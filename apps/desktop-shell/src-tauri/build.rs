fn main() {
    // Compile-time update repository injection (`owner/repo`) for the
    // lightweight `remote-only` self-updater; rebuild when it changes.
    println!("cargo:rerun-if-env-changed=CODEXHOST_REMOTE_UPDATE_REPOSITORY");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/macos_file_drop.m");
        cc::Build::new()
            .file("src/macos_file_drop.m")
            .flag("-fobjc-arc")
            .flag("-Wall")
            .flag("-Wextra")
            .compile("codexhost_file_drop");
        println!("cargo:rustc-link-lib=framework=ImageIO");
        println!("cargo:rustc-link-lib=framework=CoreGraphics");

        println!("cargo:rerun-if-changed=src/macos_notifications.m");
        cc::Build::new()
            .file("src/macos_notifications.m")
            .flag("-fobjc-arc")
            .flag("-Wall")
            .flag("-Wextra")
            .compile("codexhost_macos_notifications");
        println!("cargo:rustc-link-lib=framework=UserNotifications");
        println!("cargo:rustc-link-lib=framework=CoreServices");

        println!("cargo:rerun-if-changed=src/macos_occlusion.m");
        cc::Build::new()
            .file("src/macos_occlusion.m")
            .flag("-fobjc-arc")
            .flag("-Wall")
            .flag("-Wextra")
            .compile("codexhost_macos_occlusion");

        println!("cargo:rerun-if-changed=src/macos_traffic_lights.m");
        cc::Build::new()
            .file("src/macos_traffic_lights.m")
            .flag("-fobjc-arc")
            .flag("-Wall")
            .flag("-Wextra")
            .compile("codexhost_macos_traffic_lights");
        println!("cargo:rustc-link-lib=framework=AppKit");

        println!("cargo:rerun-if-changed=src/macos_navigation_failure.m");
        cc::Build::new()
            .file("src/macos_navigation_failure.m")
            .flag("-fobjc-arc")
            .flag("-Wall")
            .flag("-Wextra")
            .compile("codexhost_macos_navigation_failure");
        println!("cargo:rustc-link-lib=framework=WebKit");
    }
    // Unbundled macOS debug runs (`npm start app`) need an embedded Info.plist
    // so WKWebView exposes `navigator.mediaDevices` for voice input.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos")
        && std::env::var("PROFILE").as_deref() == Ok("debug")
    {
        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
        let plist = std::path::Path::new(&manifest_dir).join("Info.plist");
        println!("cargo:rerun-if-changed={}", plist.display());
        println!("cargo:rustc-link-arg-bin=codexhost-shell=-Wl,-sectcreate");
        println!("cargo:rustc-link-arg-bin=codexhost-shell=-Wl,__TEXT");
        println!("cargo:rustc-link-arg-bin=codexhost-shell=-Wl,__info_plist");
        println!(
            "cargo:rustc-link-arg-bin=codexhost-shell=-Wl,{}",
            plist.display()
        );
    }

    println!("cargo:rerun-if-changed=windows.manifest");
    println!("cargo:rerun-if-changed=tauri.remote.conf.json");

    tauri_build::try_build(
        tauri_build::Attributes::new()
            .windows_attributes(
                tauri_build::WindowsAttributes::new()
                    .app_manifest(include_str!("windows.manifest")),
            )
            .app_manifest(tauri_build::AppManifest::new().commands(&[
                "choose_surface",
                "open_onboarding",
                "list_remote_targets",
                "save_remote_target",
                "delete_remote_target",
                "clear_remote_target_password",
                "test_remote_target",
                "choose_remote_target",
                "check_remote_update",
                "install_remote_update",
                "retry",
                "open_console",
                "get_state",
                "ensure_web_access",
                "open_web_browser",
                "open_logs_dir",
                "window_start_dragging",
                "window_minimize",
                "window_toggle_maximize",
                "window_close",
                "window_open_session",
                "window_allow_foreground",
                "window_set_theme",
                "window_chrome_state",
                "show_page_menu",
                "window_visibility_get",
                "window_zoom_get",
                "window_zoom_step",
                "window_zoom_set",
                "shortcut_recording_set",
                "resolve_host_route_dispatch",
                "host_switch_state",
                "host_switch_navigate",
                "host_switch_return_home",
                "host_switch_open_chooser",
                "startup_diagnostic_report",
                "window_set_memory_draft",
                "notification_take_click",
                "notification_get_state",
                "notification_request_permission",
                "notification_set_enabled",
                "notification_set_mode",
                "notification_set_badge_count",
                "notification_send",
                "notification_open_settings",
                "download_start",
                "download_cancel",
                "download_reveal",
                "codex_desktop_installed",
                "open_codex_desktop",
                "extension_window_drag",
                "extension_window_hit_regions",
                "sidebar_browser_ensure",
                "sidebar_browser_navigate",
                "sidebar_browser_set_bounds",
                "sidebar_browser_nav_action",
                "sidebar_browser_close",
                "list_system_fonts",
            ])),
    )
    .expect("build Tauri desktop shell");
}
