//! What the tablet sends: one pen report, decoded. This module alone knows the
//! byte layout, so a second tablet model is a change here and nowhere else.

/// The largest value of [`PenReport::x`] and [`PenReport::y`].
pub const POSITION_MAX: u16 = 32767;
/// The largest value of [`PenReport::pressure`].
pub const PRESSURE_MAX: u16 = 16383;

const PEN_REPORT: u8 = 7;
const LENGTH: usize = 10;

/// One report from the pen interface of an `XPPen` Artist 13.3 Pro V2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "one bool per flag bit of the report")]
pub struct PenReport {
    /// The pen is in range of the tablet.
    pub near: bool,
    /// The end that faces the tablet touches it.
    pub tip: bool,
    /// The barrel button nearer the tip is held.
    pub lower: bool,
    /// The barrel button farther from the tip is held.
    pub upper: bool,
    /// The eraser end faces the tablet.
    pub eraser: bool,
    /// Across the tablet, 0 at its left edge to [`POSITION_MAX`].
    pub x: u16,
    /// Down the tablet, 0 at its top edge to [`POSITION_MAX`].
    pub y: u16,
    /// 0 to [`PRESSURE_MAX`].
    pub pressure: u16,
    /// Degrees from upright: right is positive.
    pub tilt_x: i8,
    /// Degrees from upright: toward the user is positive.
    pub tilt_y: i8,
}

impl PenReport {
    /// Decodes `bytes` as read from the pen interface, report id first.
    /// Anything else the tablet sends is `None`: there is nothing to do with it.
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let &[PEN_REPORT, flags, x0, x1, y0, y1, p0, p1, tx, ty] = bytes.get(..LENGTH)? else {
            return None;
        };
        let bit = |n: u8| flags & (1 << n) != 0;
        Some(Self {
            near: bit(5),
            tip: bit(0),
            lower: bit(1),
            upper: bit(2),
            eraser: bit(3),
            x: u16::from_le_bytes([x0, x1]).min(POSITION_MAX),
            y: u16::from_le_bytes([y0, y1]).min(POSITION_MAX),
            pressure: u16::from_le_bytes([p0, p1]).min(PRESSURE_MAX),
            tilt_x: i8::from_le_bytes([tx]),
            tilt_y: i8::from_le_bytes([ty]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A report as the tablet sends it: flags, x, y, pressure, tilt.
    fn bytes(flags: u8, x: u16, y: u16, pressure: u16, tilt: (i8, i8)) -> Vec<u8> {
        let mut b = vec![7, flags];
        for v in [x, y, pressure] {
            b.extend(v.to_le_bytes());
        }
        b.extend([tilt.0.to_le_bytes()[0], tilt.1.to_le_bytes()[0]]);
        b
    }

    #[test]
    fn decodes_a_pressed_tip() {
        // Captured from the tablet: flags 10100001, x=19896 y=18638 p=11108 tilt=16,-1.
        let r = PenReport::parse(&bytes(0b1010_0001, 19896, 18638, 11108, (16, -1))).unwrap();
        assert!(r.near && r.tip && !r.lower && !r.upper && !r.eraser);
        assert_eq!((r.x, r.y, r.pressure, r.tilt_x, r.tilt_y), (19896, 18638, 11108, 16, -1));
    }

    #[test]
    fn decodes_each_flag_the_tablet_was_seen_to_send() {
        let flags = |f: u8| {
            let r = PenReport::parse(&bytes(f, 0, 0, 0, (0, 0))).unwrap();
            (r.near, r.tip, r.lower, r.upper, r.eraser)
        };
        assert_eq!(flags(0b1010_0000), (true, false, false, false, false));
        assert_eq!(flags(0b1010_0011), (true, true, true, false, false));
        assert_eq!(flags(0b1010_0100), (true, false, false, true, false));
        assert_eq!(flags(0b1010_1001), (true, true, false, false, true));
        assert_eq!(flags(0b1100_0000), (false, false, false, false, false));
    }

    #[test]
    fn holds_values_inside_their_ranges() {
        let r = PenReport::parse(&bytes(0b1010_0000, 40000, 65535, 20000, (0, 0))).unwrap();
        assert_eq!((r.x, r.y, r.pressure), (POSITION_MAX, POSITION_MAX, PRESSURE_MAX));
    }

    #[test]
    fn anything_else_is_not_a_pen_report() {
        assert_eq!(PenReport::parse(&[]), None);
        assert_eq!(PenReport::parse(&[7, 0xa0, 0, 0]), None);
        assert_eq!(PenReport::parse(&[6, 0, 5, 0, 0, 0, 0, 0, 0, 0]), None);
    }
}
