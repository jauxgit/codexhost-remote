# 架构与打包说明

本文说明 CodexHost Remote 当前的结构、打包产物与自更新契约。

## 构成

- `apps/desktop-shell/`：Tauri 2 桌面壳。`remote-only` 编译特性启用纯远程客户端行为：
  - 不查找、不启动本机 `codexhost` launcher，也不启动本地 Web 服务或 Node.js 运行时；
  - 无参启动时根据 `<data_dir>/launch-preferences-v1.json` 直接连接已记住的远端目标，否则进入引导页；
  - 数据目录默认 `~/.codexhost-remote`，标识符 `com.codexhost.remote`，可与完整版 CodexHost 同机共存。
- `crates/platform/`：跨平台原生集成 crate（启动、进程、安装与外部链接等），由桌面壳作为唯一内部路径依赖使用。
- `scripts/release/`：独立的打包与发布辅助脚本。

## remote-only 编译特性

`apps/desktop-shell/src-tauri/Cargo.toml` 定义 `remote-only` 特性，同时启用纯 Rust 自更新依赖（`ureq`、`rustls`、`sha2`、`flate2`、`tar`、`zip`、`semver`）。默认特性仍保留完整版构建路径；本仓库不删除非 `remote-only` 代码。

## 打包产物

统一入口为 `scripts/release/package-remote-client.mjs`：

| 目标 | 产物 |
| --- | --- |
| `macos-arm64` / `macos-x64` | `CodexHost-Remote-<version>-<arch>.dmg` |
| `windows-x64` / `windows-arm64` | `CodexHost-Remote-Setup-<version>-<arch>.exe`（Inno Setup）与 `CodexHost-Remote-<version>-windows-<arch>-portable.zip` |
| `linux-x64` / `linux-arm64` | `codexhost-remote-<version>-linux-<arch>.tar.gz`，`dpkg-deb` 可用时额外产出 `codexhost-remote_<version>_<arch>.deb` |

每个目标的输出目录都会写入 `remote-client-manifest.json`，记录产物文件名、字节数与 SHA-256。打包脚本会拒绝包含 `node`、`host-runtime`、`web-server`、`web-modules`、`harness-plugins` 等完整版运行时条目的归档。

## 更新清单契约

`scripts/release/build-remote-update-manifest.mjs` 汇总 6 个目标的 `remote-client-manifest.json`，生成 `remote-update-manifest.json`：

- `schemaVersion: 1`，`product: "CodexHost Remote"`，含 `version`、`tag`、`publishedAt`、`notes`；
- `targets.<target>` 下按插槽分类：`linux-*` 为 `archive` + `deb`，`windows-*` 为 `installer` + `portable`，`macos-*` 为 `dmg`；
- 每个资产包含 `fileName`、`url`、`bytes`、`sha256`，下载地址基于 Release tag 的 https 前缀生成，并拒绝含凭据、查询串或片段的基础地址。

客户端自更新源优先级：`<data_dir>/remote-update-config-v1.json` 覆盖配置 → 编译期注入的 `CODEXHOST_REMOTE_UPDATE_REPOSITORY` → 未配置时给出明确提示。

## 版本同步

`scripts/release/prepare-version.mjs` 仅在本仓库实际存在的清单文件之间同步版本：`package.json`、`package-lock.json`、根 `Cargo.toml`（`[workspace.package]`）、根 `Cargo.lock`，以及 `apps/desktop-shell/src-tauri/Cargo.toml`、其 `Cargo.lock`、`tauri.conf.json` 与 `tauri.remote.conf.json`。`validateReleaseVersion` 已内联在本脚本中，不再依赖上游 monorepo 的自动化包。

## CI 与发布

- `.github/workflows/ci.yml`：Linux 下运行 `codexhost-platform` 测试、`remote-only` 桌面壳测试与打包脚本单测。
- `.github/workflows/remote-client-release.yml`：手动触发或 `remote-v*` tag 触发，按 6 个目标在各自 runner 上构建、签名/公证（macOS 可选凭据）、汇总校验和与更新清单并发布 GitHub Release。
