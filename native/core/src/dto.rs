//! Typed cross-layer DTOs shared between Rust core and Objective-C UIKit (TASK-0002).
//! Fixes schema mismatches (e.g., interactive button `title`, poll SHA-256 option hashes,
//! self-chat delivery rank separation, SMOKE-03 presentation metadata & epoch guard).

use ring::digest;
use serde::{Deserialize, Serialize};

use crate::text_util;

/// Build identity DTO shown in Account/Settings (fixes Ninegram `'0.1.0'` / placeholder copy — SMOKE-03).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildIdentityDto {
    pub app_name: String,
    pub bundle_id: String,
    pub marketing_version: String,
    pub build_commit: String,
    pub subtitle: String,
}

impl Default for BuildIdentityDto {
    fn default() -> Self {
        Self {
            app_name: "ZapFast".to_owned(),
            bundle_id: "com.lmhdez.zapfast-legacy.preview".to_owned(),
            marketing_version: "1.0.0-parity".to_owned(),
            build_commit: option_env!("ZFL_GIT_SHA").unwrap_or("local").to_owned(),
            subtitle: "Native WhatsApp for Legacy iPad".to_owned(),
        }
    }
}

/// Formats UNIX seconds timestamp; never emits `'01.01.70'` for unset/invalid timestamps (SMOKE-03 / DEF-0100).
pub fn format_timestamp_label(unix_secs: i64) -> String {
    if unix_secs <= 0 {
        return String::new();
    }
    let secs_of_day = unix_secs.rem_euclid(86_400);
    let hour = secs_of_day / 3600;
    let min = (secs_of_day % 3600) / 60;
    format!("{hour:02}:{min:02}")
}

/// Interactive button DTO using canonical `title` key expected by UIKit card renderers (DEF-0098 / A13-015).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InteractiveButtonDto {
    pub id: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InteractiveCardDto {
    pub kind: String,
    pub body: String,
    pub footer: Option<String>,
    pub buttons: Vec<InteractiveButtonDto>,
}

/// Poll option carrying canonical plaintext title AND 32-byte WhatsApp vote hash (SHA-256 of option name).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PollOptionDto {
    pub name: String,
    pub sha256_hex: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PollCreationDto {
    pub kind: String,
    pub title: String,
    pub selectable_count: u32,
    pub options: Vec<PollOptionDto>,
    pub message_secret_hex: Option<String>,
}

pub fn hash_poll_option_sha256(option_name: &str) -> String {
    let d = digest::digest(&digest::SHA256, option_name.as_bytes());
    text_util::hex(d.as_ref())
}

impl PollCreationDto {
    pub fn build(title: &str, option_names: &[&str], selectable_count: u32, secret: Option<&[u8]>) -> Option<Self> {
        let title = text_util::sanitize_title(title, "");
        if title.is_empty() || option_names.len() < 2 || option_names.len() > 12 {
            return None;
        }
        let mut options = Vec::with_capacity(option_names.len());
        let mut seen = std::collections::BTreeSet::new();
        for &raw in option_names {
            let clean = raw.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_owned();
            if clean.is_empty() || !seen.insert(clean.clone()) {
                return None;
            }
            options.push(PollOptionDto {
                sha256_hex: hash_poll_option_sha256(&clean),
                name: clean,
            });
        }
        if let Some(s) = secret && s.len() != 32 {
            return None;
        }
        Some(Self {
            kind: "poll".to_owned(),
            title,
            selectable_count: selectable_count.clamp(1, options.len() as u32),
            options,
            message_secret_hex: secret.map(text_util::hex),
        })
    }
}

/// Monotonic delivery state distinguishing own-device sync/self-chat receipts from peer receipts (DEF-0054).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum DeliveryStage {
    LocalPending = 0,
    ServerAck = 1,
    Delivered = 2,
    Read = 3,
    Played = 4,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryReceiptDto {
    pub stage: DeliveryStage,
    pub is_own_device: bool,
    pub is_self_chat: bool,
    pub peer_read_count: u32,
    pub peer_played_count: u32,
}

impl DeliveryReceiptDto {
    /// Merge an incoming receipt without allowing own-device self-sync to masquerade as peer Read.
    pub fn merge_receipt(&mut self, incoming: DeliveryStage, is_own_device: bool) {
        if self.is_self_chat {
            // In "Message Yourself", synced self-messages start at ServerAck/Delivered unless explicitly played.
            let effective = if incoming == DeliveryStage::Played {
                DeliveryStage::Played
            } else {
                incoming.min(DeliveryStage::Delivered)
            };
            if effective > self.stage {
                self.stage = effective;
            }
            return;
        }
        if is_own_device {
            // Own multi-device delivery receipts must never upgrade peer read/played state.
            let capped = incoming.min(DeliveryStage::ServerAck);
            if capped > self.stage {
                self.stage = capped;
            }
            return;
        }
        if incoming > self.stage {
            self.stage = incoming;
        }
        if incoming == DeliveryStage::Read {
            self.peer_read_count = self.peer_read_count.saturating_add(1);
        } else if incoming == DeliveryStage::Played {
            self.peer_played_count = self.peer_played_count.saturating_add(1);
        }
    }
}

/// Resolved contact display DTO guaranteeing LID/PN normalization and never falling back to `"Self"`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactDisplayDto {
    pub canonical_jid: String,
    pub display_name: String,
    pub subtitle: String,
    pub is_verified: bool,
    pub is_self: bool,
}

impl ContactDisplayDto {
    pub fn resolve(jid: &str, saved_name: Option<&str>, push_name: Option<&str>, is_self: bool) -> Self {
        let user_digits: String = jid
            .split('@')
            .next()
            .unwrap_or_default()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        let fallback_phone = if user_digits.len() >= 6 && !jid.ends_with("@lid") {
            text_util::phone(&user_digits)
        } else if is_self {
            "You".to_owned()
        } else {
            "WhatsApp User".to_owned()
        };
        let picked = saved_name
            .map(|s| text_util::sanitize_title(s, ""))
            .filter(|s| !s.is_empty())
            .or_else(|| push_name.map(|s| text_util::sanitize_title(s, "")).filter(|s| !s.is_empty()))
            .unwrap_or_else(|| fallback_phone.clone());
        let display_name = if is_self && !picked.ends_with("(You)") && picked != "You" {
            format!("{picked} (You)")
        } else {
            picked
        };
        Self {
            canonical_jid: jid.to_owned(),
            display_name,
            subtitle: fallback_phone,
            is_verified: saved_name.is_some(),
            is_self,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_identity_never_reports_ninegram_or_0_1_0() {
        let meta = BuildIdentityDto::default();
        assert_eq!(meta.app_name, "ZapFast");
        assert!(!meta.marketing_version.contains("0.1.0"));
        assert!(!meta.subtitle.to_lowercase().contains("ninegram"));
        assert_eq!(format_timestamp_label(0), "");
        assert_eq!(format_timestamp_label(-10), "");
        assert_eq!(format_timestamp_label(1_700_000_000), "22:13");
    }

    #[test]
    fn poll_dto_computes_real_sha256_hashes_and_rejects_bad_secrets() {
        let secret = [0x11u8; 32];
        let poll = PollCreationDto::build("Lunch?", &["Tacos", "Pizza"], 2, Some(&secret)).unwrap();
        assert_eq!(poll.options.len(), 2);
        assert_eq!(poll.options[0].sha256_hex.len(), 64);
        assert_ne!(poll.options[0].sha256_hex, poll.options[1].sha256_hex);
        assert!(PollCreationDto::build("Lunch?", &["OnlyOne"], 1, None).is_none());
        assert!(PollCreationDto::build("Lunch?", &["A", "B"], 1, Some(&[0x11u8; 16])).is_none());
    }

    #[test]
    fn self_chat_and_own_device_receipts_do_not_inflate_peer_read() {
        let mut r = DeliveryReceiptDto {
            stage: DeliveryStage::ServerAck,
            is_own_device: true,
            is_self_chat: false,
            peer_read_count: 0,
            peer_played_count: 0,
        };
        r.merge_receipt(DeliveryStage::Read, true);
        assert_eq!(r.stage, DeliveryStage::ServerAck);
        assert_eq!(r.peer_read_count, 0);

        r.merge_receipt(DeliveryStage::Read, false);
        assert_eq!(r.stage, DeliveryStage::Read);
        assert_eq!(r.peer_read_count, 1);

        let mut self_msg = DeliveryReceiptDto {
            stage: DeliveryStage::ServerAck,
            is_own_device: true,
            is_self_chat: true,
            peer_read_count: 0,
            peer_played_count: 0,
        };
        self_msg.merge_receipt(DeliveryStage::Read, true);
        assert_eq!(self_msg.stage, DeliveryStage::Delivered);
    }

    #[test]
    fn contact_resolution_never_emits_self_or_raw_lid() {
        let self_c = ContactDisplayDto::resolve("15550000001@s.whatsapp.net", Some("Self"), None, true);
        assert!(!self_c.display_name.contains("Self"));
        assert!(self_c.display_name.contains("(You)"));
        let self_lid = ContactDisplayDto::resolve("9988776655@lid", Some("Self"), None, true);
        assert_eq!(self_lid.display_name, "You");
        let lid_c = ContactDisplayDto::resolve("9988776655@lid", None, Some("Ada"), false);
        assert_eq!(lid_c.display_name, "Ada");
        assert_eq!(lid_c.subtitle, "WhatsApp User");
    }
}
