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
}
