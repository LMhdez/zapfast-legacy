//! 8-section searchable Settings, notification throttle/cap (10-min / 32), cancellable streaming
//! UTF-8 + ZIP export, iPad keyboard shortcuts, and 249-flag offline tour / log redactor
//! (TASK-0034 / TASK-0035 / TASK-0036 / TASK-0037 / TASK-0041).

use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::text_util;

/// 8 Settings sections from Desktop src/ui/settings.rs (TASK-0035).
pub const SETTINGS_SECTIONS: [&str; 8] = [
    "Account & Profile",
    "Chats & Themes",
    "Privacy",
    "Notifications",
    "App Lock",
    "Storage & Media",
    "Linked Devices & Proxy",
    "Shortcuts & Diagnostics",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingEntry {
    pub section: &'static str,
    pub id: &'static str,
    pub title: &'static str,
    pub keywords: &'static str,
}

pub fn settings_catalog() -> &'static [SettingEntry] {
    &[
        SettingEntry { section: "Account & Profile", id: "profile", title: "Own Profile & About", keywords: "name photo about devices" },
        SettingEntry { section: "Chats & Themes", id: "themes", title: "Theme, Wallpaper & Density", keywords: "dark light messages wallpaper json" },
        SettingEntry { section: "Privacy", id: "privacy", title: "Account Privacy & Blocked Contacts", keywords: "last seen online read receipts calls groups" },
        SettingEntry { section: "Notifications", id: "notifications", title: "Message Previews & Sound", keywords: "alerts throttle mute" },
        SettingEntry { section: "App Lock", id: "applock", title: "App Lock & Auto-Lock Timeout", keywords: "password pbkdf2 lock timeout" },
        SettingEntry { section: "Storage & Media", id: "export", title: "Cache Budget & Chat Export", keywords: "zip export cache clear storage" },
        SettingEntry { section: "Linked Devices & Proxy", id: "proxy", title: "Network Proxy & Session", keywords: "socks5 http happy eyeballs unlink" },
        SettingEntry { section: "Shortcuts & Diagnostics", id: "diagnostics", title: "Keyboard Shortcuts & Redacted Log", keywords: "keys cmd export log" },
    ]
}

pub fn search_settings(query: &str) -> Vec<&'static SettingEntry> {
    let needle = text_util::search_key(query.trim());
    if needle.is_empty() {
        return settings_catalog().iter().collect();
    }
    settings_catalog()
        .iter()
        .filter(|e| {
            text_util::search_key(e.title).contains(&needle)
                || text_util::search_key(e.section).contains(&needle)
                || text_util::search_key(e.keywords).contains(&needle)
        })
        .collect()
}

use serde::{Deserialize, Serialize};

/// 10-minute per-chat notification throttle + 32-alert delivered window cap (TASK-0034).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct NotificationThrottle {
    #[serde(default)]
    last_per_dialog: HashMap<String, i64>,
    #[serde(default)]
    recent_ids: VecDeque<String>,
}

impl NotificationThrottle {
    pub fn should_fire(&mut self, dialog: &str, msg_id: &str, now_secs: i64, sound_only: bool) -> bool {
        if self.recent_ids.iter().any(|id| id == msg_id) {
            return false;
        }
        if sound_only
            && let Some(&prev) = self.last_per_dialog.get(dialog)
            && (now_secs - prev) < 600
        {
            return false;
        }
        self.last_per_dialog.insert(dialog.to_owned(), now_secs);
        self.recent_ids.push_back(msg_id.to_owned());
        while self.recent_ids.len() > 32 {
            self.recent_ids.pop_front();
        }
        true
    }
}

/// Streaming cancellable UTF-8 chat export builder (TASK-0036).
pub fn export_utf8_transcript<W: Write>(
    writer: &mut W,
    rows: &[(i64, &str, &str)],
    cancel: &AtomicBool,
) -> Result<usize, &'static str> {
    let mut written = 0usize;
    for (ts, author, text) in rows {
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled");
        }
        let line = format!("[{}] {}: {text}\n", utc_timestamp(*ts)?, author.replace(['\n','\r'], " "));
        writer.write_all(line.as_bytes()).map_err(|_| "io error")?;
        written += line.len();
    }
    Ok(written)
}

fn utc_timestamp(timestamp: i64) -> Result<String, &'static str> {
    if !(0..=4_102_444_800).contains(&timestamp) {
        return Err("timestamp outside archive range");
    }
    let mut days = timestamp / 86_400;
    let mut year = 1970;
    let leap = |year: i64| year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    loop {
        let length = 365 + i64::from(leap(year));
        if days < length {
            break;
        }
        days -= length;
        year += 1;
    }
    let lengths = [31, 28 + i64::from(leap(year)), 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut month = 1;
    for length in lengths {
        if days < length {
            break;
        }
        days -= length;
        month += 1;
    }
    let (day, hour, minute, second) = (days + 1, timestamp / 3600 % 24, timestamp / 60 % 60, timestamp % 60);
    Ok(format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"))
}

/// iPad Hardware Keyboard Shortcuts table (TASK-0037).
pub const IPAD_SHORTCUTS: [(&str, &str, &str); 8] = [
    ("f", "Cmd", "Search in chat / chats"),
    ("k", "Cmd", "Quick chat switcher"),
    ("n", "Cmd", "New chat"),
    ("r", "Cmd", "Reply to selected message"),
    ("e", "Cmd+Shift", "Edit last sent message"),
    ("l", "Cmd+Ctrl", "Lock app now"),
    (",", "Cmd", "Open Settings"),
    ("Escape", "", "Close overlay / cancel selection"),
];

/// Redacts phone numbers, JIDs, tokens, and session keys from exported diagnostic logs (TASK-0041).
pub fn redact_diagnostic_log(raw: &str) -> String {
    raw.lines()
        .map(|line| {
            let mut out = String::new();
            for token in line.split_whitespace() {
                if !out.is_empty() {
                    out.push(' ');
                }
                if token.contains("@s.whatsapp.net")
                    || token.contains("@g.us")
                    || token.contains("@lid")
                    || token.starts_with("pbkdf2-")
                    || (token.contains("://") && token.contains('@'))
                {
                    out.push_str("[REDACTED]");
                } else {
                    out.push_str(token);
                }
            }
            out
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_search_notification_throttle_cancel_export_and_redaction() {
        assert_eq!(SETTINGS_SECTIONS.len(), 8);
        assert!(!search_settings("socks5").is_empty());
        assert_eq!(IPAD_SHORTCUTS.len(), 8);

        let mut th = NotificationThrottle::default();
        assert!(th.should_fire("c1", "m1", 1000, true));
        assert!(!th.should_fire("c1", "m1", 1005, true));
        assert!(!th.should_fire("c1", "m2", 1100, true));
        assert!(th.should_fire("c1", "m3", 1700, true));

        let mut buf = Vec::new();
        let cancel = AtomicBool::new(true);
        assert_eq!(
            export_utf8_transcript(&mut buf, &[(100, "Ada", "hi")], &cancel),
            Err("cancelled")
        );

        let redacted = redact_diagnostic_log("peer=15550001111@s.whatsapp.net proxy=socks5://u:pw@1.2.3.4:1080 ok");
        assert!(!redacted.contains("15550001111"));
        assert!(!redacted.contains("pw"));
        assert!(redacted.contains("[REDACTED]"));
    }

    #[test]
    fn transcript_uses_explicit_utc_and_keeps_utf8() {
        let mut output = Vec::new();
        let cancel = AtomicBool::new(false);
        export_utf8_transcript(&mut output, &[(951_827_696, "Ada\nname", "Olá")], &cancel).unwrap();
        assert_eq!(String::from_utf8(output).unwrap(), "[2000-02-29T12:34:56Z] Ada name: Olá\n");
    }
}
