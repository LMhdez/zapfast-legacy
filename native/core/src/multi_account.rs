//! Multi-account local storage, Keychain namespacing, and atomic switcher registry (TASK-0008 / DEF-0052).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::dir_migration;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountProfile {
    pub account_id: String,
    pub jid: Option<String>,
    pub display_name: String,
    pub connected: bool,
    pub unread_count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountPaths {
    pub root: PathBuf,
    pub session_db: PathBuf,
    pub archive_db: PathBuf,
    pub media_cache: PathBuf,
    pub settings_json: PathBuf,
    pub drafts_dir: PathBuf,
    pub keychain_service_archive: String,
    pub keychain_service_session: String,
}

impl AccountPaths {
    pub fn for_account(base_root: &Path, account_id: &str) -> Result<Self, dir_migration::DirError> {
        dir_migration::validate_account_id(account_id)?;
        let root = base_root.join("accounts").join(account_id);
        Ok(Self {
            session_db: root.join("session.sqlite"),
            archive_db: root.join("archive.sqlite"),
            media_cache: root.join("media-cache"),
            settings_json: root.join("settings.json"),
            drafts_dir: root.join("drafts"),
            keychain_service_archive: format!("com.lmhdez.zapfast-legacy.acct.{account_id}.archive"),
            keychain_service_session: format!("com.lmhdez.zapfast-legacy.acct.{account_id}.session"),
            root,
        })
    }
}

#[derive(Debug, Default)]
pub struct AccountRegistry {
    accounts: Vec<AccountProfile>,
    active_id: Option<String>,
}

impl AccountRegistry {
    pub fn upsert(&mut self, profile: AccountProfile) -> Result<(), dir_migration::DirError> {
        dir_migration::validate_account_id(&profile.account_id)?;
        if let Some(existing) = self
            .accounts
            .iter_mut()
            .find(|a| a.account_id == profile.account_id)
        {
            *existing = profile;
        } else {
            let make_active = self.active_id.is_none();
            let id = profile.account_id.clone();
            self.accounts.push(profile);
            if make_active {
                self.active_id = Some(id);
            }
        }
        Ok(())
    }

    pub fn switch_active(&mut self, account_id: &str) -> Option<&AccountProfile> {
        if self.accounts.iter().any(|a| a.account_id == account_id) {
            self.active_id = Some(account_id.to_owned());
            self.active()
        } else {
            None
        }
    }

    pub fn active(&self) -> Option<&AccountProfile> {
        let id = self.active_id.as_deref()?;
        self.accounts.iter().find(|a| a.account_id == id)
    }

    pub fn all(&self) -> &[AccountProfile] {
        &self.accounts
    }

    pub fn total_unread_other_accounts(&self) -> u32 {
        let active = self.active_id.as_deref();
        self.accounts
            .iter()
            .filter(|a| Some(a.account_id.as_str()) != active)
            .map(|a| a.unread_count)
            .sum()
    }
}

/// Roster entry for non-destructive cold-start reconciliation (A14-004).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountRosterSlot {
    pub slot: String,
    pub label: String,
    pub active: bool,
    pub session_status: i32,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub direct_consent: bool,
    #[serde(default)]
    pub auto_connect_authorized: bool,
    #[serde(default)]
    pub unlinked_confirmed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RosterReconcileResult {
    pub active_slot: String,
    pub healed_from_empty_slot: bool,
    pub slots: Vec<AccountRosterSlot>,
}

/// Ensures an empty secondary slot never silently displaces a valid linked primary account,
/// while preserving all existing secondary slots in the roster without deleting them.
pub fn reconcile_account_roster(input: &[AccountRosterSlot]) -> RosterReconcileResult {
    let mut slots = input.to_vec();
    if slots.is_empty() {
        slots.push(AccountRosterSlot {
            slot: "primary".to_owned(),
            label: "Primary Account".to_owned(),
            active: true,
            session_status: 0,
            subtitle: None,
            direct_consent: false,
            auto_connect_authorized: false,
            unlinked_confirmed: false,
        });
        return RosterReconcileResult {
            active_slot: "primary".to_owned(),
            healed_from_empty_slot: false,
            slots,
        };
    }

    let current_active_idx = slots.iter().position(|s| s.active);
    let primary_linked_idx = slots
        .iter()
        .position(|s| s.slot == "primary" && s.session_status == 1);
    let any_linked_idx = slots.iter().position(|s| s.session_status == 1);
    let primary_idx = slots.iter().position(|s| s.slot == "primary");

    let mut healed = false;
    let chosen_idx = match current_active_idx {
        Some(idx) => {
            let active_slot = &slots[idx];
            if active_slot.slot != "primary" && active_slot.session_status == 0 {
                if let Some(p_idx) = primary_linked_idx.or(any_linked_idx) {
                    healed = true;
                    p_idx
                } else {
                    idx
                }
            } else {
                idx
            }
        }
        None => primary_linked_idx
            .or(any_linked_idx)
            .or(primary_idx)
            .unwrap_or(0),
    };

    for (i, s) in slots.iter_mut().enumerate() {
        s.active = i == chosen_idx;
    }

    let active_slot = slots[chosen_idx].slot.clone();
    RosterReconcileResult {
        active_slot,
        healed_from_empty_slot: healed,
        slots,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounts_isolate_paths_and_keychain_namespaces() {
        let root = Path::new("/var/mobile/Library/ZapFast");
        let a1 = AccountPaths::for_account(root, "acct_1").unwrap();
        let a2 = AccountPaths::for_account(root, "acct_2").unwrap();
        assert_ne!(a1.session_db, a2.session_db);
        assert_ne!(a1.archive_db, a2.archive_db);
        assert_ne!(a1.media_cache, a2.media_cache);
        assert_ne!(a1.keychain_service_archive, a2.keychain_service_archive);
        assert!(AccountPaths::for_account(root, "../escape").is_err());

        let mut reg = AccountRegistry::default();
        reg.upsert(AccountProfile {
            account_id: "acct_1".into(),
            jid: Some("15550001111@s.whatsapp.net".into()),
            display_name: "Personal".into(),
            connected: true,
            unread_count: 2,
        })
        .unwrap();
        reg.upsert(AccountProfile {
            account_id: "acct_2".into(),
            jid: Some("15550002222@s.whatsapp.net".into()),
            display_name: "Work".into(),
            connected: true,
            unread_count: 5,
        })
        .unwrap();
        assert_eq!(reg.total_unread_other_accounts(), 5);
        assert_eq!(reg.switch_active("acct_2").unwrap().display_name, "Work");
        assert_eq!(reg.total_unread_other_accounts(), 2);
    }

    #[test]
    fn empty_secondary_slot_never_displaces_valid_primary_and_is_not_deleted() {
        let roster = vec![
            AccountRosterSlot {
                slot: "primary".into(),
                label: "Primary Account".into(),
                active: false,
                session_status: 1,
                subtitle: Some("15550001111@s.whatsapp.net".into()),
                direct_consent: true,
                auto_connect_authorized: true,
                unlinked_confirmed: false,
            },
            AccountRosterSlot {
                slot: "slot-deadbeef".into(),
                label: "Account 2".into(),
                active: true,
                session_status: 0,
                subtitle: None,
                direct_consent: false,
                auto_connect_authorized: false,
                unlinked_confirmed: false,
            },
        ];
        let res = reconcile_account_roster(&roster);
        assert!(res.healed_from_empty_slot);
        assert_eq!(res.active_slot, "primary");
        // Secondary slot MUST NOT be deleted automatically
        assert_eq!(res.slots.len(), 2);
        assert!(res.slots[0].active);
        assert!(!res.slots[1].active);

        // Linked secondary slot remains active when intentionally selected and linked
        let mut linked_secondary = roster.clone();
        linked_secondary[1].session_status = 1;
        let res2 = reconcile_account_roster(&linked_secondary);
        assert!(!res2.healed_from_empty_slot);
        assert_eq!(res2.active_slot, "slot-deadbeef");
    }
}
