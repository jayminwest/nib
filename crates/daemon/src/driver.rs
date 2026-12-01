//! The driver loop: the tablet's reports in, pointer events out to the system.
//! It decides nothing about the pen (the core does); it decides when to look
//! for the tablet and for its display. The machine is behind [`Host`], so the
//! tests run the same loop on a scripted one.

use std::sync::atomic::{AtomicBool, Ordering};

use nib_core::{Event, Pen, PenReport, Rect, Tablet};

/// Why the driver has nothing to do right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Idle {
    /// The system does not let this process post pointer events. The tablet is
    /// left alone: a pen the driver took and cannot move would be a dead pen.
    NoAccess,
    /// No tablet is plugged in.
    NoTablet,
}

/// An open tablet's pen reports.
pub trait Reports {
    /// The next report's length in `buf`; `Some(0)` when none came within a
    /// short wait; `None` when the tablet is gone.
    fn read(&mut self, buf: &mut [u8]) -> Option<usize>;
}

/// The machine as the driver needs it.
pub trait Host {
    type Reports: Reports;
    /// Whether the system lets this process post pointer events.
    fn can_post(&self) -> bool;
    /// Takes the tablet's pen from the system, if the tablet is there.
    fn open(&mut self, tablet: &Tablet) -> Option<Self::Reports>;
    /// Where the tablet's own display is on the desktop now, if it is lit.
    fn display(&self, tablet: &Tablet) -> Option<Rect>;
    fn post(&mut self, event: &Event);
    /// Seconds on a steady clock.
    fn now(&self) -> f64;
    /// Waits a moment before the driver looks again.
    fn idle(&mut self, why: Idle);
}

/// Drives `tablet` until `stop` is set: across unplugs, replugs and changes of
/// display arrangement.
pub fn drive(host: &mut impl Host, tablet: &Tablet, stop: &AtomicBool) {
    let mut pen = Pen::new();
    while !stop.load(Ordering::Relaxed) {
        if !host.can_post() {
            host.idle(Idle::NoAccess);
            continue;
        }
        let Some(mut reports) = host.open(tablet) else {
            host.idle(Idle::NoTablet);
            continue;
        };
        follow(host, tablet, &mut reports, &mut pen, stop);
        // Unplugged or stopped in the middle of a stroke: nothing stays held.
        for event in pen.lift() {
            host.post(&event);
        }
    }
}

/// Follows one open tablet until it is gone or `stop` is set.
fn follow<H: Host>(
    host: &mut H,
    tablet: &Tablet,
    reports: &mut H::Reports,
    pen: &mut Pen,
    stop: &AtomicBool,
) {
    let mut buf = [0u8; 64];
    let mut display = None;
    while !stop.load(Ordering::Relaxed) {
        let Some(length) = reports.read(&mut buf) else { return };
        let Some(report) = buf.get(..length).and_then(PenReport::parse) else { continue };
        // The display is looked up each time the pen arrives and never stored
        // past that: there is no setting that can go stale.
        if report.near && !pen.near() {
            display = host.display(tablet);
        }
        let Some(display) = display else { continue };
        for event in pen.step(&report, display, host.now()) {
            host.post(&event);
        }
    }
}

#[cfg(test)]
mod tests;
