use std::collections::VecDeque;
use std::sync::atomic::AtomicBool;

use nib_core::{ARTIST_13_3_PRO_V2, Button, Phase};

use super::*;

const DISPLAY: Rect = Rect { x: 1512.0, y: 0.0, width: 1920.0, height: 1080.0 };
const HOVER: u8 = 0b1010_0000;
const TOUCH: u8 = 0b1010_0001;
const GONE: u8 = 0b1100_0000;

/// A pen report as the tablet sends it, at the tablet's top left corner.
fn report(flags: u8) -> Vec<u8> {
    vec![7, flags, 0, 0, 0, 0, 0, 0, 0, 0]
}

/// One plug-in of the tablet: the reports it sends before it is unplugged.
struct Plug(VecDeque<Vec<u8>>);

impl Reports for Plug {
    fn read(&mut self, buf: &mut [u8]) -> Option<usize> {
        let bytes = self.0.pop_front()?;
        buf[..bytes.len()].copy_from_slice(&bytes);
        Some(bytes.len())
    }
}

/// A scripted machine. It stops the driver when it first idles with no plug left.
struct Machine<'a> {
    can_post: bool,
    plugs: VecDeque<Vec<Vec<u8>>>,
    /// What each look for the display finds; the last answer stays.
    displays: VecDeque<Option<Rect>>,
    opened: usize,
    idled: Vec<Idle>,
    posted: Vec<Event>,
    stop: &'a AtomicBool,
}

impl<'a> Machine<'a> {
    fn new(stop: &'a AtomicBool, plugs: &[&[Vec<u8>]]) -> Self {
        Self {
            can_post: true,
            plugs: plugs.iter().map(|p| p.to_vec()).collect(),
            displays: VecDeque::from([Some(DISPLAY)]),
            opened: 0,
            idled: Vec::new(),
            posted: Vec::new(),
            stop,
        }
    }

    fn run(mut self) -> Self {
        let stop = self.stop;
        drive(&mut self, &ARTIST_13_3_PRO_V2, stop);
        self
    }

    fn strokes(&self) -> Vec<(Phase, Button)> {
        self.posted
            .iter()
            .filter_map(|e| match e {
                Event::Stroke(s) => Some((s.phase, s.button)),
                _ => None,
            })
            .collect()
    }
}

impl Host for Machine<'_> {
    type Reports = Plug;

    fn can_post(&self) -> bool {
        self.can_post
    }

    fn open(&mut self, _: &Tablet) -> Option<Plug> {
        let plug = self.plugs.pop_front()?;
        self.opened += 1;
        Some(Plug(plug.into()))
    }

    fn display(&self, _: &Tablet) -> Option<Rect> {
        self.displays.front().copied().flatten()
    }

    fn post(&mut self, event: &Event) {
        self.posted.push(*event);
        if self.displays.len() > 1 {
            self.displays.pop_front();
        }
    }

    fn now(&self) -> f64 {
        0.0
    }

    fn idle(&mut self, why: Idle) {
        self.idled.push(why);
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[test]
fn the_pen_draws_on_the_tablets_display() {
    let stop = AtomicBool::new(false);
    let plug =
        [report(HOVER), report(TOUCH), vec![6, 0, 5, 0, 0, 0, 0, 0], report(HOVER), report(GONE)];
    let m = Machine::new(&stop, &[&plug]).run();
    assert_eq!(m.posted.first(), Some(&Event::Near { eraser: false }));
    assert_eq!(
        m.strokes(),
        [(Phase::Move, Button::Tip), (Phase::Down, Button::Tip), (Phase::Up, Button::Tip)]
    );
    let Event::Stroke(first) = m.posted[1] else { panic!("{:?}", m.posted) };
    assert_eq!((first.x, first.y), (DISPLAY.x, DISPLAY.y));
    assert_eq!(m.posted.last(), Some(&Event::Far));
    assert_eq!(m.idled, [Idle::NoTablet]);
}

#[test]
fn an_unplug_mid_stroke_releases_the_pen_and_a_replug_is_followed() {
    let stop = AtomicBool::new(false);
    let (first, second) = ([report(HOVER), report(TOUCH)], [report(HOVER), report(GONE)]);
    let m = Machine::new(&stop, &[&first, &second]).run();
    assert_eq!(m.opened, 2);
    assert_eq!(
        m.strokes(),
        [
            (Phase::Move, Button::Tip),
            (Phase::Down, Button::Tip),
            (Phase::Up, Button::Tip),
            (Phase::Move, Button::Tip)
        ]
    );
    let far = m.posted.iter().filter(|e| **e == Event::Far).count();
    assert_eq!(far, 2);
}

#[test]
fn the_display_is_looked_up_each_time_the_pen_arrives() {
    let stop = AtomicBool::new(false);
    let moved = Rect { x: -1920.0, ..DISPLAY };
    let plug = [report(HOVER), report(GONE), report(HOVER)];
    let mut m = Machine::new(&stop, &[&plug]);
    // The arrangement changes after the first visit's three events (near, move, far).
    m.displays = VecDeque::from([Some(DISPLAY), Some(DISPLAY), Some(DISPLAY), Some(moved)]);
    let m = m.run();
    let xs: Vec<f64> = m
        .posted
        .iter()
        .filter_map(|e| match e {
            Event::Stroke(s) => Some(s.x),
            _ => None,
        })
        .collect();
    assert_eq!(xs, [DISPLAY.x, moved.x]);
}

#[test]
fn a_tablet_whose_display_is_dark_moves_nothing() {
    let stop = AtomicBool::new(false);
    let plug = [report(HOVER), report(TOUCH), report(GONE)];
    let mut m = Machine::new(&stop, &[&plug]);
    m.displays = VecDeque::from([None]);
    assert_eq!(m.run().posted, []);
}

#[test]
fn without_leave_to_post_the_tablet_is_left_alone() {
    let stop = AtomicBool::new(false);
    let plug = [report(HOVER)];
    let mut m = Machine::new(&stop, &[&plug]);
    m.can_post = false;
    let m = m.run();
    assert_eq!((m.opened, m.idled.as_slice()), (0, &[Idle::NoAccess][..]));
    assert_eq!(m.posted, []);
}

#[test]
fn a_stop_ends_the_driver_while_the_tablet_is_plugged_in() {
    let stop = AtomicBool::new(true);
    let plug = [report(HOVER)];
    let m = Machine::new(&stop, &[&plug]).run();
    assert_eq!((m.opened, m.posted.len()), (0, 0));
}
