use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;

use tauri::{AppHandle, Manager};
use url::Url;

use crate::{MAIN, Page, PendingHostSwitch, Shell, Status, preview_window, session_window};

const HIDDEN_TIMEOUT: Duration = Duration::from_secs(5 * 60);
const REMOTE_ONLY_HIDDEN_TIMEOUT: Duration = Duration::from_secs(30);

fn hidden_timeout(remote_only: bool) -> Duration {
    if remote_only {
        REMOTE_ONLY_HIDDEN_TIMEOUT
    } else {
        HIDDEN_TIMEOUT
    }
}

/// Whether an in-flight or committed host switch must keep the remote WebView
/// alive. A pure remote session may hibernate once the switch committed.
fn blocks_remote_hibernate(
    home_login: Option<&Url>,
    remote_entry_url: Option<&Url>,
    active_origin: Option<&Url>,
    pending_switch: Option<&PendingHostSwitch>,
) -> bool {
    if crate::remote_mode::is_pure_remote_bootstrap(home_login, remote_entry_url) {
        return pending_switch.is_some();
    }
    active_origin.is_some() || pending_switch.is_some_and(|pending| !pending.is_home)
}

/// Whether hiding the window may arm the hibernate timer for `page`.
fn can_schedule_hibernate(page: &Page, remote_only: bool) -> bool {
    if remote_only {
        matches!(page, Page::Web | Page::Onboarding | Page::Loading(_, _))
    } else {
        page.accepts_web_events()
    }
}

/// Whether an expired hibernate timer may destroy the window for `page`.
fn can_destroy_page(page: &Page, remote_only: bool) -> bool {
    if remote_only {
        matches!(
            page,
            Page::Web | Page::Onboarding | Page::Loading(Status::Error, _)
        )
    } else {
        matches!(page, Page::Web)
    }
}

/// Restore the page that was active before hibernation when destroying the
/// hidden window fails.
fn restore_after_failed_destroy(page: &mut Page, previous_page: Page) {
    *page = previous_page;
}

#[derive(Default)]
pub(super) struct IdleTimer {
    generation: u64,
    // Dropping the sender releases the sleeping worker immediately. The generation
    // also invalidates timeouts already queued on the main thread.
    cancel: Option<Sender<()>>,
}

#[derive(Default)]
struct Blockers {
    visible: bool,
    stopping: bool,
    notifications: bool,
    downloads: bool,
    preview: bool,
    session_window: bool,
    sidebar: bool,
    memory_draft: bool,
    remote: bool,
}

#[derive(Debug, PartialEq)]
enum Action {
    Cancel,
    Retry,
    Destroy,
}

impl IdleTimer {
    pub(super) fn cancel(&mut self) {
        self.generation += 1;
        self.cancel = None;
    }

    fn expire(
        &mut self,
        generation: u64,
        page: &mut Page,
        blockers: Blockers,
        remote_only: bool,
    ) -> Action {
        if generation != self.generation || self.cancel.is_none() {
            return Action::Cancel;
        }
        if blockers.visible || blockers.stopping || !can_schedule_hibernate(page, remote_only) {
            self.cancel();
            return Action::Cancel;
        }
        if !can_destroy_page(page, remote_only)
            || blockers.notifications
            || blockers.downloads
            || blockers.preview
            || blockers.session_window
            || blockers.sidebar
            || blockers.memory_draft
            || blockers.remote
        {
            return Action::Retry;
        }
        self.cancel();
        *page = Page::Hibernated;
        Action::Destroy
    }

    fn arm(&mut self) -> (u64, mpsc::Receiver<()>) {
        self.cancel();
        let (tx, rx) = mpsc::channel();
        self.cancel = Some(tx);
        (self.generation, rx)
    }

    fn schedule(&mut self, app: &AppHandle) {
        let (generation, rx) = self.arm();
        let app = app.clone();
        let timeout = hidden_timeout(crate::remote_edition::IS_REMOTE_ONLY);
        tauri::async_runtime::spawn_blocking(move || {
            if let Err(RecvTimeoutError::Timeout) = rx.recv_timeout(timeout) {
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || expire(&handle, generation));
            }
        });
    }
}

// Only explicit hide starts the clock. Minimized and occluded windows still
// belong to the user's workspace and must not be destroyed.
pub(super) fn visibility_changed(app: &AppHandle, visible: bool) {
    let shell = app.state::<Shell>();
    let mut view = shell.view.lock().unwrap();
    if visible || !can_schedule_hibernate(&view.page, crate::remote_edition::IS_REMOTE_ONLY) {
        view.idle.cancel();
    } else {
        view.idle.schedule(app);
    }
}

pub(super) fn navigation_started(app: &AppHandle) {
    let shell = app.state::<Shell>();
    let mut view = shell.view.lock().unwrap();
    view.memory_draft = false;
    if view.idle.cancel.is_some() {
        view.idle.schedule(app);
    }
}

fn expire(app: &AppHandle, generation: u64) {
    let shell = app.state::<Shell>();
    let Some(window) = app.get_window(MAIN) else {
        return;
    };
    let visible = window.is_visible().unwrap_or(true);
    let preview = preview_window::has_open_preview_windows(app);
    let session = session_window::has_open_session_windows(app);
    let remote_only = crate::remote_edition::IS_REMOTE_ONLY;
    let previous_page = {
        let mut view = shell.view.lock().unwrap();
        let view = &mut *view;
        let blockers = Blockers {
            visible,
            stopping: shell.launcher.is_stopping(),
            notifications: shell.notifications.lock().unwrap().enabled(),
            downloads: shell.downloads.has_active_downloads(),
            preview,
            session_window: session,
            sidebar: shell.sidebar_browser.has_active_tab(),
            memory_draft: view.memory_draft,
            remote: blocks_remote_hibernate(
                view.home_login.as_ref(),
                view.remote_entry_url.as_ref(),
                view.active_origin.as_ref(),
                view.pending_switch.as_ref(),
            ),
        };
        let previous_page = view.page.clone();
        match view
            .idle
            .expire(generation, &mut view.page, blockers, remote_only)
        {
            Action::Cancel => return,
            Action::Retry => return view.idle.schedule(app),
            Action::Destroy => previous_page,
        }
    };
    shell.sidebar_browser.close_all(app);
    #[cfg(target_os = "macos")]
    let (observer, traffic_lights, nav_failure) = (
        shell.occlusion_observer.lock().unwrap().take(),
        shell.traffic_lights_guard.lock().unwrap().take(),
        shell.navigation_failure_guard.lock().unwrap().take(),
    );
    if let Err(error) = window.destroy() {
        eprintln!("CodexHost: could not destroy hidden desktop window: {error}");
        #[cfg(target_os = "macos")]
        {
            *shell.occlusion_observer.lock().unwrap() = observer;
            *shell.traffic_lights_guard.lock().unwrap() = traffic_lights;
            *shell.navigation_failure_guard.lock().unwrap() = nav_failure;
        }
        let mut view = shell.view.lock().unwrap();
        restore_after_failed_destroy(&mut view.page, previous_page);
        view.idle.schedule(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_latest_hidden_web_timeout_can_hibernate() {
        let mut timer = IdleTimer::default();
        let mut page = Page::Web;
        let (old, _) = timer.arm();
        let (current, _) = timer.arm();
        assert_eq!(
            timer.expire(old, &mut page, Blockers::default(), false),
            Action::Cancel
        );
        assert!(matches!(page, Page::Web));
        for blockers in [
            Blockers {
                notifications: true,
                ..Blockers::default()
            },
            Blockers {
                downloads: true,
                ..Blockers::default()
            },
            Blockers {
                preview: true,
                ..Blockers::default()
            },
            Blockers {
                session_window: true,
                ..Blockers::default()
            },
            Blockers {
                sidebar: true,
                ..Blockers::default()
            },
            Blockers {
                memory_draft: true,
                ..Blockers::default()
            },
            Blockers {
                remote: true,
                ..Blockers::default()
            },
        ] {
            assert_eq!(
                timer.expire(current, &mut page, blockers, false),
                Action::Retry
            );
            assert!(matches!(page, Page::Web));
        }
        let mut loading = Page::Loading(Status::Starting, None);
        assert_eq!(
            timer.expire(current, &mut loading, Blockers::default(), false),
            Action::Retry
        );
        assert_eq!(
            timer.expire(current, &mut page, Blockers::default(), false),
            Action::Destroy
        );
        assert!(matches!(page, Page::Hibernated));
        assert!(!page.relaunch_shows_chooser());
        assert!(!page.accepts_web_events());
    }

    #[test]
    fn visible_stopping_and_non_web_windows_are_not_destroyed() {
        for (mut page, blockers) in [
            (
                Page::Web,
                Blockers {
                    visible: true,
                    ..Default::default()
                },
            ),
            (
                Page::Web,
                Blockers {
                    stopping: true,
                    ..Default::default()
                },
            ),
            (Page::Onboarding, Blockers::default()),
            (Page::Dormant, Blockers::default()),
        ] {
            let mut timer = IdleTimer::default();
            let (generation, _) = timer.arm();
            assert_eq!(
                timer.expire(generation, &mut page, blockers, false),
                Action::Cancel
            );
            assert!(!matches!(page, Page::Hibernated));
        }
    }

    #[test]
    fn pure_remote_hibernation_is_only_blocked_by_pending_switches() {
        let entry = Url::parse("http://192.168.1.10:4400/#token=secret").unwrap();
        let origin = Url::parse("http://192.168.1.10:4400/").unwrap();
        let pending = PendingHostSwitch {
            origin: origin.clone(),
            is_home: false,
        };
        assert!(!blocks_remote_hibernate(
            None,
            Some(&entry),
            Some(&origin),
            None
        ));
        assert!(blocks_remote_hibernate(
            None,
            Some(&entry),
            Some(&origin),
            Some(&pending)
        ));
        assert!(!blocks_remote_hibernate(None, Some(&entry), None, None));

        let home = Url::parse("http://127.0.0.1:4400/").unwrap();
        assert!(blocks_remote_hibernate(
            Some(&home),
            Some(&entry),
            Some(&origin),
            None
        ));
        assert!(!blocks_remote_hibernate(
            Some(&home),
            Some(&entry),
            None,
            None
        ));
        let home_pending = PendingHostSwitch {
            origin: home.clone(),
            is_home: true,
        };
        assert!(!blocks_remote_hibernate(
            Some(&home),
            None,
            None,
            Some(&home_pending)
        ));
        assert!(blocks_remote_hibernate(
            Some(&home),
            None,
            None,
            Some(&pending)
        ));
    }

    #[test]
    fn remote_only_uses_a_short_hidden_timeout() {
        assert_eq!(hidden_timeout(true), Duration::from_secs(30));
        assert_eq!(hidden_timeout(false), Duration::from_secs(5 * 60));
        assert_eq!(hidden_timeout(false), HIDDEN_TIMEOUT);
    }

    #[test]
    fn remote_only_can_hibernate_onboarding_and_error_pages() {
        for page in [
            Page::Web,
            Page::Onboarding,
            Page::Loading(Status::Error, Some("Connection timed out".into())),
        ] {
            assert!(can_schedule_hibernate(&page, true), "{page:?}");
            assert!(can_destroy_page(&page, true), "{page:?}");
        }
        for page in [
            Page::Loading(Status::Starting, None),
            Page::Loading(Status::Reconnecting, None),
        ] {
            assert!(can_schedule_hibernate(&page, true), "{page:?}");
            assert!(!can_destroy_page(&page, true), "{page:?}");
        }
        assert!(!can_schedule_hibernate(&Page::Dormant, true));
        assert!(!can_destroy_page(&Page::Dormant, true));

        // The full build keeps its existing hibernate rules.
        assert!(can_schedule_hibernate(&Page::Web, false));
        assert!(can_destroy_page(&Page::Web, false));
        assert!(can_schedule_hibernate(
            &Page::Loading(Status::Error, None),
            false
        ));
        assert!(!can_destroy_page(
            &Page::Loading(Status::Error, None),
            false
        ));
        assert!(!can_schedule_hibernate(&Page::Onboarding, false));
        assert!(!can_destroy_page(&Page::Onboarding, false));
    }

    #[test]
    fn remote_only_timer_destroys_onboarding_and_error_pages_but_retries_connecting() {
        for previous in [
            Page::Onboarding,
            Page::Loading(Status::Error, Some("timeout".into())),
        ] {
            let mut timer = IdleTimer::default();
            let (generation, _) = timer.arm();
            let mut page = previous.clone();
            assert_eq!(
                timer.expire(generation, &mut page, Blockers::default(), true),
                Action::Destroy
            );
            assert_eq!(page, Page::Hibernated);
        }

        let mut timer = IdleTimer::default();
        let (generation, _) = timer.arm();
        let mut starting = Page::Loading(Status::Starting, None);
        assert_eq!(
            timer.expire(generation, &mut starting, Blockers::default(), true),
            Action::Retry
        );
        assert_eq!(starting, Page::Loading(Status::Starting, None));
    }

    #[test]
    fn failed_destroy_restores_the_previous_page() {
        for previous in [
            Page::Web,
            Page::Onboarding,
            Page::Loading(Status::Error, Some("Connection timed out".into())),
        ] {
            let mut page = Page::Hibernated;
            restore_after_failed_destroy(&mut page, previous.clone());
            assert_eq!(page, previous);
        }
    }
}
