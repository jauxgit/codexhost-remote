use std::collections::HashSet;
use std::fs;
use std::io::{ErrorKind, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use url::{Host, Url};

use crate::remote_relay_v2::{RawRelayV2, build_relay_v2_target};
use crate::remote_ssh::{
    SshAuthMode, SshFailure, SshFailureKind, SshTargetConfig, validate_ssh_target,
};
use crate::remote_ssh_secrets::{PasswordUpdate, SshSecrets, apply_password_update};

const TARGETS_FILE: &str = "remote-targets-v1.json";
const PEERS_FILE: &str = "remote-peers-v1.json";
const MAX_STORE_BYTES: u64 = 4 * 1024 * 1024;
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum RemoteTransportKind {
    Direct,
    Tailscale,
    Lan,
    Relay,
    RelayV2,
    Ssh,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum RemoteTargetSource {
    Saved,
    Peer,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum RemoteTargetKind {
    #[default]
    Url,
    Ssh,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RemoteTargetSummary {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) display_origin: String,
    pub(crate) transport_kind: RemoteTransportKind,
    pub(crate) kind: RemoteTargetKind,
    pub(crate) source: RemoteTargetSource,
    pub(crate) supported: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) unsupported_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) ssh: Option<SshTargetConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) has_saved_password: Option<bool>,
    pub(crate) deletable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResolvedRemoteTarget {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) display_origin: String,
    pub(crate) transport_kind: RemoteTransportKind,
    pub(crate) kind: RemoteTargetKind,
    pub(crate) source: RemoteTargetSource,
    pub(crate) supported: bool,
    pub(crate) unsupported_reason: Option<String>,
    pub(crate) entry_url: Option<Url>,
    pub(crate) ssh: Option<SshTargetConfig>,
    pub(crate) deletable: bool,
}

impl ResolvedRemoteTarget {
    pub(crate) fn summary(&self) -> RemoteTargetSummary {
        RemoteTargetSummary {
            id: self.id.clone(),
            name: self.name.clone(),
            display_origin: self.display_origin.clone(),
            transport_kind: self.transport_kind,
            kind: self.kind,
            source: self.source,
            supported: self.supported,
            unsupported_reason: self.unsupported_reason.clone(),
            ssh: self.ssh.clone(),
            has_saved_password: None,
            deletable: self.deletable,
        }
    }
}

fn summary_with_password(
    target: &ResolvedRemoteTarget,
    data_dir: &Path,
    secrets: &SshSecrets,
) -> RemoteTargetSummary {
    let mut summary = target.summary();
    if summary.kind == RemoteTargetKind::Ssh {
        summary.has_saved_password = Some(secrets.has_saved_password(data_dir, &summary.id));
    }
    summary
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredRemoteTarget {
    id: String,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kind: Option<RemoteTargetKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ssh: Option<SshTargetConfig>,
    created_at: String,
    updated_at: String,
}

impl StoredRemoteTarget {
    fn kind(&self) -> RemoteTargetKind {
        self.kind.unwrap_or(if self.ssh.is_some() {
            RemoteTargetKind::Ssh
        } else {
            RemoteTargetKind::Url
        })
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct RemoteTargetsFile {
    version: u8,
    targets: Vec<StoredRemoteTarget>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RemoteTargetTestResult {
    pub(crate) ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) latency_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) auth_required: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) codexhost_missing: Option<bool>,
}

impl RemoteTargetTestResult {
    pub(crate) fn failure(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            latency_ms: None,
            message: Some(redact_sensitive_text(&message.into())),
            auth_required: None,
            codexhost_missing: None,
        }
    }

    pub(crate) fn success(latency_ms: Option<u64>) -> Self {
        Self {
            ok: true,
            latency_ms,
            message: None,
            auth_required: None,
            codexhost_missing: None,
        }
    }

    pub(crate) fn ssh_failure(latency_ms: u64, failure: &SshFailure) -> Self {
        Self {
            ok: false,
            latency_ms: Some(latency_ms),
            message: Some(redact_sensitive_text(&failure.message)),
            auth_required: (failure.kind == SshFailureKind::AuthRequired).then_some(true),
            codexhost_missing: (failure.kind == SshFailureKind::CodexhostMissing).then_some(true),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPeer {
    #[serde(default)]
    peer_id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    origin: Option<String>,
    #[serde(default)]
    token: Option<String>,
    #[serde(default)]
    transport_kind: Option<String>,
    #[serde(default)]
    ssh: Option<serde_json::Value>,
    #[serde(default)]
    ssh_key_path: Option<String>,
    #[serde(default)]
    relay_v2: Option<RawRelayV2>,
    #[serde(default = "default_true")]
    enabled: bool,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawSsh {
    #[serde(default)]
    host: Option<String>,
    #[serde(default)]
    port: Option<u16>,
    #[serde(default)]
    user: Option<String>,
    #[serde(default)]
    identity_file: Option<String>,
    #[serde(default)]
    auth_mode: Option<SshAuthMode>,
    #[serde(default)]
    remote_data_dir: Option<String>,
}

fn default_true() -> bool {
    true
}

pub(crate) fn valid_target_id(id: &str) -> bool {
    if let Some(value) = id.strip_prefix("saved:") {
        return (1..=128).contains(&value.len())
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));
    }
    if let Some(value) = id.strip_prefix("peer:") {
        return (1..=64).contains(&value.len())
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));
    }
    false
}

pub(crate) fn validate_target_url(raw: &str) -> Result<(Url, Url), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Remote address is required".into());
    }
    let url = Url::parse(trimmed).map_err(|_| "Invalid remote address".to_owned())?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("Remote address must use http or https".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("Remote address must not include userinfo".into());
    }
    if url.host_str().is_none_or(str::is_empty) {
        return Err("Remote address is missing a host".into());
    }
    if url.port() == Some(0) {
        return Err("Remote address has an invalid port".into());
    }
    let origin = url.origin().ascii_serialization();
    if origin == "null" {
        return Err("Remote address has no valid origin".into());
    }
    let origin = Url::parse(&format!("{origin}/"))
        .map_err(|_| "Remote address has no valid origin".to_owned())?;
    Ok((url, origin))
}

pub(crate) fn display_origin(url: &Url) -> String {
    let origin = url.origin().ascii_serialization();
    if origin != "null" {
        return origin;
    }
    match url.host() {
        Some(Host::Ipv4(host)) => format!("{}://{host}", url.scheme()),
        Some(Host::Ipv6(host)) => format!("{}://[{host}]", url.scheme()),
        Some(Host::Domain(host)) => format!("{}://{host}", url.scheme()),
        None => String::new(),
    }
}

pub(crate) fn redact_sensitive_text(input: &str) -> String {
    let input = redact_compact_relay_fragments(input);
    const KEYS: [&str; 4] = ["accesskey=", "access_key=", "token=", "key="];
    let mut output = String::with_capacity(input.len());
    let mut rest = input.as_str();
    while let Some(key_end) = find_sensitive_assignment(rest, &KEYS) {
        output.push_str(&rest[..key_end]);
        let after = &rest[key_end..];
        let value_end = after
            .find(|ch: char| {
                ch.is_whitespace() || matches!(ch, '&' | '#' | '"' | '\'' | ')' | '>' | ']' | '}')
            })
            .unwrap_or(after.len());
        output.push_str("[redacted]");
        rest = &after[value_end..];
    }
    output.push_str(rest);
    output
}

fn redact_compact_relay_fragments(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("#2.") {
        let prefix_end = start + 3;
        output.push_str(&rest[..prefix_end]);
        let after = &rest[prefix_end..];
        let length = after
            .bytes()
            .take_while(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
            .count();
        if length >= 32 {
            output.push_str("[redacted]");
        } else {
            output.push_str(&after[..length]);
        }
        rest = &after[length..];
    }
    output.push_str(rest);
    output
}

fn find_sensitive_assignment(input: &str, keys: &[&str]) -> Option<usize> {
    let bytes = input.as_bytes();
    for start in 0..bytes.len() {
        if start > 0
            && (bytes[start - 1].is_ascii_alphanumeric() || matches!(bytes[start - 1], b'_' | b'-'))
        {
            continue;
        }
        for key in keys {
            let end = start + key.len();
            if end <= bytes.len() && bytes[start..end].eq_ignore_ascii_case(key.as_bytes()) {
                return Some(end);
            }
        }
    }
    None
}

#[cfg(test)]
pub(crate) fn list_remote_targets(
    data_dir: &Path,
    secrets: &SshSecrets,
) -> Result<Vec<RemoteTargetSummary>, String> {
    list_remote_targets_with_fallback(data_dir, None, secrets)
}

/// Lists saved targets plus peers from `data_dir` and an optional read-only
/// fallback peers directory (the full CodexHost install for `remote-only`).
pub(crate) fn list_remote_targets_with_fallback(
    data_dir: &Path,
    fallback_peers_dir: Option<&Path>,
    secrets: &SshSecrets,
) -> Result<Vec<RemoteTargetSummary>, String> {
    let mut targets = load_saved_targets(data_dir)?
        .into_iter()
        .filter_map(|record| saved_record_to_resolved(record).ok())
        .map(|target| summary_with_password(&target, data_dir, secrets))
        .collect::<Vec<_>>();
    targets.extend(
        load_peer_targets(data_dir, fallback_peers_dir)
            .into_iter()
            .map(|target| summary_with_password(&target, data_dir, secrets)),
    );
    Ok(targets)
}

pub(crate) fn save_remote_target(
    data_dir: &Path,
    id: Option<&str>,
    kind: Option<RemoteTargetKind>,
    name: &str,
    url: Option<&str>,
    ssh: Option<&SshTargetConfig>,
    secrets: &SshSecrets,
    password_update: PasswordUpdate<'_>,
) -> Result<RemoteTargetSummary, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 120 {
        return Err("Remote target name must contain 1 to 120 characters".into());
    }
    let mut store = load_targets_file(data_dir)?;
    let now = timestamp_now();
    let record = if let Some(id) = id {
        if !id.starts_with("saved:") || !valid_target_id(id) {
            return Err("Only saved remote targets can be edited".into());
        }
        let existing = store
            .targets
            .iter_mut()
            .find(|record| record.id == id)
            .ok_or("Remote target was not found")?;
        let effective_kind = kind.unwrap_or_else(|| existing.kind());
        if effective_kind == RemoteTargetKind::Ssh {
            let ssh = ssh.ok_or("SSH settings are required")?;
            existing.ssh = Some(validate_ssh_target(ssh)?);
            existing.url = None;
            existing.kind = Some(RemoteTargetKind::Ssh);
        } else {
            if let Some(url) = url.map(str::trim).filter(|url| !url.is_empty()) {
                let (url, _) = validate_target_url(url)?;
                existing.url = Some(url.to_string());
            }
            if existing.url.is_none() {
                return Err("Remote address is required".into());
            }
            existing.ssh = None;
            existing.kind = Some(RemoteTargetKind::Url);
        }
        existing.name = name.to_owned();
        existing.updated_at = now;
        existing.clone()
    } else {
        let kind = kind
            .or_else(|| ssh.map(|_| RemoteTargetKind::Ssh))
            .unwrap_or_default();
        let (url, ssh) = match kind {
            RemoteTargetKind::Ssh => {
                let ssh = ssh.ok_or("SSH settings are required")?;
                (None, Some(validate_ssh_target(ssh)?))
            }
            RemoteTargetKind::Url => {
                let url = url
                    .map(str::trim)
                    .filter(|url| !url.is_empty())
                    .ok_or("Remote address is required")?;
                let (url, _) = validate_target_url(url)?;
                (Some(url.to_string()), None)
            }
        };
        let mut bytes = [0_u8; 16];
        getrandom::fill(&mut bytes)
            .map_err(|error| format!("Cannot generate a remote target id: {error}"))?;
        let mut id = String::from("saved:");
        for byte in bytes {
            use std::fmt::Write as _;
            let _ = write!(&mut id, "{byte:02x}");
        }
        let record = StoredRemoteTarget {
            id,
            name: name.to_owned(),
            url,
            kind: Some(kind),
            ssh,
            created_at: now.clone(),
            updated_at: now,
        };
        store.targets.push(record.clone());
        record
    };
    if record.kind() == RemoteTargetKind::Ssh {
        apply_password_update(secrets, data_dir, &record.id, password_update)?;
    } else {
        let _ = secrets.delete_password(data_dir, &record.id);
    }
    write_targets_file(data_dir, &store)?;
    let resolved = saved_record_to_resolved(record)?;
    Ok(summary_with_password(&resolved, data_dir, secrets))
}

pub(crate) fn delete_remote_target(
    data_dir: &Path,
    id: &str,
    secrets: &SshSecrets,
) -> Result<(), String> {
    if !id.starts_with("saved:") || !valid_target_id(id) {
        return Err("Only saved remote targets can be deleted".into());
    }
    let mut store = load_targets_file(data_dir)?;
    let previous_len = store.targets.len();
    store.targets.retain(|record| record.id != id);
    if store.targets.len() == previous_len {
        return Err("Remote target was not found".into());
    }
    write_targets_file(data_dir, &store)?;
    let _ = secrets.delete_password(data_dir, id);
    Ok(())
}

#[cfg(test)]
pub(crate) fn resolve_remote_target(
    data_dir: &Path,
    id: &str,
) -> Result<ResolvedRemoteTarget, String> {
    resolve_remote_target_with_fallback(data_dir, None, id)
}

pub(crate) fn resolve_remote_target_with_fallback(
    data_dir: &Path,
    fallback_peers_dir: Option<&Path>,
    id: &str,
) -> Result<ResolvedRemoteTarget, String> {
    if !valid_target_id(id) {
        return Err("Invalid remote target id".into());
    }
    if id.starts_with("saved:") {
        let record = load_saved_targets(data_dir)?
            .into_iter()
            .find(|record| record.id == id)
            .ok_or("Remote target was not found")?;
        return saved_record_to_resolved(record);
    }
    load_peer_targets(data_dir, fallback_peers_dir)
        .into_iter()
        .find(|target| target.id == id)
        .ok_or_else(|| "Remote peer was not found".into())
}

fn probe_timeout_message(target_url: &Url) -> String {
    lan_timeout_hint(target_url, "Connection timed out.")
        .unwrap_or_else(|| "Connection timed out".to_owned())
}

pub(crate) fn probe_remote_target(target_url: &Url) -> RemoteTargetTestResult {
    let Some(host) = target_url.host() else {
        return RemoteTargetTestResult::failure("Remote address is missing a host");
    };
    let Some(port) = target_url.port_or_known_default() else {
        return RemoteTargetTestResult::failure("Remote address has no valid port");
    };
    let started = Instant::now();
    let addresses = match resolve_addresses(host, port, PROBE_TIMEOUT) {
        Ok(addresses) => addresses,
        Err(ResolveAddressesError::TimedOut) => {
            return RemoteTargetTestResult::failure(probe_timeout_message(target_url));
        }
        Err(ResolveAddressesError::Failed(message)) => {
            return RemoteTargetTestResult::failure(message);
        }
    };
    let mut last_error = None;
    for address in addresses {
        let Some(remaining) = PROBE_TIMEOUT.checked_sub(started.elapsed()) else {
            return RemoteTargetTestResult::failure(probe_timeout_message(target_url));
        };
        if remaining.is_zero() {
            return RemoteTargetTestResult::failure(probe_timeout_message(target_url));
        }
        match TcpStream::connect_timeout(&address, remaining) {
            Ok(_) => {
                return RemoteTargetTestResult::success(Some(started.elapsed().as_millis() as u64));
            }
            Err(error) => last_error = Some(error),
        }
    }
    let message = match last_error.map(|error| error.kind()) {
        Some(ErrorKind::TimedOut) => probe_timeout_message(target_url),
        Some(ErrorKind::ConnectionRefused) => "Remote host refused the connection".to_owned(),
        Some(kind) => format!("Could not connect to the remote host ({kind})"),
        None => "Remote host did not resolve to an address".to_owned(),
    };
    RemoteTargetTestResult::failure(message)
}

enum ResolveAddressesError {
    TimedOut,
    Failed(String),
}

fn resolve_addresses(
    host: Host<&str>,
    port: u16,
    timeout: Duration,
) -> Result<Vec<SocketAddr>, ResolveAddressesError> {
    match host {
        Host::Ipv4(address) => Ok(vec![SocketAddr::new(address.into(), port)]),
        Host::Ipv6(address) => Ok(vec![SocketAddr::new(address.into(), port)]),
        Host::Domain(domain) => {
            let domain = domain.to_owned();
            let (sender, receiver) = mpsc::channel();
            std::thread::spawn(move || {
                let addresses = (domain.as_str(), port)
                    .to_socket_addrs()
                    .map(|addresses| addresses.collect::<Vec<_>>());
                let _ = sender.send(addresses);
            });
            match receiver.recv_timeout(timeout) {
                Ok(Ok(addresses)) if !addresses.is_empty() => Ok(addresses),
                Ok(Ok(_)) => Err(ResolveAddressesError::Failed(
                    "Remote host did not resolve to an address".into(),
                )),
                Ok(Err(_)) | Err(mpsc::RecvTimeoutError::Disconnected) => Err(
                    ResolveAddressesError::Failed("Could not resolve remote host".into()),
                ),
                Err(mpsc::RecvTimeoutError::Timeout) => Err(ResolveAddressesError::TimedOut),
            }
        }
    }
}

fn load_targets_file(data_dir: &Path) -> Result<RemoteTargetsFile, String> {
    let path = data_dir.join(TARGETS_FILE);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Ok(RemoteTargetsFile {
                version: 1,
                targets: Vec::new(),
            });
        }
        Err(error) => return Err(format!("Cannot read saved remote targets: {error}")),
    };
    if bytes.len() as u64 > MAX_STORE_BYTES {
        return Err("Saved remote targets file is too large".into());
    }
    let store: RemoteTargetsFile =
        serde_json::from_slice(&bytes).map_err(|_| "Invalid saved remote targets file")?;
    if store.version != 1 {
        return Err("Unsupported saved remote targets version".into());
    }
    Ok(store)
}

fn load_saved_targets(data_dir: &Path) -> Result<Vec<StoredRemoteTarget>, String> {
    Ok(load_targets_file(data_dir)?.targets)
}

fn write_targets_file(data_dir: &Path, store: &RemoteTargetsFile) -> Result<(), String> {
    fs::create_dir_all(data_dir)
        .map_err(|error| format!("Cannot create the CodexHost data directory: {error}"))?;
    let path = data_dir.join(TARGETS_FILE);
    let mut file = tempfile::NamedTempFile::new_in(data_dir)
        .map_err(|error| format!("Cannot create the remote targets file: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.as_file()
            .set_permissions(fs::Permissions::from_mode(0o600))
            .map_err(|error| format!("Cannot restrict the remote targets file: {error}"))?;
    }
    serde_json::to_writer_pretty(&mut file, store)
        .map_err(|error| format!("Cannot encode remote targets: {error}"))?;
    writeln!(file).map_err(|error| format!("Cannot write remote targets: {error}"))?;
    file.as_file()
        .sync_all()
        .map_err(|error| format!("Cannot sync remote targets: {error}"))?;
    file.persist(&path)
        .map_err(|error| format!("Cannot publish remote targets: {}", error.error))?;
    Ok(())
}

fn saved_record_to_resolved(record: StoredRemoteTarget) -> Result<ResolvedRemoteTarget, String> {
    if record.kind() == RemoteTargetKind::Ssh {
        let ssh = record
            .ssh
            .ok_or("Saved SSH target is missing its SSH settings")?;
        let ssh = validate_ssh_target(&ssh)?;
        return Ok(ResolvedRemoteTarget {
            id: record.id,
            name: record.name,
            display_origin: ssh_config_display_origin(&ssh),
            transport_kind: RemoteTransportKind::Ssh,
            kind: RemoteTargetKind::Ssh,
            source: RemoteTargetSource::Saved,
            supported: true,
            unsupported_reason: None,
            entry_url: None,
            ssh: Some(ssh),
            deletable: true,
        });
    }
    let url = record
        .url
        .ok_or("Saved remote target is missing its address")?;
    let (entry_url, _) = validate_target_url(&url)?;
    let transport_kind = classify_transport(&entry_url);
    Ok(ResolvedRemoteTarget {
        id: record.id,
        name: record.name,
        display_origin: display_origin(&entry_url),
        transport_kind,
        kind: RemoteTargetKind::Url,
        source: RemoteTargetSource::Saved,
        supported: true,
        unsupported_reason: None,
        entry_url: Some(entry_url),
        ssh: None,
        deletable: true,
    })
}

/// Peers from `data_dir` win; peers only present in the read-only fallback
/// directory are appended without ever writing to that directory.
fn load_peer_targets(
    data_dir: &Path,
    fallback_peers_dir: Option<&Path>,
) -> Vec<ResolvedRemoteTarget> {
    let mut targets = load_peer_targets_from(data_dir);
    if let Some(fallback) = fallback_peers_dir {
        let known: HashSet<String> = targets.iter().map(|target| target.id.clone()).collect();
        targets.extend(
            load_peer_targets_from(fallback)
                .into_iter()
                .filter(|target| !known.contains(&target.id)),
        );
    }
    targets
}

fn load_peer_targets_from(data_dir: &Path) -> Vec<ResolvedRemoteTarget> {
    let path = data_dir.join(PEERS_FILE);
    let Ok(metadata) = fs::metadata(&path) else {
        return Vec::new();
    };
    if metadata.len() > MAX_STORE_BYTES {
        return Vec::new();
    }
    let Ok(bytes) = fs::read(&path) else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return Vec::new();
    };
    let entries = value
        .as_array()
        .cloned()
        .or_else(|| {
            value
                .get("peers")
                .and_then(serde_json::Value::as_array)
                .cloned()
        })
        .unwrap_or_default();
    entries
        .into_iter()
        .filter_map(|entry| serde_json::from_value::<RawPeer>(entry).ok())
        .filter(|peer| peer.enabled)
        .filter_map(peer_to_resolved)
        .collect()
}

fn peer_to_resolved(peer: RawPeer) -> Option<ResolvedRemoteTarget> {
    let peer_id = peer.peer_id.as_deref()?;
    if !(1..=64).contains(&peer_id.len())
        || !peer_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return None;
    }
    let name = peer.name.as_deref()?.trim().to_owned();
    if name.is_empty() || name.chars().count() > 120 {
        return None;
    }
    let origin = peer.origin.as_deref().unwrap_or_default().to_owned();
    let transport = peer.transport_kind.as_deref().unwrap_or_default();
    let is_ssh = transport.eq_ignore_ascii_case("ssh")
        || peer.ssh.is_some()
        || origin.to_ascii_lowercase().starts_with("ssh://");
    if is_ssh {
        if let Some(ssh) = peer_ssh_config(&peer) {
            return Some(ResolvedRemoteTarget {
                id: format!("peer:{peer_id}"),
                name,
                display_origin: ssh_config_display_origin(&ssh),
                transport_kind: RemoteTransportKind::Ssh,
                kind: RemoteTargetKind::Ssh,
                source: RemoteTargetSource::Peer,
                supported: true,
                unsupported_reason: None,
                entry_url: None,
                ssh: Some(ssh),
                deletable: false,
            });
        }
        let display = ssh_display_origin(&origin, peer.ssh.as_ref());
        return Some(ResolvedRemoteTarget {
            id: format!("peer:{peer_id}"),
            name,
            display_origin: display,
            transport_kind: RemoteTransportKind::Ssh,
            kind: RemoteTargetKind::Ssh,
            source: RemoteTargetSource::Peer,
            supported: false,
            unsupported_reason: Some("Invalid SSH configuration / SSH 配置无效".into()),
            entry_url: None,
            ssh: None,
            deletable: false,
        });
    }
    let token = peer.token.filter(|token| !token.is_empty())?;
    if transport.eq_ignore_ascii_case("relay-v2")
        || peer.relay_v2.is_some()
        || origin.to_ascii_lowercase().starts_with("relay-v2://")
    {
        let relay = peer.relay_v2?;
        let (url, origin) = build_relay_v2_target(&relay, &token, &name).ok()?;
        return Some(ResolvedRemoteTarget {
            id: format!("peer:{peer_id}"),
            name,
            display_origin: origin,
            transport_kind: RemoteTransportKind::RelayV2,
            kind: RemoteTargetKind::Url,
            source: RemoteTargetSource::Peer,
            supported: true,
            unsupported_reason: None,
            entry_url: Some(url),
            ssh: None,
            deletable: false,
        });
    }
    let (origin_url, origin) = validate_target_url(&origin).ok()?;
    let transport_kind = match transport {
        "lan" => RemoteTransportKind::Lan,
        "tailscale" => RemoteTransportKind::Tailscale,
        "relay" => RemoteTransportKind::Relay,
        "direct" => RemoteTransportKind::Direct,
        _ => classify_transport(&origin_url),
    };
    let entry_url = Url::parse(&format!(
        "{}/#token={}",
        origin.origin().ascii_serialization(),
        encode_uri_component(&token)
    ))
    .ok()?;
    Some(ResolvedRemoteTarget {
        id: format!("peer:{peer_id}"),
        name,
        display_origin: display_origin(&entry_url),
        transport_kind,
        kind: RemoteTargetKind::Url,
        source: RemoteTargetSource::Peer,
        supported: true,
        unsupported_reason: None,
        entry_url: Some(entry_url),
        ssh: None,
        deletable: false,
    })
}

fn peer_ssh_config(peer: &RawPeer) -> Option<SshTargetConfig> {
    let parsed = peer
        .ssh
        .as_ref()
        .and_then(|value| serde_json::from_value::<RawSsh>(value.clone()).ok())
        .unwrap_or_default();
    let mut host = parsed.host.unwrap_or_default().trim().to_owned();
    let mut port = parsed.port;
    let mut user = parsed.user;
    if host.is_empty()
        && let Ok(url) = Url::parse(peer.origin.as_deref().unwrap_or_default())
        && url.scheme().eq_ignore_ascii_case("ssh")
    {
        host = url.host_str()?.to_owned();
        port = port.or(url.port());
        if user.is_none() && !url.username().is_empty() {
            user = Some(url.username().to_owned());
        }
    }
    if host.is_empty() {
        return None;
    }
    let config = SshTargetConfig {
        host,
        port,
        user,
        identity_file: parsed.identity_file.or_else(|| peer.ssh_key_path.clone()),
        auth_mode: parsed.auth_mode,
        remote_data_dir: parsed.remote_data_dir,
    };
    validate_ssh_target(&config).ok()
}

fn ssh_config_display_origin(config: &SshTargetConfig) -> String {
    let host = if config.host.contains(':') && !config.host.starts_with('[') {
        format!("[{}]", config.host)
    } else {
        config.host.clone()
    };
    let user = config
        .user
        .as_deref()
        .map(|user| format!("{user}@"))
        .unwrap_or_default();
    format!("{user}{host}:{}", config.port.unwrap_or(22))
}

fn ssh_display_origin(origin: &str, ssh: Option<&serde_json::Value>) -> String {
    if let Ok(url) = Url::parse(origin)
        && url.scheme().eq_ignore_ascii_case("ssh")
    {
        let host = match url.host() {
            Some(Host::Ipv4(host)) => host.to_string(),
            Some(Host::Ipv6(host)) => format!("[{host}]"),
            Some(Host::Domain(host)) => host.to_owned(),
            None => String::new(),
        };
        if !host.is_empty() {
            return match url.port() {
                Some(port) => format!("ssh://{host}:{port}"),
                None => format!("ssh://{host}"),
            };
        }
    }
    if let Some(ssh) = ssh
        && let Ok(ssh) = serde_json::from_value::<RawSsh>(ssh.clone())
        && let Some(host) = ssh.host.filter(|host| !host.trim().is_empty())
    {
        let host = if host.contains(':') && !host.starts_with('[') {
            format!("[{host}]")
        } else {
            host
        };
        return match ssh.port {
            Some(port) => format!("ssh://{host}:{port}"),
            None => format!("ssh://{host}"),
        };
    }
    "ssh://remote".into()
}

fn classify_transport(url: &Url) -> RemoteTransportKind {
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    let fragment = url.fragment().unwrap_or_default();
    if host == "app.chost.dev"
        || fragment.contains("relay=")
        || fragment.contains("v=2")
        || url.scheme().eq_ignore_ascii_case("relay-v2")
    {
        return RemoteTransportKind::RelayV2;
    }
    if host.ends_with(".r.chost.dev") {
        return RemoteTransportKind::Relay;
    }
    if host.ends_with(".ts.net")
        || host
            .parse::<std::net::Ipv4Addr>()
            .is_ok_and(|ip| is_tailscale_ip(ip))
    {
        return RemoteTransportKind::Tailscale;
    }
    if host == "localhost"
        || host.ends_with(".local")
        || host
            .parse::<std::net::Ipv4Addr>()
            .is_ok_and(|ip| ip.is_loopback() || ip.is_private())
    {
        return RemoteTransportKind::Lan;
    }
    RemoteTransportKind::Direct
}

fn is_loopback_host(url: &Url) -> bool {
    match url.host() {
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        Some(Host::Domain(host)) => host.eq_ignore_ascii_case("localhost"),
        None => false,
    }
}

pub(crate) fn lan_timeout_hint(target_url: &Url, prefix: &str) -> Option<String> {
    if is_loopback_host(target_url) || classify_transport(target_url) != RemoteTransportKind::Lan {
        return None;
    }
    let port = target_url.port_or_known_default()?;
    Some(format!(
        "{prefix} Check that the host firewall allows inbound TCP port {port} and both devices are on the same network."
    ))
}

fn is_tailscale_ip(ip: std::net::Ipv4Addr) -> bool {
    let [first, second, _, _] = ip.octets();
    first == 100 && (64..=127).contains(&second)
}

pub(crate) fn encode_uri_component(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric()
            || matches!(
                byte,
                b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')'
            )
        {
            encoded.push(byte as char);
        } else {
            use std::fmt::Write as _;
            let _ = write!(&mut encoded, "%{byte:02X}");
        }
    }
    encoded
}

fn timestamp_now() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format_unix_utc(seconds)
}

fn format_unix_utc(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64;
    let remainder = seconds % 86_400;
    let hour = remainder / 3_600;
    let minute = (remainder % 3_600) / 60;
    let second = remainder % 60;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote_ssh_secrets::MemoryStore;

    fn test_secrets() -> SshSecrets {
        SshSecrets::for_tests(MemoryStore::new())
    }

    #[test]
    fn saves_edits_deletes_and_restricts_permissions() {
        let root = tempfile::tempdir().unwrap();
        let first = save_remote_target(
            root.path(),
            None,
            None,
            "Mac Studio",
            Some("https://host.example.com/#token=first-secret"),
            None,
            &test_secrets(),
            PasswordUpdate::default(),
        )
        .unwrap();
        assert!(first.id.starts_with("saved:"));
        assert_eq!(first.display_origin, "https://host.example.com");
        assert!(first.deletable);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(root.path().join(TARGETS_FILE))
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }

        let edited = save_remote_target(
            root.path(),
            Some(&first.id),
            None,
            "Renamed",
            Some("  "),
            None,
            &test_secrets(),
            PasswordUpdate::default(),
        )
        .unwrap();
        assert_eq!(edited.name, "Renamed");
        let resolved = resolve_remote_target(root.path(), &first.id).unwrap();
        assert!(
            resolved
                .entry_url
                .as_ref()
                .unwrap()
                .as_str()
                .ends_with("#token=first-secret")
        );
        let listed = list_remote_targets(root.path(), &test_secrets()).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Renamed");
        delete_remote_target(root.path(), &first.id, &test_secrets()).unwrap();
        assert!(
            list_remote_targets(root.path(), &test_secrets())
                .unwrap()
                .is_empty()
        );
        assert!(resolve_remote_target(root.path(), &first.id).is_err());
    }

    #[test]
    fn rejects_unsafe_urls_and_ids() {
        for url in [
            "ftp://host.example.com/",
            "https://user:pass@host.example.com/",
            "https://user@host.example.com/",
            "https://[::1",
            "http://host.example.com:0/",
        ] {
            assert!(validate_target_url(url).is_err(), "{url}");
        }
        for id in [
            "",
            "saved:",
            "saved:../escape",
            "saved:has space",
            "peer:has/slash",
            "other:value",
        ] {
            assert!(!valid_target_id(id), "{id}");
        }
        assert!(valid_target_id(
            "saved:550e8400-e29b-41d4-a716-446655440000"
        ));
        assert!(valid_target_id("peer:peer-1_abc"));
    }

    #[test]
    fn redacts_tokens_and_keys_from_messages() {
        let redacted = redact_sensitive_text(
            "failed https://host.example.com/?token=secret&key=another#token=third",
        );
        assert!(!redacted.contains("secret"));
        assert!(!redacted.contains("another"));
        assert!(!redacted.contains("third"));
        assert!(redacted.contains("token=[redacted]"));
        assert!(redacted.contains("key=[redacted]"));
        assert_eq!(
            redact_sensitive_text("connection refused"),
            "connection refused"
        );
        let compact = format!("failed https://app.chost.dev/#2.{}", "A".repeat(64));
        assert_eq!(
            redact_sensitive_text(&compact),
            "failed https://app.chost.dev/#2.[redacted]"
        );
        assert_eq!(
            redact_sensitive_text("https://app.chost.dev/#2.short"),
            "https://app.chost.dev/#2.short"
        );
    }

    #[test]
    fn reads_peers_without_modifying_the_peer_store() {
        let root = tempfile::tempdir().unwrap();
        let peer_bytes = br#"[
          {
            "peerId": "direct-1",
            "name": "Office",
            "origin": "https://peer.example.com",
            "token": "a+b/c=",
            "enabled": true
          },
          {
            "peerId": "relay-1",
            "name": "Relay",
            "origin": "relay-v2://host@relay.example.com",
            "token": "relay-secret",
            "enabled": true,
            "transportKind": "relay-v2",
            "relayV2": {
              "relayUrl": "https://relay.example.com",
              "hostId": "abcdefghijklmnopqrstuvwxyz"
            }
          },
          {
            "peerId": "ssh-1",
            "name": "SSH",
            "origin": "ssh://alice@server.example.com:2222",
            "token": "ssh-secret",
            "enabled": true,
            "transportKind": "ssh"
          },
          {
            "peerId": "disabled-1",
            "name": "Disabled",
            "origin": "https://disabled.example.com",
            "token": "disabled-secret",
            "enabled": false
          },
          { "peerId": "bad id", "name": "Bad", "origin": "https://bad", "token": "x" }
        ]"#;
        let peer_path = root.path().join(PEERS_FILE);
        fs::write(&peer_path, peer_bytes).unwrap();

        let targets = list_remote_targets(root.path(), &test_secrets()).unwrap();
        assert_eq!(targets.len(), 3);
        assert!(targets.iter().all(|target| target.id != "peer:disabled-1"));
        let direct = targets
            .iter()
            .find(|target| target.id == "peer:direct-1")
            .unwrap();
        assert!(direct.supported);
        assert_eq!(direct.display_origin, "https://peer.example.com");
        let direct_resolved = resolve_remote_target(root.path(), "peer:direct-1").unwrap();
        assert_eq!(
            direct_resolved.entry_url.unwrap().as_str(),
            "https://peer.example.com/#token=a%2Bb%2Fc%3D"
        );

        let relay = targets
            .iter()
            .find(|target| target.id == "peer:relay-1")
            .unwrap();
        assert_eq!(relay.transport_kind, RemoteTransportKind::RelayV2);
        assert!(relay.supported);
        assert_eq!(relay.display_origin, "https://relay.example.com");
        let relay_url = resolve_remote_target(root.path(), "peer:relay-1")
            .unwrap()
            .entry_url
            .unwrap();
        assert_eq!(relay_url.host_str(), Some("relay.example.com"));
        assert!(relay_url.fragment().unwrap().contains("relay="));
        assert!(relay_url.fragment().unwrap().contains("key=relay-secret"));

        let ssh = targets
            .iter()
            .find(|target| target.id == "peer:ssh-1")
            .unwrap();
        assert!(ssh.supported);
        assert_eq!(ssh.transport_kind, RemoteTransportKind::Ssh);
        assert!(!ssh.deletable);
        assert_eq!(ssh.kind, RemoteTargetKind::Ssh);
        assert_eq!(ssh.display_origin, "alice@server.example.com:2222");
        let ssh_config = ssh.ssh.as_ref().unwrap();
        assert_eq!(ssh_config.host, "server.example.com");
        assert_eq!(ssh_config.user.as_deref(), Some("alice"));
        assert_eq!(ssh_config.port, Some(2222));
        let ssh_resolved = resolve_remote_target(root.path(), "peer:ssh-1").unwrap();
        assert!(ssh_resolved.supported);
        assert!(ssh_resolved.entry_url.is_none());
        assert!(ssh_resolved.ssh.is_some());
        let serialized = serde_json::to_string(&targets).unwrap();
        assert!(!serialized.contains("a+b/c="));
        assert!(!serialized.contains("relay-secret"));
        assert!(!serialized.contains("ssh-secret"));
        assert_eq!(fs::read(&peer_path).unwrap(), peer_bytes);
    }

    #[test]
    fn merges_a_read_only_fallback_peers_directory_without_writing_to_it() {
        let root = tempfile::tempdir().unwrap();
        let own_dir = root.path().join("remote");
        let fallback_dir = root.path().join("codexhost");
        fs::create_dir_all(&own_dir).unwrap();
        fs::create_dir_all(&fallback_dir).unwrap();
        let own_peer = r#"[{"peerId":"shared","name":"Own","origin":"https://own.example.com","token":"own-token","enabled":true}]"#;
        let fallback_peer = r#"[
          {"peerId":"shared","name":"Fallback","origin":"https://fallback.example.com","token":"fallback-token","enabled":true},
          {"peerId":"inherited","name":"Inherited","origin":"https://inherited.example.com","token":"inherited-token","enabled":true}
        ]"#;
        fs::write(own_dir.join(PEERS_FILE), own_peer).unwrap();
        let fallback_path = fallback_dir.join(PEERS_FILE);
        fs::write(&fallback_path, fallback_peer).unwrap();

        let targets =
            list_remote_targets_with_fallback(&own_dir, Some(&fallback_dir), &test_secrets())
                .unwrap();
        let ids: Vec<&str> = targets.iter().map(|target| target.id.as_str()).collect();
        assert_eq!(ids, vec!["peer:shared", "peer:inherited"]);
        assert_eq!(targets[0].name, "Own");
        assert_eq!(targets[1].display_origin, "https://inherited.example.com");

        let resolved =
            resolve_remote_target_with_fallback(&own_dir, Some(&fallback_dir), "peer:inherited")
                .unwrap();
        assert_eq!(
            resolved.entry_url.unwrap().host_str(),
            Some("inherited.example.com")
        );
        assert_eq!(fs::read(&fallback_path).unwrap(), fallback_peer.as_bytes());
        assert!(!own_dir.join(TARGETS_FILE).exists());
        assert_eq!(
            list_remote_targets(&own_dir, &test_secrets())
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn stores_ssh_targets_without_passwords_and_keeps_legacy_records() {
        let root = tempfile::tempdir().unwrap();
        let ssh = SshTargetConfig {
            host: "gpu.example.com".into(),
            port: Some(2222),
            user: Some("ubuntu".into()),
            identity_file: Some("~/.ssh/id_ed25519".into()),
            auth_mode: Some(SshAuthMode::Key),
            remote_data_dir: None,
        };
        let saved = save_remote_target(
            root.path(),
            None,
            Some(RemoteTargetKind::Ssh),
            "GPU",
            None,
            Some(&ssh),
            &test_secrets(),
            PasswordUpdate::default(),
        )
        .unwrap();
        assert_eq!(saved.kind, RemoteTargetKind::Ssh);
        assert_eq!(saved.display_origin, "ubuntu@gpu.example.com:2222");
        assert_eq!(saved.ssh.as_ref().unwrap().host, "gpu.example.com");
        let resolved = resolve_remote_target(root.path(), &saved.id).unwrap();
        assert!(resolved.supported);
        assert!(resolved.entry_url.is_none());
        let raw = fs::read_to_string(root.path().join(TARGETS_FILE)).unwrap();
        assert!(!raw.contains("password"));
        assert!(raw.contains("\"kind\": \"ssh\""));

        let edited = save_remote_target(
            root.path(),
            Some(&saved.id),
            None,
            "GPU 2",
            None,
            Some(&SshTargetConfig {
                port: Some(2200),
                ..ssh.clone()
            }),
            &test_secrets(),
            PasswordUpdate::default(),
        )
        .unwrap();
        assert_eq!(edited.name, "GPU 2");
        assert_eq!(edited.display_origin, "ubuntu@gpu.example.com:2200");

        let invalid = save_remote_target(
            root.path(),
            None,
            Some(RemoteTargetKind::Ssh),
            "Bad",
            None,
            Some(&SshTargetConfig {
                host: "-oProxyCommand=evil".into(),
                port: None,
                user: None,
                identity_file: None,
                auth_mode: None,
                remote_data_dir: None,
            }),
            &test_secrets(),
            PasswordUpdate::default(),
        );
        assert!(invalid.is_err());

        let legacy = r#"{"version":1,"targets":[{"id":"saved:legacy","name":"Legacy","url":"https://legacy.example/#token=secret","createdAt":"2026-01-01T00:00:00Z","updatedAt":"2026-01-01T00:00:00Z"}]}"#;
        fs::write(root.path().join(TARGETS_FILE), legacy).unwrap();
        let targets = list_remote_targets(root.path(), &test_secrets()).unwrap();
        let legacy_target = targets
            .iter()
            .find(|target| target.id == "saved:legacy")
            .unwrap();
        assert_eq!(legacy_target.kind, RemoteTargetKind::Url);
        assert!(legacy_target.supported);
        assert!(legacy_target.ssh.is_none());
    }

    #[test]
    fn ssh_peers_fall_back_to_identity_file_and_reject_bad_hosts() {
        let root = tempfile::tempdir().unwrap();
        let peer_bytes = br#"[
          {
            "peerId": "ssh-key-1",
            "name": "Keyed",
            "origin": "ssh://builder@box.example.org:2200",
            "token": "x",
            "enabled": true,
            "transportKind": "ssh",
            "ssh": { "host": "box.example.org", "port": 2200, "user": "builder", "authMode": "key" },
            "sshKeyPath": "~/.codexhost/keys/id_ed25519"
          },
          {
            "peerId": "ssh-bad-1",
            "name": "Bad",
            "origin": "ssh://-oProxyCommand=evil",
            "token": "x",
            "enabled": true,
            "transportKind": "ssh",
            "ssh": { "host": "-oProxyCommand=evil" }
          }
        ]"#;
        fs::write(root.path().join(PEERS_FILE), peer_bytes).unwrap();
        let targets = list_remote_targets(root.path(), &test_secrets()).unwrap();
        let keyed = targets
            .iter()
            .find(|target| target.id == "peer:ssh-key-1")
            .unwrap();
        assert!(keyed.supported);
        assert_eq!(
            keyed.ssh.as_ref().unwrap().identity_file.as_deref(),
            Some("~/.codexhost/keys/id_ed25519")
        );
        let bad = targets
            .iter()
            .find(|target| target.id == "peer:ssh-bad-1")
            .unwrap();
        assert!(!bad.supported);
        assert!(bad.ssh.is_none());
    }

    #[test]
    fn classifies_common_remote_transports() {
        let cases = [
            ("https://host.example.com/", RemoteTransportKind::Direct),
            ("http://192.168.1.10:4400/", RemoteTransportKind::Lan),
            (
                "https://mac.tail123.ts.net/",
                RemoteTransportKind::Tailscale,
            ),
            ("https://peer.r.chost.dev/", RemoteTransportKind::Relay),
            (
                "https://app.chost.dev/#relay=x",
                RemoteTransportKind::RelayV2,
            ),
        ];
        for (raw, expected) in cases {
            assert_eq!(classify_transport(&Url::parse(raw).unwrap()), expected);
        }
    }

    #[test]
    fn probes_a_local_tcp_listener() {
        let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let accept = std::thread::spawn(move || {
            let _ = listener.accept();
        });
        let result = probe_remote_target(
            &Url::parse(&format!("http://127.0.0.1:{port}/#token=secret")).unwrap(),
        );
        assert!(result.ok);
        assert!(result.latency_ms.is_some());
        accept.join().unwrap();
    }

    #[test]
    fn lan_probe_timeout_hint_names_the_port_without_leaking_tokens() {
        let lan = Url::parse("http://192.168.1.10:4400/?token=secret").unwrap();
        let message = probe_timeout_message(&lan);
        assert_eq!(
            message,
            "Connection timed out. Check that the host firewall allows inbound TCP port 4400 and both devices are on the same network."
        );
        assert!(!message.contains("secret"));
        assert!(message.chars().count() <= 200);

        let remote = Url::parse("https://host.example.com/").unwrap();
        assert_eq!(probe_timeout_message(&remote), "Connection timed out");
    }

    #[test]
    fn loopback_timeouts_do_not_get_lan_firewall_hints() {
        for raw in [
            "http://127.0.0.1:54321/#token=secret",
            "http://127.0.0.1:4400/",
            "http://127.0.0.2:4400/",
            "http://localhost:4400/",
            "https://localhost:4400/",
            "http://[::1]:4400/",
        ] {
            let url = Url::parse(raw).unwrap();
            assert_eq!(
                lan_timeout_hint(&url, "Connection timed out."),
                None,
                "{raw}"
            );
            assert_eq!(probe_timeout_message(&url), "Connection timed out", "{raw}");
        }
        let lan = Url::parse("http://192.168.1.10:4400/?token=secret").unwrap();
        assert!(lan_timeout_hint(&lan, "Connection timed out.").is_some());
    }

    #[test]
    fn formats_utc_timestamps() {
        assert_eq!(format_unix_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_unix_utc(1_798_070_400), "2026-12-24T00:00:00Z");
    }

    #[test]
    fn reports_and_cleans_saved_passwords_without_storing_them_on_disk() {
        let root = tempfile::tempdir().unwrap();
        let secrets = test_secrets();
        let ssh = SshTargetConfig {
            host: "gpu.example.com".into(),
            port: Some(2222),
            user: Some("ubuntu".into()),
            identity_file: None,
            auth_mode: None,
            remote_data_dir: None,
        };
        let saved = save_remote_target(
            root.path(),
            None,
            Some(RemoteTargetKind::Ssh),
            "GPU",
            None,
            Some(&ssh),
            &secrets,
            PasswordUpdate {
                password: Some("saved-secret-value"),
                save: true,
                clear: false,
            },
        )
        .unwrap();
        assert_eq!(saved.has_saved_password, Some(true));
        assert_eq!(
            secrets.get_password(root.path(), &saved.id).unwrap(),
            Some("saved-secret-value".to_owned())
        );
        let raw = fs::read_to_string(root.path().join(TARGETS_FILE)).unwrap();
        assert!(!raw.contains("saved-secret-value"));

        let url = save_remote_target(
            root.path(),
            None,
            None,
            "Web",
            Some("https://studio.example/#token=secret"),
            None,
            &secrets,
            PasswordUpdate::default(),
        )
        .unwrap();
        assert_eq!(url.has_saved_password, None);
        let listed = list_remote_targets(root.path(), &secrets).unwrap();
        assert_eq!(
            listed
                .iter()
                .find(|target| target.id == saved.id)
                .unwrap()
                .has_saved_password,
            Some(true)
        );
        assert_eq!(
            listed
                .iter()
                .find(|target| target.id == url.id)
                .unwrap()
                .has_saved_password,
            None
        );

        let cleared = save_remote_target(
            root.path(),
            Some(&saved.id),
            None,
            "GPU",
            None,
            Some(&ssh),
            &secrets,
            PasswordUpdate {
                password: None,
                save: false,
                clear: true,
            },
        )
        .unwrap();
        assert_eq!(cleared.has_saved_password, Some(false));

        secrets
            .set_password(root.path(), &saved.id, "another-secret")
            .unwrap();
        delete_remote_target(root.path(), &saved.id, &secrets).unwrap();
        assert!(!secrets.has_saved_password(root.path(), &saved.id));
    }
}
