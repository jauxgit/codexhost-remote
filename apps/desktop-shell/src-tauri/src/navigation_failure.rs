//! Main-window navigation failure hooks for WebKitGTK (Linux) and WebView2
//! (Windows). macOS installs its own WKWebView observer in `lib.rs`.

use crate::handle_host_switch_navigation_failure;

#[cfg(target_os = "linux")]
pub(crate) fn install_linux(view: &webkit2gtk::WebView, app: crate::AppHandle) {
    use webkit2gtk::WebViewExt;

    // Returning `true` only when the failure was taken over stops WebKitGTK from
    // loading its stock error page over our own remote loading/error page.
    view.connect_load_failed(move |_view, _load_event, failing_uri, error| {
        let Some(reason) = linux_load_failure_reason(error) else {
            return false;
        };
        handle_host_switch_navigation_failure(&app, Some(failing_uri), &reason, false)
    });
}

#[cfg(target_os = "linux")]
fn linux_load_failure_reason(error: &webkit2gtk::glib::Error) -> Option<String> {
    use webkit2gtk::{NetworkError, PluginError, PolicyError};

    // Navigation we cancel ourselves or that WebKit interrupts while another
    // load takes over must not be reported as a failed load.
    if error.matches(NetworkError::Cancelled)
        || error.matches(PolicyError::FrameLoadInterruptedByPolicyChange)
        || error.matches(PluginError::WillHandleLoad)
    {
        return None;
    }
    let message = error.message().trim();
    Some(if message.is_empty() {
        "Navigation failed".to_owned()
    } else {
        message.to_owned()
    })
}

#[cfg(target_os = "windows")]
pub(crate) fn install_windows(
    controller: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
    app: crate::AppHandle,
) -> windows::core::Result<()> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use webview2_com::{
        Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_WEB_ERROR_STATUS, ICoreWebView2NavigationCompletedEventArgs2,
        },
        NavigationCompletedEventHandler, NavigationStartingEventHandler, take_pwstr,
    };
    use windows::core::{BOOL, Interface, PWSTR};

    let webview = unsafe { controller.CoreWebView2()? };
    let pending_uris = Arc::new(Mutex::new(HashMap::<u64, String>::new()));
    let mut token = 0;
    let starting_uris = Arc::clone(&pending_uris);
    unsafe {
        webview.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    // SAFETY: `args` is a live WebView2 event argument; the
                    // returned PWSTR is CoTaskMem-allocated and freed by `take_pwstr`.
                    unsafe {
                        let mut navigation_id = 0_u64;
                        let mut uri = PWSTR::null();
                        if args.NavigationId(&mut navigation_id).is_ok()
                            && args.Uri(&mut uri).is_ok()
                        {
                            let mut uris = starting_uris.lock().unwrap();
                            if uris.len() >= 32 {
                                uris.clear();
                            }
                            uris.insert(navigation_id, take_pwstr(uri));
                        }
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    let mut token = 0;
    unsafe {
        webview.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                // SAFETY: all calls operate on live WebView2 event arguments.
                unsafe {
                    let mut navigation_id = 0_u64;
                    if args.NavigationId(&mut navigation_id).is_err() {
                        return Ok(());
                    }
                    let completed_url = pending_uris.lock().unwrap().remove(&navigation_id);
                    let mut success = BOOL::default();
                    if args.IsSuccess(&mut success).is_err() {
                        return Ok(());
                    }
                    if success.as_bool() {
                        confirm_committed_switch(&app, completed_url.as_deref());
                        return Ok(());
                    }
                    // A non-zero HTTP status means the host answered; HTTP error
                    // pages (for example an invalid-token 401) are not transport
                    // failures and must keep rendering.
                    let mut http_status = 0;
                    if args
                        .cast::<ICoreWebView2NavigationCompletedEventArgs2>()
                        .is_ok_and(|args| args.HttpStatusCode(&mut http_status).is_ok())
                        && http_status > 0
                    {
                        return Ok(());
                    }
                    let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                    if args.WebErrorStatus(&mut status).is_err() {
                        return Ok(());
                    }
                    if let Some(reason) =
                        windows_navigation_failure_reason(status.0, completed_url.as_deref())
                        && handle_host_switch_navigation_failure(
                            &app,
                            completed_url.as_deref(),
                            &reason,
                            true,
                        )
                    {
                        restore_previous_document_after_rollback(&app);
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn confirm_committed_switch(app: &crate::AppHandle, completed_url: Option<&str>) {
    use tauri::Manager;

    let Some(loaded_url) = completed_url.and_then(|raw| url::Url::parse(raw).ok()) else {
        return;
    };
    let Some(shell) = app.try_state::<crate::Shell>() else {
        return;
    };
    shell
        .view
        .lock()
        .unwrap()
        .confirm_committed_switch(&loaded_url);
}

#[cfg(target_os = "windows")]
fn restore_previous_document_after_rollback(app: &crate::AppHandle) {
    use tauri::Manager;

    // WebView2 swaps a failed navigation for its built-in error page, so the
    // `host-switch-failed` event has no live document to reach. Put the window
    // back on the host it came from when a rollback left a live Web page active.
    let Some(shell) = app.try_state::<crate::Shell>() else {
        return;
    };
    let restore = {
        let view = shell.view.lock().unwrap();
        if matches!(view.page, crate::Page::Web) {
            view.active_origin
                .clone()
                .or_else(|| view.home_login.clone())
        } else {
            None
        }
    };
    if let Some(url) = restore {
        let _ = crate::navigate(app, url);
    }
}

/// Maps a `COREWEBVIEW2_WEB_ERROR_STATUS` value (`webview2-com` 0.39) to a
/// user-facing reason. Cancellations and benign statuses return `None` so a
/// superseded navigation does not roll back the pending host switch.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn windows_navigation_failure_reason(
    status: i32,
    failing_url: Option<&str>,
) -> Option<String> {
    match status {
        // COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT
        7 => Some(windows_timeout_reason(failing_url)),
        // CERTIFICATE_COMMON_NAME_IS_INCORRECT, CERTIFICATE_EXPIRED,
        // CLIENT_CERTIFICATE_CONTAINS_ERRORS, CERTIFICATE_REVOKED, CERTIFICATE_IS_INVALID
        1..=5 => Some("The remote host presented an invalid TLS certificate".to_owned()),
        // SERVER_UNREACHABLE, CONNECTION_RESET, DISCONNECTED, CANNOT_CONNECT
        6 | 10 | 11 | 12 => Some("Could not connect to the remote host".to_owned()),
        // ERROR_HTTP_INVALID_SERVER_RESPONSE
        8 => Some("The remote host returned an invalid response".to_owned()),
        // HOST_NAME_NOT_RESOLVED
        13 => Some("Could not resolve the remote host name".to_owned()),
        // REDIRECT_FAILED, UNEXPECTED_ERROR
        15 | 16 => Some("Could not load the remote page".to_owned()),
        // UNKNOWN (includes HTTP error pages), CONNECTION_ABORTED (window.stop()),
        // OPERATION_CANCELED, VALID_*_AUTHENTICATION_REQUIRED
        _ => None,
    }
}

#[cfg(any(target_os = "windows", test))]
fn windows_timeout_reason(failing_url: Option<&str>) -> String {
    failing_url
        .and_then(|url| url::Url::parse(url).ok())
        .and_then(|url| crate::remote_targets::lan_timeout_hint(&url, "Connection timed out."))
        .unwrap_or_else(|| "Connection timed out".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_webview2_network_errors_and_ignores_benign_statuses() {
        let lan = "http://192.168.1.10:4400/?token=secret";
        let lan_reason = windows_navigation_failure_reason(7, Some(lan)).unwrap();
        assert_eq!(
            lan_reason,
            "Connection timed out. Check that the host firewall allows inbound TCP port 4400 and both devices are on the same network."
        );
        assert!(!lan_reason.contains("secret"));
        assert_eq!(
            windows_navigation_failure_reason(7, Some("https://host.example.com/")).as_deref(),
            Some("Connection timed out")
        );
        assert_eq!(
            windows_navigation_failure_reason(7, None).as_deref(),
            Some("Connection timed out")
        );
        assert_eq!(
            windows_navigation_failure_reason(2, None).as_deref(),
            Some("The remote host presented an invalid TLS certificate")
        );
        assert_eq!(
            windows_navigation_failure_reason(6, None).as_deref(),
            Some("Could not connect to the remote host")
        );
        assert_eq!(
            windows_navigation_failure_reason(13, None).as_deref(),
            Some("Could not resolve the remote host name")
        );
        // Unknown/HTTP error pages, aborted loads, cancellations and auth
        // prompts are not catastrophically failed navigations.
        for benign in [0, 9, 14, 17, 18] {
            assert!(windows_navigation_failure_reason(benign, None).is_none());
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn ignores_webkitgtk_cancelled_and_policy_interrupted_loads() {
        use webkit2gtk::glib;
        use webkit2gtk::{NetworkError, PluginError, PolicyError};

        let cancelled = glib::Error::new(NetworkError::Cancelled, "Load cancelled");
        assert!(linux_load_failure_reason(&cancelled).is_none());
        let policy = glib::Error::new(
            PolicyError::FrameLoadInterruptedByPolicyChange,
            "Interrupted by policy change",
        );
        assert!(linux_load_failure_reason(&policy).is_none());
        let plugin = glib::Error::new(PluginError::WillHandleLoad, "Will handle load");
        assert!(linux_load_failure_reason(&plugin).is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn reports_real_webkitgtk_load_failures() {
        use webkit2gtk::NetworkError;
        use webkit2gtk::glib;

        let failed = glib::Error::new(
            NetworkError::Transport,
            "Could not connect: Connection refused",
        );
        assert_eq!(
            linux_load_failure_reason(&failed).as_deref(),
            Some("Could not connect: Connection refused")
        );
        let empty = glib::Error::new(NetworkError::Failed, "  ");
        assert_eq!(
            linux_load_failure_reason(&empty).as_deref(),
            Some("Navigation failed")
        );
    }
}
