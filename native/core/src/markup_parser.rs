//! Linear-time WhatsApp markup parser producing typed spans (derived from crmne/zapfast src/markup.rs).

use serde::{Deserialize, Serialize};

use crate::mentions;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mention {
    pub user: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub mono: bool,
    pub quote: bool,
    pub link: Option<String>,
    pub mention: bool,
}

/// Parses WhatsApp formatting (`*bold*`, `_italic_`, `~strike~`, `` `mono` ``, ``` ```block``` ```,
/// `> quote`, `- bullet`, links, phone numbers, `@mentions`).
pub fn parse(text: &str, mentions_list: &[Mention]) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut in_block = false;
    let mut first = true;
    for line in text.split('\n') {
        if !first {
            spans.push(Span {
                text: "\n".to_owned(),
                ..Default::default()
            });
        }
        first = false;
        let trimmed = line.trim_end();
        if trimmed.trim() == "```" {
            in_block = !in_block;
            continue;
        }
        if in_block {
            spans.push(Span {
                text: line.to_owned(),
                mono: true,
                ..Default::default()
            });
            continue;
        }
        let mut quote = false;
        let mut content = line;
        if let Some(rest) = content.strip_prefix("> ") {
            quote = true;
            content = rest;
            spans.push(Span {
                text: "▎ ".to_owned(),
                quote: true,
                ..Default::default()
            });
        }
        let indent = content.len() - content.trim_start().len();
        let body = &content[indent..];
        let bullet = ["* ", "- ", "• ", "◦ "]
            .into_iter()
            .find_map(|marker| body.strip_prefix(marker));
        if let Some(rest) = bullet {
            spans.push(Span {
                text: format!("{}•  ", &content[..indent]),
                quote,
                ..Default::default()
            });
            content = rest;
        }
        for mut span in inline(content) {
            span.quote = quote;
            if span.mono {
                spans.push(span);
            } else {
                spans.extend(link_and_mention(span, mentions_list));
            }
        }
    }
    spans
}

pub fn plain(text: &str, mentions_list: &[Mention]) -> String {
    parse(text, mentions_list)
        .into_iter()
        .map(|s| s.text)
        .collect()
}

pub fn links(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for span in parse(text, &[]) {
        if let Some(link) = span.link
            && !link.starts_with("mailto:")
            && !found.contains(&link)
        {
            found.push(link);
        }
    }
    found
}

fn inline(line: &str) -> Vec<Span> {
    let chars: Vec<char> = line.chars().collect();
    let mut spans = Vec::new();
    let mut run = String::new();
    let mut flags = [false; 3];
    let flush = |run: &mut String, spans: &mut Vec<Span>, flags: [bool; 3]| {
        if !run.is_empty() {
            spans.push(Span {
                text: std::mem::take(run),
                bold: flags[0],
                italic: flags[1],
                strike: flags[2],
                ..Default::default()
            });
        }
    };
    let literal = in_links(line);
    let last_closer = last_closers(&chars, &literal);
    let mut i = 0;
    let triple = |at: usize| {
        at + 2 < chars.len() && chars[at] == '`' && chars[at + 1] == '`' && chars[at + 2] == '`'
    };
    while i < chars.len() {
        let c = chars[i];
        if triple(i)
            && let Some(close) = (i + 3..chars.len()).find(|&at| triple(at))
            && close > i + 3
        {
            flush(&mut run, &mut spans, flags);
            spans.push(Span {
                text: chars[i + 3..close].iter().collect(),
                mono: true,
                ..Default::default()
            });
            i = close + 3;
            continue;
        }
        if c == '`'
            && let Some(close) = chars[i + 1..].iter().position(|c| *c == '`')
        {
            let close = i + 1 + close;
            if close > i + 1 {
                flush(&mut run, &mut spans, flags);
                spans.push(Span {
                    text: chars[i + 1..close].iter().collect(),
                    mono: true,
                    ..Default::default()
                });
                i = close + 1;
                continue;
            }
        }
        if matches!(c, '*' | '_' | '~') && !literal[i] {
            let index = match c {
                '*' => 0,
                '_' => 1,
                _ => 2,
            };
            if flags[index] {
                if is_closer(&chars, i) {
                    flush(&mut run, &mut spans, flags);
                    flags[index] = false;
                    i += 1;
                    continue;
                }
            } else if is_opener(&chars, i) && last_closer[index].is_some_and(|close| close > i) {
                flush(&mut run, &mut spans, flags);
                flags[index] = true;
                i += 1;
                continue;
            }
        }
        run.push(c);
        i += 1;
    }
    flush(&mut run, &mut spans, flags);
    spans
}

fn last_closers(chars: &[char], literal: &[bool]) -> [Option<usize>; 3] {
    ['*', '_', '~'].map(|marker| {
        (0..chars.len()).rfind(|&j| chars[j] == marker && !literal[j] && is_closer(chars, j))
    })
}

fn in_links(line: &str) -> Vec<bool> {
    let mut literal = Vec::with_capacity(line.len());
    let mut word_start = None;
    let mark = |literal: &mut Vec<bool>, start: usize, end: usize| {
        let word = &line[start..end];
        literal.extend(std::iter::repeat_n(false, word.chars().count()));
        if !word.contains(['*', '_', '~']) {
            return;
        }
        let first = word.find(|c: char| c.is_ascii_alphanumeric());
        let http = word.to_ascii_lowercase().find("http");
        let base = literal.len() - word.chars().count();
        let mut scan = LinkScan::default();
        let mut covered = 0;
        for offset in [first, http].into_iter().flatten() {
            if offset < covered {
                continue;
            }
            let before = word[..offset].chars().next_back();
            if before.is_some_and(char::is_alphanumeric) {
                continue;
            }
            if let Some((end, _)) = scan.link_at(word, offset) {
                let from = base + word[..offset].chars().count();
                let to = base + word[..end].chars().count();
                literal[from..to].fill(true);
                covered = end;
            }
        }
    };
    for (at, c) in line.char_indices() {
        if c.is_whitespace() {
            if let Some(start) = word_start.take() {
                mark(&mut literal, start, at);
            }
            literal.push(false);
        } else if word_start.is_none() {
            word_start = Some(at);
        }
    }
    if let Some(start) = word_start {
        mark(&mut literal, start, line.len());
    }
    literal
}

fn is_opener(chars: &[char], i: usize) -> bool {
    let before_ok = i == 0 || !chars[i - 1].is_alphanumeric();
    let after_ok = chars
        .get(i + 1)
        .is_some_and(|next| !next.is_whitespace() && *next != chars[i]);
    before_ok && after_ok
}

fn is_closer(chars: &[char], i: usize) -> bool {
    let before_ok = i > 0 && !chars[i - 1].is_whitespace() && chars[i - 1] != chars[i];
    let after_ok = chars.get(i + 1).is_none_or(|next| !next.is_alphanumeric());
    before_ok && after_ok
}

fn link_and_mention(span: Span, mentions_list: &[Mention]) -> Vec<Span> {
    let mut out = Vec::new();
    let text = span.text.as_str();
    let mut plain_start = 0;
    let mut i = 0;
    let bytes = text.as_bytes();
    let mut scan = LinkScan::default();
    let mut number_read_until = 0;
    while i < text.len() {
        if !text.is_char_boundary(i) {
            i += 1;
            continue;
        }
        let at_boundary = i == 0
            || !text[..i]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric());
        if at_boundary {
            if bytes[i].is_ascii_digit() || matches!(bytes[i], b'+' | b'(') {
                if let Some(end) = date_end(text, i) {
                    i = end;
                    continue;
                }
                if i >= number_read_until {
                    let (end, digits, valid) = phone_at(text, i);
                    if valid {
                        push_plain(&mut out, &span, &text[plain_start..i]);
                        out.push(Span {
                            text: text[i..end].to_owned(),
                            link: Some(format!("tel:{digits}")),
                            bold: span.bold,
                            italic: span.italic,
                            strike: span.strike,
                            quote: span.quote,
                            ..Default::default()
                        });
                        plain_start = end;
                        i = end;
                        continue;
                    }
                    if digits.is_empty() {
                        i = end.max(i + 1);
                        continue;
                    }
                    if digits.len() > 15 && !text[end..].starts_with('@') {
                        i = end;
                        continue;
                    }
                    number_read_until = end;
                    if bytes[i] == b'('
                        && end > i
                        && let Some(digits_at) =
                            text[i + 1..end].bytes().position(|b| b.is_ascii_digit())
                    {
                        i += 1 + digits_at;
                        continue;
                    }
                }
            }
            if bytes[i] == b'@'
                && let Some((end, mention)) = mention_at(text, i, mentions_list)
            {
                push_plain(&mut out, &span, &text[plain_start..i]);
                out.push(Span {
                    text: format!("@{}", mention.name),
                    mention: true,
                    quote: span.quote,
                    ..Default::default()
                });
                plain_start = end;
                i = end;
                continue;
            }
            if bytes[i].is_ascii_alphanumeric()
                && let Some((end, url)) = scan.link_at(text, i)
            {
                push_plain(&mut out, &span, &text[plain_start..i]);
                out.push(Span {
                    text: text[i..end].to_owned(),
                    link: Some(url),
                    bold: span.bold,
                    italic: span.italic,
                    strike: span.strike,
                    quote: span.quote,
                    ..Default::default()
                });
                plain_start = end;
                i = end;
                continue;
            }
        }
        i += 1;
    }
    push_plain(&mut out, &span, &text[plain_start..]);
    out
}

fn date_end(text: &str, at: usize) -> Option<usize> {
    let date_at = at + usize::from(text[at..].starts_with('('));
    let date = text.as_bytes().get(date_at..date_at + 10)?;
    (date[4] == b'-'
        && date[7] == b'-'
        && date[..4].iter().all(u8::is_ascii_digit)
        && date[5..7].iter().all(u8::is_ascii_digit)
        && date[8..].iter().all(u8::is_ascii_digit))
    .then_some(date_at + 10)
}

fn phone_at(text: &str, at: usize) -> (usize, String, bool) {
    if let Some(end) = date_end(text, at) {
        return (end, String::new(), false);
    }
    let mut end = at;
    let mut digits = String::new();
    for (offset, c) in text[at..].char_indices() {
        if c.is_ascii_digit() {
            digits.push(c);
        } else if matches!(c, '+' | ' ' | '-' | '(' | ')') {
            if c == '+' && offset != 0 {
                break;
            }
        } else {
            break;
        }
        end = at + offset + c.len_utf8();
    }
    let run_end = end;
    while end > at && text[..end].ends_with([' ', '-', '(']) {
        end -= text[..end].chars().next_back().map_or(0, char::len_utf8);
    }
    let following = text[end..].chars().next();
    let valid = (7..=15).contains(&digits.len())
        && following.is_none_or(|c| !c.is_ascii_alphanumeric() && c != '@');
    (
        if digits.is_empty() { run_end } else { end },
        if text[at..].starts_with('+') {
            format!("+{digits}")
        } else {
            digits
        },
        valid,
    )
}

fn push_plain(out: &mut Vec<Span>, template: &Span, text: &str) {
    if !text.is_empty() {
        out.push(Span {
            text: text.to_owned(),
            link: None,
            mention: false,
            ..template.clone()
        });
    }
}

fn mention_at<'m>(text: &str, at: usize, mentions_list: &'m [Mention]) -> Option<(usize, &'m Mention)> {
    if let Some(end) = mentions::everyone_token_end(text, at)
        && let Some(mention) = mentions_list
            .iter()
            .find(|mention| mention.user == mentions::ALL_USER)
    {
        return Some((end, mention));
    }
    let rest = &text[at + 1..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.len() < 5 {
        return None;
    }
    let mention = mentions_list.iter().find(|mention| mention.user == digits)?;
    Some((at + 1 + digits.len(), mention))
}

#[derive(Default)]
struct LinkScan {
    tokens: Tokens,
    at_sign: Option<(usize, Option<usize>)>,
    slash: Option<(usize, Option<usize>)>,
    host: Option<(usize, usize, bool)>,
    host_stop: Option<(usize, usize)>,
    host_name: Option<(usize, usize, bool)>,
    not_a_host_before: usize,
}

impl LinkScan {
    fn link_at(&mut self, text: &str, at: usize) -> Option<(usize, String)> {
        let end = self.tokens.stripped_end(text, at);
        let token = &text[at..end];
        if token.len() < 4 {
            return None;
        }
        let starts = |scheme: &str| {
            token
                .get(..scheme.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(scheme))
        };
        if starts("http://") || starts("https://") {
            return (token.len() > 8).then(|| (end, token.to_owned()));
        }
        if starts("www.") {
            return Some((end, format!("https://{token}")));
        }
        if starts("mailto:") {
            return Some((end, token.to_owned()));
        }
        let at_sign = next_byte(text, at, b'@', &mut self.at_sign).filter(|s| *s < end);
        let slash = next_byte(text, at, b'/', &mut self.slash);
        if let Some(at_sign) = at_sign
            && slash.is_none_or(|s| s > at_sign)
            && self.host_is(text, at_sign + 1, end)
        {
            return Some((end, format!("mailto:{token}")));
        }
        if at >= self.not_a_host_before {
            let host_end = slash.filter(|s| *s < end).unwrap_or(end);
            match host_from(text, at, host_end) {
                Ok(()) => return Some((end, format!("https://{token}"))),
                Err(until) => self.not_a_host_before = self.not_a_host_before.max(until),
            }
        }
        None
    }

    fn host_is(&mut self, text: &str, from: usize, end: usize) -> bool {
        if let Some((asked_from, asked_end, is_host)) = self.host
            && asked_from == from
            && asked_end == end
        {
            return is_host;
        }
        let stop = match self.host_stop {
            Some((asked_from, stop)) if asked_from == from => stop,
            _ => {
                let stop = host_stops_at(text, from);
                self.host_stop = Some((from, stop));
                stop
            }
        };
        let is_host = if stop < end {
            text.as_bytes()[stop] == b':' && self.host_name_is(text, from, stop)
        } else {
            host_from(text, from, end).is_ok()
        };
        self.host = Some((from, end, is_host));
        is_host
    }

    fn host_name_is(&mut self, text: &str, from: usize, colon: usize) -> bool {
        if let Some((asked_from, asked_colon, is_host)) = self.host_name
            && asked_from == from
            && asked_colon == colon
        {
            return is_host;
        }
        let is_host = host_from(text, from, colon).is_ok();
        self.host_name = Some((from, colon, is_host));
        is_host
    }
}

fn next_byte(
    text: &str,
    at: usize,
    byte: u8,
    last: &mut Option<(usize, Option<usize>)>,
) -> Option<usize> {
    if last.is_none_or(|(from, found)| at < from || found.is_some_and(|found| found < at)) {
        let found = text.as_bytes()[at..]
            .iter()
            .position(|found| *found == byte)
            .map(|found| found + at);
        *last = Some((at, found));
    }
    last.as_ref().and_then(|(_, found)| *found)
}

fn host_from(text: &str, start: usize, end: usize) -> Result<(), usize> {
    let bytes = text.as_bytes();
    if start == end {
        return Err(start + 1);
    }
    let mut at = start;
    while at < end {
        match bytes[at] {
            b':' => break,
            b'.' => {
                if at + 1 < end && matches!(bytes[at + 1], b'.' | b'-') {
                    return Err(at + 2);
                }
                if at > start && bytes[at - 1] == b'-' {
                    return Err(at + 1);
                }
            }
            b'-' if at == start => return Err(start + 1),
            byte if byte.is_ascii_alphanumeric() || byte == b'-' => {}
            _ => return Err(at + 1),
        }
        at += 1;
    }
    let name = at;
    if is_domain(&text[start..name]) {
        Ok(())
    } else if bytes[start].is_ascii_alphanumeric() {
        Err(name)
    } else {
        Err(start + 1)
    }
}

fn host_stops_at(text: &str, from: usize) -> usize {
    text.as_bytes()[from..]
        .iter()
        .position(|byte| !(byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.')))
        .map_or(text.len(), |stop| from + stop)
}

#[derive(Default)]
struct Tokens {
    from: usize,
    end: usize,
    read: bool,
    ends: Option<Vec<u32>>,
    stripped: Vec<(usize, usize)>,
    closers: Vec<usize>,
}

impl Tokens {
    fn stripped_end(&mut self, text: &str, at: usize) -> usize {
        if !self.read || at < self.from || at >= self.end {
            self.read_token(text, at);
        }
        let end = match &self.ends {
            Some(ends) => ends[at - self.from] as usize,
            None => self.end,
        };
        let found = self
            .stripped
            .binary_search_by_key(&end, |&(raw, _)| raw)
            .expect("each end of range listed");
        self.stripped[found].1
    }

    fn read_token(&mut self, text: &str, at: usize) {
        let (mut parens, mut squares) = (0usize, 0usize);
        self.closers.clear();
        let mut end = text.len();
        for (offset, c) in text[at..].char_indices() {
            let depth = match c {
                '(' | ')' => &mut parens,
                '[' | ']' => &mut squares,
                _ => {
                    if c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '{' | '}') {
                        end = at + offset;
                        break;
                    }
                    continue;
                }
            };
            if matches!(c, '(' | '[') {
                *depth += 1;
            } else if *depth > 0 {
                *depth -= 1;
                self.closers.push(at + offset);
            } else {
                end = at + offset;
                break;
            }
        }
        self.from = at;
        self.end = end;
        self.read = true;
        if self.closers.is_empty() {
            self.ends = None;
        } else {
            let ends = self.ends.get_or_insert_with(Vec::new);
            ends.clear();
            ends.resize(end - at, end as u32);
            for (open, close) in [(b'(', b')'), (b'[', b']')] {
                let (mut enclosing, mut outer) = (end, Vec::new());
                for position in (at..end).rev() {
                    match text.as_bytes()[position] {
                        byte if byte == close => {
                            outer.push(enclosing);
                            enclosing = position;
                        }
                        byte if byte == open => enclosing = outer.pop().unwrap_or(enclosing),
                        _ => {}
                    }
                    ends[position - at] = ends[position - at].min(enclosing as u32);
                }
            }
        }
        self.stripped.clear();
        for raw in self.closers.iter().copied().chain([end]) {
            let mut stripped = raw;
            while stripped > at
                && matches!(
                    text.as_bytes()[stripped - 1],
                    b'.' | b',' | b';' | b':' | b'!' | b'?' | b'*' | b'_' | b'~'
                )
            {
                stripped -= 1;
            }
            self.stripped.push((raw, stripped));
        }
    }
}

fn is_domain(host: &str) -> bool {
    let host = host.split_once(':').map_or(host, |(name, _)| name);
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 || labels.iter().any(|label| label.is_empty()) {
        return false;
    }
    if !labels.iter().all(|label| {
        label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            && !label.starts_with('-')
            && !label.ends_with('-')
    }) {
        return false;
    }
    let tld = labels[labels.len() - 1].to_ascii_lowercase();
    if !tld.chars().all(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    match tld.len() {
        0..=1 => false,
        2 => !matches!(
            tld.as_str(),
            "js" | "rs" | "py" | "ts" | "md" | "sh" | "go" | "rb" | "cs" | "cc" | "hs" | "ml" | "so"
        ),
        _ => matches!(
            tld.as_str(),
            "com" | "net" | "org" | "edu" | "gov" | "mil" | "int" | "info" | "biz" | "app" | "dev" | "io" | "ai" | "xyz" | "site" | "online" | "tech" | "cloud" | "page" | "wiki" | "live" | "media" | "news" | "blog" | "chat" | "group"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_quotes_links_and_mentions_parse_cleanly() {
        let m = vec![Mention {
            user: "15550001111".into(),
            name: "Ada".into(),
        }];
        let spans = parse("> hi *bold* _it_ ~no~ `code` @15550001111 https://ex.com/a~b~/q", &m);
        assert!(spans.iter().any(|s| s.quote && s.text == "▎ "));
        assert!(spans.iter().any(|s| s.bold && s.text == "bold"));
        assert!(spans.iter().any(|s| s.italic && s.text == "it"));
        assert!(spans.iter().any(|s| s.strike && s.text == "no"));
        assert!(spans.iter().any(|s| s.mono && s.text == "code"));
        assert!(spans.iter().any(|s| s.mention && s.text == "@Ada"));
        assert!(spans.iter().any(|s| s.link.as_deref() == Some("https://ex.com/a~b~/q")));
    }

    #[test]
    fn linear_complexity_on_unclosed_openers() {
        let pathological = "*".repeat(20_000);
        let spans = parse(&pathological, &[]);
        assert_eq!(spans.len(), 1);
    }
}
