# CodexHost Remote

CodexHost Remote 是一个轻量的远程桌面瘦客户端：本机不安装 Node.js、不运行 CodexHost 主机服务，也不在本机启动任何 Agent，只负责把桌面界面连接到你在自己机器上运行的 CodexHost 远端主机。

> 本项目是受 [BytePioneer-AI/codex-host](https://github.com/BytePioneer-AI/codex-host) 启发、基于其源码二次开发的独立衍生项目，详见[衍生来源与开源定位声明](#衍生来源与开源定位声明)与 [NOTICE](NOTICE)。

## 特性

- **本机零依赖**：单个原生可执行文件，不携带 Node.js 运行时、Host 运行时、Web 服务或预装 Harness 插件。
- **多种连接方式**：HTTP(S) 直连、局域网 / Tailscale 地址、Relay v1 / Relay v2，以及原生 SSH 隧道。
- **系统凭据库**：SSH 隧道可选保存凭据，使用操作系统钥匙串（macOS Keychain / Windows Credential Manager / Linux Secret Service）。
- **同机隔离共存**：独立标识符 `com.codexhost.remote`、独立数据目录 `~/.codexhost-remote` 与独立实例锁，可与完整版 CodexHost 安装在同一台机器上。
- **纯 Rust 自更新**：通过 GitHub Release 上的 `remote-update-manifest.json` + SHA-256 校验完成一键更新，无额外私钥或外部更新器。
- **三端独立打包**：macOS DMG、Windows 安装包与便携版、Linux `tar.gz` 与可选 `.deb`，由 GitHub Actions 统一构建发布。

## 使用方式

1. 在你有控制权的机器上部署并启动 CodexHost 主机服务（例如 `codexhost web`）。
2. 在本机安装 CodexHost Remote 客户端（来自本仓库的 GitHub Releases 页面，或按下文从源码构建）。
3. 首次启动进入引导页，填写远端主机地址（HTTP(S) / LAN / Tailscale）、Relay 链接或 SSH 隧道信息。
4. 连接成功后即可像普通桌面应用一样使用远端主机上的工作区与 Agent 会话。

## 从源码构建

### 前置条件

- Rust 1.97.1（`rust-toolchain.toml` 已固定）
- 系统 WebView 与 Tauri 依赖：macOS 自带；Windows 需 WebView2；Linux 需 `libwebkit2gtk-4.1-dev`、`libgtk-3-dev`、`libayatana-appindicator3-dev`、`librsvg2-dev`、`libdbus-1-dev` 与 `pkg-config`
- 打包脚本需要 Node.js（见 `.node-version`）

### 本地构建与打包

```sh
# 编译远程瘦客户端（只需 remote-only 特性）
cargo build --release --manifest-path apps/desktop-shell/src-tauri/Cargo.toml --features remote-only

# 打包当前平台（示例：Linux x64）
node scripts/release/package-remote-client.mjs --target linux-x64 --skip-build
```

`--target` 取值：`macos-arm64`、`macos-x64`、`windows-x64`、`windows-arm64`、`linux-x64`、`linux-arm64`。若省略 `--skip-build`，脚本会先以 `remote-only` 特性执行 release 构建。

## 发布流程

发布由 `.github/workflows/remote-client-release.yml` 驱动：

- **手动触发**（`workflow_dispatch`）：选择目标平台（或 `all`），可勾选 `publish_release` 并填写形如 `remote-v0.57.0` 的 `release_tag`。
- **Tag 触发**：推送 `remote-v*` 标签即自动构建并发布。

工作流会为 6 个目标生成平台产物与 `remote-client-manifest.json`，汇总 `SHA256SUMS-remote.txt` 与 `remote-update-manifest.json`，并上传到对应 GitHub Release。构建时自动注入 `CODEXHOST_REMOTE_UPDATE_REPOSITORY=${{ github.repository }}` 作为自更新源。

## 开发与测试

```sh
# Rust：远端瘦客户端（remote-only 特性）
cargo test --manifest-path apps/desktop-shell/src-tauri/Cargo.toml --features remote-only

# Rust：跨平台集成 crate
cargo test --manifest-path Cargo.toml -p codexhost-platform

# 打包与更新清单脚本单元测试
npm install
npm run test:release
```

## 目录结构

| 路径 | 职责 |
| --- | --- |
| `apps/desktop-shell/` | Tauri 原生壳与引导/加载页 UI（保留 `remote-only` 编译特性结构） |
| `crates/platform/` | 跨平台原生集成 crate（启动、安装、进程与凭据相关能力） |
| `crates/launcher/assets/` | 应用图标 |
| `scripts/release/` | 远端客户端打包、版本准备与更新清单生成脚本 |
| `.github/workflows/` | 发布工作流与精简 CI |
| `tests/release/` | 打包脚本与工作流契约单元测试 |
| `docs/architecture.md` | 架构、打包与自更新说明 |

## 衍生来源与开源定位声明

- **衍生关系**：CodexHost Remote 受 [BytePioneer-AI/codex-host](https://github.com/BytePioneer-AI/codex-host) 启发，并基于其 `apps/desktop-shell`、`crates/platform` 及相关打包脚本源码二次开发。基准提交为 `ebaa96950d62eb796b4584b096318b48b1b594c1`（上游 `feat/remote-thin-client` 分支），merge-base 为 `8fc4cf1987e032d6c9aada16946644bb3d716dc4`。
- **非官方**：本项目是社区独立衍生客户端，与原项目作者无隶属或背书关系，也不代表原项目官方发布。
- **遵守原项目定位**：沿用原项目的开源立场——免费开源、本地优先、不绑定账号、不转卖模型额度、不代理用户凭据。本客户端只连接你自己机器上运行的 CodexHost 主机服务，不提供任何账号、代充、代管或模型额度中转服务。
- **上游版权**：上游源码版权归原 codexhost 贡献者所有；本项目修改部分由 CodexHost Remote 衍生贡献者维护。完整衍生修改清单见 [NOTICE](NOTICE)。

## License

本项目继续以 [LGPL-3.0](LICENSE) 许可证开源。`LICENSE` 文件保留上游 LGPL-3.0 全文，衍生关系与修改说明见 [NOTICE](NOTICE)。
