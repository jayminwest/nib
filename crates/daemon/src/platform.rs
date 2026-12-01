//! The Mac behind the driver's [`Host`]: the tablet through `hidapi`, the
//! displays and the pointer events through CoreGraphics. This file alone
//! touches either (`budgets/layer-rules.json`, `ffi-in-platform`). It holds no
//! decisions, and no test runs it: check it by hand with the tablet.
#![expect(unsafe_code, reason = "declares one CoreGraphics function the bindings lack")]

use std::io::Write;
use std::time::{Duration, Instant};

use core_graphics::display::CGDisplay;
use core_graphics::event::{CGEvent, CGEventTapLocation, CGEventType, CGMouseButton, EventField};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use core_graphics::geometry::CGPoint;
use hidapi::{HidApi, HidDevice};

use nib_core::{Button, Event, Phase, Rect, Stroke, Tablet};

use crate::driver::{Host, Idle, Reports};

/// How long a read waits for a report, so a stop is seen soon.
const READ_MS: i32 = 100;
/// How long the driver waits before it looks for the tablet again.
const RETRY: Duration = Duration::from_millis(500);
/// `kCGEventMouseSubtypeTabletPoint`: the event carries pen data.
const TABLET_POINT: i64 = 1;
/// `NSPointingDeviceType`: pen and eraser.
const PEN: i64 = 1;
const ERASER: i64 = 3;
/// Any id: proximity and point events of one pen carry the same one.
const DEVICE: i64 = 1;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    safe fn CGPreflightPostEventAccess() -> bool;
}

/// This machine.
pub struct Mac {
    hid: Option<HidApi>,
    started: Instant,
    told: bool,
}

impl Mac {
    pub fn new() -> Self {
        Self { hid: None, started: Instant::now(), told: false }
    }
}

/// The tablet's pen interface, taken from the system for as long as this lives.
pub struct MacPen(HidDevice);

impl Reports for MacPen {
    fn read(&mut self, buf: &mut [u8]) -> Option<usize> {
        self.0.read_timeout(buf, READ_MS).ok()
    }
}

impl Host for Mac {
    type Reports = MacPen;

    fn can_post(&self) -> bool {
        CGPreflightPostEventAccess()
    }

    fn open(&mut self, tablet: &Tablet) -> Option<MacPen> {
        let hid = match &mut self.hid {
            Some(hid) => {
                hid.refresh_devices().ok()?;
                hid
            }
            none => none.insert(HidApi::new().ok()?),
        };
        // Exclusive: the system stops moving the pointer for this pen itself.
        hid.set_open_exclusive(true);
        let pen = hid.device_list().find(|d| {
            (d.vendor_id(), d.product_id()) == tablet.usb && d.usage_page() == tablet.pen_usage_page
        })?;
        pen.open_device(hid).ok().map(MacPen)
    }

    fn display(&self, tablet: &Tablet) -> Option<Rect> {
        let displays = CGDisplay::active_displays().ok()?;
        let display = displays
            .into_iter()
            .map(CGDisplay::new)
            .find(|d| (d.vendor_number(), d.model_number()) == tablet.display)?;
        let bounds = display.bounds();
        Some(Rect {
            x: bounds.origin.x,
            y: bounds.origin.y,
            width: bounds.size.width,
            height: bounds.size.height,
        })
    }

    fn post(&mut self, event: &Event) {
        // An event the system will not make is an event dropped: the next report makes another.
        let Ok(source) = CGEventSource::new(CGEventSourceStateID::HIDSystemState) else { return };
        let made = match event {
            Event::Near { eraser } => proximity(source, true, *eraser),
            Event::Far => proximity(source, false, false),
            Event::Stroke(stroke) => point(source, stroke),
        };
        if let Some(event) = made {
            event.post(CGEventTapLocation::HID);
        }
    }

    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn idle(&mut self, why: Idle) {
        if why == Idle::NoAccess && !self.told {
            self.told = true;
            // The daemon's stderr is its log. If it is closed there is no one to tell.
            let _ = writeln!(
                std::io::stderr(),
                "✗ nibd may not post pointer events, so it leaves the tablet alone\n  allow it in System Settings > Privacy & Security > Accessibility; it starts by itself then"
            );
        }
        std::thread::sleep(RETRY);
    }
}

fn proximity(source: CGEventSource, enter: bool, eraser: bool) -> Option<CGEvent> {
    let event = CGEvent::new(source).ok()?;
    event.set_type(CGEventType::TabletProximity);
    let set = |field, value| event.set_integer_value_field(field, value);
    set(EventField::TABLET_PROXIMITY_EVENT_ENTER_PROXIMITY, i64::from(enter));
    set(EventField::TABLET_PROXIMITY_EVENT_POINTER_TYPE, if eraser { ERASER } else { PEN });
    set(EventField::TABLET_PROXIMITY_EVENT_DEVICE_ID, DEVICE);
    Some(event)
}

fn point(source: CGEventSource, stroke: &Stroke) -> Option<CGEvent> {
    use CGEventType as T;
    let (kind, button) = match (stroke.phase, stroke.button) {
        (Phase::Move, _) => (T::MouseMoved, CGMouseButton::Left),
        (Phase::Down, Button::Tip) => (T::LeftMouseDown, CGMouseButton::Left),
        (Phase::Drag, Button::Tip) => (T::LeftMouseDragged, CGMouseButton::Left),
        (Phase::Up, Button::Tip) => (T::LeftMouseUp, CGMouseButton::Left),
        (Phase::Down, Button::Lower) => (T::RightMouseDown, CGMouseButton::Right),
        (Phase::Drag, Button::Lower) => (T::RightMouseDragged, CGMouseButton::Right),
        (Phase::Up, Button::Lower) => (T::RightMouseUp, CGMouseButton::Right),
        (Phase::Down, Button::Upper) => (T::OtherMouseDown, CGMouseButton::Center),
        (Phase::Drag, Button::Upper) => (T::OtherMouseDragged, CGMouseButton::Center),
        (Phase::Up, Button::Upper) => (T::OtherMouseUp, CGMouseButton::Center),
    };
    let event =
        CGEvent::new_mouse_event(source, kind, CGPoint::new(stroke.x, stroke.y), button).ok()?;
    event.set_integer_value_field(EventField::MOUSE_EVENT_SUB_TYPE, TABLET_POINT);
    event.set_integer_value_field(EventField::TABLET_EVENT_DEVICE_ID, DEVICE);
    if stroke.clicks > 0 {
        event
            .set_integer_value_field(EventField::MOUSE_EVENT_CLICK_STATE, i64::from(stroke.clicks));
    }
    event.set_double_value_field(EventField::MOUSE_EVENT_PRESSURE, stroke.pressure);
    event.set_double_value_field(EventField::TABLET_EVENT_POINT_PRESSURE, stroke.pressure);
    event.set_double_value_field(EventField::TABLET_EVENT_TILT_X, stroke.tilt_x);
    event.set_double_value_field(EventField::TABLET_EVENT_TILT_Y, stroke.tilt_y);
    Some(event)
}
