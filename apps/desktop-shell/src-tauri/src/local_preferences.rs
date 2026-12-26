//! Direct read/write access to `<data_dir>/launch-preferences-v1.json`.
//!
//! The on-disk schema is byte-compatible with `crates/launcher`'s
//! `launch_preferences` module (version 1, kebab-case enums, camelCase fields
//! and `0600` permissions). The `remote-only` edition uses this module instead
//! of spawning the external `codexhost launch-prefs` CLI.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::remote_targets::valid_target_id;

const FILE: &str = "launch-preferences-v1.json";
const VERSION: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Surface {
    NativeShell,
    CodexDesktop,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum StartupMode {
    #[default]
    Local,
    Remote,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Preferences {
    version: u8,
    pub(crate) default_desktop_surface: Surface,
    pub(crate) onboarding_completed: bool,
    #[serde(default)]
    pub(crate) startup_mode: StartupMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) remote_target_id: Option<String>,
}

impl Preferences {
    fn new(surface: Surface, onboarding_completed: bool) -> Self {
        Self {
            version: VERSION,
            default_desktop_surface: surface,
            onboarding_completed,
            startup_mode: StartupMode::Local,
            remote_target_id: None,
        }
    }

    fn remote(target_id: impl Into<String>, onboarding_completed: bool) -> Self {
        Self {
            version: VERSION,
            default_desktop_surface: Surface::NativeShell,
            onboarding_completed,
            startup_mode: StartupMode::Remote,
            remote_target_id: Some(target_id.into()),
        }
    }

    /// The remembered remote target when onboarding completed in remote mode.
    pub(crate) fn remote_startup_target(&self) -> Option<&str> {
        (self.startup_mode == StartupMode::Remote && self.onboarding_completed)
            .then(|| self.remote_target_id.as_deref())
            .flatten()
    }
}

fn validate(preferences: &Preferences) -> Result<(), String> {
    if preferences.version != VERSION {
        return Err(format!(
            "Unsupported {FILE} version: {}",
            preferences.version
        ));
    }
    if let Some(target) = preferences.remote_target_id.as_deref()
        && !valid_target_id(target)
    {
        return Err(format!("Invalid remote target id in {FILE}"));
    }
    Ok(())
}

pub(crate) fn read(data_dir: &Path) -> Result<Option<Preferences>, String> {
    let bytes = match fs::read(data_dir.join(FILE)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("Cannot read {FILE}: {error}")),
    };
    let preferences: Preferences =
        serde_json::from_slice(&bytes).map_err(|error| format!("Invalid {FILE}: {error}"))?;
    validate(&preferences)?;
    Ok(Some(preferences))
}

pub(crate) fn save(data_dir: &Path, preferences: &Preferences) -> Result<(), String> {
    validate(preferences)?;
    fs::create_dir_all(data_dir)
        .map_err(|error| format!("Cannot create the CodexHost data directory: {error}"))?;
    let path = data_dir.join(FILE);
    let mut file = tempfile::NamedTempFile::new_in(data_dir)
        .map_err(|error| format!("Cannot create {FILE}: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.as_file()
            .set_permissions(fs::Permissions::from_mode(0o600))
            .map_err(|error| format!("Cannot restrict {FILE}: {error}"))?;
    }
    serde_json::to_writer(&mut file, preferences)
        .map_err(|error| format!("Cannot encode {FILE}: {error}"))?;
    writeln!(file).map_err(|error| format!("Cannot write {FILE}: {error}"))?;
    file.as_file()
        .sync_all()
        .map_err(|error| format!("Cannot sync {FILE}: {error}"))?;
    file.persist(&path)
        .map_err(|error| format!("Cannot publish {FILE}: {}", error.error))?;
    Ok(())
}

/// Persists the remote startup choice exactly like
/// `codexhost launch-prefs set --mode remote --remote-target <id> --onboarding-completed <bool>`.
pub(crate) fn set_remote_target(
    data_dir: &Path,
    target_id: &str,
    remember: bool,
) -> Result<(), String> {
    if !valid_target_id(target_id) {
        return Err("Invalid remote target id".into());
    }
    save(data_dir, &Preferences::remote(target_id, remember))
}

/// Persists a local desktop surface choice like
/// `codexhost launch-prefs set --surface <surface> --onboarding-completed <bool>`.
pub(crate) fn set_surface(data_dir: &Path, surface: Surface, remember: bool) -> Result<(), String> {
    save(data_dir, &Preferences::new(surface, remember))
}

/// Returns the `codexhost launch-prefs get --json` shape used by the shell.
pub(crate) fn launcher_preferences(
    data_dir: &Path,
) -> Result<crate::launcher::LaunchPreferences, String> {
    let preferences = read(data_dir)?;
    let startup_mode = preferences.as_ref().map(|prefs| match prefs.startup_mode {
        StartupMode::Local => "local",
        StartupMode::Remote => "remote",
    });
    let remote_target_id = preferences
        .as_ref()
        .filter(|prefs| prefs.startup_mode == StartupMode::Remote)
        .and_then(|prefs| prefs.remote_target_id.clone())
        .filter(|target| valid_target_id(target));
    Ok(crate::launcher::LaunchPreferences {
        codex_desktop_installed: false,
        startup_mode: startup_mode.map(str::to_owned),
        remote_target_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_reads_as_no_preference() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(read(root.path()).unwrap(), None);
        let launcher = launcher_preferences(root.path()).unwrap();
        assert!(!launcher.codex_desktop_installed);
        assert_eq!(launcher.startup_mode, None);
        assert_eq!(launcher.remote_target_id, None);
    }

    #[test]
    fn writes_the_launcher_compatible_versioned_json() {
        let root = tempfile::tempdir().unwrap();
        set_remote_target(root.path(), "saved:abc123", true).unwrap();
        let bytes = fs::read_to_string(root.path().join(FILE)).unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&bytes).unwrap(),
            serde_json::json!({
                "version": 1,
                "defaultDesktopSurface": "native-shell",
                "onboardingCompleted": true,
                "startupMode": "remote",
                "remoteTargetId": "saved:abc123",
            })
        );
        let preferences = read(root.path()).unwrap().unwrap();
        assert_eq!(preferences.remote_startup_target(), Some("saved:abc123"));
        let launcher = launcher_preferences(root.path()).unwrap();
        assert_eq!(launcher.startup_mode.as_deref(), Some("remote"));
        assert_eq!(launcher.remote_target_id.as_deref(), Some("saved:abc123"));

        set_remote_target(root.path(), "peer:xyz", false).unwrap();
        let preferences = read(root.path()).unwrap().unwrap();
        assert!(!preferences.onboarding_completed);
        assert_eq!(preferences.remote_startup_target(), None);
        let launcher = launcher_preferences(root.path()).unwrap();
        assert_eq!(launcher.remote_target_id.as_deref(), Some("peer:xyz"));
    }

    #[test]
    fn legacy_json_without_startup_fields_defaults_to_local() {
        let root = tempfile::tempdir().unwrap();
        fs::write(
            root.path().join(FILE),
            br#"{"version":1,"defaultDesktopSurface":"native-shell","onboardingCompleted":true}"#,
        )
        .unwrap();
        let preferences = read(root.path()).unwrap().unwrap();
        assert_eq!(preferences.startup_mode, StartupMode::Local);
        assert_eq!(preferences.remote_target_id, None);
        assert_eq!(preferences.remote_startup_target(), None);
    }

    #[test]
    fn rejects_invalid_target_ids_and_versions_without_leaking_tokens() {
        let root = tempfile::tempdir().unwrap();
        assert!(set_remote_target(root.path(), "https://example.com/#token=secret", true).is_err());
        assert!(set_remote_target(root.path(), "saved:../escape", true).is_err());
        assert!(!root.path().join(FILE).exists());

        fs::write(
            root.path().join(FILE),
            br#"{"version":2,"defaultDesktopSurface":"native-shell","onboardingCompleted":true}"#,
        )
        .unwrap();
        let error = read(root.path()).unwrap_err();
        assert!(error.contains("version"));

        fs::write(
            root.path().join(FILE),
            br#"{"version":1,"defaultDesktopSurface":"native-shell","onboardingCompleted":true,"startupMode":"remote","remoteTargetId":"https://example.com/#token=secret"}"#,
        )
        .unwrap();
        let error = read(root.path()).unwrap_err();
        assert!(error.contains("remote target id"));
        assert!(!error.contains("token=secret"));
    }

    #[cfg(unix)]
    #[test]
    fn writes_private_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        set_surface(root.path(), Surface::CodexDesktop, true).unwrap();
        let mode = fs::metadata(root.path().join(FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(
                &fs::read_to_string(root.path().join(FILE)).unwrap()
            )
            .unwrap(),
            serde_json::json!({
                "version": 1,
                "defaultDesktopSurface": "codex-desktop",
                "onboardingCompleted": true,
                "startupMode": "local",
            })
        );
    }
}
