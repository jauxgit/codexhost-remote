import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";

import { REMOTE_CLIENT_MANIFEST, REMOTE_CLIENT_PRODUCT } from "./package-remote-client.mjs";
import { validateReleaseVersion } from "./prepare-version.mjs";
import { supportedReleaseTargets } from "./targets.mjs";

export const REMOTE_UPDATE_MANIFEST_FILENAME = "remote-update-manifest.json";
export const REMOTE_UPDATE_MANIFEST_SCHEMA_VERSION = 1;
export const REMOTE_UPDATE_ASSET_SLOTS = Object.freeze([
  "archive",
  "deb",
  "installer",
  "portable",
  "dmg",
]);

const MAX_ASSET_BYTES = 128 * 1024 * 1024;
const REMOTE_RELEASE_TAG = /^remote-v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?)$/u;
const STRING_OPTION_KEYS = new Map([
  ["--artifacts-dir", "artifactsDir"],
  ["--tag", "tag"],
  ["--version", "version"],
  ["--download-base-url", "downloadBaseUrl"],
  ["--output", "output"],
  ["--published-at", "publishedAt"],
  ["--notes", "notes"],
]);
const REQUIRED_OPTIONS = [
  ["artifactsDir", "--artifacts-dir"],
  ["tag", "--tag"],
  ["version", "--version"],
  ["downloadBaseUrl", "--download-base-url"],
  ["output", "--output"],
];

export function remoteUpdateManifestUsage() {
  return [
    "usage: node scripts/release/build-remote-update-manifest.mjs --artifacts-dir <dir> --tag <remote-v<semver>> --version <semver> --download-base-url <https-url> --output <path> [--published-at <iso-timestamp>] [--notes <text>]",
    "scans <dir> for remote-client-manifest.json files and writes the CodexHost Remote update manifest",
  ].join("\n");
}

function validateRemoteReleaseTag(raw, version) {
  if (typeof raw !== "string" || raw.trim() === "") {
    throw new Error("--tag is required");
  }
  const tag = raw.trim();
  const match = REMOTE_RELEASE_TAG.exec(tag);
  if (!match) {
    throw new Error(`--tag must look like remote-v<semver>: ${raw}`);
  }
  const tagVersion = validateReleaseVersion(match[1]);
  if (tagVersion !== version) {
    throw new Error(`--tag version '${tagVersion}' does not match --version '${version}'`);
  }
  return tag;
}

export function normalizeRemoteUpdateBaseUrl(raw) {
  if (typeof raw !== "string" || raw.trim() === "") {
    throw new Error("--download-base-url is required");
  }
  let url;
  try {
    url = new URL(raw.trim());
  } catch {
    throw new Error(`--download-base-url must be a valid URL: ${raw}`);
  }
  if (url.protocol !== "https:") {
    throw new Error(`--download-base-url must use https: ${raw}`);
  }
  if (url.username !== "" || url.password !== "") {
    throw new Error("--download-base-url must not contain credentials");
  }
  if (url.search !== "" || url.hash !== "") {
    throw new Error("--download-base-url must not include a query or fragment");
  }
  return url.href.replace(/\/+$/u, "");
}

function normalizePublishedAt(raw) {
  if (raw === undefined || raw === null || raw === "") {
    return new Date().toISOString();
  }
  const timestamp = Date.parse(raw);
  if (!Number.isFinite(timestamp)) {
    throw new Error(`--published-at must be a valid ISO timestamp: ${raw}`);
  }
  return new Date(timestamp).toISOString();
}

function normalizeNotes(raw, version) {
  if (raw === undefined || raw === null) return `CodexHost Remote ${version}`;
  const notes = String(raw).trim();
  return notes === "" ? `CodexHost Remote ${version}` : notes;
}

function validateAssetFileName(name, label) {
  if (typeof name !== "string" || name.length === 0 || name.length > 128) {
    throw new Error(`${label} has an invalid file name: ${name}`);
  }
  if (
    name.startsWith(".") ||
    name.includes("/") ||
    name.includes("\\") ||
    name.includes(":") ||
    /\p{Cc}/u.test(name)
  ) {
    throw new Error(`${label} has an unsafe file name: ${name}`);
  }
}

function validateSha256(value, label) {
  if (typeof value !== "string" || !/^[0-9a-f]{64}$/u.test(value)) {
    throw new Error(`${label} must be a 64-character lowercase hex sha256`);
  }
}

function validateAssetBytes(value, label) {
  if (!Number.isInteger(value) || value <= 0 || value > MAX_ASSET_BYTES) {
    throw new Error(`${label} must be a positive byte count within ${MAX_ASSET_BYTES} bytes`);
  }
}

export function classifyRemoteAssetSlot(targetId, fileName) {
  if (!supportedReleaseTargets().includes(targetId)) {
    throw new Error(`unknown remote client target: ${targetId}`);
  }
  if (typeof fileName !== "string") {
    throw new Error(`remote client artifact for ${targetId} is missing a file name`);
  }
  const lower = fileName.toLowerCase();
  if (targetId.startsWith("linux-")) {
    if (lower.endsWith(".tar.gz")) return "archive";
    if (lower.endsWith(".deb")) return "deb";
  } else if (targetId.startsWith("windows-")) {
    if (lower.endsWith(".exe") && fileName.includes("Setup-")) return "installer";
    if (lower.endsWith("-portable.zip")) return "portable";
  } else if (targetId.startsWith("macos-")) {
    if (lower.endsWith(".dmg")) return "dmg";
  }
  throw new Error(`unexpected remote client artifact for ${targetId}: ${fileName}`);
}

async function collectRemoteClientManifests(directory, collected = []) {
  const entries = await readdir(directory, { withFileTypes: true });
  for (const entry of entries) {
    const entryPath = path.join(directory, entry.name);
    if (entry.isDirectory()) {
      await collectRemoteClientManifests(entryPath, collected);
    } else if (entry.isFile() && entry.name === REMOTE_CLIENT_MANIFEST) {
      collected.push(entryPath);
    }
  }
  return collected;
}

function parseRemoteClientManifest(text, manifestPath) {
  let manifest;
  try {
    manifest = JSON.parse(text);
  } catch (error) {
    throw new Error(
      `${manifestPath} is not valid JSON: ${error instanceof Error ? error.message : error}`,
    );
  }
  if (manifest === null || typeof manifest !== "object" || Array.isArray(manifest)) {
    throw new Error(`${manifestPath} must contain a JSON object`);
  }
  if (manifest.product !== REMOTE_CLIENT_PRODUCT) {
    throw new Error(
      `${manifestPath} belongs to a different product: ${JSON.stringify(manifest.product)}`,
    );
  }
  if (!supportedReleaseTargets().includes(manifest.target)) {
    throw new Error(`${manifestPath} has an unknown target: ${JSON.stringify(manifest.target)}`);
  }
  validateReleaseVersion(manifest.version);
  if (!Array.isArray(manifest.artifacts) || manifest.artifacts.length === 0) {
    throw new Error(`${manifestPath} must list at least one artifact`);
  }
  return manifest;
}

function remoteUpdateAsset(artifact, downloadBaseUrl, label) {
  if (artifact === null || typeof artifact !== "object" || Array.isArray(artifact)) {
    throw new Error(`${label} is not an artifact object`);
  }
  validateAssetFileName(artifact.fileName, label);
  validateSha256(artifact.sha256, label);
  validateAssetBytes(artifact.bytes, label);
  return {
    fileName: artifact.fileName,
    url: `${downloadBaseUrl}/${encodeURIComponent(artifact.fileName)}`,
    bytes: artifact.bytes,
    sha256: artifact.sha256,
  };
}

export async function buildRemoteUpdateManifest({
  artifactsDir,
  tag,
  version,
  downloadBaseUrl,
  publishedAt,
  notes,
}) {
  if (typeof artifactsDir !== "string" || artifactsDir.trim() === "") {
    throw new Error("--artifacts-dir is required");
  }
  const normalizedVersion = validateReleaseVersion(version);
  const normalizedTag = validateRemoteReleaseTag(tag, normalizedVersion);
  const baseUrl = normalizeRemoteUpdateBaseUrl(downloadBaseUrl);
  const timestamp = normalizePublishedAt(publishedAt);
  const manifestPaths = (await collectRemoteClientManifests(path.resolve(artifactsDir))).sort();
  if (manifestPaths.length === 0) {
    throw new Error(`no ${REMOTE_CLIENT_MANIFEST} files found under ${path.resolve(artifactsDir)}`);
  }

  const targets = new Map();
  const manifestSources = new Map();
  for (const manifestPath of manifestPaths) {
    const manifest = parseRemoteClientManifest(await readFile(manifestPath, "utf8"), manifestPath);
    if (manifest.version !== normalizedVersion) {
      throw new Error(
        `${manifestPath} version '${manifest.version}' does not match --version '${normalizedVersion}'`,
      );
    }
    if (targets.has(manifest.target)) {
      throw new Error(
        `duplicate ${REMOTE_CLIENT_MANIFEST} for target '${manifest.target}': ${manifestSources.get(manifest.target)} and ${manifestPath}`,
      );
    }

    const slots = new Map();
    for (const artifact of manifest.artifacts) {
      const label = `${manifest.target} artifact '${artifact?.fileName}'`;
      const slot = classifyRemoteAssetSlot(manifest.target, artifact?.fileName);
      if (slots.has(slot)) {
        throw new Error(`${manifest.target} lists more than one ${slot} artifact`);
      }
      slots.set(slot, remoteUpdateAsset(artifact, baseUrl, label));
    }

    const orderedSlots = {};
    for (const slot of REMOTE_UPDATE_ASSET_SLOTS) {
      if (slots.has(slot)) orderedSlots[slot] = slots.get(slot);
    }
    targets.set(manifest.target, orderedSlots);
    manifestSources.set(manifest.target, manifestPath);
  }

  const orderedTargets = {};
  for (const targetId of [...targets.keys()].sort()) {
    orderedTargets[targetId] = targets.get(targetId);
  }

  return {
    schemaVersion: REMOTE_UPDATE_MANIFEST_SCHEMA_VERSION,
    product: REMOTE_CLIENT_PRODUCT,
    version: normalizedVersion,
    tag: normalizedTag,
    publishedAt: timestamp,
    notes: normalizeNotes(notes, normalizedVersion),
    targets: orderedTargets,
  };
}

export function parseUpdateManifestArguments(arguments_) {
  const values = {
    artifactsDir: undefined,
    tag: undefined,
    version: undefined,
    downloadBaseUrl: undefined,
    output: undefined,
    publishedAt: undefined,
    notes: undefined,
  };
  for (let index = 0; index < arguments_.length; index += 1) {
    const argument = arguments_[index];
    if (argument === "--help" || argument === "-h") return { help: true };
    const option = [...STRING_OPTION_KEYS.keys()].find(
      (name) => argument === name || argument.startsWith(`${name}=`),
    );
    if (!option) throw new Error(`unknown update manifest option: ${argument}`);
    let value;
    if (argument.startsWith(`${option}=`)) {
      value = argument.slice(option.length + 1);
    } else {
      value = arguments_[index + 1];
      index += 1;
    }
    if (!value) throw new Error(`${option} requires a value`);
    const key = STRING_OPTION_KEYS.get(option);
    if (values[key] !== undefined) throw new Error(`${option} may only be provided once`);
    values[key] = value;
  }
  for (const [key, option] of REQUIRED_OPTIONS) {
    if (values[key] === undefined) throw new Error(`${option} is required`);
  }
  const version = validateReleaseVersion(values.version);
  return {
    help: false,
    artifactsDir: values.artifactsDir,
    tag: validateRemoteReleaseTag(values.tag, version),
    version,
    downloadBaseUrl: normalizeRemoteUpdateBaseUrl(values.downloadBaseUrl),
    output: values.output,
    publishedAt: normalizePublishedAt(values.publishedAt),
    notes: normalizeNotes(values.notes, version),
  };
}

export async function writeRemoteUpdateManifest({
  output,
  manifest,
  artifactsDir,
  tag,
  version,
  downloadBaseUrl,
  publishedAt,
  notes,
}) {
  const document =
    manifest ??
    (await buildRemoteUpdateManifest({
      artifactsDir,
      tag,
      version,
      downloadBaseUrl,
      publishedAt,
      notes,
    }));
  const outputPath = path.resolve(output);
  await mkdir(path.dirname(outputPath), { recursive: true });
  await writeFile(outputPath, `${JSON.stringify(document, null, 2)}\n`, "utf8");
  return { manifest: document, outputPath };
}

export async function runUpdateManifestCli(arguments_) {
  const parsed = parseUpdateManifestArguments(arguments_);
  if (parsed.help) {
    console.log(remoteUpdateManifestUsage());
    return;
  }
  const { manifest, outputPath } = await writeRemoteUpdateManifest(parsed);
  console.log(`manifest=${outputPath}`);
  for (const [targetId, slots] of Object.entries(manifest.targets)) {
    console.log(`target=${targetId} slots=${Object.keys(slots).join(",")}`);
  }
}

const invoked = process.argv[1] ? pathToFileURL(path.resolve(process.argv[1])).href : null;
if (invoked === import.meta.url) {
  runUpdateManifestCli(process.argv.slice(2)).catch((error) => {
    console.error(
      `codexhost remote update manifest: ${error instanceof Error ? error.message : error}`,
    );
    process.exitCode = 1;
  });
}
