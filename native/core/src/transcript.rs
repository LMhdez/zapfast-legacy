//! Multi-message transcript copy formatter (crmne/zapfast src/transcript.rs).

use serde::{Deserialize, Serialize};

pub const PLACEHOLDER: char = '\u{FFFC}';

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Row {
    pub header: String,
    pub body: String,
    #[serde(default)]
    pub placements: Vec<String>,
    #[serde(default)]
    pub marker: Option<String>,
    #[serde(default)]
    pub reactions: String,
    #[serde(default)]
    pub quote: Option<String>,
}

impl Row {
    pub(crate) fn line(&self, body: &str) -> String {
        let mut line = self.header.clone();
        if let Some(quote) = &self.quote {
            line.push_str(quote);
            line.push(' ');
        }
        if let Some(marker) = &self.marker {
            line.push_str(marker);
            if !body.is_empty() {
                line.push(' ');
            }
        }
        line.push_str(body);
        line.push_str(&self.reactions);
        line
    }

    fn restored(&self, start: usize, segment: &str) -> String {
        if self.placements.is_empty() {
            return segment.to_owned();
        }
        let mut next = self.body[..start]
            .chars()
            .filter(|&c| c == PLACEHOLDER)
            .count();
        let mut out = String::with_capacity(segment.len());
        for character in segment.chars() {
            if character == PLACEHOLDER {
                match self.placements.get(next) {
                    Some(emoji) => out.push_str(emoji),
                    None => out.push(character),
                }
                next += 1;
            } else {
                out.push(character);
            }
        }
        out
    }
}

pub fn refine(copied: &str, rows: &[Row]) -> Option<String> {
    if let Some(annotated) = annotate(copied, rows) {
        return Some(annotated);
    }
    if !copied.contains(PLACEHOLDER) {
        return None;
    }
    for row in rows {
        if let Some(start) = row.body.find(copied) {
            return Some(row.restored(start, copied));
        }
    }
    None
}

pub fn annotate(copied: &str, rows: &[Row]) -> Option<String> {
    for start in 0..rows.len() {
        if let Some(lines) = walk(copied, &rows[start..])
            && lines.len() >= 2
        {
            return Some(lines.join("\n"));
        }
    }
    None
}

fn walk(copied: &str, rows: &[Row]) -> Option<Vec<String>> {
    let row = rows.first()?;
    for cut in 0..row.body.len() {
        if !row.body.is_char_boundary(cut) {
            continue;
        }
        let part = &row.body[cut..];
        let Some(rest) = copied.strip_prefix(part) else {
            continue;
        };
        let line = row.line(&row.restored(cut, part));
        if rest.is_empty() {
            return Some(vec![line]);
        }
        if let Some(mut tail) = follow(rest, &rows[1..]) {
            tail.insert(0, line);
            return Some(tail);
        }
    }
    None
}

fn follow(copied: &str, rows: &[Row]) -> Option<Vec<String>> {
    let remaining = copied
        .strip_prefix("\n\n")
        .or_else(|| copied.strip_prefix('\n'))?;
    if remaining.is_empty() {
        return None;
    }
    let mut passed = Vec::new();
    for (skipped, row) in rows.iter().enumerate() {
        if row.body.is_empty() {
            if row.marker.is_some() {
                passed.push(row.line(""));
            }
            continue;
        }
        if row.body.starts_with(remaining) {
            passed.push(row.line(&row.restored(0, remaining)));
            return Some(passed);
        }
        if let Some(rest) = remaining.strip_prefix(row.body.as_str())
            && let Some(tail) = follow(rest, &rows[skipped + 1..])
        {
            passed.push(row.line(&row.restored(0, &row.body)));
            passed.extend(tail);
            return Some(passed);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_multi_message_transcript_selection_with_headers_quotes_and_reactions() {
        let first = Row {
            header: "[9:00, 1/2/2026] Ada: ".into(),
            body: "look at this".into(),
            marker: Some("[photo]".into()),
            reactions: " (❤️ You)".into(),
            ..Default::default()
        };
        let second = Row {
            header: "[9:05, 1/2/2026] You: ".into(),
            body: "lovely".into(),
            quote: Some("(replying to Ada: \"look at this\")".into()),
            ..Default::default()
        };
        assert_eq!(
            annotate("at this\nlovely", &[first, second]).as_deref(),
            Some(
                "[9:00, 1/2/2026] Ada: [photo] at this (❤️ You)\n[9:05, 1/2/2026] You: (replying to Ada: \"look at this\") lovely"
            )
        );
    }
}
