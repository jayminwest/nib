//! The pen as a pointer: reports in, pointer events out. [`Pen`] holds what is
//! down, so every press it reports gets its release, also when the pen leaves
//! or the tablet is unplugged in the middle of a stroke.

use crate::report::{POSITION_MAX, PRESSURE_MAX, PenReport};

/// How long after a press a second one at the same place still counts as the same click run.
const CLICK_SECONDS: f64 = 0.5;
/// How far, in display points, a second press may be from the first.
const CLICK_POINTS: f64 = 6.0;
/// A pen held flat reads 90 degrees: tilt is reported as a share of that.
const FLAT_DEGREES: f64 = 90.0;

/// A display's place on the desktop, in points, as the system gives it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// What can be pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// The end that touches the tablet: the nib, or the eraser.
    Tip,
    /// The barrel button nearer the tip.
    Lower,
    /// The barrel button farther from the tip.
    Upper,
}

const BUTTONS: [Button; 3] = [Button::Tip, Button::Lower, Button::Upper];

/// What a [`Stroke`] says of its button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Nothing is held: the pen hovers.
    Move,
    Down,
    /// The button is held and the pen moved.
    Drag,
    Up,
}

/// The pen at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    pub phase: Phase,
    /// The button the phase is about; [`Button::Tip`] for a move.
    pub button: Button,
    /// Which press of a run of quick presses this is: 1, or 2 for a double click. 0 for a move.
    pub clicks: u8,
    /// On the desktop, in points.
    pub x: f64,
    pub y: f64,
    /// 0 to 1.
    pub pressure: f64,
    /// -1 (flat to the left) to 1 (flat to the right).
    pub tilt_x: f64,
    /// -1 (flat toward the user) to 1 (flat away).
    pub tilt_y: f64,
}

/// What the system is told.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    /// The pen came into range, with its eraser end or not.
    Near {
        eraser: bool,
    },
    /// The pen left.
    Far,
    Stroke(Stroke),
}

/// The pen's state between reports.
#[derive(Debug, Default)]
pub struct Pen {
    near: bool,
    held: [bool; 3],
    clicks: [u8; 3],
    /// The last press: its button, when, where, and its place in the run.
    pressed: Option<(Button, f64, f64, f64)>,
    last: Option<Stroke>,
}

impl Pen {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the pen is in range.
    #[must_use]
    pub fn near(&self) -> bool {
        self.near
    }

    /// The events one report makes. `display` is where the tablet's own display
    /// is now, and `now` is in seconds on any steady clock.
    pub fn step(&mut self, report: &PenReport, display: Rect, now: f64) -> Vec<Event> {
        if !report.near {
            return self.lift();
        }
        let mut events = Vec::new();
        if !self.near {
            self.near = true;
            events.push(Event::Near { eraser: report.eraser });
        }
        let hover = Stroke {
            phase: Phase::Move,
            button: Button::Tip,
            clicks: 0,
            x: display.x + share(report.x, POSITION_MAX) * (display.width - 1.0),
            y: display.y + share(report.y, POSITION_MAX) * (display.height - 1.0),
            pressure: 0.0,
            tilt_x: (f64::from(report.tilt_x) / FLAT_DEGREES).clamp(-1.0, 1.0),
            tilt_y: (-f64::from(report.tilt_y) / FLAT_DEGREES).clamp(-1.0, 1.0),
        };
        let pressure = share(report.pressure, PRESSURE_MAX);
        let now_held = [report.tip, report.lower, report.upper];
        let before = events.len();
        for (i, button) in BUTTONS.into_iter().enumerate() {
            let phase = match (self.held[i], now_held[i]) {
                (false, true) => {
                    self.clicks[i] = self.run(button, now, &hover);
                    Phase::Down
                }
                (true, false) => Phase::Up,
                _ => continue,
            };
            self.held[i] = now_held[i];
            let pressure =
                if phase == Phase::Down && button == Button::Tip { pressure } else { 0.0 };
            events.push(Event::Stroke(Stroke {
                phase,
                button,
                clicks: self.clicks[i],
                pressure,
                ..hover
            }));
        }
        if events.len() == before {
            events.push(Event::Stroke(match self.held.iter().position(|held| *held) {
                Some(i) => Stroke {
                    phase: Phase::Drag,
                    button: BUTTONS[i],
                    clicks: self.clicks[i],
                    pressure: if report.tip { pressure } else { 0.0 },
                    ..hover
                },
                None => hover,
            }));
        }
        self.last = Some(hover);
        events
    }

    /// Ends whatever is going on: releases what is held, then the pen leaves.
    /// Call it when the tablet goes away. Nothing to end is no events.
    pub fn lift(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        if let Some(last) = self.last.take() {
            for (i, button) in BUTTONS.into_iter().enumerate() {
                if std::mem::take(&mut self.held[i]) {
                    let clicks = self.clicks[i];
                    events.push(Event::Stroke(Stroke { phase: Phase::Up, button, clicks, ..last }));
                }
            }
        }
        if std::mem::take(&mut self.near) {
            events.push(Event::Far);
        }
        events
    }

    /// The place of a press in its run of quick presses, and remembers the press.
    fn run(&mut self, button: Button, now: f64, at: &Stroke) -> u8 {
        let clicks = match self.pressed {
            Some((b, when, x, y))
                if b == button
                    && now - when <= CLICK_SECONDS
                    && (at.x - x).abs() <= CLICK_POINTS
                    && (at.y - y).abs() <= CLICK_POINTS =>
            {
                self.clicks[BUTTONS.iter().position(|b| *b == button).unwrap_or(0)]
                    .saturating_add(1)
            }
            _ => 1,
        };
        self.pressed = Some((button, now, at.x, at.y));
        clicks
    }
}

fn share(value: u16, max: u16) -> f64 {
    f64::from(value) / f64::from(max)
}

#[cfg(test)]
mod tests;
