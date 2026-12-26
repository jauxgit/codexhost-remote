//! Document-start origin sync scripts for the main WebView.
//!
//! The shell tells each Web document which origin is currently authorized:
//! the local home Web UI through `__codexhostSyncHomeOrigin` and a registered
//! remote origin through `__codexhostSyncActiveOrigin`. Both scripts must be
//! installed before the document starts loading.

use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Manager};
use url::Url;

use crate::navigation::{self, is_same_web_origin};
use crate::{MAIN, Page, Shell, navigate};

pub(crate) fn should_navigate_home_after_sync(
    stopping: bool,
    page: &Page,
    home_login: Option<&Url>,
    remote_active_or_pending: bool,
    target: &Url,
    expected_nav_seq: u64,
    current_nav_seq: u64,
) -> bool {
    !stopping
        && expected_nav_seq == current_nav_seq
        && matches!(page, Page::Web)
        && !remote_active_or_pending
        && home_login.is_some_and(|home| is_same_web_origin(target, home))
}

fn navigate_home_if_still_active(app: &AppHandle, url: Url, expected_nav_seq: u64) {
    let shell = app.state::<Shell>();
    let allowed = {
        let view = shell.view.lock().unwrap();
        should_navigate_home_after_sync(
            shell.launcher.is_stopping(),
            &view.page,
            view.home_login.as_ref(),
            view.active_origin.is_some() || view.has_pending_remote_switch(),
            &url,
            expected_nav_seq,
            view.home_nav_seq,
        )
    };
    if allowed {
        navigate(app, url);
    }
}

/// Installs `script` as a document-start script in the main WebView and runs
/// `then` once the WebView accepted it (or immediately when scheduling fails).
pub(crate) fn install_main_document_start_script(
    app: &AppHandle,
    script: String,
    then: impl FnOnce(&AppHandle) + Send + 'static,
) {
    let Some(webview) = app.get_webview(MAIN) else {
        then(app);
        return;
    };
    let then: Arc<Mutex<Option<Box<dyn FnOnce(&AppHandle) + Send>>>> =
        Arc::new(Mutex::new(Some(Box::new(then))));
    let run = {
        let then = Arc::clone(&then);
        move |app: &AppHandle| {
            if let Some(callback) = then.lock().unwrap().take() {
                callback(app);
            }
        }
    };
    #[cfg(target_os = "macos")]
    {
        match std::ffi::CString::new(script) {
            Ok(script_c) => {
                let app_done = app.clone();
                let run_done = run.clone();
                let scheduled = webview.with_webview(move |platform| {
                    unsafe extern "C" {
                        fn codexhost_sync_home_origin(
                            webview: *mut std::ffi::c_void,
                            home_origin: *const std::ffi::c_char,
                            sync_script: *const std::ffi::c_char,
                        );
                    }
                    unsafe {
                        codexhost_sync_home_origin(
                            platform.inner(),
                            std::ptr::null(),
                            script_c.as_ptr(),
                        );
                    }
                    run_done(&app_done);
                });
                if scheduled.is_err() {
                    run(app);
                }
            }
            Err(_) => run(app),
        }
    }
    #[cfg(target_os = "linux")]
    {
        let app_done = app.clone();
        let run_done = run.clone();
        let scheduled = webview.with_webview(move |platform| {
            crate::linux_file_drop::add_document_start_script(&platform.inner(), &script);
            run_done(&app_done);
        });
        if scheduled.is_err() {
            run(app);
        }
    }
    #[cfg(target_os = "windows")]
    {
        let app_done = app.clone();
        let run_done = run.clone();
        let scheduled = webview.with_webview(move |platform| {
            let app_cb = app_done.clone();
            let run_cb = run_done.clone();
            let added = crate::windows_file_drop::add_document_start_script(
                &platform.controller(),
                &script,
                move || run_cb(&app_cb),
            );
            if added.is_err() {
                run_done(&app_done);
            }
        });
        if scheduled.is_err() {
            run(app);
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = (webview, script);
        run(app);
    }
}

pub(crate) fn sync_webview_home_origin(
    app: &AppHandle,
    login_url: &Url,
    navigate_after: Option<Url>,
) {
    let Some(home_origin) = navigation::origin_string(login_url) else {
        if let Some(url) = navigate_after {
            navigate(app, url);
        }
        return;
    };
    let shell = app.state::<Shell>();
    let nav_seq = navigate_after.as_ref().map(|_| {
        let mut view = shell.view.lock().unwrap();
        view.home_nav_seq = view.home_nav_seq.wrapping_add(1);
        view.home_nav_seq
    });
    if app.get_webview(MAIN).is_none() {
        return;
    }
    let needs_script = {
        let mut view = shell.view.lock().unwrap();
        if view.installed_home_origin.as_deref() == Some(home_origin.as_str()) {
            false
        } else {
            view.installed_home_origin = Some(home_origin.clone());
            true
        }
    };
    if !needs_script {
        if let Some(url) = navigate_after {
            navigate(app, url);
        }
        return;
    }
    let sync_script = navigation::home_origin_sync_script(&shell.home_origin_nonce, &home_origin);
    let pending = navigate_after.zip(nav_seq);
    install_main_document_start_script(app, sync_script, move |app| {
        if let Some((url, seq)) = pending {
            navigate_home_if_still_active(app, url, seq);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_origin_sync_defers_navigation_while_remote_is_active() {
        let home = Url::parse("http://127.0.0.1:4400/?token=secret").unwrap();
        let target = Url::parse("http://127.0.0.1:4400/").unwrap();
        assert!(should_navigate_home_after_sync(
            false,
            &Page::Web,
            Some(&home),
            false,
            &target,
            3,
            3
        ));
        assert!(!should_navigate_home_after_sync(
            false,
            &Page::Web,
            Some(&home),
            true,
            &target,
            3,
            3
        ));
        assert!(!should_navigate_home_after_sync(
            false,
            &Page::Web,
            Some(&home),
            false,
            &target,
            3,
            4
        ));
        assert!(!should_navigate_home_after_sync(
            true,
            &Page::Web,
            Some(&home),
            false,
            &target,
            3,
            3
        ));
    }
}
