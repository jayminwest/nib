//! A user-space driver for `XPPen` drawing tablets on macOS, in place of the vendor software.
//!
//! The core holds the domain logic. It does no terminal or process IO and knows
//! nothing about its front ends, so every consumer gets the same behavior and
//! the same errors.
//!
//! The driver is three steps, each a module: bytes from the tablet become a
//! [`PenReport`]; a [`Pen`] turns reports into pointer [`Event`]s placed on
//! the tablet's own display; the daemon posts those to the system.

mod error;
mod pen;
mod report;
mod tablet;

pub use error::{Error, Result};
pub use pen::{Button, Event, Pen, Phase, Rect, Stroke};
pub use report::PenReport;
pub use tablet::{ARTIST_13_3_PRO_V2, Tablet};

/// Placeholder capability: replace it with the first real one.
///
/// # Errors
///
/// [`Error::Invalid`] when `name` is blank.
pub fn greet(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Invalid {
            message: "name is empty".into(),
            hint: Some("pass a non-empty name".into()),
        });
    }
    Ok(format!("hello, {name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greets_a_trimmed_name() {
        assert_eq!(greet("  ada ").unwrap(), "hello, ada");
    }

    #[test]
    fn rejects_a_blank_name_as_invalid() {
        let err = greet("   ").unwrap_err();
        assert_eq!(err.code(), "invalid");
        assert!(err.hint().is_some());
    }
}
