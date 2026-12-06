//! Unified validation boundary between untrusted network/message payloads and native handlers.
//! Derived from crmne/zapfast src/safety.rs + SSRF/path-traversal hardening (TASK-0004).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::Path;

/// Invisible formatting characters that can disguise file extensions or URLs.
pub fn disguises(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{180E}'
            | '\u{200B}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}'
    )
}

/// Replaces control/disguise characters with `_` so displayed filenames match stored names.
pub fn plain_file_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_control() || disguises(c) {
                '_'
            } else {
                c
            }
        })
        .collect()
}

/// Strict single-component attachment filename sanitizer (prevents traversal, colons, trailing dots/spaces).
pub fn safe_download_file_name(raw: &str, fallback: &str) -> String {
    let base = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(fallback);
    let mut clean: String = plain_file_name(base)
        .chars()
        .map(|c| if matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c })
        .collect::<String>()
        .trim()
        .trim_end_matches('.')
        .to_owned();
    if clean.is_empty() || clean == "." || clean == ".." {
        clean = fallback.to_owned();
    }
    clean
}

fn hides_anything(value: &str) -> bool {
    value.chars().any(|c| c.is_control() || disguises(c)) || value.contains('\\')
}

/// Rejects private, loopback, link-local, unspecified, documentation, and local-network hosts.
pub fn is_ssrf_unsafe_host(host: &str) -> bool {
    let h = host
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if h.is_empty()
        || h == "localhost"
        || h.ends_with(".localhost")
        || h.ends_with(".local")
        || h.ends_with(".internal")
        || h.ends_with(".home.arpa")
    {
        return true;
    }
    if let Ok(ip) = h.parse::<IpAddr>() {
        return is_non_public_ip(ip);
    }
    false
}

fn is_non_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_non_public_v4(v4),
        IpAddr::V6(v6) => is_non_public_v6(v6),
    }
}

fn is_non_public_v4(v4: Ipv4Addr) -> bool {
    let o = v4.octets();
    v4.is_private()
        || v4.is_loopback()
        || v4.is_link_local()
        || v4.is_broadcast()
        || v4.is_unspecified()
        || v4.is_multicast()
        || (o[0] == 100 && (64..=127).contains(&o[1])) // CGNAT 100.64.0.0/10
        || (o[0] == 192 && o[1] == 0 && (o[2] == 0 || o[2] == 2))
        || (o[0] == 198 && (o[1] == 18 || o[1] == 19 || (o[1] == 51 && o[2] == 100)))
        || (o[0] == 203 && o[1] == 0 && o[2] == 113)
        || o[0] >= 240
}

fn is_non_public_v6(v6: Ipv6Addr) -> bool {
    if let Some(v4) = v6.to_ipv4_mapped() {
        return is_non_public_v4(v4);
    }
    let seg = v6.segments();
    v6.is_loopback()
        || v6.is_unspecified()
        || v6.is_multicast()
        || (seg[0] & 0xfe00) == 0xfc00 // ULA fc00::/7
        || (seg[0] & 0xffc0) == 0xfe80 // Link-local fe80::/10
        || (seg[0] == 0x2001 && seg[1] == 0x0db8)
}

/// Sanitizes HTTPS link-preview URLs (blocks HTTP, userinfo credentials, loopback/private IPs, hides).
pub fn link_preview_url(value: &str) -> Option<String> {
    if hides_anything(value) {
        return None;
    }
    let url = url::Url::parse(value.trim()).ok()?;
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    let host = url.host_str()?;
    if is_ssrf_unsafe_host(host) {
        return None;
    }
    Some(url.to_string())
}

/// Preview metadata may supply a bare public host, never a dangerous URI scheme or private IP.
pub fn preview_url(value: &str) -> Option<String> {
    if hides_anything(value) {
        return None;
    }
    let value = value.trim();
    let url = match url::Url::parse(value) {
        Ok(url) => url,
        Err(_) => url::Url::parse(&format!("https://{value}")).ok()?,
    };
    if !matches!(url.scheme(), "http" | "https") || !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    let host = url.host_str()?;
    if is_ssrf_unsafe_host(host) {
        return None;
    }
    Some(url.to_string())
}

/// First HTTP(S) web address in message text, trimming outer sentence punctuation.
pub fn first_link(text: &str) -> Option<String> {
    text.split_whitespace().find_map(|token| {
        let token = token.trim_start_matches(['(', '[', '<', '"', '\'']);
        (token.starts_with("http://") || token.starts_with("https://")).then(|| {
            let mut link = token;
            loop {
                let trimmed = link.trim_end_matches(['.', ',', '?', '!', ';', ':', '>', '"', '\'']);
                let closes = |open: char, close: char| {
                    trimmed.ends_with(close)
                        && trimmed.matches(close).count() > trimmed.matches(open).count()
                };
                let trimmed = if closes('(', ')') || closes('[', ']') {
                    &trimmed[..trimmed.len() - 1]
                } else {
                    trimmed
                };
                if trimmed.len() == link.len() {
                    break trimmed.to_owned();
                }
                link = trimmed;
            }
        })
    })
}

/// Action-boundary check for opening external URLs (`http`, `https`, `mailto` only; blocks SSRF hosts for http/https).
pub fn external_url(value: &str) -> Option<String> {
    if hides_anything(value) {
        return None;
    }
    let url = url::Url::parse(value).ok()?;
    match url.scheme() {
        "http" | "https" => {
            let host = url.host_str()?;
            if is_ssrf_unsafe_host(host) {
                None
            } else {
                Some(url.to_string())
            }
        }
        "mailto" if !url.path().is_empty() => Some(url.to_string()),
        _ => None,
    }
}

/// Image formats safe for in-process preview decode.
pub fn can_preview_image(path: &Path) -> bool {
    let Some(extension) = path.extension().and_then(|value| value.to_str()) else {
        return false;
    };
    matches!(
        extension.to_ascii_lowercase().as_str(),
        "jpg" | "jpeg" | "png" | "gif" | "webp"
    )
}

/// Extract WhatsApp group invite code if the URI matches official domains/schemes.
pub fn group_invite_code(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(url) = url::Url::parse(trimmed)
        && matches!(url.scheme(), "whatsapp" | "whatsapp-send")
    {
        let host = url.host_str().unwrap_or_default();
        if host.eq_ignore_ascii_case("chat") {
            for (key, val) in url.query_pairs() {
                if key == "code" {
                    if is_valid_group_invite_code(&val) {
                        return Some(val.into_owned());
                    }
                    if let Some(code) = http_group_invite_code(&val) {
                        return Some(code);
                    }
                }
            }
        } else if host.eq_ignore_ascii_case("invite")
            && let Some(segments) = url.path_segments()
        {
            let mut iter = segments.filter(|s| !s.is_empty());
            if let Some(code) = iter.next()
                && iter.next().is_none()
                && is_valid_group_invite_code(code)
            {
                return Some(code.to_owned());
            }
        }
        return None;
    }
    http_group_invite_code(trimmed)
}

fn http_group_invite_code(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let url_to_parse =
        if lower.starts_with("chat.whatsapp.com/") || lower.starts_with("www.chat.whatsapp.com/") {
            format!("https://{trimmed}")
        } else {
            trimmed.to_owned()
        };
    let url = url::Url::parse(&url_to_parse).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?;
    if !host.eq_ignore_ascii_case("chat.whatsapp.com")
        && !host.eq_ignore_ascii_case("www.chat.whatsapp.com")
    {
        return None;
    }
    let mut segments = url.path_segments()?.filter(|segment| !segment.is_empty());
    let first = segments.next()?;
    let code = if first == "invite" {
        segments.next()?
    } else {
        first
    };
    (segments.next().is_none() && is_valid_group_invite_code(code)).then(|| code.to_owned())
}

fn is_valid_group_invite_code(code: &str) -> bool {
    (10..=40).contains(&code.len()) && code.chars().all(|c| c.is_ascii_alphanumeric())
}

/// Parse WhatsApp call link token + whether video (`/video/`) vs voice (`/voice/` or `/audio/`).
pub fn call_link(value: &str) -> Option<(String, bool)> {
    let url = url::Url::parse(value.trim()).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.host_str()?.eq_ignore_ascii_case("call.whatsapp.com")
    {
        return None;
    }
    let mut segments = url.path_segments()?.filter(|segment| !segment.is_empty());
    let video = match segments.next()? {
        "voice" | "audio" => false,
        "video" => true,
        _ => return None,
    };
    let token = segments.next()?;
    (segments.next().is_none()
        && (8..=64).contains(&token.len())
        && token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')))
    .then(|| (token.to_owned(), video))
}

/// Recognised safe document/media extensions allowed to hand off to viewer sheets.
pub fn can_open_attachment(path: &Path) -> bool {
    let Some(extension) = path.extension().and_then(|value| value.to_str()) else {
        return false;
    };
    matches!(
        extension.to_ascii_lowercase().as_str(),
        "jpg"
            | "jpeg"
            | "png"
            | "gif"
            | "webp"
            | "bmp"
            | "tif"
            | "tiff"
            | "heic"
            | "heif"
            | "avif"
            | "mp4"
            | "m4v"
            | "mov"
            | "webm"
            | "mkv"
            | "3gp"
            | "mp3"
            | "m4a"
            | "aac"
            | "ogg"
            | "opus"
            | "wav"
            | "flac"
            | "pdf"
            | "txt"
            | "log"
            | "csv"
            | "docx"
            | "xlsx"
            | "pptx"
            | "odt"
            | "ods"
            | "odp"
            | "rtf"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_cannot_hide_extension_or_traverse() {
        assert_eq!(plain_file_name("invoice\u{202E}fdp.scr"), "invoice_fdp.scr");
        assert_eq!(plain_file_name("tab\there.txt"), "tab_here.txt");
        let joined = "می\u{200C}خواهم 👩\u{200D}💻.pdf";
        assert_eq!(plain_file_name(joined), joined);
        assert_eq!(safe_download_file_name("../../etc/passwd", "file"), "passwd");
        assert_eq!(safe_download_file_name("file:payload.exe", "file"), "file_payload.exe");
        assert_eq!(safe_download_file_name("..", "attachment.bin"), "attachment.bin");
    }

    #[test]
    fn ssrf_and_dangerous_schemes_are_blocked() {
        for bad in [
            "https://127.0.0.1/admin",
            "https://169.254.169.254/latest/meta-data/",
            "https://10.0.0.1/internal",
            "https://172.16.0.5/",
            "https://192.168.1.1/",
            "https://[::1]/",
            "https://[::ffff:127.0.0.1]/",
            "https://user@example.org/",
            "https://localhost/secret",
            "http://example.org/docs",
            "javascript:alert(1)",
            "file:///tmp/x",
            "data:text/html,hi",
        ] {
            assert!(link_preview_url(bad).is_none(), "expected reject for {bad}");
        }
        assert_eq!(
            link_preview_url("https://example.org/docs?v=1").as_deref(),
            Some("https://example.org/docs?v=1")
        );
        assert_eq!(
            external_url("mailto:test@example.com").as_deref(),
            Some("mailto:test@example.com")
        );
        assert!(external_url("http://127.0.0.1:8080").is_none());
    }

    #[test]
    fn group_and_call_links_strictly_validated() {
        let code = "AbCdEf1234567890XyZ";
        assert_eq!(
            group_invite_code(&format!("https://chat.whatsapp.com/{code}")).as_deref(),
            Some(code)
        );
        assert_eq!(group_invite_code("https://evil.example/AbCdEf1234567890XyZ"), None);

        let token = "AbCdEf1234567890";
        assert_eq!(
            call_link(&format!("https://call.whatsapp.com/video/{token}")),
            Some((token.to_owned(), true))
        );
        assert_eq!(call_link("https://call.whatsapp.com.evil/video/AbCdEf1234567890"), None);
    }

    #[test]
    fn attachment_extensions_enforced() {
        assert!(can_open_attachment(Path::new("document.pdf")));
        assert!(!can_open_attachment(Path::new("invoice.pdf.exe")));
        assert!(!can_open_attachment(Path::new("script.ps1")));
        assert!(can_preview_image(Path::new("photo.webp")));
        assert!(!can_preview_image(Path::new("photo.jpg.exe")));
    }
}
