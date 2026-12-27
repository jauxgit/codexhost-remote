import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdtemp, mkdir, readFile, rm, stat, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";

import { describe, expect, it } from "vitest";

import {
  buildRemoteUpdateManifest,
  classifyRemoteAssetSlot,
  parseUpdateManifestArguments,
  REMOTE_UPDATE_ASSET_SLOTS,
  remoteUpdateManifestUsage,
} from "../../scripts/release/build-remote-update-manifest.mjs";
import {
  assertRemotePayloadClean,
  forbiddenRemotePayloadEntries,
  packageRemoteClient,
  parseRemotePackageArguments,
  REMOTE_UPDATE_REPOSITORY_ENV,
  remoteBinaryPath,
  remoteBuildCommand,
  remoteDebArchitecture,
  remoteLinuxArchiveName,
  remoteLinuxDesktopEntry,
  remotePackageUsage,
  remoteTauriConfigOverride,
  resolveRemoteUpdateRepository,
  stageLinuxDebRoot,
} from "../../scripts/release/package-remote-client.mjs";
import { releaseTarget, supportedReleaseTargets } from "../../scripts/release/targets.mjs";

const root = path.resolve(import.meta.dirname, "../..");
const brandIcon = path.join(root, "crates/launcher/assets/codexhost.png");
const workflowPath = path.join(root, ".github/workflows/remote-client-release.yml");

async function temporaryDirectory() {
  return mkdtemp(path.join(os.tmpdir(), "codexhost-remote-packager-"));
}

function workflowRunBodies(source) {
  const bodies = [];
  const lines = source.split("\n");
  for (let index = 0; index < lines.length; index += 1) {
    const match = /^(\s*)(?:-\s+)?run:[ \t]*(.*)$/u.exec(lines[index]);
    if (!match) continue;
    const indent = match[1].length;
    const value = match[2].trim();
    if (!/^[|>][+-]?$/u.test(value)) {
      bodies.push(value);
      continue;
    }
    const body = [];
    let cursor = index + 1;
    for (; cursor < lines.length; cursor += 1) {
      const candidate = lines[cursor];
      if (candidate.trim() !== "" && candidate.search(/\S/u) <= indent) break;
      body.push(candidate);
    }
    bodies.push(body.join("\n"));
    index = cursor - 1;
  }
  return bodies;
}

describe("CodexHost Remote packaging arguments", () => {
  it("parses the remote packaging options and prints usage", () => {
    expect(parseRemotePackageArguments(["--help"])).toEqual({ help: true });
    expect(remotePackageUsage()).toContain("release:package-remote");
    for (const target of supportedReleaseTargets()) {
      expect(parseRemotePackageArguments(["--target", target])).toMatchObject({
        help: false,
        target: { id: target },
        skipBuild: false,
      });
    }
    expect(
      parseRemotePackageArguments([
        "--target=linux-arm64",
        "--skip-build",
        "--binary",
        "/tmp/codexhost-shell",
        "--output-dir=/tmp/remote-out",
        "--version",
        "1.2.3",
      ]),
    ).toMatchObject({
      target: { id: "linux-arm64" },
      skipBuild: true,
      binary: "/tmp/codexhost-shell",
      outputDir: "/tmp/remote-out",
      version: "1.2.3",
    });
  });

  it("rejects missing, unknown, repeated, and malformed options", () => {
    expect(() => parseRemotePackageArguments([])).toThrow("--target is required");
    expect(() => parseRemotePackageArguments(["--target"])).toThrow("--target requires a value");
    expect(() => parseRemotePackageArguments(["--target", "freebsd-x64"])).toThrow(
      "expected one of",
    );
    expect(() => parseRemotePackageArguments(["--target", "linux-x64", "--nope"])).toThrow(
      "unknown remote packaging option",
    );
    expect(() =>
      parseRemotePackageArguments(["--target", "linux-x64", "--target", "linux-arm64"]),
    ).toThrow("--target may only be provided once");
    expect(() =>
      parseRemotePackageArguments(["--target", "linux-x64", "--version", "1.2"]),
    ).toThrow("must be valid semver");
    expect(() =>
      parseRemotePackageArguments(["--target", "linux-x64", "--version", "0.0.0"]),
    ).toThrow("must not be 0.0.0");
  });
});

describe("CodexHost Remote build plan", () => {
  it("builds the remote-only shell natively and adds --target only for cross-compiles", () => {
    const native = remoteBuildCommand(releaseTarget("linux-x64"), {
      platform: "linux",
      arch: "x64",
    });
    expect(native.command).toBe("cargo");
    expect(native.args).toEqual([
      "build",
      "--release",
      "--manifest-path",
      "apps/desktop-shell/src-tauri/Cargo.toml",
      "--features",
      "remote-only",
      "--locked",
    ]);
    const cross = remoteBuildCommand(releaseTarget("macos-arm64"), {
      platform: "linux",
      arch: "x64",
    });
    expect(cross.args).toContain("--target");
    expect(cross.args.at(-1)).toBe("aarch64-apple-darwin");
    expect(native.env).toBeUndefined();
    const configured = remoteBuildCommand(
      releaseTarget("linux-x64"),
      { platform: "linux", arch: "x64" },
      { tauriConfig: '{"productName":"CodexHost Remote"}' },
    );
    expect(configured.env).toEqual({ TAURI_CONFIG: '{"productName":"CodexHost Remote"}' });
    expect(remoteBinaryPath(releaseTarget("linux-x64"))).toBe(
      path.join(root, "apps/desktop-shell/src-tauri/target/release/codexhost-shell"),
    );
    expect(remoteBinaryPath(releaseTarget("windows-x64"))).toMatch(/codexhost-shell\.exe$/u);
  });

  it("feeds the remote Tauri override through TAURI_CONFIG", async () => {
    const override = JSON.parse(await remoteTauriConfigOverride());
    expect(override).toMatchObject({
      productName: "CodexHost Remote",
      identifier: "com.codexhost.remote",
    });
    expect(override.$schema).toBeUndefined();
    const manifest = JSON.parse(await readFile(path.join(root, "package.json"), "utf8"));
    expect(override.version).toBe(manifest.version);
  });
});

describe("CodexHost Remote update repository injection", () => {
  it("threads TAURI_CONFIG and CODEXHOST_REMOTE_UPDATE_REPOSITORY into the cargo env", () => {
    const target = releaseTarget("linux-x64");
    const host = { platform: "linux", arch: "x64" };
    const combined = remoteBuildCommand(target, host, {
      tauriConfig: '{"productName":"CodexHost Remote"}',
      updateRepository: "acme/codex-host",
    });
    expect(combined.env).toEqual({
      TAURI_CONFIG: '{"productName":"CodexHost Remote"}',
      [REMOTE_UPDATE_REPOSITORY_ENV]: "acme/codex-host",
    });
    expect(remoteBuildCommand(target, host, { updateRepository: "acme/codex-host" }).env).toEqual({
      [REMOTE_UPDATE_REPOSITORY_ENV]: "acme/codex-host",
    });
    expect(remoteBuildCommand(target, host, { tauriConfig: "{}" }).env).toEqual({
      TAURI_CONFIG: "{}",
    });
    for (const invalid of ["acme", "acme/codex-host/extra", "acme/..", "a b/c", ""]) {
      expect(() => remoteBuildCommand(target, host, { updateRepository: invalid })).toThrow(
        "owner/repo",
      );
    }
  });

  it("resolves the update repository from the option first, then the environment", () => {
    expect(resolveRemoteUpdateRepository({ environment: {} })).toBeUndefined();
    expect(
      resolveRemoteUpdateRepository({ environment: { [REMOTE_UPDATE_REPOSITORY_ENV]: " " } }),
    ).toBeUndefined();
    expect(
      resolveRemoteUpdateRepository({
        environment: { [REMOTE_UPDATE_REPOSITORY_ENV]: " acme/codex-host " },
      }),
    ).toBe("acme/codex-host");
    expect(
      resolveRemoteUpdateRepository({
        updateRepository: "acme/codex-host",
        environment: { [REMOTE_UPDATE_REPOSITORY_ENV]: "other/repo" },
      }),
    ).toBe("acme/codex-host");
    expect(() =>
      resolveRemoteUpdateRepository({
        environment: { [REMOTE_UPDATE_REPOSITORY_ENV]: "not a repository" },
      }),
    ).toThrow("owner/repo");
  });

  it("accepts --update-repo and rejects malformed repository values", () => {
    const parsed = parseRemotePackageArguments([
      "--target",
      "linux-x64",
      "--update-repo",
      "acme/codex-host",
    ]);
    expect(parsed.updateRepository).toBe("acme/codex-host");
    expect(parseRemotePackageArguments(["--target", "linux-x64"]).updateRepository).toBeUndefined();
    expect(remotePackageUsage()).toContain("--update-repo");
    expect(() =>
      parseRemotePackageArguments(["--target", "linux-x64", "--update-repo", "acme/codex-host/x"]),
    ).toThrow("owner/repo");
  });

  it.runIf(process.platform !== "win32")(
    "passes CODEXHOST_REMOTE_UPDATE_REPOSITORY into the remote cargo build environment",
    async () => {
      const work = await temporaryDirectory();
      try {
        const binaryPath = path.join(work, "codexhost-shell");
        await writeFile(binaryPath, "#!/bin/sh\necho remote fixture\n", { mode: 0o755 });
        const buildCommands = [];
        const runCommand = async ({ command, args, env }, cwd) => {
          if (command === "cargo") {
            buildCommands.push({ command, args, env });
            return;
          }
          execFileSync(command, args, { cwd, stdio: "pipe" });
        };
        await packageRemoteClient({
          target: releaseTarget("linux-x64"),
          version: "1.2.3",
          binary: binaryPath,
          outputDir: path.join(work, "out"),
          platform: "linux",
          arch: "x64",
          environment: { [REMOTE_UPDATE_REPOSITORY_ENV]: "acme/codex-host" },
          runCommand,
        });
        expect(buildCommands).toHaveLength(1);
        expect(buildCommands[0].env[REMOTE_UPDATE_REPOSITORY_ENV]).toBe("acme/codex-host");
        expect(JSON.parse(buildCommands[0].env.TAURI_CONFIG)).toMatchObject({
          productName: "CodexHost Remote",
        });
      } finally {
        await rm(work, { recursive: true, force: true });
      }
    },
  );
});

describe("CodexHost Remote update manifest", () => {
  const baseUrl = "https://github.com/acme/codex-host/releases/download/remote-v0.57.0";
  const targetArtifacts = {
    "linux-x64": ["codexhost-remote-0.57.0-linux-x64.tar.gz", "codexhost-remote_0.57.0_amd64.deb"],
    "linux-arm64": [
      "codexhost-remote-0.57.0-linux-arm64.tar.gz",
      "codexhost-remote_0.57.0_arm64.deb",
    ],
    "windows-x64": [
      "CodexHost-Remote-0.57.0-windows-x64-portable.zip",
      "CodexHost-Remote-Setup-0.57.0-x64.exe",
    ],
    "windows-arm64": [
      "CodexHost-Remote-0.57.0-windows-arm64-portable.zip",
      "CodexHost-Remote-Setup-0.57.0-arm64.exe",
    ],
    "macos-arm64": ["CodexHost-Remote-0.57.0-arm64.dmg"],
    "macos-x64": ["CodexHost-Remote-0.57.0-x64.dmg"],
  };

  function fixtureArtifacts(targetId) {
    return targetArtifacts[targetId].map((fileName, index) => ({
      fileName,
      bytes: 1024 + index,
      sha256: createHash("sha256").update(`${targetId}:${fileName}`).digest("hex"),
    }));
  }

  async function writeRemoteClientManifestFixture(directory, targetId, overrides = {}) {
    await mkdir(directory, { recursive: true });
    const manifest = {
      product: "CodexHost Remote",
      identifier: "com.codexhost.remote",
      target: targetId,
      version: "0.57.0",
      artifacts: fixtureArtifacts(targetId),
      ...overrides,
    };
    await writeFile(
      path.join(directory, "remote-client-manifest.json"),
      `${JSON.stringify(manifest, null, 2)}\n`,
      "utf8",
    );
  }

  function manifestOptions(work) {
    return {
      artifactsDir: work,
      tag: "remote-v0.57.0",
      version: "0.57.0",
      downloadBaseUrl: `${baseUrl}/`,
      publishedAt: "2026-12-26T10:00:00Z",
    };
  }

  it("aggregates all six target manifests into the updater manifest contract", async () => {
    const work = await temporaryDirectory();
    try {
      for (const targetId of supportedReleaseTargets()) {
        await writeRemoteClientManifestFixture(
          path.join(work, `codexhost-remote-${targetId}`),
          targetId,
        );
      }
      const manifest = await buildRemoteUpdateManifest(manifestOptions(work));
      expect(manifest).toMatchObject({
        schemaVersion: 1,
        product: "CodexHost Remote",
        version: "0.57.0",
        tag: "remote-v0.57.0",
        publishedAt: "2026-12-26T10:00:00.000Z",
        notes: "CodexHost Remote 0.57.0",
      });
      expect(Object.keys(manifest.targets)).toEqual([...supportedReleaseTargets()].sort());
      expect(Object.keys(manifest.targets["linux-x64"])).toEqual(["archive", "deb"]);
      expect(Object.keys(manifest.targets["linux-arm64"])).toEqual(["archive", "deb"]);
      expect(Object.keys(manifest.targets["windows-x64"])).toEqual(["installer", "portable"]);
      expect(Object.keys(manifest.targets["windows-arm64"])).toEqual(["installer", "portable"]);
      expect(Object.keys(manifest.targets["macos-arm64"])).toEqual(["dmg"]);
      expect(Object.keys(manifest.targets["macos-x64"])).toEqual(["dmg"]);

      const archive = manifest.targets["linux-x64"].archive;
      expect(Object.keys(archive)).toEqual(["fileName", "url", "bytes", "sha256"]);
      expect(archive).toEqual({
        fileName: "codexhost-remote-0.57.0-linux-x64.tar.gz",
        url: `${baseUrl}/codexhost-remote-0.57.0-linux-x64.tar.gz`,
        bytes: 1024,
        sha256: createHash("sha256")
          .update("linux-x64:codexhost-remote-0.57.0-linux-x64.tar.gz")
          .digest("hex"),
      });
      expect(manifest.targets["linux-x64"].deb.fileName).toBe("codexhost-remote_0.57.0_amd64.deb");
      expect(manifest.targets["windows-x64"].installer).toMatchObject({
        fileName: "CodexHost-Remote-Setup-0.57.0-x64.exe",
        url: `${baseUrl}/CodexHost-Remote-Setup-0.57.0-x64.exe`,
      });
      expect(manifest.targets["windows-arm64"].portable.fileName).toBe(
        "CodexHost-Remote-0.57.0-windows-arm64-portable.zip",
      );
      expect(manifest.targets["macos-x64"].dmg.fileName).toBe("CodexHost-Remote-0.57.0-x64.dmg");
    } finally {
      await rm(work, { recursive: true, force: true });
    }
  });

  it("classifies platform artifacts into the client TargetAssets slots", () => {
    expect(classifyRemoteAssetSlot("linux-x64", "codexhost-remote-0.57.0-linux-x64.tar.gz")).toBe(
      "archive",
    );
    expect(classifyRemoteAssetSlot("linux-arm64", "codexhost-remote_0.57.0_arm64.deb")).toBe("deb");
    expect(classifyRemoteAssetSlot("windows-x64", "CodexHost-Remote-Setup-0.57.0-x64.exe")).toBe(
      "installer",
    );
    expect(
      classifyRemoteAssetSlot("windows-x64", "CodexHost-Remote-0.57.0-windows-x64-portable.zip"),
    ).toBe("portable");
    expect(classifyRemoteAssetSlot("macos-arm64", "CodexHost-Remote-0.57.0-arm64.dmg")).toBe("dmg");
    expect(() =>
      classifyRemoteAssetSlot("linux-x64", "CodexHost-Remote-Setup-0.57.0-x64.exe"),
    ).toThrow("unexpected remote client artifact");
    expect(() =>
      classifyRemoteAssetSlot("macos-x64", "codexhost-remote-0.57.0-linux-x64.tar.gz"),
    ).toThrow("unexpected remote client artifact");
    expect(() =>
      classifyRemoteAssetSlot("windows-x64", "CodexHost-Remote-0.57.0-windows-x64.zip"),
    ).toThrow("unexpected remote client artifact");
    expect(() => classifyRemoteAssetSlot("freebsd-x64", "any.tar.gz")).toThrow(
      "unknown remote client target",
    );
    expect(() => classifyRemoteAssetSlot("linux-x64", undefined)).toThrow("missing a file name");
  });

  it("url-encodes artifact file names under the download base URL", async () => {
    const work = await temporaryDirectory();
    try {
      await writeRemoteClientManifestFixture(path.join(work, "windows-x64"), "windows-x64", {
        artifacts: [
          {
            fileName: "CodexHost-Remote-Setup-0.57.0 x64.exe",
            bytes: 2048,
            sha256: createHash("sha256").update("spaced").digest("hex"),
          },
        ],
      });
      const manifest = await buildRemoteUpdateManifest(manifestOptions(work));
      expect(manifest.targets["windows-x64"].installer.url).toBe(
        `${baseUrl}/CodexHost-Remote-Setup-0.57.0%20x64.exe`,
      );
    } finally {
      await rm(work, { recursive: true, force: true });
    }
  });

  it("rejects version drift, missing manifests, duplicate slots, and unexpected files", async () => {
    const empty = await temporaryDirectory();
    try {
      await expect(buildRemoteUpdateManifest(manifestOptions(empty))).rejects.toThrow(
        "no remote-client-manifest.json files found",
      );
    } finally {
      await rm(empty, { recursive: true, force: true });
    }

    const drift = await temporaryDirectory();
    try {
      await writeRemoteClientManifestFixture(drift, "linux-x64", { version: "0.56.0" });
      await expect(buildRemoteUpdateManifest(manifestOptions(drift))).rejects.toThrow(
        "does not match --version '0.57.0'",
      );
    } finally {
      await rm(drift, { recursive: true, force: true });
    }

    const split = await temporaryDirectory();
    try {
      await writeRemoteClientManifestFixture(path.join(split, "one"), "linux-x64");
      await writeRemoteClientManifestFixture(path.join(split, "two"), "linux-x64");
      await expect(buildRemoteUpdateManifest(manifestOptions(split))).rejects.toThrow(
        "duplicate remote-client-manifest.json for target 'linux-x64'",
      );
    } finally {
      await rm(split, { recursive: true, force: true });
    }

    const extra = await temporaryDirectory();
    try {
      await writeRemoteClientManifestFixture(extra, "linux-x64", {
        artifacts: [
          {
            fileName: "codexhost-remote-0.57.0-linux-x64.tar.gz",
            bytes: 1024,
            sha256: createHash("sha256").update("archive").digest("hex"),
          },
          {
            fileName: "notes.txt",
            bytes: 64,
            sha256: createHash("sha256").update("notes").digest("hex"),
          },
        ],
      });
      await expect(buildRemoteUpdateManifest(manifestOptions(extra))).rejects.toThrow(
        "unexpected remote client artifact",
      );
    } finally {
      await rm(extra, { recursive: true, force: true });
    }

    const duplicatedSlot = await temporaryDirectory();
    try {
      await writeRemoteClientManifestFixture(duplicatedSlot, "linux-x64", {
        artifacts: [
          {
            fileName: "codexhost-remote-0.57.0-linux-x64.tar.gz",
            bytes: 1024,
            sha256: createHash("sha256").update("a").digest("hex"),
          },
          {
            fileName: "codexhost-remote-0.57.0-linux-x64-extra.tar.gz",
            bytes: 1024,
            sha256: createHash("sha256").update("b").digest("hex"),
          },
        ],
      });
      await expect(buildRemoteUpdateManifest(manifestOptions(duplicatedSlot))).rejects.toThrow(
        "more than one archive artifact",
      );
    } finally {
      await rm(duplicatedSlot, { recursive: true, force: true });
    }
  });

  it("rejects unsafe asset metadata and invalid manifest documents", async () => {
    const work = await temporaryDirectory();
    try {
      const validSha = createHash("sha256").update("valid").digest("hex");
      const badBuckets = [
        {
          label: "sha256 uppercase",
          artifacts: [
            {
              fileName: "codexhost-remote-0.57.0-linux-x64.tar.gz",
              bytes: 1024,
              sha256: validSha.toUpperCase(),
            },
          ],
          message: "lowercase hex sha256",
        },
        {
          label: "zero bytes",
          artifacts: [
            { fileName: "codexhost-remote-0.57.0-linux-x64.tar.gz", bytes: 0, sha256: validSha },
          ],
          message: "positive byte count",
        },
        {
          label: "path traversal",
          artifacts: [
            {
              fileName: "../codexhost-remote-0.57.0-linux-x64.tar.gz",
              bytes: 1024,
              sha256: validSha,
            },
          ],
          message: "unsafe file name",
        },
      ];
      for (const bucket of badBuckets) {
        const directory = path.join(work, bucket.label.replaceAll(" ", "-"));
        await writeRemoteClientManifestFixture(directory, "linux-x64", {
          artifacts: bucket.artifacts,
        });
        await expect(buildRemoteUpdateManifest(manifestOptions(work))).rejects.toThrow(
          bucket.message,
        );
        await rm(directory, { recursive: true, force: true });
      }

      const wrongProduct = path.join(work, "wrong-product");
      await writeRemoteClientManifestFixture(wrongProduct, "linux-x64", { product: "CodexHost" });
      await expect(buildRemoteUpdateManifest(manifestOptions(work))).rejects.toThrow(
        "different product",
      );
      await rm(wrongProduct, { recursive: true, force: true });

      const emptyArtifacts = path.join(work, "empty-artifacts");
      await writeRemoteClientManifestFixture(emptyArtifacts, "linux-x64", { artifacts: [] });
      await expect(buildRemoteUpdateManifest(manifestOptions(work))).rejects.toThrow(
        "at least one artifact",
      );
      await rm(emptyArtifacts, { recursive: true, force: true });

      await writeRemoteClientManifestFixture(path.join(work, "valid"), "linux-x64");
      const base = manifestOptions(work);
      for (const invalidBaseUrl of [
        "http://github.com/acme/codex-host/releases/download/remote-v0.57.0",
        "https://user:secret@github.com/acme/codex-host/releases/download/remote-v0.57.0",
        "https://github.com/acme/codex-host/releases/download/remote-v0.57.0?token=1",
        "https://github.com/acme/codex-host/releases/download/remote-v0.57.0#fragment",
        "not a url",
      ]) {
        await expect(
          buildRemoteUpdateManifest({ ...base, downloadBaseUrl: invalidBaseUrl }),
        ).rejects.toThrow();
      }
      await expect(buildRemoteUpdateManifest({ ...base, tag: "v0.57.0" })).rejects.toThrow(
        "must look like remote-v<semver>",
      );
      await expect(buildRemoteUpdateManifest({ ...base, tag: "remote-v0.58.0" })).rejects.toThrow(
        "does not match --version '0.57.0'",
      );
      await expect(buildRemoteUpdateManifest({ ...base, version: "1.2" })).rejects.toThrow(
        "must be valid semver",
      );
      await expect(
        buildRemoteUpdateManifest({ ...base, publishedAt: "yesterday" }),
      ).rejects.toThrow("--published-at");
    } finally {
      await rm(work, { recursive: true, force: true });
    }
  });

  it("parses the manifest CLI options and rejects malformed arguments", () => {
    expect(parseUpdateManifestArguments(["--help"])).toEqual({ help: true });
    expect(remoteUpdateManifestUsage()).toContain("--download-base-url");
    expect(
      parseUpdateManifestArguments([
        "--artifacts-dir",
        "/tmp/artifacts",
        "--tag=remote-v0.57.0",
        "--version",
        "0.57.0",
        "--download-base-url",
        `${baseUrl}/`,
        "--output",
        "/tmp/remote-update-manifest.json",
        "--published-at",
        "2026-12-26T10:00:00Z",
        "--notes",
        "Update",
      ]),
    ).toEqual({
      help: false,
      artifactsDir: "/tmp/artifacts",
      tag: "remote-v0.57.0",
      version: "0.57.0",
      downloadBaseUrl: baseUrl,
      output: "/tmp/remote-update-manifest.json",
      publishedAt: "2026-12-26T10:00:00.000Z",
      notes: "Update",
    });
    expect(() => parseUpdateManifestArguments([])).toThrow("--artifacts-dir is required");
    expect(() => parseUpdateManifestArguments(["--artifacts-dir"])).toThrow(
      "--artifacts-dir requires a value",
    );
    expect(() => parseUpdateManifestArguments(["--artifacts-dir", "a", "--nope"])).toThrow(
      "unknown update manifest option",
    );
    expect(() =>
      parseUpdateManifestArguments(["--artifacts-dir", "a", "--artifacts-dir=b"]),
    ).toThrow("--artifacts-dir may only be provided once");
  });
});

function snakeToCamel(value) {
  return value.replace(/_([a-z])/gu, (_, letter) => letter.toUpperCase());
}

describe("CodexHost Remote update manifest contract", () => {
  it("matches the Manifest, TargetAssets, and Asset fields in remote_updater.rs", async () => {
    const rust = await readFile(
      path.join(root, "apps/desktop-shell/src-tauri/src/remote_updater.rs"),
      "utf8",
    );
    const structFields = (name) => {
      const match = new RegExp(`pub\\(crate\\) struct ${name} \\{([\\s\\S]*?)\\n\\}`, "u").exec(
        rust,
      );
      expect(match, `${name} struct`).toBeTruthy();
      return [...match[1].matchAll(/pub\(crate\) (\w+):/gu)]
        .map((field) => snakeToCamel(field[1]))
        .sort();
    };
    expect(rust).toContain('#[serde(rename = "schemaVersion")]');
    expect(rust).toContain('#[serde(default, rename = "publishedAt")]');
    expect(rust).toContain('#[serde(rename_all = "camelCase")]\npub(crate) struct TargetAssets');
    expect(rust).toContain('#[serde(rename_all = "camelCase")]\npub(crate) struct Asset');
    expect(structFields("TargetAssets")).toEqual([...REMOTE_UPDATE_ASSET_SLOTS].sort());
    expect(structFields("Asset")).toEqual(["bytes", "fileName", "sha256", "url"]);
    expect(rust).toContain("MAX_MANIFEST_BYTES: u64 = 256 * 1024");
    expect(rust).toContain("MAX_ARCHIVE_BYTES: u64 = 128 * 1024 * 1024");

    const work = await temporaryDirectory();
    try {
      for (const targetId of supportedReleaseTargets()) {
        const directory = path.join(work, `codexhost-remote-${targetId}`);
        await mkdir(directory, { recursive: true });
        const names = {
          "linux-x64": [
            "codexhost-remote-0.57.0-linux-x64.tar.gz",
            "codexhost-remote_0.57.0_amd64.deb",
          ],
          "linux-arm64": [
            "codexhost-remote-0.57.0-linux-arm64.tar.gz",
            "codexhost-remote_0.57.0_arm64.deb",
          ],
          "windows-x64": [
            "CodexHost-Remote-0.57.0-windows-x64-portable.zip",
            "CodexHost-Remote-Setup-0.57.0-x64.exe",
          ],
          "windows-arm64": [
            "CodexHost-Remote-0.57.0-windows-arm64-portable.zip",
            "CodexHost-Remote-Setup-0.57.0-arm64.exe",
          ],
          "macos-arm64": ["CodexHost-Remote-0.57.0-arm64.dmg"],
          "macos-x64": ["CodexHost-Remote-0.57.0-x64.dmg"],
        }[targetId];
        await writeFile(
          path.join(directory, "remote-client-manifest.json"),
          JSON.stringify({
            product: "CodexHost Remote",
            identifier: "com.codexhost.remote",
            target: targetId,
            version: "0.57.0",
            artifacts: names.map((fileName) => ({
              fileName,
              bytes: 4096,
              sha256: createHash("sha256").update(fileName).digest("hex"),
            })),
          }),
          "utf8",
        );
      }
      const manifest = await buildRemoteUpdateManifest({
        artifactsDir: work,
        tag: "remote-v0.57.0",
        version: "0.57.0",
        downloadBaseUrl: "https://github.com/acme/codex-host/releases/download/remote-v0.57.0",
        publishedAt: "2026-12-26T10:00:00Z",
      });

      expect(Object.keys(manifest).sort()).toEqual(structFields("Manifest"));
      expect(Buffer.byteLength(`${JSON.stringify(manifest, null, 2)}\n`)).toBeLessThanOrEqual(
        256 * 1024,
      );
      for (const slots of Object.values(manifest.targets)) {
        for (const [slot, asset] of Object.entries(slots)) {
          expect(REMOTE_UPDATE_ASSET_SLOTS).toContain(slot);
          expect(Object.keys(asset).sort()).toEqual(structFields("Asset"));
          expect(asset.fileName.length).toBeGreaterThan(0);
          expect(asset.fileName.length).toBeLessThanOrEqual(128);
          expect(asset.fileName).not.toMatch(/^\.|[\\/:\p{Cc}]/u);
          expect(asset.sha256).toMatch(/^[0-9a-f]{64}$/u);
          expect(asset.bytes).toBeGreaterThan(0);
          expect(asset.bytes).toBeLessThanOrEqual(128 * 1024 * 1024);
          const url = new URL(asset.url);
          expect(url.protocol).toBe("https:");
          expect(url.username).toBe("");
          expect(url.password).toBe("");
          expect(url.pathname.endsWith(`/${encodeURIComponent(asset.fileName)}`)).toBe(true);
        }
      }
      expect(manifest.schemaVersion).toBe(1);
      expect(manifest.product).toBe("CodexHost Remote");
      expect(manifest.version).toBe("0.57.0");
    } finally {
      await rm(work, { recursive: true, force: true });
    }
  });
});

describe("CodexHost Remote payload cleanliness", () => {
  it("flags archives that carry the full CodexHost runtime", () => {
    const entries = [
      "codexhost-remote-1.2.3-linux-x64/bin/codexhost-remote",
      "codexhost-remote-1.2.3-linux-x64/runtime/node",
      "codexhost-remote-1.2.3-linux-x64/app/web-server.mjs",
      "codexhost-remote-1.2.3-linux-x64/app/host-runtime/main.mjs",
      "codexhost-remote-1.2.3-linux-x64/app/web-modules/node_modules/node-pty/package.json",
      "codexhost-remote-1.2.3-linux-x64/app/plugins/harness-plugins/enabled.json",
      "codexhost-remote-1.2.3-linux-x64/libexec/codexhost-shim",
      "codexhost-remote-1.2.3-linux-x64/libexec/codexhost-updater",
      "codexhost-remote-1.2.3-linux-x64/node.exe",
    ];
    expect(forbiddenRemotePayloadEntries(entries)).toEqual(entries.slice(1));
    expect(() => assertRemotePayloadClean(entries, "remote tarball")).toThrow(
      "remote tarball contains forbidden entries",
    );
    expect(
      assertRemotePayloadClean([
        entries[0],
        "codexhost-remote-1.2.3-linux-x64/share/applications/codexhost-remote.desktop",
      ]),
    ).toHaveLength(2);
  });
});

describe("CodexHost Remote Linux packaging", () => {
  it("stages the Debian tree with the expected control file and files", async () => {
    const work = await temporaryDirectory();
    const binaryPath = path.join(work, "codexhost-shell");
    await writeFile(binaryPath, "fixture binary");
    try {
      expect(remoteDebArchitecture(releaseTarget("linux-x64"))).toBe("amd64");
      expect(remoteDebArchitecture(releaseTarget("linux-arm64"))).toBe("arm64");
      const debRoot = path.join(work, "deb");
      await stageLinuxDebRoot({
        debRoot,
        version: "1.2.3",
        architecture: "arm64",
        binaryPath,
        iconPath: brandIcon,
      });
      const control = await readFile(path.join(debRoot, "DEBIAN/control"), "utf8");
      expect(control).toContain("Package: codexhost-remote");
      expect(control).toContain("Version: 1.2.3");
      expect(control).toContain("Architecture: arm64");
      expect(control).toContain(
        "Depends: libwebkit2gtk-4.1-0 | libwebkit2gtk-4.0-37, libgtk-3-0, libdbus-1-3",
      );
      expect((await stat(path.join(debRoot, "usr/bin/codexhost-remote"))).mode & 0o777).toBe(0o755);
      expect(
        await readFile(
          path.join(debRoot, "usr/share/applications/codexhost-remote.desktop"),
          "utf8",
        ),
      ).toBe(remoteLinuxDesktopEntry());
    } finally {
      await rm(work, { recursive: true, force: true });
    }
  });

  it.runIf(process.platform !== "win32")(
    "assembles a clean linux tar.gz, manifest, and install scripts",
    async () => {
      const work = await temporaryDirectory();
      const binaryPath = path.join(work, "codexhost-shell");
      await writeFile(binaryPath, "#!/bin/sh\necho remote fixture\n", { mode: 0o755 });
      const outputDir = path.join(work, "out");
      try {
        const target = releaseTarget("linux-x64");
        const archiveName = remoteLinuxArchiveName(target, "1.2.3");
        expect(archiveName).toBe("codexhost-remote-1.2.3-linux-x64");
        const result = await packageRemoteClient({
          target,
          version: "1.2.3",
          binary: binaryPath,
          outputDir,
          skipBuild: true,
        });
        const archivePath = path.join(outputDir, `${archiveName}.tar.gz`);
        expect(result.artifacts).toContain(archivePath);

        const manifest = JSON.parse(
          await readFile(path.join(outputDir, "remote-client-manifest.json"), "utf8"),
        );
        expect(manifest).toMatchObject({
          product: "CodexHost Remote",
          identifier: "com.codexhost.remote",
          target: "linux-x64",
          version: "1.2.3",
        });
        const archive = manifest.artifacts.find(
          (artifact) => artifact.fileName === `${archiveName}.tar.gz`,
        );
        expect(archive.bytes).toBe((await stat(archivePath)).size);
        expect(archive.sha256).toBe(
          createHash("sha256")
            .update(await readFile(archivePath))
            .digest("hex"),
        );

        const listing = execFileSync("tar", ["-tzf", archivePath], { encoding: "utf8" });
        const entries = listing.split(/\r?\n/u).filter(Boolean);
        expect(entries).toEqual(
          expect.arrayContaining([
            `${archiveName}/bin/codexhost-remote`,
            `${archiveName}/share/applications/codexhost-remote.desktop`,
            `${archiveName}/share/icons/hicolor/256x256/apps/codexhost-remote.png`,
            `${archiveName}/install.sh`,
            `${archiveName}/uninstall.sh`,
          ]),
        );
        expect(forbiddenRemotePayloadEntries(entries)).toEqual([]);

        const extract = path.join(work, "extract");
        await mkdir(extract, { recursive: true });
        execFileSync("tar", ["-xzf", archivePath, "-C", extract]);
        const stagedRoot = path.join(extract, archiveName);
        for (const relative of ["bin/codexhost-remote", "install.sh", "uninstall.sh"]) {
          expect((await stat(path.join(stagedRoot, relative))).mode & 0o777).toBe(0o755);
        }
        const desktopEntry = await readFile(
          path.join(stagedRoot, "share/applications/codexhost-remote.desktop"),
          "utf8",
        );
        expect(desktopEntry).toContain("Name=CodexHost Remote");
        expect(desktopEntry).toContain("StartupWMClass=codexhost-remote");
        const installScript = await readFile(path.join(stagedRoot, "install.sh"), "utf8");
        expect(installScript).toContain('BIN_DIR="$HOME/.local/bin"');
        expect(installScript).toContain("XDG_DATA_HOME:-$HOME/.local/share");
        expect(await readFile(path.join(stagedRoot, "uninstall.sh"), "utf8")).toContain(
          "codexhost-remote.desktop",
        );
      } finally {
        await rm(work, { recursive: true, force: true });
      }
    },
  );
});

describe("CodexHost Remote platform package definitions", () => {
  it("defines an independent macOS app bundle and DMG script", async () => {
    const scriptPath = path.join(root, "scripts/release/macos/package-remote.sh");
    const [source, shellPlist] = await Promise.all([
      readFile(scriptPath, "utf8"),
      readFile(path.join(root, "apps/desktop-shell/src-tauri/Info.plist"), "utf8"),
    ]);
    expect(source).toContain('*/"CodexHost Remote.app")');
    expect(source).toContain('cp "$BINARY_PATH" "$CONTENTS/MacOS/codexhost-remote"');
    expect(source).toContain("<key>CFBundleExecutable</key>\n  <string>codexhost-remote</string>");
    expect(source).toContain(
      "<key>CFBundleIdentifier</key>\n  <string>com.codexhost.remote</string>",
    );
    expect(source).toContain("<key>CFBundleDisplayName</key>\n  <string>CodexHost Remote</string>");
    expect(source).toContain("<key>CFBundleName</key>\n  <string>CodexHost Remote</string>");
    expect(source).toContain("iconutil -c icns");
    expect(source).toContain('create-dmg \\\n  --volname "CodexHost Remote"');
    expect(source).toContain('--icon "CodexHost Remote.app" 200 190');
    expect(source).toContain("codesign --verify --deep --strict");
    expect(source).toContain("hdiutil verify");
    expect(source).toContain('SIGN_IDENTITY="${CODEXHOST_MACOS_SIGN_IDENTITY:--}"');
    const transportSecurity = [
      "<key>NSAppTransportSecurity</key>",
      "  <dict>",
      "    <key>NSAllowsLocalNetworking</key>",
      "    <true/>",
      "  </dict>",
    ].join("\n");
    for (const [plist, description] of [
      [source, "CodexHost Remote connects to your CodexHost computer on the local network."],
      [shellPlist, "CodexHost connects to your CodexHost computer on the local network."],
    ]) {
      expect(plist).toContain('<?xml version="1.0" encoding="UTF-8"?>');
      expect(plist).toContain('<plist version="1.0">');
      expect(plist).toContain("</dict>\n</plist>");
      expect(plist).toContain(`  ${transportSecurity}`);
      expect(plist).toContain(
        `<key>NSLocalNetworkUsageDescription</key>\n  <string>${description}</string>`,
      );
      expect(plist).not.toContain("NSAllowsArbitraryLoads");
    }
    expect(shellPlist.trimEnd().endsWith("</plist>")).toBe(true);
    for (const forbidden of [
      "runtime/node",
      "codexhost-shim",
      "codexhost-updater",
      "libexec",
      "web-modules",
      "host-runtime",
      "harness-plugins",
    ]) {
      expect(source).not.toContain(forbidden);
    }
    if (process.platform !== "win32") {
      execFileSync("bash", ["-n", scriptPath], { stdio: "pipe" });
    }
  });

  it("keeps the Windows remote installer independent from the full installer", async () => {
    const [remoteIss, script] = await Promise.all([
      readFile(path.join(root, "scripts/release/windows/RemoteInstaller.iss"), "utf8"),
      readFile(path.join(root, "scripts/release/windows/package-remote.ps1"), "utf8"),
    ]);
    const fullInstallerAppId = "8A7B4E80-A650-4D47-9D05-8D4D7F13E67E";
    const appId = (source) => /^AppId=\{\{([0-9A-F-]{36})\}/mu.exec(source)?.[1];
    expect(appId(remoteIss)).toMatch(/^[0-9A-F-]{36}$/u);
    expect(appId(remoteIss)).not.toBe(fullInstallerAppId);
    expect(remoteIss).toContain("AppName=CodexHost Remote");
    expect(remoteIss).toContain("DefaultDirName={localappdata}\\Programs\\CodexHost Remote");
    expect(remoteIss).toContain("PrivilegesRequired=lowest");
    expect(remoteIss).toContain('Filename: "{app}\\codexhost-remote.exe"');
    expect(remoteIss).toContain('AppUserModelID: "com.codexhost.remote"');
    expect(remoteIss).toContain(
      'Source: "{#BinaryPath}"; DestDir: "{app}"; DestName: "codexhost-remote.exe"',
    );
    for (const forbidden of [
      "codexhost-updater.exe",
      "codexhost-start.exe",
      "runtime\\node",
      "codexhost-install-helper",
      "\\bin\\codexhost",
    ]) {
      expect(remoteIss).not.toContain(forbidden);
    }
    expect(script).toContain('Join-Path $PSScriptRoot "RemoteInstaller.iss"');
    expect(script).toContain("CodexHost-Remote-$Version-windows-$Architecture-portable.zip");
    expect(script).toContain("CodexHost-Remote-Setup-$Version-$Architecture.exe");
    expect(script).toContain("ISCC.exe");
    expect(script).not.toMatch(/Resolve-Path\b[^\r\n]*-PathType/u);
    expect(script).toContain("Test-Path -LiteralPath $BinaryPath -PathType Leaf");
    expect(script).toContain("Resolve-Path -LiteralPath $BinaryPath");
    expect(script).toContain("Compress-Archive");
  });

  it("keeps the remote Tauri override aligned with the host manifest", async () => {
    const [remoteSource, tauriSource, packageSource] = await Promise.all([
      readFile(path.join(root, "apps/desktop-shell/src-tauri/tauri.remote.conf.json"), "utf8"),
      readFile(path.join(root, "apps/desktop-shell/src-tauri/tauri.conf.json"), "utf8"),
      readFile(path.join(root, "package.json"), "utf8"),
    ]);
    const remote = JSON.parse(remoteSource);
    const full = JSON.parse(tauriSource);
    const manifest = JSON.parse(packageSource);
    expect(remote).toMatchObject({
      productName: "CodexHost Remote",
      identifier: "com.codexhost.remote",
    });
    expect(remote.identifier).not.toBe(full.identifier);
    expect(remote.version).toBe(full.version);
    expect(remote.version).toBe(manifest.version);
  });
});

describe("CodexHost Remote GitHub Actions workflow", () => {
  const expectedRunners = {
    "macos-arm64": "macos-15",
    "macos-x64": "macos-15",
    "windows-x64": "windows-latest",
    "windows-arm64": "windows-latest",
    "linux-x64": "ubuntu-22.04",
    "linux-arm64": "ubuntu-22.04-arm",
  };

  it("covers every release target on its host runner", async () => {
    const source = await readFile(workflowPath, "utf8");
    expect(Object.keys(expectedRunners).sort()).toEqual([...supportedReleaseTargets()].sort());
    for (const [target, runner] of Object.entries(expectedRunners)) {
      expect(source).toContain(`${JSON.stringify(target)}: ${JSON.stringify(runner)}`);
      expect(source).toContain(`- "${target}"`);
    }
    expect(source).toContain('pathToFileURL(resolve("scripts/release/targets.mjs")).href');
    expect(source).toContain("RELEASE_TARGETS[target].rustTarget");
    expect(source).toContain("fromJSON(needs.prepare.outputs.matrix)");
  });

  it("pins every action to a full commit SHA and keeps credentials out of checkouts", async () => {
    const source = await readFile(workflowPath, "utf8");
    const references = [...source.matchAll(/^\s*(?:-\s+)?uses:\s*(\S+)/gmu)].map(
      (match) => match[1],
    );
    expect(references.length).toBeGreaterThanOrEqual(6);
    for (const reference of references) {
      expect(reference).toMatch(/^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+@[0-9a-f]{40}$/u);
    }
    const checkouts = source.split("actions/checkout@").slice(1);
    expect(checkouts.length).toBeGreaterThan(0);
    for (const checkout of checkouts) {
      expect(checkout.split(/\n\s*- name:/u)[0]).toContain("persist-credentials: false");
    }
    expect(source).toContain("permissions:\n  contents: read\n");
    expect(source).toContain("      contents: write\n");
  });

  it("passes dispatch inputs through env and never interpolates them into run steps", async () => {
    const source = await readFile(workflowPath, "utf8");
    expect(source).not.toMatch(/run:.*\$\{\{\s*inputs\./u);
    expect(source).toContain("INPUT_TARGET: ${{ inputs.target }}");
    expect(source).toContain("INPUT_PUBLISH_RELEASE: ${{ inputs.publish_release }}");
    expect(source).toContain("INPUT_RELEASE_TAG: ${{ inputs.release_tag }}");
    expect(source).toContain("INPUT_PRERELEASE: ${{ inputs.prerelease }}");
    for (const variable of [
      "INPUT_TARGET",
      "INPUT_PUBLISH_RELEASE",
      "INPUT_RELEASE_TAG",
      "INPUT_PRERELEASE",
    ]) {
      expect(source).toContain(`process.env.${variable}`);
    }
    const bodies = workflowRunBodies(source);
    expect(bodies.length).toBeGreaterThan(8);
    for (const body of bodies) {
      expect(body).not.toMatch(/\$\{\{\s*inputs\./u);
      expect(body).not.toMatch(/\$\{\{\s*github\.event\.inputs\./u);
    }
    expect(source).toContain("must look like remote-v<semver>");
    expect(source).toContain("does not match package.json version");
  });

  it("builds the remote-only shell without npm installs and uploads per-target artifacts", async () => {
    const source = await readFile(workflowPath, "utf8");
    expect(source).toContain("node scripts/release/package-remote-client.mjs");
    expect(source).toContain('--target "$TARGET"');
    expect(source).toContain('--output-dir "dist/release-remote/$TARGET"');
    expect(source).toContain('--version "$VERSION"');
    expect(source).not.toContain("npm ci");
    expect(source).not.toContain("build:typescript");
    expect(source).toContain("name: codexhost-remote-${{ matrix.target }}");
    expect(source).toContain("if-no-files-found: error");
    expect(source).toContain("remote-client-manifest.json");
    expect(source).toContain("libwebkit2gtk-4.1-dev");
    expect(source).toContain("libgtk-3-dev");
    expect(source).toContain("libayatana-appindicator3-dev");
    expect(source).toContain("librsvg2-dev");
    expect(source).toContain("libdbus-1-dev");
    expect(source).toContain("pkg-config");
    expect(source).toContain("choco install innosetup --no-progress -y");
    expect(source).toContain("brew install create-dmg");
    expect(source).toContain("RUSTUP_TOOLCHAIN: 1.97.1");
    expect(source).toContain("shared-key: remote-client-${{ matrix.target }}");
  });

  it("handles macOS signing, ad-hoc fallback, and keychain cleanup", async () => {
    const source = await readFile(workflowPath, "utf8");
    expect(source).toContain("Import macOS signing certificate");
    expect(source).toContain("secrets.MACOS_SIGN_P12_BASE64");
    expect(source).toContain('echo "CODEXHOST_MACOS_SIGN_IDENTITY=-" >> "$GITHUB_ENV"');
    expect(source).toContain("Notarize and staple macOS DMG");
    expect(source).toContain("xcrun notarytool submit");
    expect(source).toContain("xcrun stapler staple");
    expect(source).toContain("Clean up macOS signing keychain and credentials");
    expect(source).toContain("if: always() && runner.os == 'macOS'");
    expect(source).toContain("security delete-keychain");
  });

  it("summarizes checksums and publishes tagged releases idempotently", async () => {
    const source = await readFile(workflowPath, "utf8");
    expect(source).toContain('tags:\n      - "remote-v*"');
    expect(source).toContain('branches:\n      - "main"');
    expect(source).toContain("pattern: codexhost-remote-*");
    expect(source).toContain("sha256sum");
    expect(source).toContain("SHA256SUMS-remote.txt");
    expect(source).toContain("codexhost-remote-checksums");
    expect(source).toContain("GITHUB_STEP_SUMMARY");
    expect(source).toContain("gh release upload");
    expect(source).toContain("--clobber");
    expect(source).toContain("gh release create");
    expect(source).toContain("needs.prepare.outputs.should_publish == 'true'");
    expect(source).toContain("RELEASE_TAG: ${{ needs.prepare.outputs.release_tag }}");
    expect(source).toContain("PRERELEASE: ${{ needs.prepare.outputs.prerelease }}");
    expect(source).toContain("--prerelease --latest=false");
  });

  it("injects CODEXHOST_REMOTE_UPDATE_REPOSITORY and publishes remote-update-manifest.json", async () => {
    const source = await readFile(workflowPath, "utf8");
    expect(source).toContain("CODEXHOST_REMOTE_UPDATE_REPOSITORY: ${{ github.repository }}");
    expect(source).toContain("node scripts/release/build-remote-update-manifest.mjs");
    expect(source).toContain("--artifacts-dir release-assets");
    expect(source).toContain('--tag "$TAG"');
    expect(source).toContain('--version "$VERSION"');
    expect(source).toContain(
      '--download-base-url "https://github.com/${GITHUB_REPOSITORY}/releases/download/${TAG}"',
    );
    expect(source).toContain("--output remote-update-manifest.json");
    expect(source).toContain('TAG="${RELEASE_TAG:-remote-v${VERSION}}"');
    expect(source).toContain('assets+=("remote-update-manifest.json")');
    expect(source).toContain('- "scripts/release/build-remote-update-manifest.mjs"');
    expect(existsSync(path.join(root, "scripts/release/build-remote-update-manifest.mjs"))).toBe(
      true,
    );
    const checksumUpload = source
      .split("- name: Upload remote client checksums")[1]
      .split("- name:")[0];
    expect(checksumUpload).toContain("SHA256SUMS-remote.txt");
    expect(checksumUpload).toContain("remote-update-manifest.json");
    expect(source.match(/name: Checkout repository/gu)).toHaveLength(3);
  });

  it("only watches paths that exist in the repository", async () => {
    const source = await readFile(workflowPath, "utf8");
    for (const watched of [
      "scripts/release/package-remote-client.mjs",
      "scripts/release/macos/package-remote.sh",
      "scripts/release/windows/RemoteInstaller.iss",
      "scripts/release/windows/package-remote.ps1",
      ".github/workflows/remote-client-release.yml",
    ]) {
      expect(source).toContain(`- "${watched}"`);
      expect(existsSync(path.join(root, watched))).toBe(true);
    }
  });
});
