//! Deep-link target parser (derived from crmne/zapfast src/target.rs).

use crate::text_util;

const PHONE_SERVER: &str = "s.whatsapp.net";
const MIN_DIGITS: usize = 6;
const MAX_DIGITS: usize = 15;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub chat: String,
    pub text: Option<String>,
}

impl Request {
    pub fn display_name(&self) -> String {
        text_util::phone(&number_of_jid(&self.chat).unwrap_or_default())
    }

    pub fn verb(&self) -> String {
        match self.text.as_deref().filter(|text| !text.trim().is_empty()) {
            Some(text) => format!("open {}\t{}", self.chat, encode(text)),
            None => format!("open {}", self.chat),
        }
    }

    pub fn from_verb(verb: &str) -> Option<Self> {
        let (chat, text) = match verb.split_once('\t') {
            Some((chat, text)) => (chat, Some(decode(text))),
            None => (verb, None),
        };
        number_of_jid(chat)?;
        Some(Self {
            chat: chat.to_owned(),
            text: text.filter(|text| !text.trim().is_empty()),
        })
    }
}

pub fn parse(target: &str) -> Option<Request> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (_, query) = split_query(trimmed);
    Some(Request {
        chat: format!("{}@{PHONE_SERVER}", number_of(trimmed)?),
        text: parameter(query, "text")
            .map(decode)
            .filter(|text| !text.trim().is_empty()),
    })
}

fn number_of(target: &str) -> Option<String> {
    let (head, query) = split_query(target);
    let lower = head.to_ascii_lowercase();
    if lower.starts_with("whatsapp:") || lower.starts_with("whatsapp-send:") {
        return parameter(query, "phone").and_then(number_in);
    }
    if let Some((host, path)) = http_host_path(head) {
        return match host.to_ascii_lowercase().as_str() {
            "wa.me" | "www.wa.me" => last_segment(path)
                .and_then(number_in)
                .or_else(|| parameter(query, "phone").and_then(number_in)),
            "api.whatsapp.com" | "web.whatsapp.com" => {
                parameter(query, "phone").and_then(number_in)
            }
            _ => None,
        };
    }
    let bare = match lower.strip_prefix("wa.me/") {
        Some(_) => &head["wa.me/".len()..],
        None => head,
    };
    number_in(bare)
}

fn split_query(target: &str) -> (&str, &str) {
    let target = target.split('#').next().unwrap_or(target);
    match target.split_once('?') {
        Some((head, query)) => (head, query),
        None => (target, ""),
    }
}

fn http_host_path(target: &str) -> Option<(&str, &str)> {
    let rest = target
        .strip_prefix("https://")
        .or_else(|| target.strip_prefix("http://"))?;
    Some(rest.split_once('/').unwrap_or((rest, "")))
}

fn last_segment(path: &str) -> Option<&str> {
    let path = path.trim_end_matches('/');
    path.rsplit('/').next().filter(|segment| !segment.is_empty())
}

fn number_in(text: &str) -> Option<String> {
    let text = decode(text);
    let mut digits = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_ascii_digit() {
            digits.push(character);
        } else if !matches!(character, '+' | ' ' | '-' | '(' | ')' | '.') {
            return None;
        }
    }
    is_a_number(&digits).then_some(digits)
}

fn is_a_number(digits: &str) -> bool {
    (MIN_DIGITS..=MAX_DIGITS).contains(&digits.len())
}

fn number_of_jid(id: &str) -> Option<String> {
    let (user, server) = id.split_once('@')?;
    (server == PHONE_SERVER && user.chars().all(|c| c.is_ascii_digit()) && is_a_number(user))
        .then(|| user.to_owned())
}

fn parameter<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    if query.is_empty() {
        return None;
    }
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name == key).then_some(value)
    })
}

fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && let Some(high) = bytes.get(index + 1).copied().and_then(hex_digit)
            && let Some(low) = bytes.get(index + 2).copied().and_then(hex_digit)
        {
            out.push(high * 16 + low);
            index += 3;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn hex_digit(byte: u8) -> Option<u8> {
    char::from(byte).to_digit(16).map(|digit| digit as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_wame_and_scheme_targets_resolve() {
        assert_eq!(
            parse("https://wa.me/20123456789?text=hello%20world"),
            Some(Request {
                chat: "20123456789@s.whatsapp.net".into(),
                text: Some("hello world".into()),
            })
        );
        assert_eq!(
            parse("whatsapp://send?phone=%2B20123456789"),
            Some(Request {
                chat: "20123456789@s.whatsapp.net".into(),
                text: None,
            })
        );
        assert!(parse("call 20123456789").is_none());
        assert!(parse("https://example.com/20123456789").is_none());
        let req = parse("+20 (123) 456-789").unwrap();
        assert_eq!(Request::from_verb(req.verb().strip_prefix("open ").unwrap()), Some(req));
    }
}
