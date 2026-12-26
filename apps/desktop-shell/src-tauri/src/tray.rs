use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use url::Url;

use crate::launcher::{Launcher, Surface};
use crate::readiness::{self, ShellReady, WebReady};
use crate::{Shell, launcher_action, return_to_home, show_main, show_onboarding};

#[derive(Debug, PartialEq, Eq)]
enum TrayWebAction {
    OpenRemote(Url),
    ShowWindow,
    EnsureLocalWeb,
}

fn plan_tray_web_action(
    home_login: Option<&Url>,
    remote_entry_url: Option<&Url>,
    ssh_active_or_pending: bool,
    ssh_live_url: Option<&Url>,
) -> TrayWebAction {
    if home_login.is_some() {
        return TrayWebAction::EnsureLocalWeb;
    }
    if ssh_active_or_pending {
        return match ssh_live_url {
            Some(url) => TrayWebAction::OpenRemote(url.clone()),
            None => TrayWebAction::ShowWindow,
        };
    }
    if let Some(url) = remote_entry_url {
        return TrayWebAction::OpenRemote(url.clone());
    }
    TrayWebAction::EnsureLocalWeb
}

fn run_action(
    app: &AppHandle,
    action: impl FnOnce(&Launcher) -> Result<(), String> + Send + 'static,
) {
    let launcher = app.state::<Shell>().launcher.clone();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(message) = launcher_action(launcher.clone(), action).await
            && !launcher.is_stopping()
        {
            app.dialog()
                .message(message)
                .title("CodexHost")
                .kind(MessageDialogKind::Error)
                .show(|_| {});
        }
    });
}

pub(crate) fn update(app: &AppHandle) {
    let shell = app.state::<Shell>();
    if shell.launcher.is_stopping() {
        return;
    }
    let prompt = if shell.locale.starts_with("zh") {
        "检查并安装可用的 CodexHost 更新？"
    } else {
        "Check for and install available CodexHost updates?"
    };
    let launcher = shell.launcher.clone();
    let app = app.clone();
    app.dialog()
        .message(prompt)
        .title("CodexHost")
        .buttons(MessageDialogButtons::OkCancel)
        .show(move |confirmed| {
            if confirmed {
                tauri::async_runtime::spawn(async move {
                    let (message, kind) = match launcher_action(launcher, Launcher::update).await {
                        Ok(message) if message.is_empty() => return,
                        Ok(message) => (message, MessageDialogKind::Info),
                        Err(message) => (message, MessageDialogKind::Error),
                    };
                    app.dialog()
                        .message(message)
                        .title("CodexHost")
                        .kind(kind)
                        .show(|_| {});
                });
            }
        });
}

pub(crate) fn quit(app: &AppHandle) {
    if crate::remote_edition::IS_REMOTE_ONLY {
        crate::remote_edition::quit_app(app);
        return;
    }
    let shell = app.state::<Shell>();
    let launcher = shell.launcher.clone();
    let pure_remote = {
        let view = shell.view.lock().unwrap();
        view.home_login.is_none() && view.remote_entry_url.is_some()
    };
    if !launcher.begin_stop() {
        return;
    }
    crate::remote_ssh::shutdown();
    // `stop` can terminate a registered shell. Unpublish before invoking it
    // so it can shut the other processes down and return its result here.
    app.state::<ShellReady>().remove_if_owned();
    if pure_remote && WebReady::read_live_optional(&launcher.data_dir).is_none() {
        app.exit(0);
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        match launcher_action(launcher, |launcher| launcher.run(&["stop"])).await {
            Ok(()) => app.exit(0),
            Err(_) if pure_remote => app.exit(0),
            Err(message) => {
                let exit = app.clone();
                app.dialog()
                    .message(message)
                    .title("CodexHost")
                    .kind(MessageDialogKind::Error)
                    .show(move |_| exit.exit(1));
            }
        }
    });
}

pub(crate) fn install(app: &AppHandle, locale: &str) -> tauri::Result<()> {
    if crate::remote_edition::IS_REMOTE_ONLY {
        return crate::remote_edition::install_tray(app, locale);
    }
    let label = |zh, en| if locale.starts_with("zh") { zh } else { en };
    let item = |id, text| MenuItem::with_id(app, id, text, true, None::<&str>);
    let show = item(
        "show",
        label("打开 CodexHost 窗口", "Open CodexHost Window"),
    )?;
    let return_home = item("return-home", label("返回本机", "Return to This Computer"))?;
    let official = item(
        "official",
        label("打开官方 Codex Desktop", "Open Official Codex Desktop"),
    )?;
    let web = item("web", label("打开 Web 端", "Open Web"))?;
    let onboarding = item("onboarding", label("打开启动引导页", "Open Launch Chooser"))?;
    let connect = item("connect", label("手机与远程连接", "Phone & Remote Access"))?;
    let native_default = item("native-default", label("自有桌面窗口", "CodexHost Window"))?;
    let official_default = item(
        "official-default",
        label("官方 Codex Desktop", "Official Codex Desktop"),
    )?;
    let ask_default = item("ask-default", label("每次启动时询问", "Ask Every Time"))?;
    let preferences = Submenu::with_items(
        app,
        label("默认启动方式", "Default Launch Surface"),
        true,
        &[&native_default, &official_default, &ask_default],
    )?;
    let console = item("console", label("诊断与日志", "Diagnostics & Logs"))?;
    let update_item = item("update", label("检查更新", "Check for Updates"))?;
    let quit_item = item(
        "quit",
        label("完全退出 CodexHost", "Quit CodexHost & Stop Services"),
    )?;
    let first_separator = PredefinedMenuItem::separator(app)?;
    let second_separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &show,
            &return_home,
            &official,
            &web,
            &first_separator,
            &onboarding,
            &connect,
            &preferences,
            &second_separator,
            &console,
            &update_item,
            &quit_item,
        ],
    )?;
    TrayIconBuilder::with_id("codexhost")
        .icon(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
        .tooltip("CodexHost")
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
            "return-home" => return_to_home(app),
            "official" => run_action(app, Launcher::open_codex),
            "web" => {
                let action = {
                    let shell = app.state::<Shell>();
                    let view = shell.view.lock().unwrap();
                    let ssh_active_or_pending = crate::remote_ssh::is_active_or_pending();
                    let ssh_live_url = if ssh_active_or_pending {
                        crate::remote_ssh::session_entry_url()
                    } else {
                        None
                    };
                    plan_tray_web_action(
                        view.home_login.as_ref(),
                        view.remote_entry_url.as_ref(),
                        ssh_active_or_pending,
                        ssh_live_url.as_ref(),
                    )
                };
                match action {
                    TrayWebAction::OpenRemote(url) => {
                        drop(tauri::async_runtime::spawn_blocking(move || {
                            let _ = codexhost_platform::open_external_url(url.as_str());
                        }));
                    }
                    TrayWebAction::ShowWindow => show_main(app, None),
                    TrayWebAction::EnsureLocalWeb => {
                        run_action(app, |launcher| {
                            let ready = readiness::ensure_web_ready(launcher)?;
                            codexhost_platform::open_external_url(ready.login_url.as_str()).map_err(
                                |error| format!("Could not open the system browser: {error}"),
                            )
                        });
                    }
                }
            }
            "onboarding" => show_onboarding(app),
            "connect" => show_main(app, Some("/#connect-devices")),
            "native-default" => run_action(app, |launcher| {
                launcher.set_surface(Surface::NativeShell, true)
            }),
            "official-default" => run_action(app, |launcher| {
                launcher.set_surface(Surface::CodexDesktop, true)
            }),
            "ask-default" => run_action(app, |launcher| {
                launcher.set_surface(Surface::NativeShell, false)
            }),
            "console" => run_action(app, |launcher| launcher.run(&["console"])),
            "update" => update(app),
            "quit" => quit(app),
            _ => (),
        })
        .build(app)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pure_remote_tray_web_opens_the_registered_remote_target() {
        let remote = Url::parse("https://remote.example/#token=secret").unwrap();
        assert_eq!(
            plan_tray_web_action(None, Some(&remote), false, None),
            TrayWebAction::OpenRemote(remote.clone())
        );
        assert_eq!(
            plan_tray_web_action(Some(&remote), Some(&remote), false, None),
            TrayWebAction::EnsureLocalWeb
        );
        assert_eq!(
            plan_tray_web_action(None, None, false, None),
            TrayWebAction::EnsureLocalWeb
        );
    }

    #[test]
    fn pure_remote_ssh_tray_web_never_starts_the_local_web_service() {
        let stale = Url::parse("http://127.0.0.1:41001/#token=old").unwrap();
        let live = Url::parse("http://127.0.0.1:41002/#token=live").unwrap();
        assert_eq!(
            plan_tray_web_action(None, None, true, None),
            TrayWebAction::ShowWindow
        );
        assert_eq!(
            plan_tray_web_action(None, Some(&stale), true, None),
            TrayWebAction::ShowWindow
        );
        assert_eq!(
            plan_tray_web_action(None, Some(&stale), true, Some(&live)),
            TrayWebAction::OpenRemote(live)
        );
        assert_eq!(
            plan_tray_web_action(Some(&stale), None, true, None),
            TrayWebAction::EnsureLocalWeb
        );
    }
}
