use std::path::Path;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use url::Url;

use crate::launcher::Launcher;
use crate::navigation::{
    LOADING, ONBOARDING, apply_host_route, is_app_origin, is_live_web_document, is_same_web_origin,
    normalize_registered_origin,
};
use crate::readiness::WebReady;
use crate::remote_ssh::{self, SshTargetConfig};
use crate::remote_ssh_secrets::{PasswordUpdate, SshSecrets};
pub(crate) use crate::remote_ssh_startup::start_ssh_startup;
use crate::remote_ssh_startup::{choose_ssh_target, schedule_ssh_reconnect};
use crate::remote_targets::{
    RemoteTargetKind, RemoteTargetSummary, RemoteTargetTestResult, redact_sensitive_text,
    valid_target_id, validate_target_url,
};
use crate::{Activation, MAIN, Page, PendingHostSwitch, Shell, Status, require_active_web_window};

const REMOTE_NAVIGATION_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Default)]
pub(crate) struct RemoteStartup {
    pub(crate) target_id: Option<String>,
    pub(crate) target_name: Option<String>,
    pub(crate) entry_url: Option<Url>,
    pub(crate) active_origin: Option<Url>,
    pub(crate) initial_message: Option<String>,
}

pub(crate) fn is_pure_remote_bootstrap(
    home_login: Option<&Url>,
    remote_entry_url: Option<&Url>,
) -> bool {
    home_login.is_none() && remote_entry_url.is_some()
}

pub(crate) fn should_ignore_background_web_event(
    page: &Page,
    home_login: Option<&Url>,
    remote_entry_url: Option<&Url>,
) -> bool {
    page.accepts_web_events()
        && (is_pure_remote_bootstrap(home_login, remote_entry_url)
            || (home_login.is_none() && remote_ssh::is_active_or_pending()))
}

#[derive(Debug, PartialEq, Eq)]
enum RemoteMainPlan {
    KeepCurrent,
    Navigate(Url),
}

#[derive(Debug, PartialEq, Eq)]
enum RemoteActivationPlan {
    Wake(String),
    Create,
    Apply,
}

fn plan_remote_activation(has_window: bool, page: &Page, target_id: &str) -> RemoteActivationPlan {
    if !has_window {
        RemoteActivationPlan::Create
    } else if matches!(page, Page::Hibernated) {
        RemoteActivationPlan::Wake(target_id.to_owned())
    } else {
        RemoteActivationPlan::Apply
    }
}

fn plan_remote_main(
    page: &Page,
    has_window: bool,
    current_url: Option<&Url>,
    active_origin: Option<&Url>,
    entry_url: &Url,
    route: Option<&str>,
) -> RemoteMainPlan {
    let reusable = has_window
        && matches!(page, Page::Web)
        && current_url
            .zip(active_origin)
            .is_some_and(|(current, origin)| {
                is_live_web_document(current, origin) && is_same_web_origin(current, entry_url)
            });
    if reusable {
        if let Some(route) = route {
            let mut target = entry_url.clone();
            apply_host_route(&mut target, route);
            return RemoteMainPlan::Navigate(target);
        }
        return RemoteMainPlan::KeepCurrent;
    }
    let mut target = entry_url.clone();
    if let Some(route) = route {
        apply_host_route(&mut target, route);
    }
    RemoteMainPlan::Navigate(target)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PageState {
    codex_desktop_installed: bool,
    locale: String,
    version: &'static str,
    platform: &'static str,
    status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
    web_running: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    web_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    web_login_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    startup_mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    remote_target_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    is_remote_loading: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    loading_target_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    initial_message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ssh_auth_target_id: Option<String>,
    remote_only_edition: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HostSwitchStatePayload {
    is_remote: bool,
    remote_only: bool,
    home_name: Option<String>,
    home_platform: Option<String>,
    home_origin: Option<String>,
}

#[tauri::command]
pub(crate) async fn get_state(shell: State<'_, Shell>) -> Result<PageState, String> {
    let (
        onboarding,
        status,
        message,
        is_remote_loading,
        loading_target_name,
        initial_message,
        view_remote_target_id,
    ) = {
        let view = shell.view.lock().unwrap();
        let (status, message) = match &view.page {
            Page::Loading(status, message) => (*status, message.clone()),
            _ => (Status::Starting, None),
        };
        (
            matches!(view.page, Page::Onboarding),
            status,
            message,
            view.home_login.is_none()
                && (view.remote_entry_url.is_some() || remote_ssh::is_active_or_pending())
                && matches!(view.page, Page::Loading(_, _)),
            view.remote_target_name.clone(),
            view.initial_message.clone(),
            view.remote_target_id.clone(),
        )
    };
    let (preferences, web_ready) = if onboarding {
        let preferences =
            crate::launcher_action(shell.launcher.clone(), Launcher::read_launch_preferences)
                .await
                .unwrap_or_default();
        let data_dir = shell.launcher.data_dir.clone();
        let web =
            tauri::async_runtime::spawn_blocking(move || WebReady::read_live_optional(&data_dir))
                .await
                .ok()
                .flatten();
        (preferences, web)
    } else {
        (Default::default(), None)
    };
    let remote_target_id = if onboarding {
        preferences.remote_target_id.or(view_remote_target_id)
    } else if is_remote_loading {
        view_remote_target_id
    } else {
        None
    };
    let ssh_auth_target_id = onboarding.then(remote_ssh::pending_auth_target).flatten();
    Ok(PageState {
        codex_desktop_installed: preferences.codex_desktop_installed,
        locale: shell.locale.clone(),
        version: env!("CARGO_PKG_VERSION"),
        platform: std::env::consts::OS,
        status,
        message,
        web_running: web_ready.is_some(),
        web_url: web_ready.as_ref().map(WebReady::display_url),
        web_login_url: web_ready.map(|ready| ready.login_url.as_str().to_owned()),
        startup_mode: onboarding.then_some(preferences.startup_mode).flatten(),
        remote_target_id,
        is_remote_loading: Some(is_remote_loading),
        loading_target_name: is_remote_loading.then_some(loading_target_name).flatten(),
        initial_message,
        ssh_auth_target_id,
        remote_only_edition: crate::remote_edition::IS_REMOTE_ONLY,
    })
}

pub(crate) fn prepare_startup(
    data_dir: &Path,
    fallback_peers_dir: Option<&Path>,
    requested: Option<&str>,
) -> RemoteStartup {
    let Some(target_id) = requested else {
        return RemoteStartup::default();
    };
    match crate::remote_targets::resolve_remote_target_with_fallback(
        data_dir,
        fallback_peers_dir,
        target_id,
    ) {
        Ok(target) if target.supported && target.entry_url.is_some() => {
            let origin = target
                .entry_url
                .as_ref()
                .and_then(|entry| normalize_registered_origin(entry).ok());
            RemoteStartup {
                target_id: Some(target.id),
                target_name: Some(target.name),
                entry_url: target.entry_url,
                active_origin: origin,
                initial_message: None,
            }
        }
        Ok(target) if target.supported && target.ssh.is_some() => {
            if let Some(config) = target.ssh.as_ref() {
                remote_ssh::set_pending_startup(&target.id, &target.name, config);
            }
            RemoteStartup {
                target_id: Some(target.id),
                target_name: Some(target.name),
                entry_url: None,
                active_origin: None,
                initial_message: None,
            }
        }
        Ok(target) => RemoteStartup {
            initial_message: Some(target.unsupported_reason.unwrap_or_else(|| {
                "The selected remote target is not supported / 所选远程目标暂不支持".into()
            })),
            ..RemoteStartup::default()
        },
        Err(_) => RemoteStartup {
            initial_message: Some(
                "The selected remote target is no longer available. Choose another remote computer. / 所选远程目标已不可用，请重新选择远程主机。"
                    .into(),
            ),
            ..RemoteStartup::default()
        },
    }
}

/// Initial page for `--remote-target`: SSH targets wait on the loading page while connecting.
pub(crate) fn remote_initial_page() -> Page {
    if remote_ssh::has_pending_startup() {
        Page::Loading(Status::Starting, None)
    } else {
        Page::Web
    }
}

pub(crate) fn show_remote_main(app: &AppHandle, route: Option<&str>) -> bool {
    let shell = app.state::<Shell>();
    if shell.launcher.is_stopping() {
        return false;
    }
    if remote_ssh::has_session() && !remote_ssh::session_is_alive() {
        schedule_ssh_reconnect(app, false, route);
        return true;
    }
    if remote_ssh::has_pending_startup() && !remote_ssh::has_session() {
        if let Some(route) = route {
            shell.view.lock().unwrap().pending_route = Some(route.to_owned());
        }
        crate::set_visible(app, true);
        return true;
    }
    let has_window = app.get_window(MAIN).is_some();
    let current_url = if has_window {
        app.get_webview(MAIN).and_then(|webview| webview.url().ok())
    } else {
        None
    };
    let (plan, origin) = {
        let mut view = shell.view.lock().unwrap();
        if !is_pure_remote_bootstrap(view.home_login.as_ref(), view.remote_entry_url.as_ref()) {
            return false;
        }
        if has_window && matches!(view.page, Page::Hibernated) {
            if let Some(route) = route {
                view.pending_route = Some(route.to_owned());
            }
            view.wake_after_destroy = Some(Activation::Show);
            return true;
        }
        let Some(entry) = view.remote_entry_url.clone() else {
            return false;
        };
        let Ok(origin) = normalize_registered_origin(&entry) else {
            return false;
        };
        let effective_route = if let Some(route) = route {
            view.pending_route = None;
            Some(route.to_owned())
        } else {
            view.pending_route.take()
        };
        let plan = plan_remote_main(
            &view.page,
            has_window,
            current_url.as_ref(),
            view.active_origin.as_ref(),
            &entry,
            effective_route.as_deref(),
        );
        (plan, origin)
    };

    match plan {
        RemoteMainPlan::KeepCurrent => {
            crate::set_visible(app, true);
            return true;
        }
        RemoteMainPlan::Navigate(target) => {
            let nav_origin = normalize_registered_origin(&target).unwrap_or(origin);
            {
                let mut view = shell.view.lock().unwrap();
                view.page = Page::Web;
                view.active_origin = Some(nav_origin.clone());
                view.pending_switch = Some(PendingHostSwitch {
                    origin: nav_origin,
                    is_home: false,
                });
                view.pending_route = None;
                view.initial_message = None;
                view.web_content_recovery.reset();
            }
            shell.sidebar_browser.close_all(app);
            if !has_window {
                if let Err(error) = crate::create_main_window(app, LOADING) {
                    eprintln!("CodexHost: could not create the remote desktop window: {error}");
                    return true;
                }
            }
            start_remote_navigation(app, target);
            crate::set_visible(app, true);
            true
        }
    }
}

fn start_remote_navigation(app: &AppHandle, url: Url) -> bool {
    let origin = normalize_registered_origin(&url).ok();
    let (sequence, pure_remote) = {
        let shell = app.state::<Shell>();
        let mut view = shell.view.lock().unwrap();
        if view.pending_switch.is_none()
            && let Some(origin) = origin
        {
            view.pending_switch = Some(PendingHostSwitch {
                origin,
                is_home: false,
            });
        }
        view.remote_nav_seq = view.remote_nav_seq.wrapping_add(1);
        (view.remote_nav_seq, view.home_login.is_none())
    };
    match crate::navigation::origin_string(&url) {
        Some(origin_text) => {
            let shell = app.state::<Shell>();
            let script = crate::navigation::active_origin_sync_script(
                &shell.active_origin_nonce,
                &origin_text,
                pure_remote && crate::web_access::is_loopback_http(&url),
                sequence,
            );
            crate::origin_sync::install_main_document_start_script(app, script, move |app| {
                if !crate::navigate(app, url) {
                    remote_navigation_failed(
                        app,
                        None,
                        "Could not navigate to the remote computer",
                    );
                }
            });
        }
        None => {
            if !crate::navigate(app, url) {
                remote_navigation_failed(app, None, "Could not navigate to the remote computer");
                return false;
            }
        }
    }
    let watchdog_app = app.clone();
    drop(tauri::async_runtime::spawn_blocking(move || {
        std::thread::sleep(REMOTE_NAVIGATION_TIMEOUT);
        let handle = watchdog_app.clone();
        let _ = watchdog_app.run_on_main_thread(move || {
            remote_navigation_timed_out(&handle, sequence);
        });
    }));
    true
}

pub(crate) fn navigate_pure_remote(app: &AppHandle, url: Url) -> bool {
    let shell = app.state::<Shell>();
    let pure_remote = {
        let view = shell.view.lock().unwrap();
        is_pure_remote_bootstrap(view.home_login.as_ref(), view.remote_entry_url.as_ref())
    };
    pure_remote && start_remote_navigation(app, url)
}

fn remote_navigation_timed_out(app: &AppHandle, sequence: u64) -> bool {
    let shell = app.state::<Shell>();
    let (should_fail, remote_entry_url) = {
        let view = shell.view.lock().unwrap();
        (
            should_fail_remote_timeout(
                sequence,
                view.remote_nav_seq,
                &view.page,
                view.home_login.as_ref(),
                view.remote_entry_url.as_ref(),
                view.pending_switch.as_ref(),
            ),
            view.remote_entry_url.clone(),
        )
    };
    if should_fail {
        let message = remote_navigation_timeout_message(remote_entry_url.as_ref());
        remote_navigation_failed(app, None, &message)
    } else {
        false
    }
}

fn remote_navigation_timeout_message(remote_entry_url: Option<&Url>) -> String {
    remote_entry_url
        .and_then(|url| {
            crate::remote_targets::lan_timeout_hint(url, "Remote connection timed out.")
        })
        .unwrap_or_else(|| "Remote connection timed out or the host is unreachable".to_owned())
}

fn should_fail_remote_timeout(
    expected_sequence: u64,
    current_sequence: u64,
    page: &Page,
    home_login: Option<&Url>,
    remote_entry_url: Option<&Url>,
    pending_switch: Option<&PendingHostSwitch>,
) -> bool {
    expected_sequence == current_sequence
        && matches!(page, Page::Web)
        && is_pure_remote_bootstrap(home_login, remote_entry_url)
        && pending_switch.is_some()
}

pub(crate) fn reconnect_remote(app: &AppHandle, reset_recovery: bool) -> bool {
    let shell = app.state::<Shell>();
    if shell.launcher.is_stopping() {
        return false;
    }
    if remote_ssh::has_session() && !remote_ssh::session_is_alive() {
        return schedule_ssh_reconnect(app, reset_recovery, None);
    }
    if remote_ssh::has_pending_startup() && !remote_ssh::has_session() {
        start_ssh_startup(app);
        return true;
    }
    let entry = {
        let mut view = shell.view.lock().unwrap();
        if view.home_login.is_some() {
            return false;
        }
        let Some(entry) = view.remote_entry_url.clone() else {
            return false;
        };
        let Ok(origin) = normalize_registered_origin(&entry) else {
            return false;
        };
        view.page = Page::Web;
        view.active_origin = Some(origin.clone());
        view.pending_switch = Some(PendingHostSwitch {
            origin,
            is_home: false,
        });
        view.pending_route = None;
        view.initial_message = None;
        if reset_recovery {
            view.web_content_recovery.reset();
        }
        entry
    };
    shell.sidebar_browser.close_all(app);
    start_remote_navigation(app, entry);
    true
}

pub(crate) fn remote_navigation_failed(
    app: &AppHandle,
    failing_url: Option<&Url>,
    reason: &str,
) -> bool {
    remote_navigation_failed_with_commit(app, failing_url, reason, false)
}

/// Windows WebView2 commits its built-in error page before reporting the failed
/// navigation, so the pending switch is already gone; let the fallback also
/// match the committed error page origin.
pub(crate) fn remote_navigation_failed_after_commit(
    app: &AppHandle,
    failing_url: Option<&Url>,
    reason: &str,
) -> bool {
    remote_navigation_failed_with_commit(app, failing_url, reason, true)
}

fn remote_navigation_failed_with_commit(
    app: &AppHandle,
    failing_url: Option<&Url>,
    reason: &str,
    committed_error_page: bool,
) -> bool {
    let shell = app.state::<Shell>();
    let should_fallback = {
        let view = shell.view.lock().unwrap();
        should_fallback_remote_failure(
            &view.page,
            view.home_login.as_ref(),
            view.remote_entry_url.as_ref(),
            view.pending_switch.as_ref(),
            view.active_origin.as_ref(),
            failing_url,
            committed_error_page,
        )
    };
    if !should_fallback {
        return false;
    }
    let message = sanitize_remote_reason(reason);
    {
        let mut view = shell.view.lock().unwrap();
        view.remote_nav_seq = view.remote_nav_seq.wrapping_add(1);
        view.page = Page::Loading(Status::Error, Some(message));
        view.active_origin = None;
        view.pending_switch = None;
        view.pending_route = None;
        view.committed_switch_rollback = None;
    }
    crate::navigate_loading(app, Status::Error);
    true
}

pub(crate) fn should_fallback_remote_failure(
    page: &Page,
    home_login: Option<&Url>,
    remote_entry_url: Option<&Url>,
    pending_switch: Option<&PendingHostSwitch>,
    active_origin: Option<&Url>,
    failing_url: Option<&Url>,
    committed_error_page: bool,
) -> bool {
    if home_login.is_some() || remote_entry_url.is_none() {
        return false;
    }
    if let Some(pending) = pending_switch {
        return failing_url.is_none_or(|url| is_same_web_origin(url, &pending.origin));
    }
    committed_error_page
        && matches!(page, Page::Web)
        && failing_url
            .is_some_and(|url| active_origin.is_some_and(|origin| is_same_web_origin(url, origin)))
}

pub(crate) fn activate_startup_target(app: &AppHandle, target_id: &str) {
    let shell = app.state::<Shell>();
    if shell.launcher.is_stopping() {
        return;
    }
    if remote_ssh::session_is_target(target_id)
        && let Some(entry) = remote_ssh::session_entry_url()
    {
        let name = remote_ssh::session_reconnect_info()
            .map(|info| info.target_name)
            .unwrap_or_default();
        if let Err(message) = apply_remote_entry(app, target_id, &name, entry) {
            show_onboarding_message(app, &message);
        }
        return;
    }
    let data_dir = shell.launcher.data_dir.clone();
    let fallback_peers_dir = shell.launcher.fallback_peers_dir.clone();
    match crate::remote_targets::resolve_remote_target_with_fallback(
        &data_dir,
        fallback_peers_dir.as_deref(),
        target_id,
    ) {
        Ok(target) if target.supported => {
            if let Some(entry) = target.entry_url {
                remote_ssh::shutdown();
                if let Err(message) = apply_remote_entry(app, &target.id, &target.name, entry) {
                    show_onboarding_message(app, &message);
                }
            } else if let Some(config) = target.ssh.as_ref() {
                remote_ssh::set_pending_startup(&target.id, &target.name, config);
                start_ssh_startup(app);
            } else {
                show_onboarding_message(
                    app,
                    "The selected remote target has no navigable address / 所选远程目标没有可用地址",
                );
            }
        }
        Ok(target) => show_onboarding_message(
            app,
            target
                .unsupported_reason
                .as_deref()
                .unwrap_or("The selected remote target is not supported / 所选远程目标暂不支持"),
        ),
        Err(_) => show_onboarding_message(
            app,
            "The selected remote target is no longer available. Choose another remote computer. / 所选远程目标已不可用，请重新选择远程主机。",
        ),
    }
}

pub(crate) fn apply_remote_entry(
    app: &AppHandle,
    target_id: &str,
    target_name: &str,
    entry: Url,
) -> Result<(), String> {
    remote_ssh::clear_pending_auth_target();
    let origin = normalize_registered_origin(&entry)?;
    let shell = app.state::<Shell>();
    let has_window = app.get_window(MAIN).is_some();
    let needs_window = {
        let mut view = shell.view.lock().unwrap();
        match plan_remote_activation(has_window, &view.page, target_id) {
            RemoteActivationPlan::Wake(target_id) => {
                view.wake_after_destroy = Some(Activation::Remote(target_id));
                return Ok(());
            }
            RemoteActivationPlan::Create => true,
            RemoteActivationPlan::Apply => false,
        }
    };
    let navigation_entry = {
        let mut view = shell.view.lock().unwrap();
        let mut navigation_entry = entry.clone();
        if let Some(route) = view.pending_route.take() {
            apply_host_route(&mut navigation_entry, &route);
        }
        view.home_login = None;
        view.page = Page::Web;
        view.active_origin = Some(origin.clone());
        view.pending_switch = Some(PendingHostSwitch {
            origin,
            is_home: false,
        });
        view.remote_target_id = Some(target_id.to_owned());
        view.remote_target_name = Some(target_name.to_owned());
        view.remote_entry_url = Some(entry);
        view.initial_message = None;
        view.web_content_recovery.reset();
        navigation_entry
    };
    shell.sidebar_browser.close_all(app);
    if needs_window {
        if let Err(error) = crate::create_main_window(app, LOADING) {
            eprintln!("CodexHost: could not create the remote desktop window: {error}");
            return Err("Could not create the remote desktop window".into());
        }
    }
    start_remote_navigation(app, navigation_entry);
    crate::set_visible(app, true);
    Ok(())
}

pub(crate) fn show_onboarding_message(app: &AppHandle, message: &str) {
    crate::show_onboarding(app);
    let should_navigate = {
        let shell = app.state::<Shell>();
        let mut view = shell.view.lock().unwrap();
        view.initial_message = Some(sanitize_remote_reason(message));
        !matches!(view.page, Page::Hibernated)
    };
    if should_navigate {
        crate::navigate_onboarding(app);
    }
}

pub(crate) fn sanitize_remote_reason(reason: &str) -> String {
    let cleaned: String = redact_sensitive_text(reason)
        .chars()
        .filter(|ch| !ch.is_control())
        .take(240)
        .collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() {
        "Remote connection failed".into()
    } else {
        cleaned.to_owned()
    }
}

#[derive(Clone, Copy)]
enum EmbeddedPage {
    Onboarding,
    Loading,
}

fn require_embedded_window(
    webview: &tauri::Webview,
    shell: &Shell,
    expected: EmbeddedPage,
) -> Result<(), String> {
    if webview.label() != MAIN {
        return Err("This command is only available on the main desktop window".into());
    }
    let current_url = webview.url().map_err(|error| error.to_string())?;
    let (expected_path, expected_page) = match expected {
        EmbeddedPage::Onboarding => (
            ONBOARDING,
            matches!(shell.view.lock().unwrap().page, Page::Onboarding),
        ),
        EmbeddedPage::Loading => (
            LOADING,
            matches!(shell.view.lock().unwrap().page, Page::Loading(_, _)),
        ),
    };
    if !is_app_origin(&current_url) || current_url.path() != expected_path || !expected_page {
        return Err("This command is not available on the current page".into());
    }
    Ok(())
}

/// Shared guard for `remote-only` commands that only the bundled onboarding
/// page may call (for example the self-updater).
#[cfg_attr(not(feature = "remote-only"), allow(dead_code))]
pub(crate) fn require_embedded_onboarding(
    webview: &tauri::Webview,
    shell: &Shell,
) -> Result<(), String> {
    require_embedded_window(webview, shell, EmbeddedPage::Onboarding)
}

pub(crate) fn main_window_is_onboarding(app: &AppHandle) -> bool {
    let shell = app.state::<Shell>();
    if !matches!(shell.view.lock().unwrap().page, Page::Onboarding) {
        return false;
    }
    app.get_webview(MAIN)
        .and_then(|webview| webview.url().ok())
        .is_some_and(|url| is_app_origin(&url) && url.path() == ONBOARDING)
}

#[tauri::command]
pub(crate) async fn list_remote_targets(
    webview: tauri::Webview,
    shell: State<'_, Shell>,
) -> Result<Vec<RemoteTargetSummary>, String> {
    require_embedded_window(&webview, &shell, EmbeddedPage::Onboarding)?;
    let data_dir = shell.launcher.data_dir.clone();
    let fallback_peers_dir = shell.launcher.fallback_peers_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let secrets = SshSecrets::system();
        crate::remote_targets::list_remote_targets_with_fallback(
            &data_dir,
            fallback_peers_dir.as_deref(),
            &secrets,
        )
    })
    .await
    .map_err(|error| format!("Remote target listing task failed: {error}"))?
}

#[tauri::command]
pub(crate) async fn save_remote_target(
    webview: tauri::Webview,
    shell: State<'_, Shell>,
    id: Option<String>,
    kind: Option<RemoteTargetKind>,
    name: String,
    url: Option<String>,
    ssh: Option<SshTargetConfig>,
    password: Option<String>,
    save_password: Option<bool>,
    clear_saved_password: Option<bool>,
) -> Result<RemoteTargetSummary, String> {
    require_embedded_window(&webview, &shell, EmbeddedPage::Onboarding)?;
    let data_dir = shell.launcher.data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let secrets = SshSecrets::system();
        crate::remote_targets::save_remote_target(
            &data_dir,
            id.as_deref(),
            kind,
            &name,
            url.as_deref(),
            ssh.as_ref(),
            &secrets,
            PasswordUpdate {
                password: password.as_deref(),
                save: save_password.unwrap_or(false),
                clear: clear_saved_password.unwrap_or(false),
            },
        )
    })
    .await
    .map_err(|error| format!("Remote target save task failed: {error}"))?
}

#[tauri::command]
pub(crate) async fn delete_remote_target(
    webview: tauri::Webview,
    shell: State<'_, Shell>,
    id: String,
) -> Result<(), String> {
    require_embedded_window(&webview, &shell, EmbeddedPage::Onboarding)?;
    let data_dir = shell.launcher.data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let secrets = SshSecrets::system();
        crate::remote_targets::delete_remote_target(&data_dir, &id, &secrets)
    })
    .await
    .map_err(|error| format!("Remote target delete task failed: {error}"))?
}

#[tauri::command]
pub(crate) async fn clear_remote_target_password(
    webview: tauri::Webview,
    shell: State<'_, Shell>,
    id: String,
) -> Result<(), String> {
    require_embedded_window(&webview, &shell, EmbeddedPage::Onboarding)?;
    if !valid_target_id(&id) {
        return Err("Invalid remote target id".into());
    }
    let data_dir = shell.launcher.data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let secrets = SshSecrets::system();
        crate::remote_ssh_secrets::clear_password(&secrets, &data_dir, &id)
    })
    .await
    .map_err(|error| format!("Remote password clear task failed: {error}"))?
}

#[tauri::command]
pub(crate) async fn test_remote_target(
    webview: tauri::Webview,
    shell: State<'_, Shell>,
    id: Option<String>,
    url: Option<String>,
    ssh: Option<SshTargetConfig>,
    password: Option<String>,
) -> Result<RemoteTargetTestResult, String> {
    require_embedded_window(&webview, &shell, EmbeddedPage::Onboarding)?;
    let data_dir = shell.launcher.data_dir.clone();
    let fallback_peers_dir = shell.launcher.fallback_peers_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let secrets = SshSecrets::system();
        let supplied = password.filter(|value| !value.is_empty());
        let attempt = |target_id: Option<&str>| -> Option<String> {
            supplied.clone().or_else(|| {
                target_id.filter(|id| valid_target_id(id)).and_then(|id| {
                    crate::remote_ssh_secrets::saved_password(&secrets, &data_dir, id)
                })
            })
        };
        if let Some(ssh_config) = ssh.as_ref() {
            let attempt = attempt(id.as_deref());
            return Ok(test_ssh_target(ssh_config, attempt.as_deref()));
        }
        if let Some(raw) = url.as_deref().map(str::trim).filter(|url| !url.is_empty()) {
            let target_url = validate_target_url(raw)?.0;
            return Ok(crate::remote_targets::probe_remote_target(&target_url));
        }
        let id = id.ok_or("A remote target id or address is required")?;
        let target = crate::remote_targets::resolve_remote_target_with_fallback(
            &data_dir,
            fallback_peers_dir.as_deref(),
            &id,
        )?;
        if !target.supported {
            return Ok(RemoteTargetTestResult::failure(
                target
                    .unsupported_reason
                    .unwrap_or_else(|| "The selected remote target is not supported".into()),
            ));
        }
        if let Some(ssh_config) = target.ssh.as_ref() {
            let attempt = attempt(Some(target.id.as_str()));
            return Ok(test_ssh_target(ssh_config, attempt.as_deref()));
        }
        let target_url = target
            .entry_url
            .ok_or("The selected remote target has no navigable address")?;
        Ok(crate::remote_targets::probe_remote_target(&target_url))
    })
    .await
    .map_err(|error| format!("Remote target test task failed: {error}"))?
}

fn test_ssh_target(config: &SshTargetConfig, password: Option<&str>) -> RemoteTargetTestResult {
    let safe = match remote_ssh::validate_ssh_target(config) {
        Ok(safe) => safe,
        Err(message) => return RemoteTargetTestResult::failure(message),
    };
    let started = Instant::now();
    match remote_ssh::run_handshake(&safe, password) {
        Ok(_) => RemoteTargetTestResult::success(Some(started.elapsed().as_millis() as u64)),
        Err(failure) => {
            RemoteTargetTestResult::ssh_failure(started.elapsed().as_millis() as u64, &failure)
        }
    }
}

#[tauri::command]
pub(crate) async fn choose_remote_target(
    app: AppHandle,
    webview: tauri::Webview,
    shell: State<'_, Shell>,
    target_id: String,
    remember: bool,
    password: Option<String>,
    save_password: Option<bool>,
) -> Result<(), String> {
    require_embedded_window(&webview, &shell, EmbeddedPage::Onboarding)?;
    if !valid_target_id(&target_id) {
        return Err("Invalid remote target id".into());
    }
    let data_dir = shell.launcher.data_dir.clone();
    let fallback_peers_dir = shell.launcher.fallback_peers_dir.clone();
    let target_id_for_load = target_id.clone();
    let target = tauri::async_runtime::spawn_blocking(move || {
        crate::remote_targets::resolve_remote_target_with_fallback(
            &data_dir,
            fallback_peers_dir.as_deref(),
            &target_id_for_load,
        )
    })
    .await
    .map_err(|error| format!("Remote target load task failed: {error}"))??;
    if !target.supported {
        return Err(target
            .unsupported_reason
            .unwrap_or_else(|| "The selected remote target is not supported".into()));
    }
    if let Some(config) = target.ssh.clone() {
        return choose_ssh_target(
            app,
            shell,
            target.id.clone(),
            target.name.clone(),
            config,
            password,
            remember,
            save_password.unwrap_or(false),
        )
        .await;
    }
    let Some(entry) = target.entry_url.clone() else {
        return Err("The selected remote target has no navigable address".into());
    };
    let launcher = shell.launcher.clone();
    let target_id_for_prefs = target_id.clone();
    crate::launcher_action(launcher, move |launcher| {
        launcher.set_remote_target(&target_id_for_prefs, remember)
    })
    .await?;
    let handle = app.clone();
    app.run_on_main_thread(move || {
        if !main_window_is_onboarding(&handle) {
            return;
        }
        remote_ssh::shutdown();
        if let Err(message) = apply_remote_entry(&handle, &target.id, &target.name, entry) {
            show_onboarding_message(&handle, &message);
        }
    })
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn retry(app: AppHandle, shell: State<'_, Shell>) {
    let mut view = shell.view.lock().unwrap();
    if !matches!(view.page, Page::Loading(Status::Error, _)) {
        return;
    }
    let pure_remote = view.home_login.is_none()
        && (view.remote_entry_url.is_some()
            || remote_ssh::has_session()
            || remote_ssh::has_pending_startup());
    if pure_remote {
        drop(view);
        if remote_ssh::has_pending_startup() && !remote_ssh::has_session() {
            start_ssh_startup(&app);
        } else {
            reconnect_remote(&app, true);
        }
        return;
    }
    view.web_content_recovery.reset();
    drop(view);
    if crate::remote_edition::IS_REMOTE_ONLY {
        crate::show_onboarding(&app);
        return;
    }
    crate::begin_web(&app, true);
}

#[tauri::command]
pub(crate) fn open_onboarding(
    app: AppHandle,
    webview: tauri::Webview,
    shell: State<'_, Shell>,
) -> Result<(), String> {
    require_embedded_window(&webview, &shell, EmbeddedPage::Loading)?;
    let auth_target = remote_ssh::pending_auth_target();
    crate::show_onboarding(&app);
    if let Some(target) = auth_target {
        remote_ssh::set_pending_auth_target(&target);
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn host_switch_state(
    webview: tauri::Webview,
    shell: State<'_, Shell>,
) -> Result<HostSwitchStatePayload, String> {
    let current_url = require_active_web_window(&webview, &shell)?;
    let view = shell.view.lock().unwrap();
    let Some(home_login) = view.home_login.as_ref() else {
        return Ok(HostSwitchStatePayload {
            is_remote: true,
            remote_only: true,
            home_name: None,
            home_platform: None,
            home_origin: None,
        });
    };
    let is_remote = !is_same_web_origin(&current_url, home_login);
    let home_origin = home_login.origin().ascii_serialization();
    Ok(HostSwitchStatePayload {
        is_remote,
        remote_only: false,
        home_name: view.home_meta.as_ref().and_then(|meta| meta.name.clone()),
        home_platform: view
            .home_meta
            .as_ref()
            .and_then(|meta| meta.platform.clone()),
        home_origin: (home_origin != "null").then_some(home_origin),
    })
}

#[tauri::command]
pub(crate) fn host_switch_navigate(
    app: AppHandle,
    webview: tauri::Webview,
    shell: State<'_, Shell>,
    url: String,
    home_name: Option<String>,
    home_platform: Option<String>,
) -> Result<(), String> {
    let current_url = require_active_web_window(&webview, &shell)?;
    let (target, registered_origin) = validate_target_url(&url)?;
    let home_login = shell.view.lock().unwrap().home_login.clone();
    let navigate_to = {
        let mut view = shell.view.lock().unwrap();
        if let Some(home_login) = home_login.clone() {
            if is_same_web_origin(&target, &home_login) {
                view.pending_switch = Some(PendingHostSwitch {
                    origin: registered_origin,
                    is_home: true,
                });
                home_login
            } else {
                if is_same_web_origin(&current_url, &home_login) {
                    let next_name = crate::sanitize_home_meta_field(home_name, 120);
                    let next_platform = crate::sanitize_home_meta_field(home_platform, 64);
                    if next_name.is_some() || next_platform.is_some() {
                        let meta = view
                            .home_meta
                            .get_or_insert_with(crate::HomeComputerMeta::default);
                        if next_name.is_some() {
                            meta.name = next_name;
                        }
                        if next_platform.is_some() {
                            meta.platform = next_platform;
                        }
                    }
                }
                view.pending_switch = Some(PendingHostSwitch {
                    origin: registered_origin,
                    is_home: false,
                });
                target
            }
        } else {
            view.pending_switch = Some(PendingHostSwitch {
                origin: registered_origin,
                is_home: false,
            });
            view.remote_entry_url = Some(target.clone());
            view.remote_target_id = None;
            view.remote_target_name = target
                .host_str()
                .map(|host| host.trim_matches(['[', ']']).to_owned());
            view.pending_route = None;
            view.web_content_recovery.clear_tripped();
            target
        }
    };
    shell.sidebar_browser.close_all(&app);
    if host_switch_needs_active_origin_sync(&navigate_to, home_login.as_ref()) {
        let keeps_ssh_tunnel = remote_ssh::session_entry_url()
            .is_some_and(|entry| is_same_web_origin(&entry, &navigate_to));
        if !keeps_ssh_tunnel {
            remote_ssh::shutdown();
        }
        start_remote_navigation(&app, navigate_to);
    } else if !crate::navigate(&app, navigate_to) {
        remote_navigation_failed(&app, None, "Could not switch to the remote computer");
    }
    Ok(())
}

/// Whether a host switch to `target` must install the active-origin document
/// start script before navigating. Pure remote sessions always do; the full
/// build also does when leaving the local home origin for a remote target so
/// the active-origin bridges (notifications, fonts, sidebar browser, drafts)
/// are mounted there too.
pub(crate) fn host_switch_needs_active_origin_sync(target: &Url, home_login: Option<&Url>) -> bool {
    !home_login.is_some_and(|home| is_same_web_origin(target, home))
}

#[tauri::command]
pub(crate) fn host_switch_return_home(
    app: AppHandle,
    webview: tauri::Webview,
    shell: State<'_, Shell>,
) -> Result<(), String> {
    require_active_web_window(&webview, &shell)?;
    if shell.view.lock().unwrap().home_login.is_none() {
        return Err(
            "Use the launch chooser to switch this remote desktop back to local mode".into(),
        );
    }
    let navigate_home = {
        let mut view = shell.view.lock().unwrap();
        if matches!(view.page, Page::Web)
            && let Some(home) = view.home_login.clone()
            && let Ok(home_origin) = normalize_registered_origin(&home)
        {
            view.pending_switch = Some(PendingHostSwitch {
                origin: home_origin,
                is_home: true,
            });
            view.pending_route = None;
            view.web_content_recovery.clear_tripped();
            Some(home)
        } else {
            None
        }
    };
    if let Some(home) = navigate_home {
        crate::navigate(&app, home);
    } else {
        crate::return_to_home(&app);
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn host_switch_open_chooser(
    app: AppHandle,
    webview: tauri::Webview,
    shell: State<'_, Shell>,
) -> Result<(), String> {
    require_active_web_window(&webview, &shell)?;
    crate::show_onboarding(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_secrets() -> SshSecrets {
        SshSecrets::for_tests(crate::remote_ssh_secrets::MemoryStore::new())
    }

    #[test]
    fn pure_remote_ignores_background_local_web_events() {
        let remote = Url::parse("https://remote.example/#token=secret").unwrap();
        assert!(should_ignore_background_web_event(
            &Page::Web,
            None,
            Some(&remote)
        ));
        assert!(!should_ignore_background_web_event(
            &Page::Web,
            Some(&remote),
            Some(&remote)
        ));
        assert!(!should_ignore_background_web_event(
            &Page::Onboarding,
            None,
            Some(&remote)
        ));
    }

    #[test]
    fn full_build_host_switch_to_a_remote_installs_the_active_origin_sync() {
        let home = Url::parse("http://127.0.0.1:4400/?token=secret").unwrap();
        let remote = Url::parse("https://remote.example/#token=secret").unwrap();
        let remote_loopback = Url::parse("http://127.0.0.1:54321/#token=secret").unwrap();
        let home_target = Url::parse("http://127.0.0.1:4400/").unwrap();
        assert!(!host_switch_needs_active_origin_sync(
            &home_target,
            Some(&home)
        ));
        assert!(host_switch_needs_active_origin_sync(&remote, Some(&home)));
        assert!(host_switch_needs_active_origin_sync(
            &remote_loopback,
            Some(&home)
        ));
        assert!(host_switch_needs_active_origin_sync(&remote, None));
    }

    #[test]
    fn existing_live_remote_window_is_reused_without_reloading() {
        let active = Url::parse("https://remote.example/").unwrap();
        let current = Url::parse("https://remote.example/?session=current").unwrap();
        let entry = Url::parse("https://remote.example/#token=secret").unwrap();
        assert_eq!(
            plan_remote_main(
                &Page::Web,
                true,
                Some(&current),
                Some(&active),
                &entry,
                None
            ),
            RemoteMainPlan::KeepCurrent
        );
        match plan_remote_main(
            &Page::Web,
            true,
            Some(&current),
            Some(&active),
            &entry,
            Some("/?session=next"),
        ) {
            RemoteMainPlan::Navigate(url) => {
                assert_eq!(url.query(), Some("session=next"));
                assert_eq!(url.fragment(), Some("token=secret"));
            }
            plan => panic!("expected navigation, got {plan:?}"),
        }
        let next_entry = Url::parse("https://other.example/#token=other").unwrap();
        match plan_remote_main(
            &Page::Web,
            true,
            Some(&current),
            Some(&active),
            &next_entry,
            Some("/?session=next"),
        ) {
            RemoteMainPlan::Navigate(url) => {
                assert_eq!(url.origin().ascii_serialization(), "https://other.example");
                assert_eq!(url.query(), Some("session=next"));
                assert_eq!(url.fragment(), Some("token=other"));
            }
            plan => panic!("expected navigation to next entry origin, got {plan:?}"),
        }
        match plan_remote_main(
            &Page::Onboarding,
            false,
            None,
            Some(&active),
            &entry,
            Some("/?session=next"),
        ) {
            RemoteMainPlan::Navigate(url) => {
                assert_eq!(url.query(), Some("session=next"));
                assert_eq!(url.fragment(), Some("token=secret"));
            }
            plan => panic!("expected navigation, got {plan:?}"),
        }
    }

    #[test]
    fn remote_navigation_timeout_is_guarded_by_sequence_and_pending_switch() {
        let remote = Url::parse("https://remote.example/").unwrap();
        let pending = PendingHostSwitch {
            origin: remote.clone(),
            is_home: false,
        };
        assert!(should_fail_remote_timeout(
            7,
            7,
            &Page::Web,
            None,
            Some(&remote),
            Some(&pending)
        ));
        assert!(!should_fail_remote_timeout(
            7,
            8,
            &Page::Web,
            None,
            Some(&remote),
            Some(&pending)
        ));
        assert!(!should_fail_remote_timeout(
            7,
            7,
            &Page::Web,
            Some(&remote),
            Some(&remote),
            Some(&pending)
        ));
        assert!(!should_fail_remote_timeout(
            7,
            7,
            &Page::Web,
            None,
            Some(&remote),
            None
        ));
    }

    #[test]
    fn committed_error_page_fallback_is_limited_to_the_pure_remote_page() {
        let entry = Url::parse("https://peer.example.com/#token=secret").unwrap();
        let origin = Url::parse("https://peer.example.com/").unwrap();
        let other = Url::parse("https://other.example.com/").unwrap();
        let home = Url::parse("http://127.0.0.1:4400/").unwrap();
        let pending = PendingHostSwitch {
            origin: origin.clone(),
            is_home: false,
        };

        // The pending-switch rules stay unchanged.
        assert!(should_fallback_remote_failure(
            &Page::Web,
            None,
            Some(&entry),
            Some(&pending),
            None,
            Some(&origin),
            false
        ));
        assert!(should_fallback_remote_failure(
            &Page::Web,
            None,
            Some(&entry),
            Some(&pending),
            None,
            None,
            false
        ));
        assert!(!should_fallback_remote_failure(
            &Page::Web,
            None,
            Some(&entry),
            Some(&pending),
            None,
            Some(&other),
            false
        ));

        // A committed error page is only rolled back for the pure remote page.
        assert!(!should_fallback_remote_failure(
            &Page::Web,
            None,
            Some(&entry),
            None,
            Some(&origin),
            Some(&origin),
            false
        ));
        assert!(should_fallback_remote_failure(
            &Page::Web,
            None,
            Some(&entry),
            None,
            Some(&origin),
            Some(&origin),
            true
        ));
        assert!(!should_fallback_remote_failure(
            &Page::Web,
            None,
            Some(&entry),
            None,
            Some(&origin),
            Some(&other),
            true
        ));
        assert!(!should_fallback_remote_failure(
            &Page::Web,
            None,
            Some(&entry),
            None,
            None,
            Some(&origin),
            true
        ));
        assert!(!should_fallback_remote_failure(
            &Page::Loading(Status::Error, None),
            None,
            Some(&entry),
            None,
            Some(&origin),
            Some(&origin),
            true
        ));
        assert!(!should_fallback_remote_failure(
            &Page::Web,
            Some(&home),
            Some(&entry),
            None,
            Some(&origin),
            Some(&origin),
            true
        ));
        assert!(!should_fallback_remote_failure(
            &Page::Web,
            None,
            None,
            None,
            Some(&origin),
            Some(&origin),
            true
        ));
    }

    #[test]
    fn lan_remote_navigation_timeout_hint_names_the_port_without_leaking_tokens() {
        let lan = Url::parse("http://192.168.1.10:4400/?token=secret").unwrap();
        let message = remote_navigation_timeout_message(Some(&lan));
        assert_eq!(
            message,
            "Remote connection timed out. Check that the host firewall allows inbound TCP port 4400 and both devices are on the same network."
        );
        assert!(!message.contains("secret"));
        assert!(message.chars().count() <= 200);
        assert_eq!(sanitize_remote_reason(&message), message);

        let remote = Url::parse("https://host.example.com/").unwrap();
        assert_eq!(
            remote_navigation_timeout_message(Some(&remote)),
            "Remote connection timed out or the host is unreachable"
        );
        assert_eq!(
            remote_navigation_timeout_message(None),
            "Remote connection timed out or the host is unreachable"
        );
    }

    #[test]
    fn pure_remote_recovery_keeps_the_complete_entry_fragment() {
        let remote_origin = Url::parse("https://remote.example/").unwrap();
        let remote_entry =
            Url::parse("https://remote.example/#2.AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA").unwrap();
        let remote_blob =
            Url::parse("blob:https://remote.example/aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee").unwrap();
        assert_eq!(
            crate::main_page_recovery_url(
                &Page::Web,
                None,
                Some(&remote_origin),
                Some(&remote_entry),
                &remote_blob
            ),
            Some(remote_entry.clone())
        );
        assert_eq!(
            crate::main_page_recovery_url(
                &Page::Web,
                None,
                Some(&remote_origin),
                Some(&remote_entry),
                &crate::navigation::embedded(ONBOARDING)
            ),
            Some(remote_entry)
        );
    }

    #[test]
    fn hibernated_remote_activation_replays_after_window_destroy() {
        assert_eq!(
            plan_remote_activation(true, &Page::Hibernated, "saved:abc"),
            RemoteActivationPlan::Wake("saved:abc".into())
        );
        assert_eq!(
            plan_remote_activation(false, &Page::Hibernated, "saved:abc"),
            RemoteActivationPlan::Create
        );
        assert_eq!(
            plan_remote_activation(true, &Page::Web, "saved:abc"),
            RemoteActivationPlan::Apply
        );
    }

    #[test]
    fn startup_resolves_a_remote_target_or_falls_back_to_onboarding() {
        let root = tempfile::tempdir().unwrap();
        let saved = crate::remote_targets::save_remote_target(
            root.path(),
            None,
            None,
            "Studio",
            Some("https://studio.example/#token=secret"),
            None,
            &test_secrets(),
            PasswordUpdate::default(),
        )
        .unwrap();
        let startup = prepare_startup(root.path(), None, Some(&saved.id));
        assert_eq!(startup.target_id.as_deref(), Some(saved.id.as_str()));
        assert_eq!(startup.target_name.as_deref(), Some("Studio"));
        assert_eq!(
            startup.active_origin.as_ref().map(Url::as_str),
            Some("https://studio.example/")
        );
        assert!(startup.initial_message.is_none());

        let missing = prepare_startup(root.path(), None, Some("saved:missing"));
        assert!(missing.entry_url.is_none());
        assert!(missing.active_origin.is_none());
        assert!(missing.initial_message.is_some());
    }

    #[test]
    fn ssh_startup_waits_on_the_loading_page_and_blocks_local_web_events() {
        let root = tempfile::tempdir().unwrap();
        let config = SshTargetConfig {
            host: "gpu.example.com".into(),
            port: Some(2222),
            user: None,
            identity_file: None,
            auth_mode: None,
            remote_data_dir: None,
        };
        let saved = crate::remote_targets::save_remote_target(
            root.path(),
            None,
            Some(RemoteTargetKind::Ssh),
            "GPU",
            None,
            Some(&config),
            &test_secrets(),
            PasswordUpdate::default(),
        )
        .unwrap();
        let startup = prepare_startup(root.path(), None, Some(&saved.id));
        assert_eq!(startup.target_id.as_deref(), Some(saved.id.as_str()));
        assert!(startup.entry_url.is_none());
        assert!(startup.initial_message.is_none());
        assert!(remote_ssh::has_pending_startup());
        assert!(matches!(
            remote_initial_page(),
            Page::Loading(Status::Starting, _)
        ));
        assert!(should_ignore_background_web_event(
            &Page::Loading(Status::Starting, None),
            None,
            None
        ));
        assert!(!should_ignore_background_web_event(
            &Page::Onboarding,
            None,
            None
        ));
        remote_ssh::shutdown();
        assert!(!remote_ssh::has_pending_startup());
        assert!(matches!(remote_initial_page(), Page::Web));
    }
}
