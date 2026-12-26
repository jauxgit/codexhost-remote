//! Edition-specific constants, startup routing, tray and lifecycle helpers for
//! the lightweight CodexHost Remote build (`--features remote-only`).
//!
//! The full CodexHost build keeps every existing behaviour; only the
//! `remote-only` feature compiles a client that never touches a local
//! `codexhost` launcher, local Web server or Node.js runtime.

use std::path::{Path, PathBuf};

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use url::Url;

use crate::launcher::Options;
use crate::local_preferences;
use crate::navigation::{LOADING, ONBOARDING, is_app_origin};
use crate::{Page, Shell, show_main, show_onboarding};

pub(crate) const IS_REMOTE_ONLY: bool = cfg!(feature = "remote-only");

pub(crate) const APP_DISPLAY_NAME: &str = if IS_REMOTE_ONLY {
    "CodexHost Remote"
} else {
    "CodexHost"
};

/// Bundle identifier / AppUserModelID; mirrors the Tauri config identifier and
/// `tauri.remote.conf.json` so notifications and shortcuts share one identity.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) const APP_IDENTIFIER: &str = if IS_REMOTE_ONLY {
    "com.codexhost.remote"
} else {
    "com.codexhost.shell"
};

pub(crate) const DEFAULT_DATA_DIR_NAME: &str = if IS_REMOTE_ONLY {
    ".codexhost-remote"
} else {
    ".codexhost"
};

pub(crate) const TRAY_ID: &str = if IS_REMOTE_ONLY {
    "codexhost-remote"
} else {
    "codexhost"
};

/// A `remote-only` install without `--data-dir` / `CODEXHOST_DATA_DIR` also
/// shows the peers configured by a full CodexHost install (read-only).
pub(crate) fn fallback_peers_dir(data_dir: &Path, explicit_data_dir: bool) -> Option<PathBuf> {
    if !IS_REMOTE_ONLY || explicit_data_dir {
        return None;
    }
    let fallback = data_dir.parent()?.join(".codexhost");
    (fallback != data_dir).then_some(fallback)
}

/// Applies the `remote-only` self-routing when the process was started without
/// any explicit launch flag: a remembered remote target connects directly,
/// everything else opens the remote launch chooser.
pub(crate) fn apply_startup_route(options: &mut Options) {
    if !IS_REMOTE_ONLY {
        return;
    }
    if options.onboarding || options.tray || options.remote_target.is_some() {
        return;
    }
    match local_preferences::read(&options.data_dir) {
        Ok(Some(preferences)) => match preferences.remote_startup_target() {
            Some(target) => options.remote_target = Some(target.to_owned()),
            None => options.onboarding = true,
        },
        _ => options.onboarding = true,
    }
}

/// In the `remote-only` build a window with no remote connection must never
/// fall back to the deleted local Web service.
pub(crate) fn redirect_show_to_onboarding(app: &AppHandle, route: Option<&str>) -> bool {
    if !IS_REMOTE_ONLY {
        return false;
    }
    let shell = app.state::<Shell>();
    let divert = {
        let view = shell.view.lock().unwrap();
        let disconnected = view.remote_entry_url.is_none()
            && !crate::remote_ssh::has_session()
            && !crate::remote_ssh::has_pending_startup();
        disconnected
            && (matches!(view.page, Page::Dormant | Page::Hibernated)
                || (matches!(view.page, Page::Onboarding) && route.is_some()))
    };
    if divert {
        show_onboarding(app);
    }
    divert
}

pub(crate) fn logs_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("logs")
}

pub(crate) fn open_logs_directory(data_dir: &Path) -> Result<(), String> {
    let logs = logs_dir(data_dir);
    std::fs::create_dir_all(&logs)
        .map_err(|error| format!("Cannot create the CodexHost Remote logs directory: {error}"))?;
    let path = logs
        .to_str()
        .ok_or_else(|| "The CodexHost Remote logs directory is not valid UTF-8".to_owned())?;
    codexhost_platform::open_external_url(path)
        .map_err(|error| format!("Could not open the logs directory: {error}"))
}

pub(crate) fn open_releases_page() -> Result<(), String> {
    codexhost_platform::open_latest_codexhost_release()
        .map_err(|error| format!("Could not open the release page: {error}"))
}

/// Rejects commands that can only work with a local `codexhost` Host service.
pub(crate) fn reject_local_service() -> Result<(), String> {
    if IS_REMOTE_ONLY {
        Err("This CodexHost Remote build has no local Host service".into())
    } else {
        Ok(())
    }
}

#[tauri::command]
pub(crate) async fn open_logs_dir(
    webview: tauri::Webview,
    shell: State<'_, Shell>,
) -> Result<(), String> {
    if webview.label() != crate::MAIN {
        return Err("The logs directory can only be opened from the main window".into());
    }
    let current_url = webview.url().map_err(|error| error.to_string())?;
    let on_embedded_page = is_app_origin(&current_url)
        && match &shell.view.lock().unwrap().page {
            Page::Onboarding => current_url.path() == ONBOARDING,
            Page::Loading(_, _) => current_url.path() == LOADING,
            _ => false,
        };
    if !on_embedded_page {
        return Err("The logs directory is only available on the launch pages".into());
    }
    let data_dir = shell.launcher.data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || open_logs_directory(&data_dir))
        .await
        .map_err(|error| format!("Open logs directory task failed: {error}"))?
}

fn remote_web_target(app: &AppHandle) -> Option<Url> {
    let shell = app.state::<Shell>();
    if crate::remote_ssh::is_active_or_pending() {
        return crate::remote_ssh::session_entry_url();
    }
    shell.view.lock().unwrap().remote_entry_url.clone()
}

fn spawn_blocking_error(app: &AppHandle, result: Result<(), String>) {
    if let Err(message) = result {
        app.dialog()
            .message(message)
            .title(APP_DISPLAY_NAME)
            .kind(MessageDialogKind::Error)
            .show(|_| {});
    }
}

pub(crate) fn quit_app(app: &AppHandle) {
    crate::remote_ssh::shutdown();
    app.state::<crate::readiness::ShellReady>()
        .remove_if_owned();
    app.exit(0);
}

pub(crate) fn install_tray(app: &AppHandle, locale: &str) -> tauri::Result<()> {
    let label = |zh: &'static str, en: &'static str| if locale.starts_with("zh") { zh } else { en };
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let show = item(
        "show",
        label("打开 CodexHost Remote 窗口", "Open CodexHost Remote Window"),
    )?;
    let web = item("web", label("打开 Web 端", "Open Web"))?;
    let onboarding = item("onboarding", label("切换远程主机", "Switch Remote Host"))?;
    let logs = item("logs", label("打开日志目录", "Open Logs Folder"))?;
    let update = item("update", label("检查更新", "Check for Updates"))?;
    let quit = item(
        "quit",
        label("退出 CodexHost Remote", "Quit CodexHost Remote"),
    )?;
    let first_separator = PredefinedMenuItem::separator(app)?;
    let second_separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &show,
            &web,
            &first_separator,
            &onboarding,
            &logs,
            &update,
            &second_separator,
            &quit,
        ],
    )?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
        .tooltip(APP_DISPLAY_NAME)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle(), None);
            }
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_main(app, None),
            "web" => {
                if let Some(url) = remote_web_target(app) {
                    tauri::async_runtime::spawn_blocking(move || {
                        let _ = codexhost_platform::open_external_url(url.as_str());
                    });
                } else {
                    show_onboarding(app);
                }
            }
            "onboarding" => show_onboarding(app),
            "logs" => {
                let data_dir = app.state::<Shell>().launcher.data_dir.clone();
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let result = tauri::async_runtime::spawn_blocking(move || {
                        open_logs_directory(&data_dir)
                    })
                    .await
                    .map_err(|error| format!("Open logs directory task failed: {error}"));
                    spawn_blocking_error(&app, result.and_then(|inner| inner));
                });
            }
            "update" => {
                if IS_REMOTE_ONLY {
                    crate::remote_updater::check_for_updates_from_tray(app);
                    return;
                }
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let result = tauri::async_runtime::spawn_blocking(open_releases_page)
                        .await
                        .map_err(|error| format!("Open release page task failed: {error}"));
                    spawn_blocking_error(&app, result.and_then(|inner| inner));
                });
            }
            "quit" => quit_app(app),
            _ => (),
        })
        .build(app)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_data_directory_name_follows_the_edition() {
        if IS_REMOTE_ONLY {
            assert_eq!(DEFAULT_DATA_DIR_NAME, ".codexhost-remote");
            assert_eq!(APP_DISPLAY_NAME, "CodexHost Remote");
            assert_eq!(APP_IDENTIFIER, "com.codexhost.remote");
            assert_eq!(TRAY_ID, "codexhost-remote");
        } else {
            assert_eq!(DEFAULT_DATA_DIR_NAME, ".codexhost");
            assert_eq!(APP_DISPLAY_NAME, "CodexHost");
            assert_eq!(APP_IDENTIFIER, "com.codexhost.shell");
            assert_eq!(TRAY_ID, "codexhost");
        }
    }

    #[test]
    fn application_identity_matches_the_tauri_config_for_the_enabled_edition() {
        let remote: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.remote.conf.json")).unwrap();
        let full: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let active = if IS_REMOTE_ONLY { &remote } else { &full };
        assert_eq!(active["identifier"].as_str(), Some(APP_IDENTIFIER));
        assert_eq!(active["productName"].as_str(), Some(APP_DISPLAY_NAME));
        assert_ne!(remote["identifier"], full["identifier"]);
    }

    #[test]
    fn fallback_peers_directory_only_applies_to_implicit_remote_only_data_dirs() {
        let home = tempfile::tempdir().unwrap();
        let remote_data = home.path().join(".codexhost-remote");
        let fallback = fallback_peers_dir(&remote_data, false);
        if IS_REMOTE_ONLY {
            assert_eq!(fallback, Some(home.path().join(".codexhost")));
        } else {
            assert_eq!(fallback, None);
        }
        assert_eq!(fallback_peers_dir(&remote_data, true), None);
    }

    #[test]
    fn explicit_launch_flags_disable_self_routing() {
        let root = tempfile::tempdir().unwrap();
        let mut options = Options::parse(
            vec!["--tray".into()],
            None,
            Some(root.path().to_path_buf().into()),
        )
        .unwrap();
        apply_startup_route(&mut options);
        assert!(options.tray);
        assert!(!options.onboarding);
        assert_eq!(options.remote_target, None);
    }

    #[test]
    fn self_routing_prefers_a_remembered_remote_target() {
        if !IS_REMOTE_ONLY {
            return;
        }
        let root = tempfile::tempdir().unwrap();
        let home: std::ffi::OsString = root.path().to_path_buf().into();
        let mut options = Options::parse(vec![], None, Some(home.clone())).unwrap();
        apply_startup_route(&mut options);
        assert!(options.onboarding);

        local_preferences::set_remote_target(&options.data_dir, "saved:studio", true).unwrap();
        let mut options = Options::parse(vec![], None, Some(home)).unwrap();
        apply_startup_route(&mut options);
        assert!(!options.onboarding);
        assert_eq!(options.remote_target.as_deref(), Some("saved:studio"));
    }

    #[test]
    fn logs_directory_lives_under_the_data_directory() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(logs_dir(root.path()), root.path().join("logs"));
    }
}
