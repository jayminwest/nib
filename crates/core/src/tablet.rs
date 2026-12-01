//! The tablets nib drives, and how to find each one's pen and its display.

/// One tablet model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tablet {
    pub name: &'static str,
    /// USB vendor and product ids.
    pub usb: (u16, u16),
    /// The HID usage page of the interface that sends pen reports.
    pub pen_usage_page: u16,
    /// The vendor and product numbers in the EDID of the tablet's own display.
    /// They are the same on every machine and after every replug, so the
    /// display is looked up, never remembered.
    pub display: (u32, u32),
}

/// The `XPPen` Artist 13.3 Pro V2.
pub const ARTIST_13_3_PRO_V2: Tablet = Tablet {
    name: "Artist 13.3 Pro V2",
    usb: (0x28bd, 0x096e),
    pen_usage_page: 0x0d,
    display: (0x54e4, 0x1302),
};
