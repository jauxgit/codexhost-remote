//! Self-update engine for the lightweight CodexHost Remote build
//! (`--features remote-only`).
//!
//! The engine resolves an update source, downloads `remote-update-manifest.json`,
//! compares SemVer versions, downloads the matching release asset with a strict
//! SHA-256 check and hands the verified file to `remote_updater_install` for an
//! in-place replacement. The full CodexHost build compiles only the minimal
//! command stubs below, so its dependency tree and behaviour stay unchanged.

#[cfg(feature = "remote-only")]
use std::collections::BTreeMap;
#[cfg(feature = "remote-only")]
use std::path::{Path, PathBuf};
#[cfg(feature = "remote-only")]
use std::time::Duration;

#[cfg(feature = "remote-only")]
use serde::Deserialize;
use serde::Serialize;
#[cfg(feature = "remote-only")]
use url::{Host, Url};

#[cfg(feature = "remote-only")]
pub(crate) const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
#[cfg(feature = "remote-only")]
pub(crate) const UPDATE_CONFIG_FILE: &str = "remote-update-config-v1.json";
#[cfg(feature = "remote-only")]
pub(crate) const UPDATE_MANIFEST_FILE: &str = "remote-update-manifest.json";
#[cfg(feature = "remote-only")]
pub(crate) const MAX_MANIFEST_BYTES: u64 = 256 * 1024;
#[cfg(feature = "remote-only")]
pub(crate) const MAX_ARCHIVE_BYTES: u64 = 128 * 1024 * 1024;
#[cfg(feature = "remote-only")]
pub(crate) const MANIFEST_TIMEOUT: Duration = Duration::from_secs(15);
#[cfg(feature = "remote-only")]
pub(crate) const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(120);

#[cfg(feature = "remote-only")]
const MAX_REDIRECTS: usize = 5;
#[cfg(feature = "remote-only")]
const UPDATE_REPOSITORY: Option<&str> = option_env!("CODEXHOST_REMOTE_UPDATE_REPOSITORY");
#[cfg(not(feature = "remote-only"))]
const UNSUPPORTED_MESSAGE: &str =
    "Automatic updates are only available in the CodexHost Remote edition";

/// Result of `check_remote_update`, shaped for the onboarding update banner.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateCheckPayload {
    pub(crate) status: String,
    pub(crate) current_version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) latest_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) published_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) asset_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) asset_bytes: Option<u64>,
}

impl UpdateCheckPayload {
    #[cfg(feature = "remote-only")]
    fn status(status: &str) -> Self {
        Self {
            status: status.to_owned(),
            current_version: CURRENT_VERSION.to_owned(),
            latest_version: None,
            notes: None,
            published_at: None,
            asset_name: None,
            asset_bytes: None,
        }
    }
}

/// Result of `install_remote_update`, shaped for the onboarding update banner
/// and the tray flow.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InstallPayload {
    pub(crate) outcome: String,
    pub(crate) message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) download_path: Option<String>,
}

/// Parsed `remote-update-manifest.json` document (schemaVersion 1).
#[cfg(feature = "remote-only")]
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Manifest {
    #[serde(rename = "schemaVersion")]
    pub(crate) schema_version: u32,
    #[serde(default)]
    pub(crate) product: Option<String>,
    pub(crate) version: String,
    #[serde(default)]
    #[allow(dead_code)]
    pub(crate) tag: Option<String>,
    #[serde(default, rename = "publishedAt")]
    pub(crate) published_at: Option<String>,
    #[serde(default)]
    pub(crate) notes: Option<String>,
    #[serde(default)]
    pub(crate) targets: BTreeMap<String, TargetAssets>,
}

/// Assets published for one platform target.
#[cfg(feature = "remote-only")]
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TargetAssets {
    #[serde(default)]
    pub(crate) archive: Option<Asset>,
    #[serde(default)]
    pub(crate) deb: Option<Asset>,
    #[serde(default)]
    pub(crate) installer: Option<Asset>,
    #[serde(default)]
    pub(crate) portable: Option<Asset>,
    #[serde(default)]
    pub(crate) dmg: Option<Asset>,
}

#[cfg(feature = "remote-only")]
impl TargetAssets {
    fn all(&self) -> [Option<&Asset>; 5] {
        [
            self.archive.as_ref(),
            self.deb.as_ref(),
            self.installer.as_ref(),
            self.portable.as_ref(),
            self.dmg.as_ref(),
        ]
    }
}

/// One downloadable release asset listed in the manifest.
#[cfg(feature = "remote-only")]
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Asset {
    pub(crate) file_name: String,
    pub(crate) url: String,
    pub(crate) bytes: u64,
    pub(crate) sha256: String,
}

/// Asset with a validated download URL (after optional mirror rewriting).
#[cfg(feature = "remote-only")]
#[derive(Clone, Debug)]
pub(crate) struct ResolvedAsset {
    pub(crate) file_name: String,
    pub(crate) url: Url,
    pub(crate) bytes: u64,
    pub(crate) sha256: String,
}

#[cfg(feature = "remote-only")]
mod engine {
    use super::*;
    use std::fs;
    use std::io::{Read, Write};
    use std::sync::Arc;

    use sha2::{Digest, Sha256};

    #[derive(Debug, Default, Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct UpdateConfig {
        #[serde(default)]
        manifest_url: Option<String>,
        #[serde(default)]
        download_base_url: Option<String>,
    }

    #[derive(Clone, Debug)]
    pub(crate) struct UpdateSource {
        pub(crate) manifest_url: Url,
        pub(crate) download_base_url: Option<Url>,
    }

    /// What the caller must do after a verified install step.
    #[derive(Clone, Debug)]
    pub(crate) enum InstallAction {
        /// Start `program` with `args` and exit the current process.
        Launch { program: PathBuf, args: Vec<String> },
        /// The update was downloaded and verified but needs a manual step.
        #[cfg_attr(target_os = "windows", allow(dead_code))]
        ManualRequired {
            message: String,
            download_path: PathBuf,
        },
    }

    /// Maps `(os, arch)` to the manifest target key.
    pub(crate) fn target_for(os: &str, arch: &str) -> Option<&'static str> {
        match (os, arch) {
            ("macos", "aarch64") => Some("macos-arm64"),
            ("macos", "x86_64") => Some("macos-x64"),
            ("windows", "x86_64") => Some("windows-x64"),
            ("windows", "aarch64") => Some("windows-arm64"),
            ("linux", "x86_64") => Some("linux-x64"),
            ("linux", "aarch64") => Some("linux-arm64"),
            _ => None,
        }
    }

    pub(crate) fn platform_target() -> Result<&'static str, String> {
        target_for(std::env::consts::OS, std::env::consts::ARCH).ok_or_else(|| {
            format!(
                "Automatic updates are not supported on {}/{}",
                std::env::consts::OS,
                std::env::consts::ARCH
            )
        })
    }

    fn is_loopback_url(url: &Url) -> bool {
        match url.host() {
            Some(Host::Ipv4(address)) => address.is_loopback(),
            Some(Host::Ipv6(address)) => address.is_loopback(),
            Some(Host::Domain(domain)) => domain.eq_ignore_ascii_case("localhost"),
            None => false,
        }
    }

    /// Accepts HTTPS URLs, and plain HTTP only when the host is loopback
    /// (used by local tests and explicit loopback mirror configuration).
    pub(crate) fn validate_download_url(raw: &str) -> Result<Url, String> {
        let trimmed = raw.trim();
        let url = Url::parse(trimmed).map_err(|error| format!("Invalid update URL: {error}"))?;
        match url.scheme() {
            "https" => {}
            "http" if is_loopback_url(&url) => {}
            other => {
                return Err(format!(
                    "Refusing update URL with unsupported scheme \"{other}\""
                ));
            }
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err("Refusing update URL with embedded credentials".into());
        }
        if url.host_str().is_none() {
            return Err("Update URL has no host".into());
        }
        Ok(url)
    }

    fn normalize_base_url(raw: &str) -> Result<Url, String> {
        let mut url = validate_download_url(raw)?;
        if !url.path().ends_with('/') {
            let path = format!("{}/", url.path());
            url.set_path(&path);
        }
        url.set_query(None);
        url.set_fragment(None);
        Ok(url)
    }

    /// Only `owner/repo` is accepted, so a bad compile-time value cannot
    /// redirect updates to an arbitrary URL.
    pub(crate) fn valid_repository(raw: &str) -> Option<&str> {
        let trimmed = raw.trim();
        let mut parts = trimmed.split('/');
        let owner = parts.next()?;
        let repo = parts.next()?;
        if parts.next().is_some() {
            return None;
        }
        let valid = |part: &str| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part.len() <= 100
                && part
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
        };
        (valid(owner) && valid(repo)).then_some(trimmed)
    }

    fn default_manifest_url(repository: &str) -> Result<Url, String> {
        Url::parse(&format!(
            "https://github.com/{repository}/releases/latest/download/{UPDATE_MANIFEST_FILE}"
        ))
        .map_err(|error| format!("Cannot build the update manifest URL: {error}"))
    }

    fn read_config(data_dir: &Path) -> Result<UpdateConfig, String> {
        let path = data_dir.join(UPDATE_CONFIG_FILE);
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text)
                .map_err(|error| format!("{} is invalid: {error}", path.display())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Ok(UpdateConfig::default())
            }
            Err(error) => Err(format!("Cannot read {}: {error}", path.display())),
        }
    }

    pub(crate) fn resolve_source_with(
        data_dir: &Path,
        repository: Option<&str>,
    ) -> Result<Option<UpdateSource>, String> {
        let config = read_config(data_dir)?;
        let manifest_override = config
            .manifest_url
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let download_base_url = match config
            .download_base_url
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            Some(raw) => Some(normalize_base_url(raw)?),
            None => None,
        };
        let manifest_url = match manifest_override {
            Some(raw) => validate_download_url(raw)?,
            None => match &download_base_url {
                Some(base) => base
                    .join(UPDATE_MANIFEST_FILE)
                    .map_err(|error| format!("Invalid update mirror URL: {error}"))?,
                None => match repository.and_then(valid_repository) {
                    Some(repo) => default_manifest_url(repo)?,
                    None => return Ok(None),
                },
            },
        };
        Ok(Some(UpdateSource {
            manifest_url,
            download_base_url,
        }))
    }

    pub(crate) fn resolve_source(data_dir: &Path) -> Result<Option<UpdateSource>, String> {
        resolve_source_with(data_dir, UPDATE_REPOSITORY)
    }

    fn valid_file_name(name: &str) -> bool {
        !name.is_empty()
            && name.len() <= 128
            && !name.starts_with('.')
            && !name.contains(['/', '\\', ':'])
            && !name.chars().any(|ch| ch.is_control())
    }

    fn valid_sha256(value: &str) -> bool {
        value.len() == 64
            && value
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    }

    impl Asset {
        fn validate(&self, target: &str) -> Result<(), String> {
            if !valid_file_name(&self.file_name) {
                return Err(format!(
                    "The update manifest has an unsafe file name for {target}: {}",
                    self.file_name
                ));
            }
            if !valid_sha256(&self.sha256) {
                return Err(format!(
                    "The update manifest has an invalid sha256 for {}",
                    self.file_name
                ));
            }
            if self.bytes == 0 || self.bytes > MAX_ARCHIVE_BYTES {
                return Err(format!(
                    "The update manifest has an invalid size for {}",
                    self.file_name
                ));
            }
            validate_download_url(&self.url)?;
            Ok(())
        }

        pub(crate) fn resolve(&self, source: &UpdateSource) -> Result<ResolvedAsset, String> {
            let url = match &source.download_base_url {
                Some(base) => base
                    .join(&self.file_name)
                    .map_err(|error| format!("Invalid update mirror URL: {error}"))?,
                None => validate_download_url(&self.url)?,
            };
            let url = validate_download_url(url.as_str())?;
            Ok(ResolvedAsset {
                file_name: self.file_name.clone(),
                url,
                bytes: self.bytes,
                sha256: self.sha256.clone(),
            })
        }
    }

    pub(crate) fn parse_manifest(bytes: &[u8]) -> Result<Manifest, String> {
        let manifest: Manifest = serde_json::from_slice(bytes)
            .map_err(|error| format!("Invalid update manifest: {error}"))?;
        if manifest.schema_version != 1 {
            return Err(format!(
                "Unsupported update manifest schemaVersion {}",
                manifest.schema_version
            ));
        }
        if manifest
            .product
            .as_deref()
            .is_some_and(|product| product != "CodexHost Remote")
        {
            return Err("The update manifest belongs to a different product".into());
        }
        semver::Version::parse(manifest.version.trim())
            .map_err(|error| format!("Invalid update manifest version: {error}"))?;
        for (target, assets) in &manifest.targets {
            for asset in assets.all().into_iter().flatten() {
                asset.validate(target)?;
            }
        }
        Ok(manifest)
    }

    /// True when `latest` is a strictly newer SemVer than `current`.
    pub(crate) fn is_newer(latest: &str, current: &str) -> Result<bool, String> {
        let latest = semver::Version::parse(latest.trim())
            .map_err(|error| format!("Invalid update version: {error}"))?;
        let current = semver::Version::parse(current.trim())
            .map_err(|error| format!("Invalid current version: {error}"))?;
        Ok(latest > current)
    }

    fn http_agent(timeout: Duration) -> ureq::Agent {
        // ring is the pure-Rust crypto backend that ureq's rustls feature can
        // use without aws-lc-rs (which needs cmake/C tooling). rustls marks
        // this provider deprecated only because it lacks post-quantum KEX.
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::Rustls)
            .unversioned_rustls_crypto_provider(provider)
            .build();
        ureq::Agent::config_builder()
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(timeout))
            .tls_config(tls)
            .user_agent(format!("CodexHost-Remote/{CURRENT_VERSION}"))
            .build()
            .new_agent()
    }

    fn next_redirect_url(current: &Url, location: &str) -> Result<Url, String> {
        let next = current
            .join(location)
            .map_err(|error| format!("Invalid update redirect: {error}"))?;
        validate_download_url(next.as_str())
    }

    fn fetch_bytes(url: &Url, max_bytes: u64, timeout: Duration) -> Result<Vec<u8>, String> {
        let mut current = url.clone();
        for _ in 0..MAX_REDIRECTS {
            let agent = http_agent(timeout);
            let mut response = agent
                .get(current.as_str())
                .call()
                .map_err(|error| format!("Update request failed: {error}"))?;
            let status = response.status().as_u16();
            if (300..400).contains(&status) {
                let location = response
                    .headers()
                    .get("location")
                    .and_then(|value| value.to_str().ok())
                    .ok_or_else(|| "Update redirect is missing a Location header".to_owned())?;
                current = next_redirect_url(&current, location)?;
                continue;
            }
            if status != 200 {
                return Err(format!("Update server returned HTTP {status}"));
            }
            if let Some(length) = response
                .body()
                .content_length()
                .filter(|length| *length > max_bytes)
            {
                return Err(format!(
                    "Update response is too large ({length} bytes, limit {max_bytes})"
                ));
            }
            let mut body = response
                .body_mut()
                .with_config()
                .limit(max_bytes)
                .read_to_vec()
                .map_err(|error| match error {
                    ureq::Error::BodyExceedsLimit(limit) => {
                        format!("Update response exceeds the {limit}-byte limit")
                    }
                    other => format!("Cannot read the update response: {other}"),
                })?;
            return Ok(std::mem::take(&mut body));
        }
        Err("Update request exceeded the redirect limit".into())
    }

    fn hex_digest(digest: &[u8]) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut out = String::with_capacity(digest.len() * 2);
        for byte in digest {
            out.push(HEX[usize::from(byte >> 4)] as char);
            out.push(HEX[usize::from(byte & 0x0f)] as char);
        }
        out
    }

    fn stream_download(
        url: &Url,
        dest: &Path,
        expected_sha256: &str,
        timeout: Duration,
    ) -> Result<(), String> {
        let mut current = url.clone();
        for _ in 0..MAX_REDIRECTS {
            let agent = http_agent(timeout);
            let mut response = agent
                .get(current.as_str())
                .call()
                .map_err(|error| format!("Update download failed: {error}"))?;
            let status = response.status().as_u16();
            if (300..400).contains(&status) {
                let location = response
                    .headers()
                    .get("location")
                    .and_then(|value| value.to_str().ok())
                    .ok_or_else(|| "Update redirect is missing a Location header".to_owned())?;
                current = next_redirect_url(&current, location)?;
                continue;
            }
            if status != 200 {
                return Err(format!("Update download returned HTTP {status}"));
            }
            if let Some(length) = response
                .body()
                .content_length()
                .filter(|length| *length > MAX_ARCHIVE_BYTES)
            {
                return Err(format!(
                    "The update download is too large ({length} bytes, limit {MAX_ARCHIVE_BYTES})"
                ));
            }
            let mut reader = response.body_mut().as_reader();
            let mut file = fs::File::create(dest)
                .map_err(|error| format!("Cannot create {}: {error}", dest.display()))?;
            let mut hasher = Sha256::new();
            let mut buffer = [0_u8; 64 * 1024];
            let mut total = 0_u64;
            loop {
                let read = reader
                    .read(&mut buffer)
                    .map_err(|error| format!("Cannot read the update download: {error}"))?;
                if read == 0 {
                    break;
                }
                total += read as u64;
                if total > MAX_ARCHIVE_BYTES {
                    drop(file);
                    let _ = fs::remove_file(dest);
                    return Err(format!(
                        "The update download exceeds the {MAX_ARCHIVE_BYTES}-byte limit"
                    ));
                }
                hasher.update(&buffer[..read]);
                file.write_all(&buffer[..read])
                    .map_err(|error| format!("Cannot write {}: {error}", dest.display()))?;
            }
            let _ = file.sync_all();
            drop(file);
            let actual = hex_digest(&hasher.finalize());
            if actual != expected_sha256 {
                let _ = fs::remove_file(dest);
                return Err(format!(
                    "The update download failed SHA-256 verification (expected {expected_sha256}, got {actual})"
                ));
            }
            return Ok(());
        }
        Err("Update download exceeded the redirect limit".into())
    }

    fn staging_suffix() -> String {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or_default();
        format!("{}-{nanos}", std::process::id())
    }

    /// Downloads `asset` into a fresh staging directory under
    /// `<data_dir>/updates/` and verifies its SHA-256. The caller owns the
    /// returned file and may remove its parent directory afterwards.
    pub(crate) fn download_verified(
        asset: &ResolvedAsset,
        data_dir: &Path,
    ) -> Result<PathBuf, String> {
        let updates = data_dir.join("updates");
        fs::create_dir_all(&updates)
            .map_err(|error| format!("Cannot create {}: {error}", updates.display()))?;
        let staging = updates.join(format!("staging-{}", staging_suffix()));
        fs::create_dir_all(&staging)
            .map_err(|error| format!("Cannot create {}: {error}", staging.display()))?;
        let dest = staging.join(&asset.file_name);
        if let Err(error) = stream_download(&asset.url, &dest, &asset.sha256, DOWNLOAD_TIMEOUT) {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }
        Ok(dest)
    }

    fn primary_asset(assets: &TargetAssets) -> Result<Asset, String> {
        #[cfg(target_os = "linux")]
        {
            assets.archive.clone().ok_or_else(|| {
                "The update manifest does not provide a Linux archive for this platform".to_owned()
            })
        }
        #[cfg(target_os = "windows")]
        {
            assets
                .installer
                .clone()
                .or_else(|| assets.portable.clone())
                .ok_or_else(|| {
                    "The update manifest does not provide a Windows package for this platform"
                        .to_owned()
                })
        }
        #[cfg(target_os = "macos")]
        {
            assets.dmg.clone().ok_or_else(|| {
                "The update manifest does not provide a macOS disk image for this platform"
                    .to_owned()
            })
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            let _ = assets;
            Err("Automatic updates are not supported on this platform".into())
        }
    }

    pub(crate) fn check(data_dir: &Path) -> Result<UpdateCheckPayload, String> {
        let Some(source) = resolve_source(data_dir)? else {
            return Ok(UpdateCheckPayload::status("unconfigured"));
        };
        let bytes = fetch_bytes(&source.manifest_url, MAX_MANIFEST_BYTES, MANIFEST_TIMEOUT)?;
        let manifest = parse_manifest(&bytes)?;
        let mut payload = UpdateCheckPayload::status("up-to-date");
        payload.latest_version = Some(manifest.version.clone());
        if !is_newer(&manifest.version, CURRENT_VERSION)? {
            return Ok(payload);
        }
        let target = platform_target()?;
        let assets = manifest
            .targets
            .get(target)
            .ok_or_else(|| format!("The update manifest has no assets for {target}"))?;
        let asset = primary_asset(assets)?;
        let resolved = asset.resolve(&source)?;
        payload.status = "update-available".into();
        payload.notes = manifest.notes.clone();
        payload.published_at = manifest.published_at.clone();
        payload.asset_name = Some(resolved.file_name);
        payload.asset_bytes = Some(resolved.bytes);
        Ok(payload)
    }

    pub(crate) fn install(
        data_dir: &Path,
        current_exe: &Path,
        explicit_data_dir: bool,
    ) -> Result<InstallAction, String> {
        let Some(source) = resolve_source(data_dir)? else {
            return Err(
                "Automatic updates are not configured for this CodexHost Remote build".into(),
            );
        };
        let bytes = fetch_bytes(&source.manifest_url, MAX_MANIFEST_BYTES, MANIFEST_TIMEOUT)?;
        let manifest = parse_manifest(&bytes)?;
        if !is_newer(&manifest.version, CURRENT_VERSION)? {
            return Err(format!(
                "CodexHost Remote {CURRENT_VERSION} is already up to date"
            ));
        }
        let target = platform_target()?;
        let assets = manifest
            .targets
            .get(target)
            .ok_or_else(|| format!("The update manifest has no assets for {target}"))?;
        crate::remote_updater_install::install_platform(
            data_dir,
            current_exe,
            explicit_data_dir,
            &source,
            assets,
        )
    }
}

#[cfg(feature = "remote-only")]
pub(crate) use engine::{InstallAction, UpdateSource, download_verified};

#[cfg(feature = "remote-only")]
pub(crate) fn launch_after_install(
    app: &tauri::AppHandle,
    program: PathBuf,
    args: Vec<String>,
) -> Result<(), String> {
    crate::remote_updater_install::prepare_restart(app);
    if let Err(error) = crate::remote_updater_install::spawn_detached(&program, &args) {
        // `prepare_restart` already tore down the SSH tunnel and instance record;
        // exit after a brief grace so the error surfaces without leaving a zombie
        // process holding the instance lock file.
        let handle = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            handle.exit(1);
        });
        return Err(format!(
            "{error}. Restart CodexHost Remote manually to finish updating."
        ));
    }
    Ok(())
}

#[cfg(feature = "remote-only")]
fn format_size(bytes: u64) -> String {
    const MIB: f64 = 1024.0 * 1024.0;
    if bytes as f64 >= MIB {
        format!("{:.1} MB", bytes as f64 / MIB)
    } else {
        format!("{:.0} KB", (bytes as f64 / 1024.0).max(1.0))
    }
}

#[cfg(feature = "remote-only")]
fn error_dialog(app: &tauri::AppHandle, zh: bool, message: &str) {
    use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
    let text = if zh {
        format!("检查或安装更新失败：{message}")
    } else {
        format!("Update check or installation failed: {message}")
    };
    app.dialog()
        .message(text)
        .title(crate::remote_edition::APP_DISPLAY_NAME)
        .kind(MessageDialogKind::Error)
        .show(|_| {});
}

#[cfg(feature = "remote-only")]
fn offer_releases_page(app: &tauri::AppHandle, zh: bool, detail: &str) {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
    let text = if zh {
        format!("{detail}\n\n是否打开发布页面？")
    } else {
        format!("{detail}\n\nOpen the releases page?")
    };
    app.dialog()
        .message(text)
        .title(crate::remote_edition::APP_DISPLAY_NAME)
        .buttons(MessageDialogButtons::OkCancel)
        .show(move |confirmed| {
            if !confirmed {
                return;
            }
            tauri::async_runtime::spawn(async move {
                let _ =
                    tauri::async_runtime::spawn_blocking(crate::remote_edition::open_releases_page)
                        .await;
            });
        });
}

#[cfg(feature = "remote-only")]
async fn run_tray_install(app: tauri::AppHandle, zh: bool, data_dir: PathBuf, explicit: bool) {
    use tauri_plugin_dialog::DialogExt;
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let current_exe = std::env::current_exe()
            .map_err(|error| format!("Cannot locate the CodexHost Remote executable: {error}"))?;
        engine::install(&data_dir, &current_exe, explicit)
    })
    .await;
    match outcome {
        Ok(Ok(InstallAction::Launch { program, args })) => {
            if let Err(error) = launch_after_install(&app, program, args) {
                error_dialog(&app, zh, &error);
            } else {
                app.exit(0);
            }
        }
        Ok(Ok(InstallAction::ManualRequired {
            message,
            download_path,
        })) => {
            let path = download_path.display().to_string();
            let text = if zh {
                format!("更新已下载到：\n{path}\n\n{message}\n\n是否打开更新目录？")
            } else {
                format!("The update was saved to:\n{path}\n\n{message}\n\nOpen the update folder?")
            };
            app.dialog()
                .message(text)
                .title(crate::remote_edition::APP_DISPLAY_NAME)
                .buttons(tauri_plugin_dialog::MessageDialogButtons::OkCancel)
                .show(move |confirmed| {
                    if !confirmed {
                        return;
                    }
                    if let Some(dir) = download_path.parent() {
                        let dir = dir.to_string_lossy().into_owned();
                        tauri::async_runtime::spawn(async move {
                            let _ = tauri::async_runtime::spawn_blocking(move || {
                                let _ = codexhost_platform::open_external_url(&dir);
                            })
                            .await;
                        });
                    }
                });
        }
        Ok(Err(error)) => error_dialog(&app, zh, &error),
        Err(error) => error_dialog(&app, zh, &error.to_string()),
    }
}

/// Native tray "Check for Updates" flow for the `remote-only` edition.
#[cfg(feature = "remote-only")]
pub(crate) fn check_for_updates_from_tray(app: &tauri::AppHandle) {
    use tauri::Manager;
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

    let shell = app.state::<crate::Shell>();
    let data_dir = shell.launcher.data_dir.clone();
    let explicit = shell.launcher.explicit_data_dir();
    let zh = shell.locale.starts_with("zh");
    let handle = app.clone();

    tauri::async_runtime::spawn(async move {
        let outcome = tauri::async_runtime::spawn_blocking({
            let dir = data_dir.clone();
            move || engine::check(&dir)
        })
        .await;
        let payload = match outcome {
            Ok(Ok(payload)) => payload,
            Ok(Err(error)) => {
                offer_releases_page(&handle, zh, &error);
                return;
            }
            Err(error) => {
                offer_releases_page(&handle, zh, &error.to_string());
                return;
            }
        };
        match payload.status.as_str() {
            "up-to-date" => {
                let message = if zh {
                    format!("已是最新版本（v{}）。", payload.current_version)
                } else {
                    format!(
                        "CodexHost Remote is up to date (v{}).",
                        payload.current_version
                    )
                };
                handle
                    .dialog()
                    .message(message)
                    .title(crate::remote_edition::APP_DISPLAY_NAME)
                    .kind(MessageDialogKind::Info)
                    .show(|_| {});
            }
            "unconfigured" => {
                let detail = if zh {
                    "当前未配置自动更新源。"
                } else {
                    "Automatic updates are not configured for this build."
                };
                offer_releases_page(&handle, zh, detail);
            }
            "update-available" => {
                let version = payload.latest_version.clone().unwrap_or_default();
                let size = payload
                    .asset_bytes
                    .map(format_size)
                    .unwrap_or_else(|| "?".into());
                let notes = payload.notes.as_deref().unwrap_or("").trim();
                let message = if zh {
                    let notes = if notes.is_empty() {
                        String::new()
                    } else {
                        format!("\n\n{notes}")
                    };
                    format!("发现新版本 v{version}（{size}）。{notes}\n\n是否立即下载并安装？")
                } else {
                    let notes = if notes.is_empty() {
                        String::new()
                    } else {
                        format!("\n\n{notes}")
                    };
                    format!(
                        "A new version v{version} ({size}) is available.{notes}\n\nDownload, install and restart now?"
                    )
                };
                let next = handle.clone();
                handle
                    .dialog()
                    .message(message)
                    .title(crate::remote_edition::APP_DISPLAY_NAME)
                    .buttons(MessageDialogButtons::OkCancel)
                    .show(move |confirmed| {
                        if !confirmed {
                            return;
                        }
                        let app = next.clone();
                        let dir = data_dir.clone();
                        tauri::async_runtime::spawn(async move {
                            run_tray_install(app, zh, dir, explicit).await;
                        });
                    });
            }
            _ => {}
        }
    });
}

#[cfg(not(feature = "remote-only"))]
pub(crate) fn check_for_updates_from_tray(_app: &tauri::AppHandle) {}

#[tauri::command]
pub(crate) async fn check_remote_update(
    webview: tauri::Webview,
    shell: tauri::State<'_, crate::Shell>,
) -> Result<UpdateCheckPayload, String> {
    #[cfg(feature = "remote-only")]
    {
        crate::remote_mode::require_embedded_onboarding(&webview, &shell)?;
        let data_dir = shell.launcher.data_dir.clone();
        tauri::async_runtime::spawn_blocking(move || engine::check(&data_dir))
            .await
            .map_err(|error| format!("Update check task failed: {error}"))?
    }
    #[cfg(not(feature = "remote-only"))]
    {
        let _ = (&webview, &shell);
        Err(UNSUPPORTED_MESSAGE.to_owned())
    }
}

#[tauri::command]
pub(crate) async fn install_remote_update(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    shell: tauri::State<'_, crate::Shell>,
) -> Result<InstallPayload, String> {
    #[cfg(feature = "remote-only")]
    {
        crate::remote_mode::require_embedded_onboarding(&webview, &shell)?;
        let data_dir = shell.launcher.data_dir.clone();
        let explicit = shell.launcher.explicit_data_dir();
        let current_exe = std::env::current_exe()
            .map_err(|error| format!("Cannot locate the CodexHost Remote executable: {error}"))?;
        let action = tauri::async_runtime::spawn_blocking(move || {
            engine::install(&data_dir, &current_exe, explicit)
        })
        .await
        .map_err(|error| format!("Update installation task failed: {error}"))??;
        match action {
            InstallAction::Launch { program, args } => {
                launch_after_install(&app, program, args)?;
                let handle = app.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(150));
                    handle.exit(0);
                });
                Ok(InstallPayload {
                    outcome: "restarting".into(),
                    message: "CodexHost Remote is restarting to finish the update.".into(),
                    download_path: None,
                })
            }
            InstallAction::ManualRequired {
                message,
                download_path,
            } => Ok(InstallPayload {
                outcome: "manual-required".into(),
                message,
                download_path: Some(download_path.display().to_string()),
            }),
        }
    }
    #[cfg(not(feature = "remote-only"))]
    {
        let _ = (&app, &webview, &shell);
        Err(UNSUPPORTED_MESSAGE.to_owned())
    }
}

#[cfg(all(test, feature = "remote-only"))]
#[path = "remote_updater_tests.rs"]
mod tests;
