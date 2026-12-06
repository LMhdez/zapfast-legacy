//! Zero-dependency Unicode BiDi paragraph & character direction helpers (UBA P2/P3 strong scan).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StrongDir {
    Ltr,
    Rtl,
}

fn classify_strong(c: char) -> Option<StrongDir> {
    if is_rtl(c) {
        return Some(StrongDir::Rtl);
    }
    match c {
        '\u{200E}' => Some(StrongDir::Ltr),
        '\u{200F}' | '\u{061C}' => Some(StrongDir::Rtl),
        // Latin, Greek, Cyrillic, Armenian, CJK/Hiragana/Katakana/Hangul, Indic, Thai/Lao/Myanmar/Georgian/Ethiopic
        'A'..='Z'
        | 'a'..='z'
        | '\u{00C0}'..='\u{02AF}'
        | '\u{0370}'..='\u{058F}'
        | '\u{0900}'..='\u{109F}'
        | '\u{1100}'..='\u{1FFF}'
        | '\u{3040}'..='\u{A4CF}'
        | '\u{AC00}'..='\u{D7AF}' => Some(StrongDir::Ltr),
        _ => None,
    }
}

fn paragraph_strong_dir(para: &str) -> Option<StrongDir> {
    let mut skip_isolate: usize = 0;
    for c in para.chars() {
        match c {
            // LRI, RLI, FSI push an isolate run whose internals don't decide outer P2 direction
            '\u{2066}' | '\u{2067}' | '\u{2068}' => skip_isolate = skip_isolate.saturating_add(1),
            '\u{2069}' => skip_isolate = skip_isolate.saturating_sub(1),
            _ if skip_isolate == 0 => {
                if let Some(dir) = classify_strong(c) {
                    return Some(dir);
                }
            }
            _ => {}
        }
    }
    None
}

/// Whether the first paragraph's base direction is right to left.
pub fn base_rtl(text: &str) -> bool {
    let first = text.split('\n').next().unwrap_or("");
    paragraph_strong_dir(first) == Some(StrongDir::Rtl)
}

/// Whether the first strong character in any paragraph is right to left.
pub fn message_rtl(text: &str) -> bool {
    for para in text.split('\n') {
        if let Some(dir) = paragraph_strong_dir(para) {
            return dir == StrongDir::Rtl;
        }
    }
    false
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
        assert!(base_rtl("\u{2066}English\u{2069} שלום"));
        assert!(is_rtl('א'));
        assert!(!is_rtl('A'));
    }
}
