//! WhatsApp 7-category server privacy state & optimistic rollback (crmne/zapfast src/privacy.rs).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PrivacyKind {
    LastSeen,
    Online,
    Profile,
    About,
    GroupAdd,
    ReadReceipts,
    CallAdd,
}

impl PrivacyKind {
    pub const ALL: [Self; 7] = [
        Self::LastSeen,
        Self::Online,
        Self::Profile,
        Self::About,
        Self::GroupAdd,
        Self::ReadReceipts,
        Self::CallAdd,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::LastSeen => "Last seen",
            Self::Online => "Online",
            Self::Profile => "Profile photo",
            Self::About => "About",
            Self::GroupAdd => "Groups",
            Self::ReadReceipts => "Read receipts",
            Self::CallAdd => "Calls",
        }
    }

    pub fn choices(self) -> &'static [PrivacyChoice] {
        match self {
            Self::LastSeen | Self::Profile | Self::About => &[
                PrivacyChoice::Everyone,
                PrivacyChoice::Contacts,
                PrivacyChoice::Nobody,
            ],
            Self::GroupAdd => &[PrivacyChoice::Everyone, PrivacyChoice::Contacts],
            Self::Online => &[PrivacyChoice::Everyone, PrivacyChoice::SameAsLastSeen],
            Self::ReadReceipts => &[PrivacyChoice::Everyone, PrivacyChoice::Nobody],
            Self::CallAdd => &[PrivacyChoice::Everyone, PrivacyChoice::Known],
        }
    }

    pub fn wire_name(self) -> &'static str {
        match self {
            Self::LastSeen => "last",
            Self::Online => "online",
            Self::Profile => "profile",
            Self::About => "status",
            Self::GroupAdd => "groupadd",
            Self::ReadReceipts => "readreceipts",
            Self::CallAdd => "calladd",
        }
    }

    pub fn from_wire_name(name: &str) -> Option<Self> {
        match name {
            "last" => Some(Self::LastSeen),
            "online" => Some(Self::Online),
            "profile" => Some(Self::Profile),
            "status" => Some(Self::About),
            "groupadd" => Some(Self::GroupAdd),
            "readreceipts" => Some(Self::ReadReceipts),
            "calladd" => Some(Self::CallAdd),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PrivacyChoice {
    Everyone,
    Contacts,
    Except,
    Nobody,
    SameAsLastSeen,
    Known,
}

impl PrivacyChoice {
    pub fn label(self) -> &'static str {
        match self {
            Self::Everyone => "Everyone",
            Self::Contacts => "My contacts",
            Self::Except => "My contacts except…",
            Self::Nobody => "Nobody",
            Self::SameAsLastSeen => "Same as last seen",
            Self::Known => "Silence unknown callers",
        }
    }

    pub fn wire_name(self) -> &'static str {
        match self {
            Self::Everyone => "all",
            Self::Contacts => "contacts",
            Self::Except => "contact_blacklist",
            Self::Nobody => "none",
            Self::SameAsLastSeen => "match_last_seen",
            Self::Known => "known",
        }
    }

    pub fn from_wire_name(name: &str) -> Option<Self> {
        match name {
            "all" | "everyone" | "Everyone" => Some(Self::Everyone),
            "contacts" | "Contacts" => Some(Self::Contacts),
            "contact_blacklist" | "except" | "Except" => Some(Self::Except),
            "none" | "nobody" | "Nobody" => Some(Self::Nobody),
            "match_last_seen" | "same_as_last_seen" | "SameAsLastSeen" => Some(Self::SameAsLastSeen),
            "known" | "Known" => Some(Self::Known),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Snapshot {
    #[serde(default)]
    values: HashMap<PrivacyKind, PrivacyChoice>,
    #[serde(default)]
    revert: HashMap<PrivacyKind, PrivacyChoice>,
    #[serde(default)]
    pub fetch_failed: bool,
    #[serde(default)]
    pub loaded: bool,
}

impl Snapshot {
    pub fn get(&self, kind: PrivacyKind) -> Option<PrivacyChoice> {
        self.values.get(&kind).copied()
    }

    pub fn pending(&self, kind: PrivacyKind) -> bool {
        self.revert.contains_key(&kind)
    }

    pub fn editable(&self) -> bool {
        self.loaded && !self.fetch_failed
    }

    pub fn apply_fetch(&mut self, values: Vec<(PrivacyKind, PrivacyChoice)>, failed: bool) {
        self.fetch_failed = failed;
        if failed {
            return;
        }
        let mut fresh: HashMap<_, _> = values.into_iter().collect();
        for (kind, confirmed) in &mut self.revert {
            if let Some(fetched) = fresh.get(kind) {
                *confirmed = *fetched;
            }
            if let Some(optimistic) = self.values.get(kind) {
                fresh.insert(*kind, *optimistic);
            }
        }
        self.values = fresh;
        self.loaded = true;
    }

    pub fn begin_set(&mut self, kind: PrivacyKind, choice: PrivacyChoice) -> bool {
        let Some(current) = self.get(kind) else {
            return false;
        };
        if current == choice || self.pending(kind) || !kind.choices().contains(&choice) {
            return false;
        }
        self.revert.insert(kind, current);
        self.values.insert(kind, choice);
        true
    }

    pub fn finish_set(&mut self, kind: PrivacyKind) -> bool {
        self.revert.remove(&kind).is_some()
    }

    pub fn fail_set(&mut self, kind: PrivacyKind) {
        if let Some(confirmed) = self.revert.remove(&kind) {
            self.values.insert(kind, confirmed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optimistic_write_rolls_back_on_failure_and_blocks_except() {
        let mut s = Snapshot::default();
        s.apply_fetch(
            vec![
                (PrivacyKind::LastSeen, PrivacyChoice::Contacts),
                (PrivacyKind::Profile, PrivacyChoice::Except),
                (PrivacyKind::CallAdd, PrivacyChoice::Everyone),
            ],
            false,
        );
        assert!(s.editable());
        assert!(!s.begin_set(PrivacyKind::LastSeen, PrivacyChoice::Except));
        assert!(s.begin_set(PrivacyKind::LastSeen, PrivacyChoice::Nobody));
        assert!(s.pending(PrivacyKind::LastSeen));
        s.fail_set(PrivacyKind::LastSeen);
        assert_eq!(s.get(PrivacyKind::LastSeen), Some(PrivacyChoice::Contacts));
        assert!(!s.pending(PrivacyKind::LastSeen));
    }
}
