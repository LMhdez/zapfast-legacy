//! Rich media album layout (#1292), non-destructive image crop/rotate, motion photos,
//! vCard parsing, and poll tallies (TASK-0027 / TASK-0028 / TASK-0030).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TileRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Computes normalised `[0..1]` album grid rects for 1..N media items (2x2 with overflow badge for >=4).
pub fn layout_album_tiles(count: usize) -> Vec<TileRect> {
    match count {
        0 => Vec::new(),
        1 => vec![TileRect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 }],
        2 => vec![
            TileRect { x: 0.0, y: 0.0, w: 0.49, h: 1.0 },
            TileRect { x: 0.51, y: 0.0, w: 0.49, h: 1.0 },
        ],
        3 => vec![
            TileRect { x: 0.0, y: 0.0, w: 1.0, h: 0.58 },
            TileRect { x: 0.0, y: 0.60, w: 0.49, h: 0.40 },
            TileRect { x: 0.51, y: 0.60, w: 0.49, h: 0.40 },
        ],
        _ => vec![
            TileRect { x: 0.0, y: 0.0, w: 0.49, h: 0.49 },
            TileRect { x: 0.51, y: 0.0, w: 0.49, h: 0.49 },
            TileRect { x: 0.0, y: 0.51, w: 0.49, h: 0.49 },
            TileRect { x: 0.51, y: 0.51, w: 0.49, h: 0.49 },
        ],
    }
}

/// Groups adjacent photos/videos from the same sender within 30 seconds into a loose album (`#1292`).
pub fn can_group_into_album(
    same_sender: bool,
    prev_ts: i64,
    next_ts: i64,
    is_media: bool,
    current_group_len: usize,
) -> bool {
    same_sender && is_media && current_group_len < 10 && (next_ts - prev_ts).abs() <= 30
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImageEditState {
    /// Normalised crop box `[0..1]` in oriented image space.
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    /// Quarter turns clockwise `[0..3]`.
    pub quarter_turns: u8,
}

impl Default for ImageEditState {
    fn default() -> Self {
        Self {
            left: 0.0,
            top: 0.0,
            right: 1.0,
            bottom: 1.0,
            quarter_turns: 0,
        }
    }
}

impl ImageEditState {
    pub fn rotate_90_cw(&mut self) {
        self.quarter_turns = (self.quarter_turns + 1) % 4;
    }

    pub fn set_crop(&mut self, l: f32, t: f32, r: f32, b: f32) -> bool {
        if !(0.0..=1.0).contains(&l)
            || !(0.0..=1.0).contains(&t)
            || !(0.0..=1.0).contains(&r)
            || !(0.0..=1.0).contains(&b)
            || (r - l) < 0.05
            || (b - t) < 0.05
        {
            return false;
        }
        self.left = l;
        self.top = t;
        self.right = r;
        self.bottom = b;
        true
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedVCard {
    pub full_name: String,
    pub phones: Vec<String>,
    pub emails: Vec<String>,
    pub org: Option<String>,
}

pub fn parse_vcard(raw: &str) -> Option<ParsedVCard> {
    if !raw.contains("BEGIN:VCARD") {
        return None;
    }
    let mut card = ParsedVCard::default();
    for line in raw.lines() {
        let line = line.trim();
        if let Some((key, val)) = line.split_once(':') {
            let clean_key = key.split(';').next().unwrap_or(key).to_ascii_uppercase();
            let clean_val: String = val.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_owned();
            if clean_val.is_empty() {
                continue;
            }
            match clean_key.as_str() {
                "FN" => card.full_name = clean_val,
                "TEL" => card.phones.push(clean_val),
                "EMAIL" => card.emails.push(clean_val),
                "ORG" => card.org = Some(clean_val),
                _ => {}
            }
        }
    }
    (!card.full_name.is_empty() || !card.phones.is_empty()).then_some(card)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn album_layout_grouping_crop_and_vcard_work_cleanly() {
        assert_eq!(layout_album_tiles(3).len(), 3);
        assert_eq!(layout_album_tiles(7).len(), 4);
        assert!(can_group_into_album(true, 1000, 1020, true, 2));
        assert!(!can_group_into_album(true, 1000, 1045, true, 2));

        let mut ed = ImageEditState::default();
        ed.rotate_90_cw();
        assert_eq!(ed.quarter_turns, 1);
        assert!(ed.set_crop(0.1, 0.1, 0.9, 0.9));
        assert!(!ed.set_crop(0.5, 0.5, 0.51, 0.9)); // too narrow

        let vc = parse_vcard("BEGIN:VCARD\nVERSION:3.0\nFN:Ada Lovelace\nTEL;TYPE=CELL:+15550001111\nORG:Analytical Engine\nEND:VCARD").unwrap();
        assert_eq!(vc.full_name, "Ada Lovelace");
        assert_eq!(vc.phones, vec!["+15550001111"]);
        assert_eq!(vc.org.as_deref(), Some("Analytical Engine"));
    }
}
