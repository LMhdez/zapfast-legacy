//! Unicode BiDi paragraph & character direction helpers using unicode-bidi (derived from src/bidi.rs).

use unicode_bidi::BidiInfo;

/// Whether the first paragraph's base direction is right to left.
pub fn base_rtl(text: &str) -> bool {
    let info = BidiInfo::new(text, None);
    info.paragraphs
        .first()
        .is_some_and(|paragraph| paragraph.level.is_rtl())
}

/// Whether the first strong character in any paragraph is right to left.
pub fn message_rtl(text: &str) -> bool {
    unicode_bidi::get_base_direction_full(text) == unicode_bidi::Direction::Rtl
}

/// Whether `c` is strongly right-to-left (Hebrew, Arabic, Syriac, Thaana, N'Ko, etc.).
pub fn is_rtl(c: char) -> bool {
    let u = c as u32;
    matches!(
        u,
        0x0590..=0x08FF
            | 0xFB1D..=0xFEFF
            | 0x10800..=0x10FFF
            | 0x1E800..=0x1EFFF
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rtl_detection_matches_uba() {
        assert!(!base_rtl("Hello world"));
        assert!(base_rtl("مرحبا بالعالم"));
        assert!(message_rtl("\nשלום"));
        assert!(!message_rtl("Hello שלום"));
        assert!(is_rtl('א'));
        assert!(!is_rtl('A'));
    }
}
