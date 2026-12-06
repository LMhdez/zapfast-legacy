//! Text normalization, phone formatting, hex encoding, and presentation metadata guards.

use unicode_segmentation::UnicodeSegmentation;

/// Hex-encode raw bytes in lowercase ASCII.
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(char::from(DIGITS[(b >> 4) as usize]));
        out.push(char::from(DIGITS[(b & 0x0f) as usize]));
    }
    out
}

/// Decode lowercase/uppercase hexadecimal text; rejects odd lengths or non-hex bytes.
pub fn unhex(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    if bytes.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        let hi = char::from(pair[0]).to_digit(16)? as u8;
        let lo = char::from(pair[1]).to_digit(16)? as u8;
        out.push((hi << 4) | lo);
    }
    Some(out)
}

/// Strip common combining diacritics for accent- and case-insensitive search without ICU data tables.
pub fn search_key(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if is_combining_mark(c) {
            continue;
        }
        for lc in fold_char(c).to_lowercase() {
            match lc {
                'ß' => out.push_str("ss"),
                'ς' => out.push('σ'),
                other => out.push(other),
            }
        }
    }
    out
}

fn is_combining_mark(c: char) -> bool {
    matches!(
        c as u32,
        0x0300..=0x036F
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x20D0..=0x20FF
            | 0xFE20..=0xFE2F
    )
}

fn fold_char(c: char) -> char {
    match c {
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'Ç' | 'ç' => 'c',
        'È' | 'É' | 'Ê' | 'Ë' | 'è' | 'é' | 'ê' | 'ë' => 'e',
        'Ì' | 'Í' | 'Î' | 'Ï' | 'ì' | 'í' | 'î' | 'ï' => 'i',
        'Ñ' | 'ñ' => 'n',
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' | 'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
        'Ù' | 'Ú' | 'Û' | 'Ü' | 'ù' | 'ú' | 'û' | 'ü' => 'u',
        'Ý' | 'Ÿ' | 'ý' | 'ÿ' => 'y',
        other => other,
    }
}

/// Whether a contact/pack search matches `name` by substring or ordered word prefix.
pub fn search_matches(name: &str, needle: &str) -> bool {
    if name.contains(needle) {
        return true;
    }
    let mut parts = search_words(needle).peekable();
    if parts.peek().is_none() {
        return false;
    }
    let mut words = search_words(name);
    parts.all(|part| words.any(|word| word.starts_with(part)))
}

fn search_words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_whitespace() || c.is_ascii_punctuation())
        .filter(|word| !word.is_empty())
}

/// Group E.164 digits as `+<digits>` with lightweight 3/4-digit spacing when country formatting
/// is absent on constrained targets.
pub fn phone(digits: &str) -> String {
    let clean: String = digits.chars().filter(char::is_ascii_digit).collect();
    if clean.is_empty() {
        return String::new();
    }
    if clean.len() <= 4 {
        return format!("+{clean}");
    }
    if clean.starts_with('1') && clean.len() == 11 {
        return format!("+1 ({}) {}-{}", &clean[1..4], &clean[4..7], &clean[7..11]);
    }
    let mut out = String::with_capacity(clean.len() + 6);
    out.push('+');
    let cc_len = if clean.starts_with("44") || clean.starts_with("49") || clean.starts_with("55") || clean.starts_with("34") || clean.starts_with("33") || clean.starts_with("39") {
        2
    } else if clean.len() > 10 {
        2
    } else {
        1
    };
    out.push_str(&clean[..cc_len]);
    for chunk in clean[cc_len..].as_bytes().chunks(3) {
        out.push(' ');
        out.push_str(std::str::from_utf8(chunk).unwrap_or_default());
    }
    out
}

/// Count Unicode grapheme clusters (used for UI password length / truncation safety).
pub fn grapheme_count(text: &str) -> usize {
    text.graphemes(true).count()
}

/// Sanitize fallback author/dialog title (never expose Ninegram `"Self"` placeholder or control chars).
pub fn sanitize_title(raw: &str, fallback: &str) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_owned();
    if clean.is_empty() || clean.eq_ignore_ascii_case("self") || clean.eq_ignore_ascii_case("ninegram") {
        fallback.to_owned()
    } else {
        clean
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_and_case_folding_matches_desktop_queries() {
        assert_eq!(search_key("Café"), "cafe");
        assert_eq!(search_key("Weiß"), "weiss");
        assert!(search_matches("william shakespeare", "will shak"));
        assert!(search_matches("john doe", "j d"));
        assert!(!search_matches("john", "   "));
    }

    #[test]
    fn hex_roundtrip_and_invalid_inputs() {
        let data = [0x00u8, 0x0f, 0xa5, 0xff];
        assert_eq!(hex(&data), "000fa5ff");
        assert_eq!(unhex("000FA5FF").as_deref(), Some(data.as_slice()));
        assert!(unhex("0").is_none());
        assert!(unhex("zz").is_none());
    }

    #[test]
    fn sanitize_title_blocks_ninegram_placeholders() {
        assert_eq!(sanitize_title("Self", "You"), "You");
        assert_eq!(sanitize_title("Ninegram", "ZapFast"), "ZapFast");
        assert_eq!(sanitize_title("  Ada\tLovelace ", "Contact"), "AdaLovelace");
    }
}
