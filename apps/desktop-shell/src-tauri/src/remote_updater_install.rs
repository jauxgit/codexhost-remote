//! Platform install, archive extraction and restart hand-off for the
//! lightweight CodexHost Remote self-updater (`--features remote-only`).
//!
//! Every archive entry is validated before anything is written: absolute
//! paths, drive letters, `..` segments, symbolic links and hard links are
//! rejected. Nothing in this module touches the installed application until
//! the downloaded asset has passed its SHA-256 check in `remote_updater`.

#![cfg(feature = "remote-only")]

use std::fs;
#[cfg(any(target_os = "linux", target_os = "windows", test))]
use std::fs::File;
#[cfg(any(target_os = "linux", target_os = "windows", test))]
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::remote_updater::{InstallAction, TargetAssets, UpdateSource, download_verified};

/// Upper bound for the extracted application binary (zip-bomb guard).
#[cfg(any(target_os = "linux", target_os = "windows", test))]
pub(crate) const MAX_BINARY_BYTES: u64 = 64 * 1024 * 1024;
#[cfg(target_os = "linux")]
const LINUX_BINARY_NAME: &str = "codexhost-remote";
#[cfg(target_os = "windows")]
const WINDOWS_BINARY_NAME: &str = "codexhost-remote.exe";
#[cfg(target_os = "macos")]
const MACOS_BUNDLE_NAME: &str = "CodexHost Remote.app";

/// Removes leftovers from a previous in-place update. Best effort, called once
/// during `remote-only` startup after this process owns the data directory.
pub(crate) fn cleanup_stale_artifacts(data_dir: &Path) {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(backup) = old_binary_path(&exe).filter(|backup| backup.is_file()) {
            let _ = fs::remove_file(&backup);
        }
        #[cfg(target_os = "windows")]
        if let Some(parent) = exe.parent() {
            let pending = parent.join(format!(".{WINDOWS_BINARY_NAME}.new"));
            if pending.is_file() {
                let _ = fs::remove_file(&pending);
            }
        }
    }
    let updates = data_dir.join("updates");
    let Ok(entries) = fs::read_dir(&updates) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if name.starts_with("staging-") {
            let path = entry.path();
            if path.is_dir() {
                let _ = fs::remove_dir_all(&path);
            } else {
                let _ = fs::remove_file(&path);
            }
        }
    }
}

/// Stops background services and releases the single-instance lock before a
/// replacement process starts.
///
/// The restarted process retries `instance::claim` for three seconds; because
/// the activation record is already removed it never forwards to (or is
/// mistaken for) the exiting instance and becomes primary as soon as this
/// process exits and releases the lock file.
pub(crate) fn prepare_restart(app: &tauri::AppHandle) {
    use tauri::Manager;
    crate::remote_ssh::shutdown();
    if let Some(ready) = app.try_state::<crate::readiness::ShellReady>() {
        ready.remove_if_owned();
    }
    if let Some(instance) = app.try_state::<crate::instance::PrimaryInstance>() {
        instance.shutdown();
    }
}

/// Starts the replacement process (or installer) detached from this one.
pub(crate) fn spawn_detached(program: &Path, args: &[String]) -> Result<(), String> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Cannot start {}: {error}", program.display()))
}

/// Normalises an archive entry path into its safe relative components.
pub(crate) fn sanitize_archive_name(raw: &str) -> Result<Vec<String>, String> {
    if raw.is_empty() {
        return Err("The update archive contains an empty entry name".into());
    }
    if raw.starts_with('/') || raw.starts_with('\\') {
        return Err(format!(
            "The update archive contains an absolute entry: {raw}"
        ));
    }
    let mut parts = Vec::new();
    for part in raw.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err(format!(
                "The update archive entry escapes its root directory: {raw}"
            ));
        }
        if part.contains(':') {
            return Err(format!(
                "The update archive entry contains a drive letter: {raw}"
            ));
        }
        if part.chars().any(|ch| ch.is_control()) {
            return Err(format!(
                "The update archive entry contains control characters: {raw:?}"
            ));
        }
        parts.push(part.to_owned());
    }
    if parts.is_empty() {
        return Err(format!("The update archive entry has no name: {raw}"));
    }
    Ok(parts)
}

/// True for a directory entry that only names the archive root (`./`, `/`
/// after validation, or an empty name), which is common in `tar -C dir .`
/// archives and carries no path to validate.
#[cfg(any(target_os = "linux", target_os = "windows", test))]
fn is_archive_root_entry(raw: &str) -> bool {
    raw.split(['/', '\\'])
        .all(|part| part.is_empty() || part == ".")
}

#[cfg(any(target_os = "linux", target_os = "windows", test))]
fn write_entry_bounded(reader: &mut impl Read, dest: &Path, limit: u64) -> Result<u64, String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Cannot create {}: {error}", parent.display()))?;
    }
    let mut file =
        File::create(dest).map_err(|error| format!("Cannot create {}: {error}", dest.display()))?;
    let mut limited = reader.take(limit.saturating_add(1));
    let mut buffer = [0_u8; 64 * 1024];
    let mut total = 0_u64;
    loop {
        let read = limited
            .read(&mut buffer)
            .map_err(|error| format!("Cannot read the update archive entry: {error}"))?;
        if read == 0 {
            break;
        }
        total += read as u64;
        if total > limit {
            drop(file);
            let _ = fs::remove_file(dest);
            return Err(format!(
                "The update archive entry exceeds the {limit}-byte limit"
            ));
        }
        file.write_all(&buffer[..read])
            .map_err(|error| format!("Cannot write {}: {error}", dest.display()))?;
    }
    let _ = file.sync_all();
    Ok(total)
}

#[cfg(any(target_os = "linux", target_os = "windows", test))]
fn extract_from_tar_gz(archive: &Path, binary_name: &str, dest: &Path) -> Result<(), String> {
    let file = File::open(archive)
        .map_err(|error| format!("Cannot open {}: {error}", archive.display()))?;
    let decoder = flate2::read::GzDecoder::new(std::io::BufReader::new(file));
    let mut tar = tar::Archive::new(decoder);
    let entries = tar
        .entries()
        .map_err(|error| format!("Cannot read the update archive: {error}"))?;
    let mut extracted = false;
    for entry in entries {
        let mut entry =
            entry.map_err(|error| format!("Cannot read the update archive: {error}"))?;
        let entry_type = entry.header().entry_type();
        if entry_type.is_pax_global_extensions() || entry_type.is_pax_local_extensions() {
            continue;
        }
        let raw = entry
            .path()
            .map_err(|error| format!("Invalid update archive entry: {error}"))?;
        let raw = raw
            .to_str()
            .ok_or_else(|| "The update archive entry path is not valid UTF-8".to_owned())?;
        if entry_type.is_symlink() || entry_type.is_hard_link() {
            return Err(format!(
                "The update archive contains a link entry that is not allowed: {raw}"
            ));
        }
        if entry_type.is_dir() {
            if is_archive_root_entry(raw) {
                continue;
            }
            sanitize_archive_name(raw)?;
            continue;
        }
        if !entry_type.is_file() {
            return Err(format!(
                "The update archive contains an unsupported entry type: {raw}"
            ));
        }
        let parts = sanitize_archive_name(raw)?;
        if parts.last().map(String::as_str) != Some(binary_name) {
            continue;
        }
        if extracted {
            return Err("The update archive contains more than one application binary".into());
        }
        let size = entry
            .header()
            .size()
            .map_err(|error| format!("Invalid update archive entry size: {error}"))?;
        if size > MAX_BINARY_BYTES {
            return Err("The update archive binary exceeds the size limit".into());
        }
        let written = write_entry_bounded(&mut entry, dest, MAX_BINARY_BYTES)?;
        if written == 0 {
            return Err("The update archive binary is empty".into());
        }
        extracted = true;
    }
    if !extracted {
        return Err(format!("The update archive does not contain {binary_name}"));
    }
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "windows", test))]
fn extract_from_zip(archive: &Path, binary_name: &str, dest: &Path) -> Result<(), String> {
    let file = File::open(archive)
        .map_err(|error| format!("Cannot open {}: {error}", archive.display()))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|error| format!("Cannot read the update archive: {error}"))?;
    let mut extracted = false;
    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|error| format!("Cannot read the update archive: {error}"))?;
        let name = entry
            .name()
            .map_err(|error| format!("Invalid update archive entry: {error}"))?
            .into_owned();
        if entry.is_symlink() {
            return Err(format!(
                "The update archive contains a symbolic link that is not allowed: {name}"
            ));
        }
        if entry.is_dir() {
            if is_archive_root_entry(&name) {
                continue;
            }
            sanitize_archive_name(&name)?;
            continue;
        }
        let parts = sanitize_archive_name(&name)?;
        if parts.last().map(String::as_str) != Some(binary_name) {
            continue;
        }
        if extracted {
            return Err("The update archive contains more than one application binary".into());
        }
        if entry.size() > MAX_BINARY_BYTES {
            return Err("The update archive binary exceeds the size limit".into());
        }
        let written = write_entry_bounded(&mut entry, dest, MAX_BINARY_BYTES)?;
        if written == 0 {
            return Err("The update archive binary is empty".into());
        }
        extracted = true;
    }
    if !extracted {
        return Err(format!("The update archive does not contain {binary_name}"));
    }
    Ok(())
}

/// Extracts only the application binary named `binary_name` from a verified
/// `.tar.gz` or `.zip` archive into `dest`.
#[cfg(any(target_os = "linux", target_os = "windows", test))]
pub(crate) fn extract_binary(archive: &Path, binary_name: &str, dest: &Path) -> Result<(), String> {
    let name = archive
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("");
    if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        extract_from_tar_gz(archive, binary_name, dest)
    } else if name.ends_with(".zip") {
        extract_from_zip(archive, binary_name, dest)
    } else {
        Err(format!("Unsupported update archive format: {name}"))
    }
}

fn old_binary_path(current: &Path) -> Option<PathBuf> {
    let mut name = current.file_name()?.to_os_string();
    name.push(".old");
    Some(current.with_file_name(name))
}

fn copy_file(source: &Path, dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Cannot create {}: {error}", parent.display()))?;
    }
    fs::copy(source, dest).map_err(|error| {
        format!(
            "Cannot copy {} to {}: {error}",
            source.display(),
            dest.display()
        )
    })?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn copy_executable(source: &Path, dest: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    copy_file(source, dest)?;
    fs::set_permissions(dest, fs::Permissions::from_mode(0o755))
        .map_err(|error| format!("Cannot make {} executable: {error}", dest.display()))
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn dir_is_writable(dir: &Path) -> bool {
    tempfile::NamedTempFile::new_in(dir).is_ok()
}

fn save_to_updates_dir(staged: &Path, file_name: &str, data_dir: &Path) -> Result<PathBuf, String> {
    let parts = sanitize_archive_name(file_name)?;
    if parts.len() != 1 {
        return Err(format!("Unsafe update file name: {file_name}"));
    }
    let updates = data_dir.join("updates");
    fs::create_dir_all(&updates)
        .map_err(|error| format!("Cannot create {}: {error}", updates.display()))?;
    let dest = updates.join(&parts[0]);
    copy_file(staged, &dest)?;
    Ok(dest)
}

fn cleanup_staging(staged: &Path) {
    let Some(parent) = staged.parent() else {
        return;
    };
    let is_staging = parent
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with("staging-"));
    if is_staging {
        let _ = fs::remove_dir_all(parent);
    }
}

/// Swaps `current` out for `replacement` using a `.old` backup, restoring the
/// original executable when the swap fails.
#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
pub(crate) fn swap_with_backup(current: &Path, replacement: &Path) -> Result<(), String> {
    let backup = old_binary_path(current)
        .ok_or_else(|| format!("Cannot derive a backup path for {}", current.display()))?;
    if backup.is_file() {
        let _ = fs::remove_file(&backup);
    }
    fs::rename(current, &backup).map_err(|error| {
        format!(
            "Cannot move {} aside for the update: {error}",
            current.display()
        )
    })?;
    if let Err(error) = fs::rename(replacement, current) {
        let _ = fs::rename(&backup, current);
        let _ = fs::remove_file(replacement);
        return Err(format!(
            "Cannot install the new executable at {}: {error}",
            current.display()
        ));
    }
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn restart_args(data_dir: &Path, explicit_data_dir: bool) -> Vec<String> {
    if explicit_data_dir {
        vec![
            "--data-dir".to_owned(),
            data_dir.to_string_lossy().into_owned(),
        ]
    } else {
        Vec::new()
    }
}

#[cfg(target_os = "linux")]
fn install_linux(
    data_dir: &Path,
    current_exe: &Path,
    explicit_data_dir: bool,
    source: &UpdateSource,
    assets: &TargetAssets,
) -> Result<InstallAction, String> {
    let exe_dir = current_exe
        .parent()
        .ok_or_else(|| "The CodexHost Remote executable has no parent directory".to_owned())?;
    if dir_is_writable(exe_dir) {
        let archive = assets.archive.as_ref().ok_or_else(|| {
            "The update manifest does not provide a Linux archive for this platform".to_owned()
        })?;
        let asset = archive.resolve(source)?;
        let staged = download_verified(&asset, data_dir)?;
        let extracted = staged.with_file_name(LINUX_BINARY_NAME);
        let result = extract_binary(&staged, LINUX_BINARY_NAME, &extracted).and_then(|()| {
            let temp = exe_dir.join(format!(".{LINUX_BINARY_NAME}.new-{}", std::process::id()));
            copy_executable(&extracted, &temp)?;
            if let Err(error) = fs::rename(&temp, current_exe) {
                let _ = fs::remove_file(&temp);
                return Err(format!("Cannot replace {}: {error}", current_exe.display()));
            }
            Ok(())
        });
        cleanup_staging(&staged);
        result?;
        return Ok(InstallAction::Launch {
            program: current_exe.to_path_buf(),
            args: restart_args(data_dir, explicit_data_dir),
        });
    }

    let asset = assets
        .deb
        .as_ref()
        .or(assets.archive.as_ref())
        .ok_or_else(|| {
            "The update manifest does not provide a Linux package for this platform".to_owned()
        })?;
    let resolved = asset.resolve(source)?;
    let staged = download_verified(&resolved, data_dir)?;
    let saved = save_to_updates_dir(&staged, &resolved.file_name, data_dir);
    cleanup_staging(&staged);
    let saved = saved?;
    let message = format!(
        "CodexHost Remote cannot write to {}. The verified update was saved to {}; install it with your package manager (for example: sudo apt install \"{}\").",
        exe_dir.display(),
        saved.display(),
        saved.display()
    );
    Ok(InstallAction::ManualRequired {
        message,
        download_path: saved,
    })
}

#[cfg(target_os = "windows")]
fn install_windows(
    data_dir: &Path,
    current_exe: &Path,
    explicit_data_dir: bool,
    source: &UpdateSource,
    assets: &TargetAssets,
) -> Result<InstallAction, String> {
    let exe_dir = current_exe
        .parent()
        .ok_or_else(|| "The CodexHost Remote executable has no parent directory".to_owned())?;
    let installer_args = vec![
        "/SILENT".to_owned(),
        "/CLOSEAPPLICATIONS".to_owned(),
        "/RESTARTAPPLICATIONS".to_owned(),
    ];
    if exe_dir.join("unins000.exe").is_file() {
        if let Some(installer) = assets.installer.as_ref() {
            let asset = installer.resolve(source)?;
            let staged = download_verified(&asset, data_dir)?;
            let saved = save_to_updates_dir(&staged, &asset.file_name, data_dir);
            cleanup_staging(&staged);
            return Ok(InstallAction::Launch {
                program: saved?,
                args: installer_args,
            });
        }
    }
    let portable = assets
        .portable
        .as_ref()
        .or(assets.installer.as_ref())
        .ok_or_else(|| {
            "The update manifest does not provide a Windows package for this platform".to_owned()
        })?;
    let asset = portable.resolve(source)?;
    let staged = download_verified(&asset, data_dir)?;
    if asset.file_name.ends_with(".zip") {
        let extracted = staged.with_file_name(WINDOWS_BINARY_NAME);
        let result = extract_binary(&staged, WINDOWS_BINARY_NAME, &extracted).and_then(|()| {
            let replacement = exe_dir.join(format!(".{WINDOWS_BINARY_NAME}.new"));
            copy_file(&extracted, &replacement)?;
            swap_with_backup(current_exe, &replacement)
        });
        cleanup_staging(&staged);
        result?;
        Ok(InstallAction::Launch {
            program: current_exe.to_path_buf(),
            args: restart_args(data_dir, explicit_data_dir),
        })
    } else {
        // Portable builds also accept the installer package.
        let saved = save_to_updates_dir(&staged, &asset.file_name, data_dir);
        cleanup_staging(&staged);
        Ok(InstallAction::Launch {
            program: saved?,
            args: installer_args,
        })
    }
}

#[cfg(target_os = "macos")]
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(target_os = "macos")]
fn install_macos(
    data_dir: &Path,
    current_exe: &Path,
    explicit_data_dir: bool,
    source: &UpdateSource,
    assets: &TargetAssets,
) -> Result<InstallAction, String> {
    let dmg = assets.dmg.as_ref().ok_or_else(|| {
        "The update manifest does not provide a macOS disk image for this platform".to_owned()
    })?;
    let asset = dmg.resolve(source)?;
    let staged = download_verified(&asset, data_dir)?;

    let bundle = current_exe
        .ancestors()
        .find(|path| path.extension().is_some_and(|ext| ext == "app"))
        .map(Path::to_path_buf);
    let bundle = bundle.filter(|bundle| {
        current_exe.starts_with(bundle.join("Contents").join("MacOS"))
            && bundle.parent().is_some_and(dir_is_writable)
    });

    let Some(bundle) = bundle else {
        let saved = save_to_updates_dir(&staged, &asset.file_name, data_dir);
        cleanup_staging(&staged);
        let saved = saved?;
        return Ok(InstallAction::ManualRequired {
            message: format!(
                "The verified update was saved to {}. Open the disk image and drag {MACOS_BUNDLE_NAME} into Applications to finish the update.",
                saved.display()
            ),
            download_path: saved,
        });
    };

    let mount = data_dir
        .join("updates")
        .join(format!("staging-mount-{}", std::process::id()));
    let _ = fs::create_dir_all(&mount);
    let attach = Command::new("hdiutil")
        .args(["attach", "-nobrowse", "-readonly", "-mountpoint"])
        .arg(&mount)
        .arg(&staged)
        .output()
        .map_err(|error| format!("Cannot mount the update disk image: {error}"))?;
    if !attach.status.success() {
        let _ = fs::remove_dir_all(&mount);
        cleanup_staging(&staged);
        return Err(format!(
            "Cannot mount the update disk image: {}",
            String::from_utf8_lossy(&attach.stderr).trim()
        ));
    }
    let mounted_app = mount.join(MACOS_BUNDLE_NAME);
    let mounted_binary = mounted_app
        .join("Contents")
        .join("MacOS")
        .join("codexhost-remote");
    if !mounted_binary.is_file() {
        let _ = Command::new("hdiutil")
            .args(["detach", "-quiet"])
            .arg(&mount)
            .status();
        let _ = fs::remove_dir_all(&mount);
        cleanup_staging(&staged);
        return Err("The update disk image does not contain CodexHost Remote.app".into());
    }

    let script = staged.with_file_name("replace-app.sh");
    let open_args = if explicit_data_dir {
        format!(
            " --args --data-dir {}",
            shell_quote(&data_dir.display().to_string())
        )
    } else {
        String::new()
    };
    let script_body = format!(
        "#!/bin/sh\nset -u\npid={pid}\napp={app}\nnew={new}\nbackup={backup}\nmount={mount}\nwhile kill -0 \"$pid\" 2>/dev/null; do sleep 0.1; done\nrm -rf \"$backup\"\nif ! mv \"$app\" \"$backup\"; then exit 1; fi\nif cp -R \"$new\" \"$app\" && rm -rf \"$backup\"; then\n  hdiutil detach \"$mount\" -quiet >/dev/null 2>&1 || true\n  open -n \"$app\"{open_args}\nelse\n  rm -rf \"$app\"\n  mv \"$backup\" \"$app\" || true\n  hdiutil detach \"$mount\" -quiet >/dev/null 2>&1 || true\n  open -n \"$app\"{open_args}\n  exit 1\nfi\n",
        pid = std::process::id(),
        app = shell_quote(&bundle.display().to_string()),
        new = shell_quote(&mounted_app.display().to_string()),
        backup = shell_quote(&format!("{}.old", bundle.display())),
        mount = shell_quote(&mount.display().to_string()),
        open_args = open_args,
    );
    fs::write(&script, script_body)
        .map_err(|error| format!("Cannot write the update helper script: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755))
            .map_err(|error| format!("Cannot make the update helper executable: {error}"))?;
    }
    Ok(InstallAction::Launch {
        program: PathBuf::from("/bin/sh"),
        args: vec![script.to_string_lossy().into_owned()],
    })
}

/// Downloads, verifies and (where possible) installs the update for the
/// current platform.
pub(crate) fn install_platform(
    data_dir: &Path,
    current_exe: &Path,
    explicit_data_dir: bool,
    source: &UpdateSource,
    assets: &TargetAssets,
) -> Result<InstallAction, String> {
    #[cfg(target_os = "linux")]
    {
        install_linux(data_dir, current_exe, explicit_data_dir, source, assets)
    }
    #[cfg(target_os = "windows")]
    {
        install_windows(data_dir, current_exe, explicit_data_dir, source, assets)
    }
    #[cfg(target_os = "macos")]
    {
        install_macos(data_dir, current_exe, explicit_data_dir, source, assets)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        let _ = (data_dir, current_exe, explicit_data_dir, source, assets);
        Err("Automatic updates are not supported on this platform".into())
    }
}
