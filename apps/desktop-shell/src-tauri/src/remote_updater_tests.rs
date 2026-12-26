//! Unit tests for the `remote-only` self-updater. Everything runs against a
//! local loopback mock HTTP server; no test ever reaches the public network.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use sha2::{Digest, Sha256};

use super::MAX_MANIFEST_BYTES;
use super::engine::{
    self, is_newer, parse_manifest, resolve_source_with, target_for, validate_download_url,
};
use crate::remote_updater_install::{extract_binary, sanitize_archive_name, swap_with_backup};

struct MockRoute {
    path: String,
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl MockRoute {
    fn ok(path: &str, body: Vec<u8>) -> Self {
        Self {
            path: path.to_owned(),
            status: 200,
            headers: Vec::new(),
            body,
        }
    }

    fn redirect(path: &str, location: &str) -> Self {
        Self {
            path: path.to_owned(),
            status: 302,
            headers: vec![("Location".to_owned(), location.to_owned())],
            body: Vec::new(),
        }
    }
}

struct MockServer {
    base: String,
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn serve_connection(stream: &mut TcpStream, routes: &[MockRoute]) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 1024];
    loop {
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..read]);
        if buffer.windows(4).any(|window| window == b"\r\n\r\n") || buffer.len() > 64 * 1024 {
            break;
        }
    }
    let request = String::from_utf8_lossy(&buffer);
    let path = request
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("/")
        .to_owned();
    let route = routes.iter().find(|route| route.path == path);
    let (status, headers, body) = match route {
        Some(route) => (route.status, route.headers.clone(), route.body.clone()),
        None => (404, Vec::new(), b"not found".to_vec()),
    };
    let reason = match status {
        200 => "OK",
        302 => "Found",
        404 => "Not Found",
        _ => "Status",
    };
    let mut response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    for (name, value) in headers {
        response.push_str(&format!("{name}: {value}\r\n"));
    }
    response.push_str("\r\n");
    stream.write_all(response.as_bytes())?;
    stream.write_all(&body)?;
    stream.flush()
}

fn start_server_with(build: impl FnOnce(&str) -> Vec<MockRoute>) -> MockServer {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let base = format!("http://127.0.0.1:{port}");
    let routes = build(&base);
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);
    let handle = thread::spawn(move || {
        while !stop_flag.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = serve_connection(&mut stream, &routes);
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(_) => break,
            }
        }
    });
    MockServer {
        base,
        stop,
        handle: Some(handle),
    }
}

fn start_server(routes: Vec<MockRoute>) -> MockServer {
    start_server_with(move |_| routes)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push(HEX[usize::from(byte >> 4)] as char);
        out.push(HEX[usize::from(byte & 0x0f)] as char);
    }
    out
}

fn tar_gz_with(entries: &[(&str, &[u8], tar::EntryType)]) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for (path, data, kind) in entries {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(*kind);
        header.set_size(data.len() as u64);
        header.set_mode(if *kind == tar::EntryType::Symlink {
            0o777
        } else {
            0o755
        });
        {
            // Write the raw name so hostile fixtures (`..`/absolute) can be
            // built even though `append_data` refuses them.
            let gnu = header.as_gnu_mut().expect("GNU header");
            let bytes = path.as_bytes();
            gnu.name[..bytes.len()].copy_from_slice(bytes);
        }
        header.set_cksum();
        builder.append(&header, *data).unwrap();
    }
    let tar_bytes = builder.into_inner().unwrap();
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    encoder.write_all(&tar_bytes).unwrap();
    encoder.finish().unwrap()
}

fn zip_with(entries: &[(&str, &[u8], Option<u32>)]) -> Vec<u8> {
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut cursor);
        for (name, data, external) in entries {
            let mut options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            if let Some(external) = external {
                options = options.external_attributes(*external);
            }
            writer.start_file(*name, options).unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap();
    }
    cursor.into_inner()
}

fn manifest_json(
    base: &str,
    version: &str,
    file_name: &str,
    archive: &[u8],
    target: &str,
) -> Vec<u8> {
    serde_json::json!({
        "schemaVersion": 1,
        "product": "CodexHost Remote",
        "version": version,
        "tag": format!("remote-v{version}"),
        "publishedAt": "2026-12-26T10:00:00Z",
        "notes": "Test update",
        "targets": {
            target: {
                "archive": {
                    "fileName": file_name,
                    "url": format!("{base}/{file_name}"),
                    "bytes": archive.len(),
                    "sha256": sha256_hex(archive),
                }
            }
        }
    })
    .to_string()
    .into_bytes()
}

fn write_update_config(data_dir: &std::path::Path, manifest_url: &str) {
    std::fs::write(
        data_dir.join(super::UPDATE_CONFIG_FILE),
        serde_json::json!({ "manifestUrl": manifest_url }).to_string(),
    )
    .unwrap();
}

#[test]
fn semver_ordering_rejects_downgrades_and_identical_versions() {
    assert!(is_newer("0.58.0", "0.57.0").unwrap());
    assert!(is_newer("1.0.0", "0.99.99").unwrap());
    assert!(is_newer("0.58.0", "0.58.0-rc.1").unwrap());
    assert!(is_newer("0.57.0", "0.57.0-rc.1").unwrap());
    assert!(!is_newer("0.57.0", "0.57.0").unwrap());
    assert!(!is_newer("0.56.9", "0.57.0").unwrap());
    assert!(!is_newer("0.58.0-rc.1", "0.58.0").unwrap());
    assert!(!is_newer("0.58.0-rc.1", "0.58.0-rc.2").unwrap());
    assert!(is_newer("not-a-version", "0.57.0").is_err());
    assert!(is_newer("0.58.0", "also-bad").is_err());
}

#[test]
fn platform_targets_map_os_and_arch() {
    assert_eq!(target_for("macos", "aarch64"), Some("macos-arm64"));
    assert_eq!(target_for("macos", "x86_64"), Some("macos-x64"));
    assert_eq!(target_for("windows", "x86_64"), Some("windows-x64"));
    assert_eq!(target_for("windows", "aarch64"), Some("windows-arm64"));
    assert_eq!(target_for("linux", "x86_64"), Some("linux-x64"));
    assert_eq!(target_for("linux", "aarch64"), Some("linux-arm64"));
    assert_eq!(target_for("freebsd", "x86_64"), None);
    assert_eq!(target_for("linux", "x86"), None);
}

#[test]
fn update_source_prefers_local_config_then_compile_time_repository() {
    let root = tempfile::tempdir().unwrap();

    assert!(resolve_source_with(root.path(), None).unwrap().is_none());
    assert!(
        resolve_source_with(root.path(), Some("not a repository"))
            .unwrap()
            .is_none()
    );

    let from_repo = resolve_source_with(root.path(), Some("acme/codexhost"))
        .unwrap()
        .expect("compile-time repository should configure a manifest URL");
    assert_eq!(
        from_repo.manifest_url.as_str(),
        "https://github.com/acme/codexhost/releases/latest/download/remote-update-manifest.json"
    );
    assert!(from_repo.download_base_url.is_none());

    write_update_config(root.path(), "http://127.0.0.1:9/custom-manifest.json");
    let override_source = resolve_source_with(root.path(), Some("acme/codexhost"))
        .unwrap()
        .unwrap();
    assert_eq!(
        override_source.manifest_url.as_str(),
        "http://127.0.0.1:9/custom-manifest.json"
    );
}

#[test]
fn download_base_url_can_serve_as_manifest_and_mirror_prefix() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(
        root.path().join(super::UPDATE_CONFIG_FILE),
        serde_json::json!({ "downloadBaseUrl": "http://127.0.0.1:9/mirror" }).to_string(),
    )
    .unwrap();
    let source = resolve_source_with(root.path(), None).unwrap().unwrap();
    assert_eq!(
        source.manifest_url.as_str(),
        "http://127.0.0.1:9/mirror/remote-update-manifest.json"
    );
    let source_with_repo = resolve_source_with(root.path(), Some("acme/codexhost"))
        .unwrap()
        .unwrap();
    assert_eq!(
        source_with_repo.manifest_url.as_str(),
        "http://127.0.0.1:9/mirror/remote-update-manifest.json"
    );
    assert_eq!(
        source.download_base_url.clone().unwrap().as_str(),
        "http://127.0.0.1:9/mirror/"
    );

    std::fs::write(root.path().join(super::UPDATE_CONFIG_FILE), "{ not json").unwrap();
    assert!(resolve_source_with(root.path(), None).is_err());
}

#[test]
fn url_validation_only_allows_https_or_loopback_http() {
    assert!(validate_download_url("https://github.com/acme/codexhost/releases/x.tar.gz").is_ok());
    assert!(validate_download_url("http://127.0.0.1:8080/manifest.json").is_ok());
    assert!(validate_download_url("http://[::1]:8080/manifest.json").is_ok());
    assert!(validate_download_url("http://localhost:8080/manifest.json").is_ok());

    assert!(validate_download_url("http://example.com/manifest.json").is_err());
    assert!(validate_download_url("ftp://example.com/manifest.json").is_err());
    assert!(validate_download_url("file:///etc/passwd").is_err());
    assert!(validate_download_url("https://user:secret@github.com/x").is_err());
    assert!(validate_download_url("https://user@github.com/x").is_err());
    assert!(validate_download_url("not a url").is_err());
}

#[test]
fn manifest_validation_rejects_unsafe_or_malformed_assets() {
    let archive = tar_gz_with(&[("bin/codexhost-remote", b"new", tar::EntryType::Regular)]);
    let valid = manifest_json(
        "https://example.com",
        "9.9.9",
        "codexhost-remote.tar.gz",
        &archive,
        "linux-x64",
    );
    assert!(parse_manifest(&valid).is_ok());

    let mutate = |key_path: &[&str], value: serde_json::Value| -> Vec<u8> {
        let mut document: serde_json::Value = serde_json::from_slice(&valid).unwrap();
        let mut cursor = &mut document;
        for key in &key_path[..key_path.len() - 1] {
            cursor = &mut cursor[*key];
        }
        cursor[key_path[key_path.len() - 1]] = value;
        document.to_string().into_bytes()
    };

    assert!(parse_manifest(&mutate(&["schemaVersion"], serde_json::json!(2))).is_err());
    assert!(
        parse_manifest(&mutate(
            &["targets", "linux-x64", "archive", "sha256"],
            serde_json::json!("A".repeat(64))
        ))
        .is_err()
    );
    assert!(
        parse_manifest(&mutate(
            &["targets", "linux-x64", "archive", "sha256"],
            serde_json::json!("abc")
        ))
        .is_err()
    );
    assert!(
        parse_manifest(&mutate(
            &["targets", "linux-x64", "archive", "fileName"],
            serde_json::json!("../escape.tar.gz")
        ))
        .is_err()
    );
    assert!(
        parse_manifest(&mutate(
            &["targets", "linux-x64", "archive", "url"],
            serde_json::json!("http://example.com/a.tar.gz")
        ))
        .is_err()
    );
    assert!(parse_manifest(&mutate(&["version"], serde_json::json!("not-semver"))).is_err());
    assert!(
        parse_manifest(&mutate(
            &["targets", "linux-x64", "archive", "bytes"],
            serde_json::json!(0)
        ))
        .is_err()
    );
}

#[test]
fn check_reports_unconfigured_without_any_network_request() {
    let root = tempfile::tempdir().unwrap();
    let payload = engine::check(root.path()).unwrap();
    assert_eq!(payload.status, "unconfigured");
    assert_eq!(payload.current_version, super::CURRENT_VERSION);
    assert!(payload.latest_version.is_none());
}

#[test]
fn check_reports_up_to_date_for_the_installed_version() {
    let root = tempfile::tempdir().unwrap();
    let archive = tar_gz_with(&[("bin/codexhost-remote", b"same", tar::EntryType::Regular)]);
    let target = engine::platform_target().unwrap();
    let server = start_server_with(|base| {
        vec![MockRoute::ok(
            "/manifest.json",
            manifest_json(
                base,
                super::CURRENT_VERSION,
                "codexhost-remote.tar.gz",
                &archive,
                target,
            ),
        )]
    });
    write_update_config(root.path(), &format!("{}/manifest.json", server.base));
    let payload = engine::check(root.path()).unwrap();
    assert_eq!(payload.status, "up-to-date");
    assert_eq!(
        payload.latest_version.as_deref(),
        Some(super::CURRENT_VERSION)
    );
}

#[test]
fn check_fetches_the_manifest_and_selects_the_platform_asset() {
    let root = tempfile::tempdir().unwrap();
    let archive = tar_gz_with(&[(
        "bin/codexhost-remote",
        b"new-binary",
        tar::EntryType::Regular,
    )]);
    let target = engine::platform_target().unwrap();
    let server = start_server_with(|base| {
        vec![MockRoute::ok(
            "/manifest.json",
            manifest_json(
                base,
                "9.9.9",
                "codexhost-remote-9.9.9.tar.gz",
                &archive,
                target,
            ),
        )]
    });
    write_update_config(root.path(), &format!("{}/manifest.json", server.base));

    let payload = engine::check(root.path()).unwrap();
    assert_eq!(payload.status, "update-available");
    assert_eq!(payload.latest_version.as_deref(), Some("9.9.9"));
    assert_eq!(
        payload.asset_name.as_deref(),
        Some("codexhost-remote-9.9.9.tar.gz")
    );
    assert_eq!(payload.asset_bytes, Some(archive.len() as u64));
    assert_eq!(payload.notes.as_deref(), Some("Test update"));
    assert_eq!(
        payload.published_at.as_deref(),
        Some("2026-12-26T10:00:00Z")
    );
}

#[test]
fn redirects_to_non_https_hosts_are_refused() {
    let root = tempfile::tempdir().unwrap();
    let server = start_server(vec![MockRoute::redirect(
        "/manifest.json",
        "http://example.com/manifest.json",
    )]);
    write_update_config(root.path(), &format!("{}/manifest.json", server.base));
    let error = engine::check(root.path()).unwrap_err();
    assert!(error.contains("scheme"), "unexpected error: {error}");
}

#[test]
fn check_rejects_an_oversized_manifest() {
    let root = tempfile::tempdir().unwrap();
    let body = vec![b' '; (MAX_MANIFEST_BYTES as usize) + 1024];
    let server = start_server(vec![MockRoute::ok("/manifest.json", body)]);
    write_update_config(root.path(), &format!("{}/manifest.json", server.base));
    let error = engine::check(root.path()).unwrap_err();
    assert!(error.contains("too large"), "unexpected error: {error}");
}

#[test]
fn download_verified_accepts_verified_bytes_and_removes_tampered_ones() {
    let archive = tar_gz_with(&[("bin/codexhost-remote", b"payload", tar::EntryType::Regular)]);
    let server = start_server(vec![MockRoute::ok("/archive.tar.gz", archive.clone())]);
    let url = url::Url::parse(&format!("{}/archive.tar.gz", server.base)).unwrap();

    let good = super::ResolvedAsset {
        file_name: "codexhost-remote.tar.gz".into(),
        url: url.clone(),
        bytes: archive.len() as u64,
        sha256: sha256_hex(&archive),
    };

    let good_dir = tempfile::tempdir().unwrap();
    let staged = super::download_verified(&good, good_dir.path()).unwrap();
    assert_eq!(std::fs::read(&staged).unwrap(), archive);

    let tampered = super::ResolvedAsset {
        sha256: "0".repeat(64),
        ..good
    };
    let bad_dir = tempfile::tempdir().unwrap();
    let error = super::download_verified(&tampered, bad_dir.path()).unwrap_err();
    assert!(error.contains("SHA-256"), "unexpected error: {error}");
    let leftovers: Vec<_> = std::fs::read_dir(bad_dir.path().join("updates"))
        .unwrap()
        .flatten()
        .collect();
    assert!(leftovers.is_empty(), "staging leftovers: {leftovers:?}");
}

#[test]
fn tar_gz_extraction_returns_the_binary_and_rejects_links() {
    let root = tempfile::tempdir().unwrap();
    let archive_bytes = tar_gz_with(&[
        ("bin/", b"", tar::EntryType::Directory),
        (
            "bin/codexhost-remote",
            b"binary-content",
            tar::EntryType::Regular,
        ),
    ]);
    let archive = root.path().join("codexhost-remote.tar.gz");
    std::fs::write(&archive, &archive_bytes).unwrap();
    let dest = root.path().join("out").join("codexhost-remote");
    extract_binary(&archive, "codexhost-remote", &dest).unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), b"binary-content");

    let link_bytes = tar_gz_with(&[
        ("bin/", b"", tar::EntryType::Directory),
        (
            "bin/codexhost-remote",
            b"/etc/passwd",
            tar::EntryType::Symlink,
        ),
    ]);
    let link_archive = root.path().join("link.tar.gz");
    std::fs::write(&link_archive, &link_bytes).unwrap();
    let error = extract_binary(&link_archive, "codexhost-remote", &dest).unwrap_err();
    assert!(error.contains("link"), "unexpected error: {error}");

    let escape_bytes = tar_gz_with(&[("../escape", b"x", tar::EntryType::Regular)]);
    let escape_archive = root.path().join("escape.tar.gz");
    std::fs::write(&escape_archive, &escape_bytes).unwrap();
    let error = extract_binary(&escape_archive, "codexhost-remote", &dest).unwrap_err();
    assert!(error.contains("escapes"), "unexpected error: {error}");

    // `tar -C dir .` archives start with a `./` root directory entry.
    let rooted_bytes = tar_gz_with(&[
        ("./", b"", tar::EntryType::Directory),
        (
            "./bin/codexhost-remote",
            b"rooted-binary",
            tar::EntryType::Regular,
        ),
    ]);
    let rooted_archive = root.path().join("rooted.tar.gz");
    std::fs::write(&rooted_archive, &rooted_bytes).unwrap();
    extract_binary(&rooted_archive, "codexhost-remote", &dest).unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), b"rooted-binary");
}

#[test]
fn zip_extraction_returns_the_binary_and_rejects_traversal_and_symlinks() {
    let root = tempfile::tempdir().unwrap();
    let valid = zip_with(&[
        ("bin/codexhost-remote.exe", b"windows-binary", None),
        ("README.txt", b"readme", None),
    ]);
    let archive = root.path().join("portable.zip");
    std::fs::write(&archive, &valid).unwrap();
    let dest = root.path().join("out").join("codexhost-remote.exe");
    extract_binary(&archive, "codexhost-remote.exe", &dest).unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), b"windows-binary");

    let traversal = zip_with(&[("../evil.txt", b"x", None)]);
    let traversal_archive = root.path().join("traversal.zip");
    std::fs::write(&traversal_archive, &traversal).unwrap();
    let error = extract_binary(&traversal_archive, "codexhost-remote.exe", &dest).unwrap_err();
    assert!(error.contains("escapes"), "unexpected error: {error}");

    let absolute = zip_with(&[("/etc/evil", b"x", None)]);
    let absolute_archive = root.path().join("absolute.zip");
    std::fs::write(&absolute_archive, &absolute).unwrap();
    let error = extract_binary(&absolute_archive, "codexhost-remote.exe", &dest).unwrap_err();
    assert!(error.contains("absolute"), "unexpected error: {error}");

    let symlink = zip_with(&[(
        "bin/codexhost-remote.exe",
        b"/etc/passwd",
        Some(0o120777 << 16),
    )]);
    let symlink_archive = root.path().join("symlink.zip");
    std::fs::write(&symlink_archive, &symlink).unwrap();
    let error = extract_binary(&symlink_archive, "codexhost-remote.exe", &dest).unwrap_err();
    assert!(error.contains("symbolic link"), "unexpected error: {error}");
}

#[test]
fn archive_names_reject_absolute_drives_and_parent_segments() {
    assert_eq!(
        sanitize_archive_name("bin/codexhost-remote").unwrap(),
        vec!["bin".to_owned(), "codexhost-remote".to_owned()]
    );
    assert_eq!(
        sanitize_archive_name("./bin/x").unwrap(),
        vec!["bin".to_owned(), "x".to_owned()]
    );
    assert!(sanitize_archive_name("/etc/passwd").is_err());
    assert!(sanitize_archive_name("\\windows\\system32").is_err());
    assert!(sanitize_archive_name("C:\\temp\\x.exe").is_err());
    assert!(sanitize_archive_name("bin/../../x").is_err());
    assert!(sanitize_archive_name("").is_err());
}

#[test]
fn swap_with_backup_replaces_the_binary_and_restores_on_failure() {
    let root = tempfile::tempdir().unwrap();
    let current = root.path().join("codexhost-remote");
    let replacement = root.path().join("codexhost-remote.new");
    std::fs::write(&current, b"old").unwrap();
    std::fs::write(&replacement, b"new").unwrap();
    swap_with_backup(&current, &replacement).unwrap();
    assert_eq!(std::fs::read(&current).unwrap(), b"new");
    assert_eq!(
        std::fs::read(root.path().join("codexhost-remote.old")).unwrap(),
        b"old"
    );
    assert!(!replacement.exists());

    let missing = root.path().join("does-not-exist");
    let error = swap_with_backup(&current, &missing).unwrap_err();
    assert!(
        error.contains("Cannot install"),
        "unexpected error: {error}"
    );
    assert_eq!(std::fs::read(&current).unwrap(), b"new");
    assert!(!root.path().join("codexhost-remote.old").exists());
}

#[test]
fn startup_cleanup_removes_staging_leftovers_but_keeps_downloaded_updates() {
    let root = tempfile::tempdir().unwrap();
    let updates = root.path().join("updates");
    std::fs::create_dir_all(updates.join("staging-123-456")).unwrap();
    std::fs::write(updates.join("staging-123-456/file.tar.gz"), b"x").unwrap();
    std::fs::write(updates.join("codexhost-remote_0.58.0_amd64.deb"), b"keep").unwrap();
    crate::remote_updater_install::cleanup_stale_artifacts(root.path());
    assert!(!updates.join("staging-123-456").exists());
    assert!(updates.join("codexhost-remote_0.58.0_amd64.deb").is_file());
}

#[cfg(target_os = "linux")]
fn linux_install_fixture(
    version: &str,
) -> (
    tempfile::TempDir,
    std::path::PathBuf,
    std::path::PathBuf,
    MockServer,
) {
    let root = tempfile::tempdir().unwrap();
    let data_dir = root.path().join("data");
    let install_dir = root.path().join("bin");
    std::fs::create_dir_all(&data_dir).unwrap();
    std::fs::create_dir_all(&install_dir).unwrap();
    let current_exe = install_dir.join("codexhost-remote");
    std::fs::write(&current_exe, b"old-binary").unwrap();
    let archive = tar_gz_with(&[
        ("bin/", b"", tar::EntryType::Directory),
        (
            "bin/codexhost-remote",
            b"new-binary",
            tar::EntryType::Regular,
        ),
    ]);
    let target = engine::platform_target().unwrap();
    let server = start_server_with(|base| {
        vec![
            MockRoute::ok(
                "/manifest.json",
                manifest_json(
                    base,
                    version,
                    "codexhost-remote-9.9.9.tar.gz",
                    &archive,
                    target,
                ),
            ),
            MockRoute::ok("/codexhost-remote-9.9.9.tar.gz", archive.clone()),
        ]
    });
    write_update_config(&data_dir, &format!("{}/manifest.json", server.base));
    (root, data_dir, current_exe, server)
}

#[cfg(target_os = "linux")]
#[test]
fn linux_install_replaces_the_running_binary_end_to_end() {
    let (_root, data_dir, current_exe, _server) = linux_install_fixture("9.9.9");
    let action = engine::install(&data_dir, &current_exe, false).unwrap();
    match action {
        super::InstallAction::Launch { program, args } => {
            assert_eq!(program, current_exe);
            assert!(args.is_empty());
        }
        other => panic!("expected a launch action, got {other:?}"),
    }
    assert_eq!(std::fs::read(&current_exe).unwrap(), b"new-binary");
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&current_exe)
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o755);
    }
    let leftovers: Vec<_> = std::fs::read_dir(data_dir.join("updates"))
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name())
        .collect();
    assert!(leftovers.is_empty(), "staging leftovers: {leftovers:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn linux_install_with_explicit_data_dir_passes_it_to_the_restarted_process() {
    let (_root, data_dir, current_exe, _server) = linux_install_fixture("9.9.9");
    match engine::install(&data_dir, &current_exe, true).unwrap() {
        super::InstallAction::Launch { args, .. } => {
            assert_eq!(
                args,
                vec!["--data-dir".to_owned(), data_dir.display().to_string()]
            );
        }
        other => panic!("expected a launch action, got {other:?}"),
    }
}

#[cfg(target_os = "linux")]
#[test]
fn linux_install_reports_already_up_to_date_without_touching_the_binary() {
    let (_root, data_dir, current_exe, _server) = linux_install_fixture(super::CURRENT_VERSION);
    let error = engine::install(&data_dir, &current_exe, false).unwrap_err();
    assert!(error.contains("up to date"), "unexpected error: {error}");
    assert_eq!(std::fs::read(&current_exe).unwrap(), b"old-binary");
}
