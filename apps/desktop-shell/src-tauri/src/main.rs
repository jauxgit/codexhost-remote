#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    if let Some(code) = codexhost_shell::remote_ssh::run_askpass_entry() {
        return code;
    }
    match codexhost_shell::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("CodexHost: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
