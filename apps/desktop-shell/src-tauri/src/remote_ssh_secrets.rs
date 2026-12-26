//! Optional SSH password storage backed by the operating system credential store.
//!
//! Credentials are scoped to the canonical data directory and target id, are never written to
//! JSON files, logs, or the UI, and report a clear error instead of falling back to plaintext.

use std::path::Path;

const SERVICE_NAME: &str = "codexhost-shell-ssh";

pub(crate) trait PasswordStore: Send + Sync {
    fn get(&self, service: &str, account: &str) -> Result<Option<String>, String>;
    fn set(&self, service: &str, account: &str, password: &str) -> Result<(), String>;
    fn delete(&self, service: &str, account: &str) -> Result<(), String>;
}

struct KeyringStore;

impl PasswordStore for KeyringStore {
    fn get(&self, service: &str, account: &str) -> Result<Option<String>, String> {
        let entry = keyring::Entry::new(service, account).map_err(|_| store_unavailable())?;
        match entry.get_password() {
            Ok(password) => Ok(Some(password)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(store_unavailable()),
        }
    }

    fn set(&self, service: &str, account: &str, password: &str) -> Result<(), String> {
        let entry = keyring::Entry::new(service, account).map_err(|_| store_unavailable())?;
        entry
            .set_password(password)
            .map_err(|_| store_unavailable())
    }

    fn delete(&self, service: &str, account: &str) -> Result<(), String> {
        let entry = keyring::Entry::new(service, account).map_err(|_| store_unavailable())?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(store_unavailable()),
        }
    }
}

fn store_unavailable() -> String {
    "The system credential store is unavailable; unlock it or connect without saving the password"
        .to_owned()
}

fn data_dir_scope(data_dir: &Path) -> String {
    let normalized = std::fs::canonicalize(data_dir).unwrap_or_else(|_| data_dir.to_path_buf());
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in normalized.to_string_lossy().as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

pub(crate) struct SshSecrets {
    store: Box<dyn PasswordStore>,
}

impl SshSecrets {
    pub(crate) fn system() -> Self {
        Self {
            store: Box::new(KeyringStore),
        }
    }

    #[cfg(test)]
    pub(crate) fn for_tests(store: impl PasswordStore + 'static) -> Self {
        Self {
            store: Box::new(store),
        }
    }

    fn account(data_dir: &Path, target_id: &str) -> String {
        format!("{}:{target_id}", data_dir_scope(data_dir))
    }

    pub(crate) fn get_password(
        &self,
        data_dir: &Path,
        target_id: &str,
    ) -> Result<Option<String>, String> {
        let stored = self
            .store
            .get(SERVICE_NAME, &Self::account(data_dir, target_id))?;
        Ok(stored.filter(|password| !password.is_empty()))
    }

    pub(crate) fn has_saved_password(&self, data_dir: &Path, target_id: &str) -> bool {
        self.get_password(data_dir, target_id)
            .is_ok_and(|password| password.is_some())
    }

    pub(crate) fn set_password(
        &self,
        data_dir: &Path,
        target_id: &str,
        password: &str,
    ) -> Result<(), String> {
        if password.is_empty() {
            return Err("The SSH password must not be empty".into());
        }
        self.store
            .set(SERVICE_NAME, &Self::account(data_dir, target_id), password)
    }

    pub(crate) fn delete_password(&self, data_dir: &Path, target_id: &str) -> Result<(), String> {
        self.store
            .delete(SERVICE_NAME, &Self::account(data_dir, target_id))
    }
}

pub(crate) fn system() -> SshSecrets {
    SshSecrets::system()
}

/// Password for one SSH attempt: an explicit password wins, otherwise the saved credential.
pub(crate) fn attempt_password(
    secrets: &SshSecrets,
    data_dir: &Path,
    target_id: &str,
    supplied: Option<&str>,
) -> Option<String> {
    if let Some(password) = supplied.filter(|value| !value.is_empty()) {
        return Some(password.to_owned());
    }
    saved_password(secrets, data_dir, target_id)
}

/// Saved password for automatic startup and reconnect attempts. A credential-store failure
/// returns `None` so key-based hosts can still connect, and the attempt surfaces auth errors.
pub(crate) fn saved_password(
    secrets: &SshSecrets,
    data_dir: &Path,
    target_id: &str,
) -> Option<String> {
    secrets.get_password(data_dir, target_id).ok().flatten()
}

pub(crate) fn save_password(
    secrets: &SshSecrets,
    data_dir: &Path,
    target_id: &str,
    password: &str,
) -> Result<(), String> {
    if password.is_empty() {
        return Err("The SSH password must not be empty".into());
    }
    secrets.set_password(data_dir, target_id, password)
}

pub(crate) fn clear_password(
    secrets: &SshSecrets,
    data_dir: &Path,
    target_id: &str,
) -> Result<(), String> {
    secrets.delete_password(data_dir, target_id)
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PasswordUpdate<'a> {
    pub(crate) password: Option<&'a str>,
    pub(crate) save: bool,
    pub(crate) clear: bool,
}

/// Apply the optional saved-password change requested while saving a remote target.
pub(crate) fn apply_password_update(
    secrets: &SshSecrets,
    data_dir: &Path,
    target_id: &str,
    update: PasswordUpdate<'_>,
) -> Result<(), String> {
    if update.clear {
        secrets.delete_password(data_dir, target_id)?;
    }
    let supplied = update.password.filter(|value| !value.is_empty());
    match (supplied, update.save) {
        (Some(password), true) => secrets.set_password(data_dir, target_id, password),
        (Some(_), false) => Ok(()),
        (None, true) => {
            Err("Enter a password before saving it to the system credential store".into())
        }
        (None, false) => Ok(()),
    }
}

#[cfg(test)]
pub(crate) struct MemoryStore {
    entries: std::sync::Mutex<std::collections::HashMap<(String, String), String>>,
    unavailable: bool,
}

#[cfg(test)]
impl MemoryStore {
    pub(crate) fn new() -> Self {
        Self {
            entries: std::sync::Mutex::new(std::collections::HashMap::new()),
            unavailable: false,
        }
    }

    pub(crate) fn unavailable() -> Self {
        Self {
            entries: std::sync::Mutex::new(std::collections::HashMap::new()),
            unavailable: true,
        }
    }
}

#[cfg(test)]
impl PasswordStore for MemoryStore {
    fn get(&self, service: &str, account: &str) -> Result<Option<String>, String> {
        if self.unavailable {
            return Err(store_unavailable());
        }
        Ok(self
            .entries
            .lock()
            .unwrap()
            .get(&(service.to_owned(), account.to_owned()))
            .cloned())
    }

    fn set(&self, service: &str, account: &str, password: &str) -> Result<(), String> {
        if self.unavailable {
            return Err(store_unavailable());
        }
        self.entries.lock().unwrap().insert(
            (service.to_owned(), account.to_owned()),
            password.to_owned(),
        );
        Ok(())
    }

    fn delete(&self, service: &str, account: &str) -> Result<(), String> {
        if self.unavailable {
            return Err(store_unavailable());
        }
        self.entries
            .lock()
            .unwrap()
            .remove(&(service.to_owned(), account.to_owned()));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secrets() -> SshSecrets {
        SshSecrets::for_tests(MemoryStore::new())
    }

    #[test]
    fn stores_lists_and_deletes_passwords_per_data_dir() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let secrets = secrets();
        assert!(!secrets.has_saved_password(first.path(), "saved:one"));
        assert_eq!(
            secrets.get_password(first.path(), "saved:one").unwrap(),
            None
        );

        secrets
            .set_password(first.path(), "saved:one", "first-secret")
            .unwrap();
        secrets
            .set_password(second.path(), "saved:one", "second-secret")
            .unwrap();
        assert!(secrets.has_saved_password(first.path(), "saved:one"));
        assert_eq!(
            secrets.get_password(first.path(), "saved:one").unwrap(),
            Some("first-secret".to_owned())
        );
        assert_eq!(
            secrets.get_password(second.path(), "saved:one").unwrap(),
            Some("second-secret".to_owned())
        );
        assert_eq!(
            secrets.get_password(first.path(), "peer:other").unwrap(),
            None
        );

        secrets.delete_password(first.path(), "saved:one").unwrap();
        assert!(!secrets.has_saved_password(first.path(), "saved:one"));
        assert!(secrets.has_saved_password(second.path(), "saved:one"));
        assert!(secrets.set_password(first.path(), "saved:one", "").is_err());
    }

    #[test]
    fn unavailable_store_reports_clear_errors_without_plaintext_fallback() {
        let root = tempfile::tempdir().unwrap();
        let secrets = SshSecrets::for_tests(MemoryStore::unavailable());
        assert!(secrets.get_password(root.path(), "saved:one").is_err());
        assert!(!secrets.has_saved_password(root.path(), "saved:one"));

        let secret = "hunter2-token=leak";
        let error = secrets
            .set_password(root.path(), "saved:one", secret)
            .unwrap_err();
        assert!(error.contains("credential store"));
        assert!(!error.contains(secret));
        assert!(!error.contains(&root.path().to_string_lossy().into_owned()));
        assert!(secrets.delete_password(root.path(), "saved:one").is_err());

        assert_eq!(
            attempt_password(&secrets, root.path(), "saved:one", None),
            None
        );
        assert_eq!(
            attempt_password(&secrets, root.path(), "saved:one", Some("typed")).as_deref(),
            Some("typed")
        );
        assert!(save_password(&secrets, root.path(), "saved:one", secret).is_err());
        assert!(clear_password(&secrets, root.path(), "saved:one").is_err());
    }

    #[test]
    fn attempt_password_prefers_the_supplied_password_over_the_saved_one() {
        let root = tempfile::tempdir().unwrap();
        let secrets = secrets();
        secrets
            .set_password(root.path(), "saved:one", "saved-secret")
            .unwrap();
        assert_eq!(
            attempt_password(&secrets, root.path(), "saved:one", None).as_deref(),
            Some("saved-secret")
        );
        assert_eq!(
            attempt_password(&secrets, root.path(), "saved:one", Some("typed")).as_deref(),
            Some("typed")
        );
        assert_eq!(
            attempt_password(&secrets, root.path(), "saved:missing", None),
            None
        );
    }

    #[test]
    fn clears_saved_passwords_for_saved_and_peer_targets() {
        let root = tempfile::tempdir().unwrap();
        let secrets = secrets();
        for target_id in ["saved:one", "peer:two"] {
            save_password(&secrets, root.path(), target_id, "secret").unwrap();
            assert!(secrets.has_saved_password(root.path(), target_id));
            clear_password(&secrets, root.path(), target_id).unwrap();
            assert!(!secrets.has_saved_password(root.path(), target_id));
            clear_password(&secrets, root.path(), target_id).unwrap();
        }
    }

    #[test]
    fn password_update_keeps_replaces_clears_or_rejects_missing_input() {
        let root = tempfile::tempdir().unwrap();
        let secrets = secrets();
        secrets
            .set_password(root.path(), "saved:one", "original")
            .unwrap();

        apply_password_update(
            &secrets,
            root.path(),
            "saved:one",
            PasswordUpdate::default(),
        )
        .unwrap();
        assert_eq!(
            secrets.get_password(root.path(), "saved:one").unwrap(),
            Some("original".to_owned())
        );

        apply_password_update(
            &secrets,
            root.path(),
            "saved:one",
            PasswordUpdate {
                password: Some("replacement"),
                save: true,
                clear: false,
            },
        )
        .unwrap();
        assert_eq!(
            secrets.get_password(root.path(), "saved:one").unwrap(),
            Some("replacement".to_owned())
        );

        apply_password_update(
            &secrets,
            root.path(),
            "saved:one",
            PasswordUpdate {
                password: None,
                save: false,
                clear: true,
            },
        )
        .unwrap();
        assert!(!secrets.has_saved_password(root.path(), "saved:one"));

        assert!(
            apply_password_update(
                &secrets,
                root.path(),
                "saved:one",
                PasswordUpdate {
                    password: None,
                    save: true,
                    clear: false,
                },
            )
            .is_err()
        );
        assert!(!secrets.has_saved_password(root.path(), "saved:one"));
    }

    #[test]
    fn data_dir_scope_hashes_normalized_paths() {
        let root = tempfile::tempdir().unwrap();
        let plain = data_dir_scope(root.path());
        assert_eq!(plain.len(), 16);
        assert!(!plain.contains(&root.path().to_string_lossy().into_owned()));
        assert_eq!(plain, data_dir_scope(&root.path().join(".")));
        let other = tempfile::tempdir().unwrap();
        assert_ne!(plain, data_dir_scope(other.path()));
    }
}
