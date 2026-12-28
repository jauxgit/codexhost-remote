//! SSH startup, reconnect and connection orchestration for the pure-remote desktop shell.

use tauri::{AppHandle, Manager, State};

use crate::navigation::LOADING;
use crate::remote_mode::{
    apply_remote_entry, main_window_is_onboarding, sanitize_remote_reason, show_onboarding_message,
};
use crate::remote_ssh::{
    self, SshConnection, SshFailure, SshFailureKind, SshStartupRequest, SshTargetConfig,
};
use crate::remote_ssh_secrets;
use crate::{Activation, MAIN, Page, Shell, Status};

pub(crate) async fn choose_ssh_target(
    app: AppHandle,
    shell: State<'_, Shell>,
    target_id: String,
    target_name: String,
    config: SshTargetConfig,
    password: Option<String>,
    remember: bool,
    save_password: bool,
) -> Result<(), String> {
    let supplied = password.filter(|value| !value.is_empty());
    let data_dir = shell.launcher.data_dir.clone();
    let generation = remote_ssh::begin_connect(&target_id);
    let connect_target_id = target_id.clone();
    let connect_data_dir = data_dir.clone();
    let connect_password = supplied.clone();
    let joined = tauri::async_runtime::spawn_blocking(move || {
        let secrets = remote_ssh_secrets::system();
        let attempt = remote_ssh_secrets::attempt_password(
            &secrets,
            &connect_data_dir,
            &connect_target_id,
            connect_password.as_deref(),
        );
        remote_ssh::connect(&config, attempt.as_deref())
    })
    .await;
    let connected = match joined {
        Ok(outcome) => outcome,
        Err(error) => {
            remote_ssh::finish_connect(generation);
            return Err(format!("SSH connection task failed: {error}"));
        }
    };
    let connection = match connected {
        Ok(connection) => connection,
        Err(failure) => {
            remote_ssh::finish_connect(generation);
            return Err(failure.required_error());
        }
    };
    if save_password && let Some(password) = supplied.as_deref() {
        let save_target_id = target_id.clone();
        let save_data_dir = data_dir.clone();
        let password = password.to_owned();
        let saved = tauri::async_runtime::spawn_blocking(move || {
            let secrets = remote_ssh_secrets::system();
            remote_ssh_secrets::save_password(&secrets, &save_data_dir, &save_target_id, &password)
        })
        .await;
        match saved {
            Ok(Ok(())) => {}
            Ok(Err(message)) => {
                drop(connection);
                remote_ssh::finish_connect(generation);
                return Err(message);
            }
            Err(error) => {
                drop(connection);
                remote_ssh::finish_connect(generation);
                return Err(format!("SSH password save task failed: {error}"));
            }
        }
    }
    let launcher = shell.launcher.clone();
    let target_id_for_prefs = target_id.clone();
    let saved = crate::launcher_action(launcher, move |launcher| {
        launcher.set_remote_target(&target_id_for_prefs, remember)
    })
    .await;
    if let Err(message) = saved {
        remote_ssh::finish_connect(generation);
        return Err(message);
    }
    let handle = app.clone();
    if app
        .run_on_main_thread(move || {
            if !remote_ssh::connect_is_current(generation, &target_id)
                || !main_window_is_onboarding(&handle)
            {
                drop(connection);
                remote_ssh::finish_connect(generation);
                return;
            }
            if let Err(message) = finish_ssh_connect(&handle, &target_id, &target_name, connection)
            {
                show_onboarding_message(&handle, &message);
            }
            remote_ssh::finish_connect(generation);
        })
        .is_err()
    {
        remote_ssh::finish_connect(generation);
        return Err("Could not deliver the SSH connection result".into());
    }
    Ok(())
}

fn finish_ssh_connect(
    app: &AppHandle,
    target_id: &str,
    target_name: &str,
    connection: SshConnection,
) -> Result<(), String> {
    let entry = remote_ssh::install_session(target_id, target_name, connection)?;
    apply_remote_entry(app, target_id, target_name, entry)
}

/// Connect a pending SSH startup request in the background, then load the tunnel URL.
pub(crate) fn start_ssh_startup(app: &AppHandle) {
    let Some(request) = remote_ssh::pending_startup() else {
        return;
    };
    if remote_ssh::is_connecting(&request.target_id) {
        crate::set_visible(app, true);
        return;
    }
    if remote_ssh::session_reconnect_info().is_some_and(|info| info.target_id != request.target_id)
    {
        remote_ssh::stop_session();
    }
    let data_dir = {
        let shell = app.state::<Shell>();
        let mut view = shell.view.lock().unwrap();
        view.page = Page::Loading(Status::Starting, None);
        view.initial_message = None;
        shell.launcher.data_dir.clone()
    };
    crate::navigate_loading(app, Status::Starting);
    let generation = remote_ssh::begin_connect(&request.target_id);
    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let config = request.config.clone();
        let target_id = request.target_id.clone();
        let connected = tauri::async_runtime::spawn_blocking(move || {
            let secrets = remote_ssh_secrets::system();
            let password = remote_ssh_secrets::saved_password(&secrets, &data_dir, &target_id);
            remote_ssh::connect(&config, password.as_deref())
        })
        .await;
        let outcome = ssh_task_outcome(connected, "SSH connection task failed");
        let handle = app_handle.clone();
        let _ = app_handle.run_on_main_thread(move || {
            finish_ssh_startup(&handle, request, generation, outcome);
        });
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SshReconnectWindowPlan {
    Wake,
    Create,
    Reuse,
}

fn plan_ssh_reconnect_window(has_window: bool, page: &Page) -> SshReconnectWindowPlan {
    if matches!(page, Page::Hibernated) {
        if has_window {
            SshReconnectWindowPlan::Wake
        } else {
            SshReconnectWindowPlan::Create
        }
    } else if has_window {
        SshReconnectWindowPlan::Reuse
    } else {
        SshReconnectWindowPlan::Create
    }
}

pub(crate) fn schedule_ssh_reconnect(
    app: &AppHandle,
    reset_recovery: bool,
    route: Option<&str>,
) -> bool {
    let Some(info) = remote_ssh::session_reconnect_info() else {
        return false;
    };
    let has_window = app.get_window(MAIN).is_some();
    let plan = {
        let shell = app.state::<Shell>();
        let view = shell.view.lock().unwrap();
        plan_ssh_reconnect_window(has_window, &view.page)
    };
    if plan == SshReconnectWindowPlan::Wake {
        let shell = app.state::<Shell>();
        let mut view = shell.view.lock().unwrap();
        if let Some(route) = route {
            view.pending_route = Some(route.to_owned());
        }
        view.wake_after_destroy = Some(Activation::Show);
        return true;
    }
    if remote_ssh::is_connecting(&info.target_id) {
        if let Some(route) = route {
            let shell = app.state::<Shell>();
            shell.view.lock().unwrap().pending_route = Some(route.to_owned());
        }
        ensure_reconnect_window(app, plan);
        return true;
    }
    let previous_page = {
        let shell = app.state::<Shell>();
        let mut view = shell.view.lock().unwrap();
        let previous_page = view.page.clone();
        view.page = Page::Loading(Status::Starting, None);
        view.active_origin = None;
        view.pending_switch = None;
        if let Some(route) = route {
            view.pending_route = Some(route.to_owned());
        }
        view.initial_message = None;
        if reset_recovery {
            view.web_content_recovery.reset();
        }
        previous_page
    };
    if plan == SshReconnectWindowPlan::Create
        && let Err(error) = crate::create_main_window(app, LOADING)
    {
        eprintln!("CodexHost: could not create the remote desktop window: {error}");
        app.state::<Shell>().view.lock().unwrap().page = previous_page;
        return true;
    }
    let shell = app.state::<Shell>();
    shell.sidebar_browser.close_all(app);
    crate::navigate_loading(app, Status::Starting);
    let generation = remote_ssh::begin_connect(&info.target_id);
    let data_dir = shell.launcher.data_dir.clone();
    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let config = info.config.clone();
        let target_id = info.target_id.clone();
        let connected = tauri::async_runtime::spawn_blocking(move || {
            let secrets = remote_ssh_secrets::system();
            let password = remote_ssh_secrets::saved_password(&secrets, &data_dir, &target_id);
            remote_ssh::connect(&config, password.as_deref())
        })
        .await;
        let outcome = ssh_task_outcome(connected, "SSH reconnect task failed");
        let handle = app_handle.clone();
        let _ = app_handle.run_on_main_thread(move || {
            let request = SshStartupRequest {
                target_id: info.target_id,
                target_name: info.target_name,
                config: info.config,
            };
            finish_ssh_startup(&handle, request, generation, outcome);
        });
    });
    crate::set_visible(app, true);
    true
}

fn ensure_reconnect_window(app: &AppHandle, plan: SshReconnectWindowPlan) {
    if plan == SshReconnectWindowPlan::Create
        && let Err(error) = crate::create_main_window(app, LOADING)
    {
        eprintln!("CodexHost: could not create the remote desktop window: {error}");
    }
    crate::set_visible(app, true);
}

fn ssh_task_outcome(
    joined: Result<Result<SshConnection, SshFailure>, impl std::fmt::Display>,
    failure: &str,
) -> Result<SshConnection, SshFailure> {
    match joined {
        Ok(outcome) => outcome,
        Err(error) => Err(SshFailure::new(
            SshFailureKind::Failed,
            format!("{failure}: {error}"),
        )),
    }
}

fn finish_ssh_startup(
    app: &AppHandle,
    request: remote_ssh::SshStartupRequest,
    generation: u64,
    outcome: Result<SshConnection, SshFailure>,
) {
    let shell = app.state::<Shell>();
    let loading = {
        let view = shell.view.lock().unwrap();
        view.home_login.is_none() && matches!(view.page, Page::Loading(_, _))
    };
    if shell.launcher.is_stopping()
        || !loading
        || !remote_ssh::connect_is_current(generation, &request.target_id)
    {
        drop(outcome);
        remote_ssh::finish_connect(generation);
        return;
    }
    match outcome {
        Ok(connection) => {
            if let Err(message) =
                finish_ssh_connect(app, &request.target_id, &request.target_name, connection)
            {
                fail_ssh_loading(app, &sanitize_remote_reason(&message));
            }
        }
        Err(failure) => {
            if failure.kind == SshFailureKind::AuthRequired {
                remote_ssh::set_pending_auth_target(&request.target_id);
            }
            fail_ssh_loading(app, &sanitize_remote_reason(&failure.required_error()));
        }
    }
    remote_ssh::finish_connect(generation);
}

fn fail_ssh_loading(app: &AppHandle, message: &str) {
    {
        let shell = app.state::<Shell>();
        let mut view = shell.view.lock().unwrap();
        view.page = Page::Loading(Status::Error, Some(message.to_owned()));
        view.active_origin = None;
        view.pending_switch = None;
    }
    crate::navigate_loading(app, Status::Error);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_ssh_reconnect_windows_for_hibernated_and_live_pages() {
        assert_eq!(
            plan_ssh_reconnect_window(true, &Page::Hibernated),
            SshReconnectWindowPlan::Wake
        );
        assert_eq!(
            plan_ssh_reconnect_window(false, &Page::Hibernated),
            SshReconnectWindowPlan::Create
        );
        assert_eq!(
            plan_ssh_reconnect_window(true, &Page::Web),
            SshReconnectWindowPlan::Reuse
        );
        assert_eq!(
            plan_ssh_reconnect_window(false, &Page::Web),
            SshReconnectWindowPlan::Create
        );
        assert_eq!(
            plan_ssh_reconnect_window(true, &Page::Loading(Status::Error, None)),
            SshReconnectWindowPlan::Reuse
        );
    }
}
