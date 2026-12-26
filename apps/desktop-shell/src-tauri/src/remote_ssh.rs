//! Native OpenSSH tunnel support for the pure-remote desktop bootstrap mode.
//!
//! The desktop shell connects to a stock remote `codexhost` host through the system `ssh`
//! client: run `codexhost web ssh-handshake --json` over SSH, then keep a loopback `-L` tunnel
//! and load `http://127.0.0.1:<localPort>/#token=…`. No local Host / `codexhost web` / Node
//! process is started, and SSH passwords never leave process memory.

use std::env;
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use url::Url;

use crate::remote_ssh_askpass::AskpassSession;
pub use crate::remote_ssh_askpass::run_askpass_entry;
use crate::remote_ssh_command::build_remote_handshake_command;
use crate::remote_targets::{encode_uri_component, redact_sensitive_text};

pub(crate) const SSH_AUTH_REQUIRED_PREFIX: &str = "[SSH_AUTH_REQUIRED]";
const HANDSHAKE_MARKER: &str = "__CODEXHOST_SSH_HANDSHAKE__=";
const SSH_MISSING_MARKER: &str = "__CODEXHOST_SSH_MISSING__";
const SSH_NODE_UNSUPPORTED_MARKER: &str = "__CODEXHOST_SSH_NODE_UNSUPPORTED__=";
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(30);
const TUNNEL_READY_TIMEOUT: Duration = Duration::from_secs(20);
const TUNNEL_PORT_ATTEMPTS: usize = 3;
const POLL_INTERVAL: Duration = Duration::from_millis(40);
const PROBE_TIMEOUT: Duration = Duration::from_millis(250);
const MAX_CAPTURED_OUTPUT_BYTES: usize = 256 * 1024;
const MAX_TUNNEL_STDERR_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SshAuthMode {
    #[default]
    Auto,
    Key,
    Password,
}

/// Persisted SSH target description. It never carries a password or key material.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SshTargetConfig {
    pub(crate) host: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) port: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) user: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) identity_file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) auth_mode: Option<SshAuthMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) remote_data_dir: Option<String>,
}

/// Validate SSH connection parameters to prevent OpenSSH option or shell injection.
pub(crate) fn validate_ssh_target(config: &SshTargetConfig) -> Result<SshTargetConfig, String> {
    let host = config.host.trim();
    if host.is_empty()
        || host.chars().count() > 255
        || host.starts_with('-')
        || host.chars().any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return Err("Invalid SSH host".into());
    }
    let user = match config.user.as_deref().map(str::trim) {
        Some(user) if !user.is_empty() => {
            if user.chars().count() > 128
                || user.starts_with('-')
                || user
                    .chars()
                    .any(|ch| ch.is_control() || ch.is_whitespace() || ch == '@')
            {
                return Err("Invalid SSH username".into());
            }
            Some(user.to_owned())
        }
        _ => None,
    };
    if config.port == Some(0) {
        return Err("Invalid SSH port".into());
    }
    let identity_file = normalise_ssh_path(config.identity_file.as_deref(), true)?;
    let remote_data_dir = normalise_ssh_path(config.remote_data_dir.as_deref(), false)?;
    Ok(SshTargetConfig {
        host: host.to_owned(),
        port: config.port,
        user,
        identity_file,
        auth_mode: config.auth_mode,
        remote_data_dir,
    })
}

fn normalise_ssh_path(
    raw: Option<&str>,
    reject_leading_dash: bool,
) -> Result<Option<String>, String> {
    let Some(value) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    if value.chars().count() > 1024
        || (reject_leading_dash && value.starts_with('-'))
        || value.chars().any(char::is_control)
    {
        return Err(if reject_leading_dash {
            "Invalid SSH identity file path".into()
        } else {
            "Invalid remote data directory".into()
        });
    }
    Ok(Some(value.to_owned()))
}

fn expand_home_path(raw: &str) -> PathBuf {
    let home = if cfg!(windows) {
        env::var_os("USERPROFILE").or_else(|| env::var_os("HOME"))
    } else {
        env::var_os("HOME")
    };
    if raw == "~" {
        return home
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(raw));
    }
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\"))
        && let Some(home) = home
    {
        return PathBuf::from(home).join(rest);
    }
    PathBuf::from(raw)
}

fn ssh_destination(config: &SshTargetConfig) -> String {
    match config.user.as_deref() {
        Some(user) => format!("{user}@{}", config.host),
        None => config.host.clone(),
    }
}

fn push_option(args: &mut Vec<String>, option: &str) {
    args.push("-o".to_owned());
    args.push(option.to_owned());
}

fn ssh_base_args(
    config: &SshTargetConfig,
    interactive: bool,
    clear_all_forwardings: bool,
) -> Vec<String> {
    let mut args = Vec::new();
    for option in [
        "ConnectTimeout=15",
        "StrictHostKeyChecking=accept-new",
        "ControlMaster=no",
        "ControlPath=none",
        "ControlPersist=no",
        "ForwardAgent=no",
        "ForwardX11=no",
        "PermitLocalCommand=no",
        "GatewayPorts=no",
    ] {
        push_option(&mut args, option);
    }
    push_option(
        &mut args,
        if clear_all_forwardings {
            "ClearAllForwardings=yes"
        } else {
            "ClearAllForwardings=no"
        },
    );
    if interactive {
        push_option(&mut args, "NumberOfPasswordPrompts=1");
    } else {
        push_option(&mut args, "BatchMode=yes");
    }
    match config.auth_mode.unwrap_or_default() {
        SshAuthMode::Auto => {}
        SshAuthMode::Key => {
            push_option(&mut args, "PubkeyAuthentication=yes");
            push_option(&mut args, "PasswordAuthentication=no");
            push_option(&mut args, "KbdInteractiveAuthentication=no");
        }
        SshAuthMode::Password => {
            push_option(&mut args, "PubkeyAuthentication=no");
            push_option(
                &mut args,
                "PreferredAuthentications=keyboard-interactive,password",
            );
        }
    }
    if let Some(port) = config.port {
        args.push("-p".to_owned());
        args.push(port.to_string());
    }
    if let Some(identity_file) = config.identity_file.as_deref() {
        args.push("-i".to_owned());
        args.push(
            expand_home_path(identity_file)
                .to_string_lossy()
                .into_owned(),
        );
        push_option(&mut args, "IdentitiesOnly=yes");
    }
    args
}

fn hide_console_window(command: &mut Command) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = command;
}

fn ssh_command(args: &[String], askpass: Option<&AskpassSession>) -> Command {
    let mut command = Command::new("ssh");
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    apply_askpass_env(&mut command, askpass);
    hide_console_window(&mut command);
    command
}

fn apply_askpass_env(command: &mut Command, askpass: Option<&AskpassSession>) {
    let Some(session) = askpass else {
        return;
    };
    for (key, value) in session.environment() {
        command.env(key, value);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SshFailureKind {
    AuthRequired,
    CodexhostMissing,
    CodexhostOutdated,
    Unreachable,
    Timeout,
    SshMissing,
    PortConflict,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SshFailure {
    pub(crate) kind: SshFailureKind,
    pub(crate) message: String,
}

impl SshFailure {
    pub(crate) fn new(kind: SshFailureKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: redact_sensitive_text(&message.into()),
        }
    }

    /// Text handed back to the onboarding page; authentication failures keep a machine prefix.
    pub(crate) fn required_error(&self) -> String {
        if self.kind == SshFailureKind::AuthRequired {
            format!("{SSH_AUTH_REQUIRED_PREFIX} {}", self.message)
        } else {
            self.message.clone()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SshHandshakePayload {
    pub(crate) port: u16,
    pub(crate) token: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) node_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) data_dir: Option<String>,
}

pub(crate) fn parse_handshake_output(stdout: &str) -> Option<SshHandshakePayload> {
    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        let Some(index) = line.find(HANDSHAKE_MARKER) else {
            continue;
        };
        let json = line[index + HANDSHAKE_MARKER.len()..].trim();
        let Ok(payload) = serde_json::from_str::<SshHandshakePayload>(json) else {
            continue;
        };
        if payload.port >= 1 && !payload.token.is_empty() && payload.token.chars().count() <= 2048 {
            return Some(payload);
        }
    }
    None
}

fn marker_value(stdout: &str, marker: &str) -> Option<String> {
    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        let Some(index) = line.find(marker) else {
            continue;
        };
        let value = line[index + marker.len()..].trim();
        if !value.is_empty() {
            return Some(value.chars().take(128).collect());
        }
    }
    None
}

fn first_sanitized_line(text: &str, fallback: &str) -> String {
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("debug") || lower.starts_with("openssh_") {
            continue;
        }
        if lower.contains("password") || lower.contains("passphrase") || lower.contains("bearer ") {
            continue;
        }
        return redact_sensitive_text(line).chars().take(240).collect();
    }
    fallback.to_owned()
}

const AUTH_FAILURE_NEEDLES: [&str; 6] = [
    "permission denied",
    "authentication failed",
    "too many authentication failures",
    "no more authentication methods",
    "host key verification failed",
    "connection closed by authenticating user",
];

const UNREACHABLE_NEEDLES: [&str; 5] = [
    "connection refused",
    "could not resolve hostname",
    "operation timed out",
    "connection timed out",
    "no route to host",
];

fn classify_exec_failure(captured: &CapturedCommand) -> SshFailure {
    if let Some(kind) = captured.spawn_error {
        if kind == std::io::ErrorKind::NotFound {
            return SshFailure::new(
                SshFailureKind::SshMissing,
                "OpenSSH client (`ssh`) was not found on this machine",
            );
        }
        let message = captured.spawn_message.clone().unwrap_or_default();
        return SshFailure::new(
            SshFailureKind::Failed,
            first_sanitized_line(&message, "Could not start the OpenSSH client"),
        );
    }
    if captured.timed_out {
        return SshFailure::new(SshFailureKind::Timeout, "SSH connection timed out");
    }
    let stdout = captured.stdout.as_str();
    let stderr = captured.stderr.as_str();
    let exit_code = captured.status.and_then(|status| status.code());
    if stdout.contains(SSH_MISSING_MARKER) || exit_code == Some(127) {
        return SshFailure::new(
            SshFailureKind::CodexhostMissing,
            "codexhost is not installed on the remote host",
        );
    }
    if let Some(version) = marker_value(stdout, SSH_NODE_UNSUPPORTED_MARKER) {
        return SshFailure::new(
            SshFailureKind::Failed,
            format!(
                "Remote Node.js {version} is not supported; @codexhost/cli requires Node.js 22.19.0 or later, except 23.x."
            ),
        );
    }
    let combined = format!("{stdout}\n{stderr}").to_ascii_lowercase();
    if combined.contains("missing optional platform package")
        || combined.contains("cannot read platform package metadata")
        || combined.contains("platform package version mismatch")
        || combined.contains("missing launcher:")
        || combined.contains("unrecognized subcommand")
        || (combined.contains("usage:")
            && combined.contains("codexhost")
            && combined.contains("ssh-handshake"))
    {
        return SshFailure::new(
            SshFailureKind::CodexhostOutdated,
            "Remote codexhost version does not support SSH handshake; please upgrade",
        );
    }
    let stderr_lower = stderr.to_ascii_lowercase();
    if AUTH_FAILURE_NEEDLES
        .iter()
        .any(|needle| stderr_lower.contains(needle))
    {
        return SshFailure::new(
            SshFailureKind::AuthRequired,
            first_sanitized_line(stderr, "SSH authentication failed"),
        );
    }
    if UNREACHABLE_NEEDLES
        .iter()
        .any(|needle| stderr_lower.contains(needle))
        || stderr_lower.contains("network is unreachable")
    {
        return SshFailure::new(
            SshFailureKind::Unreachable,
            first_sanitized_line(stderr, "Remote SSH host is unreachable"),
        );
    }
    SshFailure::new(
        SshFailureKind::Failed,
        first_sanitized_line(stderr, "SSH handshake failed"),
    )
}

struct CapturedCommand {
    status: Option<ExitStatus>,
    stdout: String,
    stderr: String,
    timed_out: bool,
    spawn_error: Option<std::io::ErrorKind>,
    spawn_message: Option<String>,
}

fn read_bounded_thread(mut pipe: impl Read + Send + 'static) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut buffer = Vec::new();
        let mut chunk = [0_u8; 8192];
        loop {
            match pipe.read(&mut chunk) {
                Ok(0) => break,
                Ok(count) => {
                    let room = MAX_CAPTURED_OUTPUT_BYTES.saturating_sub(buffer.len());
                    buffer.extend_from_slice(&chunk[..count.min(room)]);
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        String::from_utf8_lossy(&buffer).into_owned()
    })
}

fn run_command_with_timeout(command: &mut Command, timeout: Duration) -> CapturedCommand {
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            return CapturedCommand {
                status: None,
                stdout: String::new(),
                stderr: String::new(),
                timed_out: false,
                spawn_error: Some(error.kind()),
                spawn_message: Some(error.to_string()),
            };
        }
    };
    let stdout = child.stdout.take().map(read_bounded_thread);
    let stderr = child.stderr.take().map(read_bounded_thread);
    let deadline = Instant::now() + timeout;
    let mut status = None;
    let mut timed_out = false;
    loop {
        match child.try_wait() {
            Ok(Some(exit)) => {
                status = Some(exit);
                break;
            }
            Ok(None) => {}
            Err(_) => break,
        }
        if Instant::now() >= deadline {
            timed_out = true;
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        thread::sleep(POLL_INTERVAL);
    }
    let stdout = stdout
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();
    let stderr = stderr
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();
    CapturedCommand {
        status,
        stdout,
        stderr,
        timed_out,
        spawn_error: None,
        spawn_message: None,
    }
}

/// Run `codexhost web ssh-handshake --json` on the remote host over SSH.
pub(crate) fn run_handshake(
    config: &SshTargetConfig,
    password: Option<&str>,
) -> Result<SshHandshakePayload, SshFailure> {
    let askpass = match password {
        Some(password) => Some(AskpassSession::start(password)?),
        None => None,
    };
    let interactive = askpass.is_some();
    let mut args = ssh_base_args(config, interactive, true);
    args.push("-T".to_owned());
    args.push("--".to_owned());
    args.push(ssh_destination(config));
    args.push(build_remote_handshake_command(
        config.remote_data_dir.as_deref(),
    ));
    let mut command = ssh_command(&args, askpass.as_ref());
    let captured = run_command_with_timeout(&mut command, HANDSHAKE_TIMEOUT);
    drop(askpass);
    if let Some(payload) = parse_handshake_output(&captured.stdout) {
        let succeeded = captured.status.is_some_and(|status| status.success());
        if succeeded || (!captured.timed_out && captured.spawn_error.is_none()) {
            return Ok(payload);
        }
    }
    Err(classify_exec_failure(&captured))
}

fn allocate_loopback_port() -> Result<u16, SshFailure> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|error| {
        SshFailure::new(
            SshFailureKind::Failed,
            format!("Could not allocate a local tunnel port: {error}"),
        )
    })?;
    listener
        .local_addr()
        .map(|address| address.port())
        .map_err(|_| {
            SshFailure::new(
                SshFailureKind::Failed,
                "Could not read the local tunnel port",
            )
        })
}

fn probe_loopback(port: u16) -> bool {
    let address = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
    TcpStream::connect_timeout(&address, PROBE_TIMEOUT).is_ok()
}

/// Supervises one `ssh -N -T -L 127.0.0.1:<local>:127.0.0.1:<remote>` child process.
pub(crate) struct ManagedSshTunnel {
    child: Option<Child>,
    local_port: u16,
    _askpass: Option<AskpassSession>,
}

impl ManagedSshTunnel {
    fn open(
        config: &SshTargetConfig,
        remote_port: u16,
        password: Option<&str>,
    ) -> Result<Self, SshFailure> {
        let mut last_failure =
            SshFailure::new(SshFailureKind::Failed, "Could not start the SSH tunnel");
        for attempt in 0..TUNNEL_PORT_ATTEMPTS {
            match Self::try_open(config, remote_port, password) {
                Ok(tunnel) => return Ok(tunnel),
                Err(failure) => {
                    let retry = failure.kind == SshFailureKind::PortConflict
                        && attempt + 1 < TUNNEL_PORT_ATTEMPTS;
                    last_failure = failure;
                    if !retry {
                        break;
                    }
                }
            }
        }
        Err(last_failure)
    }

    fn try_open(
        config: &SshTargetConfig,
        remote_port: u16,
        password: Option<&str>,
    ) -> Result<Self, SshFailure> {
        let local_port = allocate_loopback_port()?;
        let askpass = match password {
            Some(password) => Some(AskpassSession::start(password)?),
            None => None,
        };
        let mut args = ssh_base_args(config, password.is_some(), false);
        for arg in [
            "-v",
            "-N",
            "-T",
            "-o",
            "ExitOnForwardFailure=yes",
            "-o",
            "ServerAliveInterval=15",
            "-o",
            "ServerAliveCountMax=3",
            "-L",
        ] {
            args.push(arg.to_owned());
        }
        args.push(format!("127.0.0.1:{local_port}:127.0.0.1:{remote_port}"));
        args.push("--".to_owned());
        args.push(ssh_destination(config));
        let mut command = ssh_command(&args, askpass.as_ref());
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                return Err(if error.kind() == std::io::ErrorKind::NotFound {
                    SshFailure::new(
                        SshFailureKind::SshMissing,
                        "OpenSSH client (`ssh`) was not found on this machine",
                    )
                } else {
                    SshFailure::new(
                        SshFailureKind::Failed,
                        format!("Could not start the OpenSSH client: {error}"),
                    )
                });
            }
        };
        let stderr = Arc::new(Mutex::new(String::new()));
        let bind_confirmed = Arc::new(AtomicBool::new(false));
        let reader = child.stderr.take().map(|pipe| {
            let stderr = Arc::clone(&stderr);
            let bind_confirmed = Arc::clone(&bind_confirmed);
            thread::spawn(move || read_tunnel_stderr(pipe, stderr, bind_confirmed, local_port))
        });
        let deadline = Instant::now() + TUNNEL_READY_TIMEOUT;
        loop {
            match child.try_wait() {
                Ok(Some(_)) => {
                    if let Some(reader) = reader {
                        let _ = reader.join();
                    }
                    let text = stderr.lock().map(|value| value.clone()).unwrap_or_default();
                    return Err(classify_tunnel_failure(&text));
                }
                Ok(None) => {}
                Err(_) => break,
            }
            if bind_confirmed.load(Ordering::Relaxed) && probe_loopback(local_port) {
                return Ok(ManagedSshTunnel {
                    child: Some(child),
                    local_port,
                    _askpass: askpass,
                });
            }
            if Instant::now() >= deadline {
                break;
            }
            thread::sleep(POLL_INTERVAL);
        }
        let _ = child.kill();
        let _ = child.wait();
        if let Some(reader) = reader {
            let _ = reader.join();
        }
        let text = stderr.lock().map(|value| value.clone()).unwrap_or_default();
        let failure = classify_tunnel_failure(&text);
        if failure.kind == SshFailureKind::PortConflict {
            Err(failure)
        } else {
            Err(SshFailure::new(
                SshFailureKind::Timeout,
                first_sanitized_line(&text, "SSH tunnel did not become ready in time"),
            ))
        }
    }

    fn local_port(&self) -> u16 {
        self.local_port
    }

    fn is_alive(&mut self) -> bool {
        matches!(self.child.as_mut().map(Child::try_wait), Some(Ok(None)))
    }
}

impl Drop for ManagedSshTunnel {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn classify_tunnel_failure(stderr: &str) -> SshFailure {
    let lower = stderr.to_ascii_lowercase();
    if lower.contains("address already in use") || lower.contains("cannot listen to port") {
        return SshFailure::new(
            SshFailureKind::PortConflict,
            "The local SSH tunnel port is already in use",
        );
    }
    if AUTH_FAILURE_NEEDLES
        .iter()
        .any(|needle| lower.contains(needle))
    {
        return SshFailure::new(
            SshFailureKind::AuthRequired,
            first_sanitized_line(stderr, "SSH authentication failed"),
        );
    }
    SshFailure::new(
        SshFailureKind::Failed,
        first_sanitized_line(stderr, "Could not start the SSH tunnel"),
    )
}

fn read_tunnel_stderr(
    mut pipe: impl Read + Send + 'static,
    stderr: Arc<Mutex<String>>,
    bind_confirmed: Arc<AtomicBool>,
    local_port: u16,
) {
    let plain = format!("local forwarding listening on 127.0.0.1 port {local_port}");
    let bracketed = format!("local forwarding listening on [127.0.0.1] port {local_port}");
    let mut chunk = [0_u8; 4096];
    let mut window: Vec<u8> = Vec::new();
    loop {
        match pipe.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => {
                let text = String::from_utf8_lossy(&chunk[..count]).into_owned();
                if let Ok(mut buffer) = stderr.lock() {
                    let room = MAX_TUNNEL_STDERR_BYTES.saturating_sub(buffer.len());
                    if room > 0 {
                        buffer.push_str(truncate_to_char_boundary(&text, room));
                    }
                }
                if !bind_confirmed.load(Ordering::Relaxed) {
                    window.extend_from_slice(&chunk[..count]);
                    let lowered = String::from_utf8_lossy(&window).to_ascii_lowercase();
                    if lowered.contains(&plain) || lowered.contains(&bracketed) {
                        bind_confirmed.store(true, Ordering::Relaxed);
                    }
                    if window.len() > 4096 {
                        window = window[window.len() - 2048..].to_vec();
                    }
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
}

fn truncate_to_char_boundary(text: &str, max_bytes: usize) -> &str {
    if text.len() <= max_bytes {
        return text;
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Outcome of a successful handshake + loopback tunnel pair.
pub(crate) struct SshConnection {
    pub(crate) tunnel: ManagedSshTunnel,
    config: SshTargetConfig,
    token: String,
}

impl SshConnection {
    pub(crate) fn entry_url(&self) -> Result<Url, String> {
        let raw = format!(
            "http://127.0.0.1:{}/#token={}",
            self.tunnel.local_port(),
            encode_uri_component(&self.token)
        );
        Url::parse(&raw).map_err(|_| "Could not build the SSH tunnel address".to_owned())
    }
}

/// Handshake over SSH and open the loopback `-L` tunnel in one blocking call.
pub(crate) fn connect(
    config: &SshTargetConfig,
    password: Option<&str>,
) -> Result<SshConnection, SshFailure> {
    let safe = validate_ssh_target(config)
        .map_err(|message| SshFailure::new(SshFailureKind::Failed, message))?;
    let handshake = run_handshake(&safe, password)?;
    let tunnel = ManagedSshTunnel::open(&safe, handshake.port, password)?;
    Ok(SshConnection {
        tunnel,
        config: safe,
        token: handshake.token,
    })
}

#[derive(Clone)]
pub(crate) struct SshStartupRequest {
    pub(crate) target_id: String,
    pub(crate) target_name: String,
    pub(crate) config: SshTargetConfig,
}

#[derive(Clone)]
pub(crate) struct SshReconnectInfo {
    pub(crate) target_id: String,
    pub(crate) target_name: String,
    pub(crate) config: SshTargetConfig,
}

struct SshSession {
    target_id: String,
    target_name: String,
    config: SshTargetConfig,
    entry_url: Url,
    tunnel: ManagedSshTunnel,
}

static SESSION: Mutex<Option<SshSession>> = Mutex::new(None);
static PENDING_STARTUP: Mutex<Option<SshStartupRequest>> = Mutex::new(None);
static PENDING_AUTH_TARGET: Mutex<Option<String>> = Mutex::new(None);

#[derive(Default)]
struct ConnectState {
    generation: u64,
    connecting: Option<(u64, String)>,
}

impl ConnectState {
    fn is_connecting(&self, target_id: &str) -> bool {
        self.connecting
            .as_ref()
            .is_some_and(|(_, id)| id == target_id)
    }

    fn begin(&mut self, target_id: &str) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        self.connecting = Some((generation, target_id.to_owned()));
        generation
    }

    fn is_current(&self, generation: u64, target_id: &str) -> bool {
        self.generation == generation
            && self
                .connecting
                .as_ref()
                .is_some_and(|(active, id)| *active == generation && id == target_id)
    }

    fn finish(&mut self, generation: u64) {
        if self
            .connecting
            .as_ref()
            .is_some_and(|(active, _)| *active == generation)
        {
            self.connecting = None;
        }
    }

    fn invalidate(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.connecting = None;
    }
}

static CONNECT: Mutex<ConnectState> = Mutex::new(ConnectState {
    generation: 0,
    connecting: None,
});

/// True while an SSH connection attempt for `target_id` is still in flight.
pub(crate) fn is_connecting(target_id: &str) -> bool {
    CONNECT.lock().unwrap().is_connecting(target_id)
}

/// Start a new connection attempt for `target_id`, invalidating older attempts.
pub(crate) fn begin_connect(target_id: &str) -> u64 {
    CONNECT.lock().unwrap().begin(target_id)
}

/// True while `generation` is still the active attempt for `target_id`.
pub(crate) fn connect_is_current(generation: u64, target_id: &str) -> bool {
    CONNECT.lock().unwrap().is_current(generation, target_id)
}

/// Mark a finished attempt as no longer in flight (no-op if superseded).
pub(crate) fn finish_connect(generation: u64) {
    CONNECT.lock().unwrap().finish(generation);
}

fn invalidate_connections() {
    CONNECT.lock().unwrap().invalidate();
}

pub(crate) fn set_pending_startup(target_id: &str, target_name: &str, config: &SshTargetConfig) {
    *PENDING_STARTUP.lock().unwrap() = Some(SshStartupRequest {
        target_id: target_id.to_owned(),
        target_name: target_name.to_owned(),
        config: config.clone(),
    });
}

pub(crate) fn pending_startup() -> Option<SshStartupRequest> {
    PENDING_STARTUP.lock().unwrap().clone()
}

pub(crate) fn has_pending_startup() -> bool {
    PENDING_STARTUP.lock().unwrap().is_some()
}

pub(crate) fn clear_pending_startup() {
    *PENDING_STARTUP.lock().unwrap() = None;
}

/// Remember the SSH target whose last attempt needed a password, so the chooser can focus it.
pub(crate) fn set_pending_auth_target(target_id: &str) {
    *PENDING_AUTH_TARGET.lock().unwrap() = Some(target_id.to_owned());
}

pub(crate) fn pending_auth_target() -> Option<String> {
    PENDING_AUTH_TARGET.lock().unwrap().clone()
}

pub(crate) fn clear_pending_auth_target() {
    *PENDING_AUTH_TARGET.lock().unwrap() = None;
}

/// Store the live tunnel for the active SSH target and return its loopback entry URL.
pub(crate) fn install_session(
    target_id: &str,
    target_name: &str,
    connection: SshConnection,
) -> Result<Url, String> {
    let entry_url = connection.entry_url()?;
    let config = connection.config.clone();
    *SESSION.lock().unwrap() = Some(SshSession {
        target_id: target_id.to_owned(),
        target_name: target_name.to_owned(),
        config,
        entry_url: entry_url.clone(),
        tunnel: connection.tunnel,
    });
    clear_pending_startup();
    Ok(entry_url)
}

pub(crate) fn stop_session() {
    *SESSION.lock().unwrap() = None;
}

/// Stop the tunnel and forget any pending SSH startup request.
pub(crate) fn shutdown() {
    stop_session();
    clear_pending_startup();
    invalidate_connections();
    clear_pending_auth_target();
}

pub(crate) fn has_session() -> bool {
    SESSION.lock().unwrap().is_some()
}

pub(crate) fn is_active_or_pending() -> bool {
    has_session() || has_pending_startup() || CONNECT.lock().unwrap().connecting.is_some()
}

pub(crate) fn session_is_alive() -> bool {
    let mut guard = SESSION.lock().unwrap();
    guard
        .as_mut()
        .is_some_and(|session| session.tunnel.is_alive())
}

pub(crate) fn session_entry_url() -> Option<Url> {
    let mut guard = SESSION.lock().unwrap();
    let session = guard.as_mut()?;
    session.tunnel.is_alive().then(|| session.entry_url.clone())
}

pub(crate) fn session_reconnect_info() -> Option<SshReconnectInfo> {
    let guard = SESSION.lock().unwrap();
    guard.as_ref().map(|session| SshReconnectInfo {
        target_id: session.target_id.clone(),
        target_name: session.target_name.clone(),
        config: session.config.clone(),
    })
}

pub(crate) fn session_is_target(target_id: &str) -> bool {
    SESSION
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|session| session.target_id == target_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> SshTargetConfig {
        SshTargetConfig {
            host: "gpu.example.com".into(),
            port: Some(2222),
            user: Some("alice".into()),
            identity_file: Some("~/.ssh/id_ed25519".into()),
            auth_mode: Some(SshAuthMode::Key),
            remote_data_dir: None,
        }
    }

    #[test]
    fn validates_ssh_targets_and_rejects_injection() {
        let safe = validate_ssh_target(&config()).unwrap();
        assert_eq!(safe.host, "gpu.example.com");
        assert_eq!(safe.user.as_deref(), Some("alice"));
        assert_eq!(safe.port, Some(2222));
        let normalised = validate_ssh_target(&SshTargetConfig {
            host: "  host.example  ".into(),
            port: None,
            user: Some("  ".into()),
            identity_file: Some("   ".into()),
            auth_mode: None,
            remote_data_dir: Some(" ".into()),
        })
        .unwrap();
        assert_eq!(normalised.host, "host.example");
        assert!(normalised.user.is_none());
        assert!(normalised.identity_file.is_none());
        assert!(normalised.remote_data_dir.is_none());

        for host in ["-oProxyCommand=evil", "a b", "host\nname", ""] {
            let mut broken = config();
            broken.host = host.into();
            assert!(validate_ssh_target(&broken).is_err(), "{host:?}");
        }
        for user in ["-x", "a b", "alice@evil", "x\ty"] {
            let mut broken = config();
            broken.user = Some(user.into());
            assert!(validate_ssh_target(&broken).is_err(), "{user:?}");
        }
        let mut zero_port = config();
        zero_port.port = Some(0);
        assert!(validate_ssh_target(&zero_port).is_err());
        let mut bad_key = config();
        bad_key.identity_file = Some("-oProxyCommand=evil".into());
        assert!(validate_ssh_target(&bad_key).is_err());
        let mut bad_dir = config();
        bad_dir.remote_data_dir = Some("dir\nname".into());
        assert!(validate_ssh_target(&bad_dir).is_err());
    }

    #[test]
    fn builds_hardened_ssh_arguments() {
        let safe = validate_ssh_target(&config()).unwrap();
        let args = ssh_base_args(&safe, false, true);
        let joined = args.join(" ");
        for option in [
            "ConnectTimeout=15",
            "StrictHostKeyChecking=accept-new",
            "ControlMaster=no",
            "ControlPath=none",
            "ControlPersist=no",
            "ForwardAgent=no",
            "ForwardX11=no",
            "PermitLocalCommand=no",
            "GatewayPorts=no",
            "ClearAllForwardings=yes",
            "BatchMode=yes",
            "PubkeyAuthentication=yes",
            "PasswordAuthentication=no",
            "IdentitiesOnly=yes",
        ] {
            assert!(joined.contains(option), "missing {option}");
        }
        assert!(joined.contains("-p 2222"));
        assert!(joined.contains("-i "));
        let tunnel_joined = ssh_base_args(&safe, true, false).join(" ");
        assert!(tunnel_joined.contains("ClearAllForwardings=no"));
        assert!(!tunnel_joined.contains("BatchMode=yes"));
        assert_eq!(ssh_destination(&safe), "alice@gpu.example.com");
    }

    #[test]
    fn parses_and_validates_handshake_output() {
        let stdout = "banner line\n__CODEXHOST_SSH_HANDSHAKE__={\"port\":4400,\"token\":\"remote-token\",\"nodeId\":\"n1\",\"version\":\"0.57.0\"}\n";
        let payload = parse_handshake_output(stdout).unwrap();
        assert_eq!(payload.port, 4400);
        assert_eq!(payload.token, "remote-token");
        assert_eq!(payload.node_id.as_deref(), Some("n1"));
        assert!(parse_handshake_output("no marker here").is_none());
        assert!(
            parse_handshake_output("__CODEXHOST_SSH_HANDSHAKE__={\"port\":0,\"token\":\"x\"}")
                .is_none()
        );
        assert!(
            parse_handshake_output("__CODEXHOST_SSH_HANDSHAKE__={\"port\":4400,\"token\":\"\"}")
                .is_none()
        );
    }

    #[test]
    fn classifies_handshake_failures() {
        let captured = |stdout: &str, stderr: &str, code: i32| CapturedCommand {
            status: exit_status(code),
            stdout: stdout.to_owned(),
            stderr: stderr.to_owned(),
            timed_out: false,
            spawn_error: None,
            spawn_message: None,
        };
        let missing = classify_exec_failure(&captured("__CODEXHOST_SSH_MISSING__\n", "", 127));
        assert_eq!(missing.kind, SshFailureKind::CodexhostMissing);
        let auth = classify_exec_failure(&captured(
            "",
            "alice@gpu: Permission denied (publickey).",
            255,
        ));
        assert_eq!(auth.kind, SshFailureKind::AuthRequired);
        assert!(auth.required_error().starts_with(SSH_AUTH_REQUIRED_PREFIX));
        assert!(!auth.required_error().contains("token="));
        let unreachable = classify_exec_failure(&captured(
            "",
            "ssh: connect to host gpu port 22: Connection refused",
            255,
        ));
        assert_eq!(unreachable.kind, SshFailureKind::Unreachable);
        let outdated = classify_exec_failure(&captured(
            "",
            "error: unrecognized subcommand 'ssh-handshake'",
            2,
        ));
        assert_eq!(outdated.kind, SshFailureKind::CodexhostOutdated);
        let host_key = classify_exec_failure(&captured("", "Host key verification failed.", 255));
        assert_eq!(host_key.kind, SshFailureKind::AuthRequired);
        let timeout = classify_exec_failure(&CapturedCommand {
            status: None,
            stdout: String::new(),
            stderr: String::new(),
            timed_out: true,
            spawn_error: None,
            spawn_message: None,
        });
        assert_eq!(timeout.kind, SshFailureKind::Timeout);
    }

    fn exit_status(code: i32) -> Option<ExitStatus> {
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            Some(ExitStatus::from_raw(code << 8))
        }
        #[cfg(not(unix))]
        {
            let _ = code;
            None
        }
    }

    #[test]
    fn classifies_tunnel_failures_and_confirmations() {
        let conflict = classify_tunnel_failure(
            "debug1: remote forward failure\nbind [127.0.0.1]:54999: Address already in use",
        );
        assert_eq!(conflict.kind, SshFailureKind::PortConflict);
        let auth = classify_tunnel_failure("Permission denied (publickey).");
        assert_eq!(auth.kind, SshFailureKind::AuthRequired);
        let other = classify_tunnel_failure("debug1: some failure\nCould not resolve hostname gpu");
        assert_eq!(other.kind, SshFailureKind::Failed);
        assert!(!other.message.contains("debug1"));

        let stderr = Arc::new(Mutex::new(String::new()));
        let confirmed = Arc::new(AtomicBool::new(false));
        let pipe = std::io::Cursor::new(
            b"debug1: local forwarding listening on 127.0.0.1 port 54999.\n".to_vec(),
        );
        read_tunnel_stderr(pipe, Arc::clone(&stderr), Arc::clone(&confirmed), 54999);
        assert!(confirmed.load(Ordering::Relaxed));
        assert!(
            stderr
                .lock()
                .unwrap()
                .contains("local forwarding listening")
        );
    }

    #[test]
    fn connect_state_guards_generation_and_single_flight() {
        let mut state = ConnectState::default();
        let first = state.begin("saved:a");
        assert!(state.is_connecting("saved:a"));
        assert!(!state.is_connecting("saved:b"));
        assert!(state.is_current(first, "saved:a"));

        let second = state.begin("saved:b");
        assert_ne!(first, second);
        assert!(!state.is_current(first, "saved:a"));
        assert!(state.is_current(second, "saved:b"));

        state.finish(first);
        assert!(state.is_current(second, "saved:b"));
        state.finish(second);
        assert!(!state.is_connecting("saved:b"));
        assert!(!state.is_current(second, "saved:b"));

        let third = state.begin("saved:a");
        assert!(state.is_current(third, "saved:a"));
        state.invalidate();
        assert!(!state.is_current(third, "saved:a"));
        assert!(!state.is_connecting("saved:a"));
    }

    #[test]
    fn truncates_tunnel_stderr_on_utf8_char_boundaries() {
        let text = "错误错误";
        assert_eq!(truncate_to_char_boundary(text, 0), "");
        assert_eq!(truncate_to_char_boundary(text, 2), "");
        assert_eq!(truncate_to_char_boundary(text, 3), "错");
        assert_eq!(truncate_to_char_boundary(text, 5), "错");
        assert_eq!(truncate_to_char_boundary(text, 12), text);
        assert_eq!(truncate_to_char_boundary(text, 64), text);

        let stderr = Arc::new(Mutex::new("x".repeat(MAX_TUNNEL_STDERR_BYTES - 2)));
        let confirmed = Arc::new(AtomicBool::new(false));
        let pipe = std::io::Cursor::new("中文".as_bytes().to_vec());
        read_tunnel_stderr(pipe, Arc::clone(&stderr), confirmed, 1234);
        let captured = stderr.lock().unwrap();
        assert_eq!(captured.len(), MAX_TUNNEL_STDERR_BYTES - 2);
        assert!(captured.chars().all(|ch| ch == 'x'));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn dropping_a_tunnel_kills_and_reaps_its_child() {
        let child = Command::new("sleep").arg("30").spawn().unwrap();
        let pid = child.id();
        let tunnel = ManagedSshTunnel {
            child: Some(child),
            local_port: 0,
            _askpass: None,
        };
        drop(tunnel);
        assert!(
            !std::path::Path::new(&format!("/proc/{pid}")).exists(),
            "tunnel child {pid} was not terminated and reaped"
        );
    }
}
