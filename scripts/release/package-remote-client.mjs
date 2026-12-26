import { createHash } from "node:crypto";
import { execFile, spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { chmod, copyFile, lstat, mkdir, readFile, rm, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";

import { validateReleaseVersion } from "./prepare-version.mjs";
import { hostReleaseTargetId, releaseTarget, supportedReleaseTargets } from "./targets.mjs";

const execFileAsync = promisify(execFile);
const repositoryRoot = path.resolve(import.meta.dirname, "../..");

export const REMOTE_CLIENT_PRODUCT = "CodexHost Remote";
export const REMOTE_CLIENT_IDENTIFIER = "com.codexhost.remote";
export const REMOTE_CLIENT_BINARY = "codexhost-remote";
export const REMOTE_CLIENT_DATA_DIRECTORY = ".codexhost-remote";
export const REMOTE_CLIENT_MANIFEST = "remote-client-manifest.json";
export const REMOTE_UPDATE_REPOSITORY_ENV = "CODEXHOST_REMOTE_UPDATE_REPOSITORY";
export const REMOTE_CLIENT_FORBIDDEN_ENTRIES = Object.freeze([
  "node",
  "node.exe",
  "codexhost-shim",
  "codexhost-updater",
  "host-runtime",
  "web-server",
  "web-modules",
  "harness-plugins",
]);

const SHELL_CARGO_MANIFEST = "apps/desktop-shell/src-tauri/Cargo.toml";
const SHELL_CARGO_BINARY = "codexhost-shell";
const SHELL_BRAND_ICON = "crates/launcher/assets/codexhost.png";
const SHELL_REMOTE_TAURI_CONFIG = "apps/desktop-shell/src-tauri/tauri.remote.conf.json";

export function remotePackageUsage() {
  return [
    "usage: npm run release:package-remote -- --target <target> [--skip-build] [--binary <path>] [--output-dir <dir>] [--version <semver>] [--update-repo <owner/repo>]",
    `targets: ${supportedReleaseTargets().join(", ")}`,
  ].join("\n");
}

const REMOTE_STRING_OPTION_KEYS = new Map([
  ["--target", "target"],
  ["--binary", "binary"],
  ["--output-dir", "outputDir"],
  ["--version", "version"],
  ["--update-repo", "updateRepository"],
]);

export function parseRemotePackageArguments(arguments_) {
  const values = {
    target: undefined,
    binary: undefined,
    outputDir: undefined,
    version: undefined,
    updateRepository: undefined,
  };
  let skipBuild = false;
  for (let index = 0; index < arguments_.length; index += 1) {
    const argument = arguments_[index];
    if (argument === "--help" || argument === "-h") return { help: true };
    if (argument === "--skip-build") {
      skipBuild = true;
      continue;
    }
    const option = [...REMOTE_STRING_OPTION_KEYS.keys()].find(
      (name) => argument === name || argument.startsWith(`${name}=`),
    );
    if (!option) throw new Error(`unknown remote packaging option: ${argument}`);
    let value;
    if (argument.startsWith(`${option}=`)) {
      value = argument.slice(option.length + 1);
    } else {
      value = arguments_[index + 1];
      index += 1;
    }
    if (!value) throw new Error(`${option} requires a value`);
    const key = REMOTE_STRING_OPTION_KEYS.get(option);
    if (values[key] !== undefined) throw new Error(`${option} may only be provided once`);
    values[key] = value;
  }
  if (values.target === undefined) throw new Error("--target is required");
  return {
    help: false,
    target: releaseTarget(values.target),
    skipBuild,
    binary: values.binary,
    outputDir: values.outputDir,
    version: values.version === undefined ? undefined : validateReleaseVersion(values.version),
    updateRepository:
      values.updateRepository === undefined
        ? undefined
        : validateRemoteUpdateRepository(values.updateRepository),
  };
}

/// Mirrors the compile-time `owner/repo` validation in `remote_updater.rs`, so
/// a malformed repository cannot silently disable or redirect updates.
export function validateRemoteUpdateRepository(raw) {
  if (typeof raw !== "string" || raw.trim() === "") {
    throw new Error("remote update repository must be owner/repo");
  }
  const trimmed = raw.trim();
  const parts = trimmed.split("/");
  const validPart = (part) =>
    part.length > 0 &&
    part.length <= 100 &&
    part !== "." &&
    part !== ".." &&
    /^[A-Za-z0-9_.-]+$/u.test(part);
  if (parts.length !== 2 || !validPart(parts[0]) || !validPart(parts[1])) {
    throw new Error(`remote update repository must be owner/repo: ${raw}`);
  }
  return trimmed;
}

export function resolveRemoteUpdateRepository({
  updateRepository,
  environment = process.env,
} = {}) {
  if (updateRepository !== undefined) {
    return validateRemoteUpdateRepository(updateRepository);
  }
  const fromEnvironment = environment?.[REMOTE_UPDATE_REPOSITORY_ENV];
  if (fromEnvironment === undefined || fromEnvironment.trim() === "") return undefined;
  return validateRemoteUpdateRepository(fromEnvironment);
}

export function remoteTargetMatchesHost(target, platform = process.platform, arch = process.arch) {
  try {
    return hostReleaseTargetId(platform, arch) === target.id;
  } catch {
    return false;
  }
}

export function remoteBuildCommand(
  target,
  host = { platform: process.platform, arch: process.arch },
  { tauriConfig, updateRepository } = {},
) {
  const args = [
    "build",
    "--release",
    "--manifest-path",
    SHELL_CARGO_MANIFEST,
    "--features",
    "remote-only",
    "--locked",
  ];
  if (!remoteTargetMatchesHost(target, host.platform, host.arch)) {
    args.push("--target", target.rustTarget);
  }
  const command = { label: "Remote client release build", command: "cargo", args };
  const env = {};
  if (tauriConfig !== undefined) env.TAURI_CONFIG = tauriConfig;
  if (updateRepository !== undefined) {
    env[REMOTE_UPDATE_REPOSITORY_ENV] = validateRemoteUpdateRepository(updateRepository);
  }
  if (Object.keys(env).length > 0) command.env = env;
  return command;
}

/// Inline JSON for `TAURI_CONFIG`, which tauri-build merges into the parsed
/// config so `productName`/`identifier` apply to the compiled binary and the
/// Windows executable resources.
export async function remoteTauriConfigOverride(root = repositoryRoot) {
  const source = await readFile(path.join(root, SHELL_REMOTE_TAURI_CONFIG), "utf8");
  const parsed = JSON.parse(source);
  delete parsed.$schema;
  return JSON.stringify(parsed);
}

export function remoteBinaryPath(target, root = repositoryRoot) {
  const crossTarget = remoteTargetMatchesHost(target) ? "" : target.rustTarget;
  return path.join(
    root,
    "apps/desktop-shell/src-tauri/target",
    crossTarget,
    "release",
    `${SHELL_CARGO_BINARY}${target.executableSuffix}`,
  );
}

export function forbiddenRemotePayloadEntries(entries) {
  return entries.filter((entry) =>
    entry
      .replaceAll("\\", "/")
      .toLowerCase()
      .split("/")
      .filter(Boolean)
      .some((segment) =>
        REMOTE_CLIENT_FORBIDDEN_ENTRIES.some(
          (token) => segment === token || segment.startsWith(`${token}.`),
        ),
      ),
  );
}

export function assertRemotePayloadClean(entries, label = "remote client package") {
  const forbidden = forbiddenRemotePayloadEntries(entries);
  if (forbidden.length > 0) {
    throw new Error(`${label} contains forbidden entries: ${forbidden.join(", ")}`);
  }
  return entries;
}

export function remoteLinuxDesktopEntry() {
  return [
    "[Desktop Entry]",
    "Type=Application",
    "Name=CodexHost Remote",
    "Comment=Connect to remote CodexHost hosts",
    "Exec=codexhost-remote",
    "Icon=codexhost-remote",
    "Terminal=false",
    "Categories=Development;Network;",
    "StartupWMClass=codexhost-remote",
    "",
  ].join("\n");
}

export function remoteLinuxInstallScript() {
  return `#!/bin/sh
set -eu

BIN_DIR="$HOME/.local/bin"
DATA_DIR="\${XDG_DATA_HOME:-$HOME/.local/share}"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"

mkdir -p "$BIN_DIR" "$DATA_DIR/applications" "$DATA_DIR/icons/hicolor/256x256/apps"
cp "$SCRIPT_DIR/bin/codexhost-remote" "$BIN_DIR/codexhost-remote"
chmod 755 "$BIN_DIR/codexhost-remote"
cp "$SCRIPT_DIR/share/applications/codexhost-remote.desktop" "$DATA_DIR/applications/codexhost-remote.desktop"
cp "$SCRIPT_DIR/share/icons/hicolor/256x256/apps/codexhost-remote.png" "$DATA_DIR/icons/hicolor/256x256/apps/codexhost-remote.png"
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$DATA_DIR/applications" >/dev/null 2>&1 || true
fi
printf 'Installed CodexHost Remote to %s\\n' "$BIN_DIR/codexhost-remote"
`;
}

export function remoteLinuxUninstallScript() {
  return `#!/bin/sh
set -eu

BIN_DIR="$HOME/.local/bin"
DATA_DIR="\${XDG_DATA_HOME:-$HOME/.local/share}"

rm -f "$BIN_DIR/codexhost-remote" \\
  "$DATA_DIR/applications/codexhost-remote.desktop" \\
  "$DATA_DIR/icons/hicolor/256x256/apps/codexhost-remote.png"
printf 'Removed CodexHost Remote; user data in ~/.codexhost-remote is kept\\n'
`;
}

export function remoteLinuxArchiveName(target, version) {
  return `codexhost-remote-${version}-linux-${target.installerArchitecture}`;
}

export function remoteDebArchitecture(target) {
  if (target.installerArchitecture === "x64") return "amd64";
  if (target.installerArchitecture === "arm64") return "arm64";
  throw new Error(`unsupported dpkg architecture for target '${target.id}'`);
}

export function remoteDebControlFile({ version, architecture }) {
  return [
    "Package: codexhost-remote",
    `Version: ${version}`,
    `Architecture: ${architecture}`,
    "Maintainer: codexhost contributors",
    "Section: utils",
    "Priority: optional",
    "Depends: libwebkit2gtk-4.1-0 | libwebkit2gtk-4.0-37, libgtk-3-0, libdbus-1-3",
    "Description: CodexHost Remote lightweight remote desktop client",
    " Connects to remote CodexHost hosts over HTTP(S), LAN, Tailscale, Relay or SSH.",
    "",
  ].join("\n");
}

export async function stageLinuxRemoteClient({ binaryPath, iconPath, stageRoot }) {
  await mkdir(path.join(stageRoot, "bin"), { recursive: true });
  await mkdir(path.join(stageRoot, "share/applications"), { recursive: true });
  await mkdir(path.join(stageRoot, "share/icons/hicolor/256x256/apps"), { recursive: true });
  await copyFile(binaryPath, path.join(stageRoot, "bin", REMOTE_CLIENT_BINARY));
  await chmod(path.join(stageRoot, "bin", REMOTE_CLIENT_BINARY), 0o755);
  await copyFile(
    iconPath,
    path.join(stageRoot, "share/icons/hicolor/256x256/apps/codexhost-remote.png"),
  );
  await writeFile(
    path.join(stageRoot, "share/applications/codexhost-remote.desktop"),
    remoteLinuxDesktopEntry(),
    "utf8",
  );
  await writeFile(path.join(stageRoot, "install.sh"), remoteLinuxInstallScript(), "utf8");
  await writeFile(path.join(stageRoot, "uninstall.sh"), remoteLinuxUninstallScript(), "utf8");
  await chmod(path.join(stageRoot, "install.sh"), 0o755);
  await chmod(path.join(stageRoot, "uninstall.sh"), 0o755);
}

export async function stageLinuxDebRoot({ debRoot, version, architecture, binaryPath, iconPath }) {
  await mkdir(path.join(debRoot, "DEBIAN"), { recursive: true });
  await mkdir(path.join(debRoot, "usr/bin"), { recursive: true });
  await mkdir(path.join(debRoot, "usr/share/applications"), { recursive: true });
  await mkdir(path.join(debRoot, "usr/share/icons/hicolor/256x256/apps"), { recursive: true });
  await writeFile(
    path.join(debRoot, "DEBIAN/control"),
    remoteDebControlFile({ version, architecture }),
    "utf8",
  );
  await copyFile(binaryPath, path.join(debRoot, "usr/bin", REMOTE_CLIENT_BINARY));
  await chmod(path.join(debRoot, "usr/bin", REMOTE_CLIENT_BINARY), 0o755);
  await copyFile(
    iconPath,
    path.join(debRoot, "usr/share/icons/hicolor/256x256/apps/codexhost-remote.png"),
  );
  await writeFile(
    path.join(debRoot, "usr/share/applications/codexhost-remote.desktop"),
    remoteLinuxDesktopEntry(),
    "utf8",
  );
}

export async function writeRemoteClientManifest({ outputRoot, target, version, artifacts }) {
  const files = [];
  for (const artifactPath of artifacts) {
    const metadata = await stat(artifactPath);
    files.push({
      fileName: path.basename(artifactPath),
      bytes: metadata.size,
      sha256: await sha256File(artifactPath),
    });
  }
  const manifest = {
    product: REMOTE_CLIENT_PRODUCT,
    identifier: REMOTE_CLIENT_IDENTIFIER,
    target: target.id,
    version,
    artifacts: files,
  };
  const manifestPath = path.join(outputRoot, REMOTE_CLIENT_MANIFEST);
  await writeFile(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
  return { manifest, manifestPath };
}

export async function sha256File(filePath) {
  return createHash("sha256")
    .update(await readFile(filePath))
    .digest("hex");
}

function commandEnvironment(env) {
  return env === undefined ? process.env : { ...process.env, ...env };
}

async function runInheritedCommand({ label, command, args, env }, cwd = repositoryRoot) {
  await new Promise((resolve, reject) => {
    const child = spawn(command, args, {
      cwd,
      stdio: "inherit",
      windowsHide: true,
      env: commandEnvironment(env),
    });
    child.on("error", (error) => reject(new Error(`${label} could not start: ${error.message}`)));
    child.on("exit", (code, signal) => {
      if (code === 0) resolve();
      else
        reject(new Error(`${label} failed with ${signal ? `signal ${signal}` : `status ${code}`}`));
    });
  });
}

async function captureCommand(command, args, cwd = repositoryRoot, env) {
  const { stdout } = await execFileAsync(command, args, {
    cwd,
    maxBuffer: 32 * 1024 * 1024,
    windowsHide: true,
    env: commandEnvironment(env),
  });
  return stdout;
}

async function executableAvailable(command) {
  try {
    await execFileAsync(command, ["--version"], { windowsHide: true });
    return true;
  } catch {
    return false;
  }
}

async function productVersion(root) {
  const manifest = JSON.parse(await readFile(path.join(root, "package.json"), "utf8"));
  if (typeof manifest.version !== "string" || manifest.version.length === 0) {
    throw new Error("root package.json must define a release version");
  }
  return manifest.version;
}

async function requireRegularFile(filePath, label) {
  const metadata = await lstat(filePath).catch((error) => {
    throw new Error(`${label} is unavailable: ${error.message}`);
  });
  if (!metadata.isFile() || metadata.isSymbolicLink()) {
    throw new Error(`${label} is not a regular file: ${filePath}`);
  }
  return metadata;
}

async function packageLinuxDeb({ target, version, binaryPath, iconPath, outputRoot, runCommand }) {
  const architecture = remoteDebArchitecture(target);
  const debPath = path.join(outputRoot, `codexhost-remote_${version}_${architecture}.deb`);
  const debRoot = path.join(outputRoot, `.deb-${architecture}`);
  await rm(debRoot, { recursive: true, force: true });
  await mkdir(debRoot, { recursive: true });
  try {
    await stageLinuxDebRoot({ debRoot, version, architecture, binaryPath, iconPath });
    await rm(debPath, { force: true });
    await runCommand(
      {
        label: "Linux remote client Debian package",
        command: "dpkg-deb",
        args: ["--build", "--root-owner-group", debRoot, debPath],
      },
      outputRoot,
    );
  } finally {
    await rm(debRoot, { recursive: true, force: true });
  }
  await requireRegularFile(debPath, "remote client Debian package");
  return debPath;
}

async function packageLinuxRemoteClient({
  target,
  version,
  binaryPath,
  outputRoot,
  root,
  runCommand,
  capture,
}) {
  const archiveName = remoteLinuxArchiveName(target, version);
  const archivePath = path.join(outputRoot, `${archiveName}.tar.gz`);
  const stageParent = path.join(outputRoot, `.stage-${archiveName}`);
  const stageRoot = path.join(stageParent, archiveName);
  const iconPath = path.join(root, SHELL_BRAND_ICON);
  await rm(stageParent, { recursive: true, force: true });
  await mkdir(stageParent, { recursive: true });
  try {
    await stageLinuxRemoteClient({ binaryPath, iconPath, stageRoot });
    await rm(archivePath, { force: true });
    await runCommand(
      {
        label: "Linux remote client archive",
        command: "tar",
        args: ["-czf", archivePath, "-C", stageParent, archiveName],
      },
      root,
    );
  } finally {
    await rm(stageParent, { recursive: true, force: true });
  }
  await requireRegularFile(archivePath, "remote client archive");
  const listing = await capture("tar", ["-tzf", archivePath], root);
  const entries = listing
    .split(/\r?\n/u)
    .map((line) => line.trim())
    .filter(Boolean);
  assertRemotePayloadClean(entries, archiveName);
  const artifacts = [archivePath];
  if (await executableAvailable("dpkg-deb")) {
    artifacts.push(
      await packageLinuxDeb({ target, version, binaryPath, iconPath, outputRoot, runCommand }),
    );
  }
  return { artifacts, entries };
}

export async function packageRemoteClient({
  target,
  root = repositoryRoot,
  version,
  binary,
  outputDir,
  skipBuild = false,
  updateRepository,
  platform = process.platform,
  arch = process.arch,
  environment = process.env,
  runCommand = runInheritedCommand,
  capture = captureCommand,
}) {
  if (target.hostPlatform !== platform) {
    throw new Error(
      `remote client target '${target.id}' requires host platform '${target.hostPlatform}', current host is '${platform}'`,
    );
  }
  const releaseVersion = validateReleaseVersion(version ?? (await productVersion(root)));
  const resolvedUpdateRepository = resolveRemoteUpdateRepository({ updateRepository, environment });
  if (!skipBuild) {
    const tauriConfig = await remoteTauriConfigOverride(root);
    await runCommand(
      remoteBuildCommand(
        target,
        { platform, arch },
        { tauriConfig, updateRepository: resolvedUpdateRepository },
      ),
      root,
    );
  }
  const binaryPath = path.resolve(root, binary ?? remoteBinaryPath(target, root));
  await requireRegularFile(binaryPath, "remote client binary");
  const outputRoot = path.resolve(
    root,
    outputDir ?? path.join("dist", "release-remote", target.id),
  );
  await mkdir(outputRoot, { recursive: true });

  let artifacts;
  if (target.hostPlatform === "linux") {
    const packaged = await packageLinuxRemoteClient({
      target,
      version: releaseVersion,
      binaryPath,
      outputRoot,
      root,
      runCommand,
      capture,
    });
    artifacts = packaged.artifacts;
  } else if (target.hostPlatform === "darwin") {
    const dmgPath = path.join(
      outputRoot,
      `CodexHost-Remote-${releaseVersion}-${target.installerArchitecture}.dmg`,
    );
    await runCommand(
      {
        label: "macOS remote DMG packaging",
        command: "bash",
        args: [
          path.join(root, "scripts/release/macos/package-remote.sh"),
          binaryPath,
          path.join(outputRoot, "CodexHost Remote.app"),
          dmgPath,
          releaseVersion,
        ],
      },
      root,
    );
    await requireRegularFile(dmgPath, "macOS remote DMG");
    artifacts = [dmgPath];
  } else {
    await runCommand(
      {
        label: "Windows remote packaging",
        command: "pwsh",
        args: [
          "-NoProfile",
          "-File",
          path.join(root, "scripts/release/windows/package-remote.ps1"),
          "-BinaryPath",
          binaryPath,
          "-OutputDirectory",
          outputRoot,
          "-Version",
          releaseVersion,
          "-Architecture",
          target.installerArchitecture,
        ],
      },
      root,
    );
    const portablePath = path.join(
      outputRoot,
      `CodexHost-Remote-${releaseVersion}-windows-${target.installerArchitecture}-portable.zip`,
    );
    await requireRegularFile(portablePath, "Windows portable remote client archive");
    artifacts = [portablePath];
    const setupPath = path.join(
      outputRoot,
      `CodexHost-Remote-Setup-${releaseVersion}-${target.installerArchitecture}.exe`,
    );
    if (existsSync(setupPath)) artifacts.push(setupPath);
  }

  const { manifest, manifestPath } = await writeRemoteClientManifest({
    outputRoot,
    target,
    version: releaseVersion,
    artifacts,
  });
  return {
    target,
    version: releaseVersion,
    binaryPath,
    outputRoot,
    artifacts,
    manifest,
    manifestPath,
  };
}

export async function runRemotePackageCli(arguments_) {
  const parsed = parseRemotePackageArguments(arguments_);
  if (parsed.help) {
    console.log(remotePackageUsage());
    return;
  }
  const result = await packageRemoteClient({
    target: parsed.target,
    version: parsed.version,
    binary: parsed.binary,
    outputDir: parsed.outputDir,
    skipBuild: parsed.skipBuild,
    updateRepository: parsed.updateRepository,
  });
  console.log(`binary=${result.binaryPath}`);
  for (const artifact of result.manifest.artifacts) {
    console.log(
      `artifact=${path.join(result.outputRoot, artifact.fileName)} bytes=${artifact.bytes} sha256=${artifact.sha256}`,
    );
  }
  console.log(`manifest=${result.manifestPath}`);
}

const invoked = process.argv[1] ? pathToFileURL(path.resolve(process.argv[1])).href : null;
if (invoked === import.meta.url) {
  runRemotePackageCli(process.argv.slice(2)).catch((error) => {
    console.error(`codexhost remote release: ${error instanceof Error ? error.message : error}`);
    process.exitCode = 1;
  });
}
