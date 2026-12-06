//! Chat list filtering, 20 local labels, 3-pin banner, durable drafts, calendar search,
//! and history sync pagination/backoff (TASK-0017 / TASK-0021 / TASK-0022 / TASK-0023).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

pub const MAX_LOCAL_LABELS: usize = 20;
pub const MAX_PINNED_MESSAGES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChatFilterChip {
    All,
    Unread,
    Favorites,
    Groups,
    Archived,
    Locked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalLabel {
    pub id: String,
    pub name: String,
    pub color_hex: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatListItem {
    pub dialog_id: String,
    pub is_group: bool,
    pub is_favorite: bool,
    pub is_archived: bool,
    pub is_locked: bool,
    pub pinned_rank: Option<u32>,
    pub unread_count: u32,
    pub label_ids: Vec<String>,
    pub last_timestamp: i64,
}

pub fn filter_chats<'a>(
    chats: &'a [ChatListItem],
    chip: ChatFilterChip,
    active_label: Option<&str>,
) -> Vec<&'a ChatListItem> {
    let mut out: Vec<&'a ChatListItem> = chats
        .iter()
        .filter(|c| {
            if let Some(lid) = active_label {
                return c.label_ids.iter().any(|l| l == lid) && !c.is_locked;
            }
            match chip {
                ChatFilterChip::All => !c.is_archived && !c.is_locked,
                ChatFilterChip::Unread => !c.is_archived && !c.is_locked && c.unread_count > 0,
                ChatFilterChip::Favorites => !c.is_archived && !c.is_locked && c.is_favorite,
                ChatFilterChip::Groups => !c.is_archived && !c.is_locked && c.is_group,
                ChatFilterChip::Archived => c.is_archived && !c.is_locked,
                ChatFilterChip::Locked => c.is_locked,
            }
        })
        .collect();
    out.sort_by(|a, b| {
        match (a.pinned_rank, b.pinned_rank) {
            (Some(pa), Some(pb)) => pa.cmp(&pb),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => b.last_timestamp.cmp(&a.last_timestamp),
        }
    });
    out
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LabelCatalog {
    labels: Vec<LocalLabel>,
}

impl LabelCatalog {
    pub fn add_label(&mut self, id: &str, name: &str, color_hex: &str) -> Result<(), &'static str> {
        if self.labels.len() >= MAX_LOCAL_LABELS {
            return Err("maximum 20 local labels allowed");
        }
        let clean = name.trim();
        if id.is_empty() || clean.is_empty() {
            return Err("empty label id or name");
        }
        if self.labels.iter().any(|l| l.id == id || l.name.eq_ignore_ascii_case(clean)) {
            return Err("duplicate label");
        }
        self.labels.push(LocalLabel {
            id: id.to_owned(),
            name: clean.to_owned(),
            color_hex: color_hex.to_owned(),
        });
        Ok(())
    }

    pub fn remove_label(&mut self, id: &str) -> bool {
        let before = self.labels.len();
        self.labels.retain(|l| l.id != id);
        self.labels.len() != before
    }

    pub fn labels(&self) -> &[LocalLabel] {
        &self.labels
    }

    pub fn len(&self) -> usize {
        self.labels.len()
    }
}

/// Manages up to 3 pinned messages per chat with cycling index (TASK-0023).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinBannerState {
    pub pinned_ids: Vec<String>,
    pub active_index: usize,
}

impl PinBannerState {
    pub fn pin(&mut self, msg_id: &str) {
        self.pinned_ids.retain(|id| id != msg_id);
        self.pinned_ids.insert(0, msg_id.to_owned());
        if self.pinned_ids.len() > MAX_PINNED_MESSAGES {
            self.pinned_ids.truncate(MAX_PINNED_MESSAGES);
        }
        self.active_index = 0;
    }

    pub fn unpin(&mut self, msg_id: &str) {
        self.pinned_ids.retain(|id| id != msg_id);
        if self.pinned_ids.is_empty() {
            self.active_index = 0;
        } else {
            self.active_index %= self.pinned_ids.len();
        }
    }

    pub fn cycle_next(&mut self) -> Option<&str> {
        if self.pinned_ids.is_empty() {
            return None;
        }
        self.active_index = (self.active_index + 1) % self.pinned_ids.len();
        self.pinned_ids.get(self.active_index).map(String::as_str)
    }
}

/// Durable per-chat draft store with single-level undo on accidental clear (TASK-0022).
#[derive(Clone, Debug, Default)]
pub struct DraftStore {
    current: BTreeMap<String, String>,
    undo: BTreeMap<String, String>,
}

impl DraftStore {
    pub fn set(&mut self, dialog: &str, text: &str) {
        let trimmed = text.trim_end();
        if trimmed.is_empty() {
            if let Some(prev) = self.current.remove(dialog) && !prev.is_empty() {
                self.undo.insert(dialog.to_owned(), prev);
            }
        } else {
            self.current.insert(dialog.to_owned(), text.to_owned());
        }
    }

    pub fn get(&self, dialog: &str) -> &str {
        self.current.get(dialog).map_or("", String::as_str)
    }

    pub fn restore_undo(&mut self, dialog: &str) -> Option<&str> {
        let prev = self.undo.remove(dialog)?;
        self.current.insert(dialog.to_owned(), prev);
        self.current.get(dialog).map(String::as_str)
    }
}

/// Maps YYYY-MM-DD calendar days to earliest matching message ID for instant jump (TASK-0022).
pub fn build_calendar_day_index<'a>(messages: impl IntoIterator<Item = (&'a str, i64)>) -> BTreeMap<i64, String> {
    let mut days = BTreeMap::new();
    for (id, ts) in messages {
        if ts <= 0 {
            continue;
        }
        let day_key = ts.div_euclid(86_400);
        days.entry(day_key).or_insert_with(|| id.to_owned());
    }
    days
}

/// On-demand history sync queue with duplicate suppression & bounded backoff (TASK-0021).
#[derive(Debug, Default)]
pub struct HistorySyncQueue {
    in_flight: BTreeSet<String>,
    exhausted: BTreeSet<String>,
    failures: BTreeMap<String, u32>,
}

impl HistorySyncQueue {
    pub fn request_older(&mut self, dialog: &str) -> bool {
        if self.exhausted.contains(dialog) || self.in_flight.contains(dialog) {
            return false;
        }
        self.in_flight.insert(dialog.to_owned());
        true
    }

    pub fn complete(&mut self, dialog: &str, has_more: bool) {
        self.in_flight.remove(dialog);
        self.failures.remove(dialog);
        if !has_more {
            self.exhausted.insert(dialog.to_owned());
        }
    }

    /// Returns exponential retry delay in seconds (2s..60s).
    pub fn fail(&mut self, dialog: &str) -> u64 {
        self.in_flight.remove(dialog);
        let n = self.failures.entry(dialog.to_owned()).or_insert(0);
        *n = n.saturating_add(1);
        (1u64 << (*n).min(6)).min(60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_filters_and_20_label_limit_enforced() {
        let mut cat = LabelCatalog::default();
        for i in 0..20 {
            cat.add_label(&format!("l{i}"), &format!("Label {i}"), "#00a884").unwrap();
        }
        assert!(cat.add_label("l20", "Label 20", "#000000").is_err());

        let chats = vec![
            ChatListItem { dialog_id: "locked".into(), is_locked: true, unread_count: 5, ..Default::default() },
            ChatListItem { dialog_id: "arch".into(), is_archived: true, unread_count: 2, ..Default::default() },
            ChatListItem { dialog_id: "fav".into(), is_favorite: true, pinned_rank: Some(1), last_timestamp: 10, ..Default::default() },
            ChatListItem { dialog_id: "grp".into(), is_group: true, unread_count: 1, label_ids: vec!["l0".into()], last_timestamp: 50, ..Default::default() },
        ];
        assert_eq!(filter_chats(&chats, ChatFilterChip::All, None).len(), 2);
        assert_eq!(filter_chats(&chats, ChatFilterChip::All, None)[0].dialog_id, "fav");
        assert_eq!(filter_chats(&chats, ChatFilterChip::Unread, None)[0].dialog_id, "grp");
        assert_eq!(filter_chats(&chats, ChatFilterChip::Locked, None)[0].dialog_id, "locked");
        assert_eq!(filter_chats(&chats, ChatFilterChip::All, Some("l0")).len(), 1);
    }

    #[test]
    fn pins_draft_undo_and_history_queue_work_cleanly() {
        let mut pins = PinBannerState::default();
        for i in 1..=4 {
            pins.pin(&format!("m{i}"));
        }
        assert_eq!(pins.pinned_ids, vec!["m4", "m3", "m2"]);
        assert_eq!(pins.cycle_next(), Some("m3"));

        let mut drafts = DraftStore::default();
        drafts.set("d1", "hello draft");
        drafts.set("d1", "   ");
        assert_eq!(drafts.get("d1"), "");
        assert_eq!(drafts.restore_undo("d1"), Some("hello draft"));

        let mut hq = HistorySyncQueue::default();
        assert!(hq.request_older("d1"));
        assert!(!hq.request_older("d1")); // concurrent duplicate suppressed
        assert_eq!(hq.fail("d1"), 2);
        assert!(hq.request_older("d1"));
        hq.complete("d1", false);
        assert!(!hq.request_older("d1")); // exhausted suppressed
    }
}
