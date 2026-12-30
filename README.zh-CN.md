<div align="center">

<img src="singland/icons/logo-256.png" width="110" alt="Singland Logo" />

# Singland

**现代化、轻量级的跨平台 [sing-box](https://github.com/SagerNet/sing-box) 桌面图形客户端。**

[![Build Status](https://img.shields.io/github/actions/workflow/status/net-breaker/sing-land/installer.yml?branch=main&style=flat-square&label=build)](https://github.com/net-breaker/sing-land/actions/workflows/installer.yml)
[![Release](https://img.shields.io/github/v/release/net-breaker/sing-land?include_prereleases&style=flat-square)](https://github.com/net-breaker/sing-land/releases)
[![sing-box](https://img.shields.io/badge/sing--box-1.14.12-37474F?style=flat-square)](https://github.com/SagerNet/sing-box)
[![Tauri](https://img.shields.io/badge/Tauri-v2-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app/)
[![Angular](https://img.shields.io/badge/Angular-22-DD0031?style=flat-square&logo=angular&logoColor=white)](https://angular.dev/)
[![License](https://img.shields.io/github/license/net-breaker/sing-land?style=flat-square)](LICENSE)

[English](README.md) · **简体中文**

[功能特性](#功能特性) · [安装下载](#安装下载) · [项目架构](#项目架构) · [本地开发](#本地开发) · [参与贡献](#参与贡献)

</div>

---

## 简介

**Singland** 基于 **Tauri v2**、**Rust** 与 **Angular** 构建，为通用代理平台 [sing-box](https://github.com/SagerNet/sing-box) 提供简洁轻量的原生桌面界面。项目集成了配置管理、内置 Monaco JSON 编辑器与实时日志查看等能力，支持跨平台开箱即用。

> [!NOTE]
> Singland 目前仍处于早期活跃开发阶段（`pre-alpha`），版本迭代期间可能存在不兼容变更。欢迎通过 [GitHub Issues](https://github.com/net-breaker/sing-land/issues) 反馈问题或提出功能建议。

---

## 功能特性

- **轻量级跨平台桌面壳** — 基于 Tauri v2 与 Rust 构建，内存占用低，深度适配 Windows、macOS（支持原生侧边栏毛玻璃效果）与 Linux。
- **托管 `sing-box` 核心与内置 GeoIP** — 内置 `sing-box`（`v1.14.12`）及官方 `SagerNet/sing-geoip` `.srs` 规则集，自动完成二进制与资源释放和升级、退出时优雅终止进程，并自动将内置 GeoIP 文件配置为本地/初始回退规则集。
- **简洁的配置管理** — 支持通过文件选择器或**拖放**导入 JSON 配置文件，一键切换当前启用的配置，轻松管理多份配置。
- **实时热重载** — 自动监听磁盘上当前启用的配置文件变更，保存后即时重载 `sing-box`。
- **内置 Monaco 代码编辑器** — 为任意配置文件打开独立的 Monaco Editor JSON 编辑窗口，支持暗色主题、代码缩略图、`Cmd/Ctrl+S` 快捷保存、外部变更同步及未保存提醒。
- **实时日志查看器** — 实时流式输出并解析 `sing-box` 运行日志，支持按日志级别筛选（`ALL`、`INFO`、`WARN`、`ERROR`、`DEBUG`、`TRACE`、`FATAL`）与一键清空。
- **系统托盘与窗口状态记忆** — 最小化至系统托盘（支持快捷操作：`系统代理` / `代理模式` / `检查更新` / `打开` / `退出`），并自动记住和恢复上次的窗口大小与位置。
- **GitHub 自动更新** — 支持手动检查更新、后台定时自动检查、可选静默后台下载、Minisign 签名校验，以及从 GitHub Releases 安全执行应用内安装并重启。

---

## 安装下载

项目通过 GitHub Actions 为主流桌面平台自动编译预构建安装包：

| 平台 | 架构 | 安装包格式 |
| :--- | :--- | :--- |
| **Windows** | `x86_64` | `.exe`（NSIS）、`.msi` |
| **macOS** | `arm64` / `x86_64`（10.15+） | `.dmg`、`.app.tar.gz` |
| **Linux** | `x86_64` | `.deb`、`.rpm`、`.AppImage` |

- **正式 / 预览版本：** 前往 [Releases](https://github.com/net-breaker/sing-land/releases) 页面下载。
- **最新 CI 构建产物：** 可直接从最新一次成功的 [Installer Workflow](https://github.com/net-breaker/sing-land/actions/workflows/installer.yml) 运行记录中下载构建产物。

---

## 项目架构

Singland 由三个职责清晰的模块组成：

```text
sing-land/
├── controller/   # Angular 22 主控桌面界面与内置静态资源
├── editor/       # 独立的 Angular 22 + Monaco Editor JSON 配置编辑窗口
└── singland/     # Tauri v2 桌面壳、Rust 后端、特权服务与打包脚本
```

| 层级 | 技术栈 |
| :--- | :--- |
| **桌面壳与后端** | [Tauri v2](https://tauri.app/)、[Rust](https://www.rust-lang.org/)、Tokio、Reqwest、Notify、Tracing |
| **核心引擎** | [sing-box](https://github.com/SagerNet/sing-box)（`v1.14.12`） |
| **主控界面** | [Angular 22](https://angular.dev/)、RxJS、Less |
| **配置编辑器** | [Monaco Editor](https://microsoft.github.io/monaco-editor/)、SweetAlert2 |
| **构建工具** | [Wireit](https://github.com/google/wireit)、Node.js、npm |

<details>
<summary><strong>运行时数据目录（<code>~/.singland</code>）</strong></summary>

Singland 运行时会将用户设置、配置文件、释放的核心二进制及日志存放在 `~/.singland` 目录下：

```text
~/.singland/
├── data/profiles/   # 已导入的 JSON 配置文件
├── log/             # 应用与 sing-box 运行日志
├── setting/         # 持久化应用配置（config.json）
└── sing-box/        # 释放的 sing-box 可执行文件、工作目录与内置 geoip/ 规则集
```

</details>

---

## 本地开发

### 环境要求

- **Node.js** `24+` 与 **npm**
- **Rust**（通过 [rustup](https://rustup.rs/) 安装 stable 工具链）
- 对应操作系统的 **Tauri v2 系统构建依赖**（参见 [官方指南](https://v2.tauri.app/start/prerequisites/)）

<details>
<summary><strong>Linux（Ubuntu / Debian）系统依赖</strong></summary>

```bash
sudo apt-get update
sudo apt-get install -y \
  libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev \
  libgtk-3-dev \
  librsvg2-dev \
  patchelf \
  build-essential \
  curl wget file \
  libxdo-dev \
  libssl-dev \
  libfuse2
```

</details>

### 1. 克隆仓库

```bash
git clone https://github.com/net-breaker/sing-land.git
cd sing-land
```

### 2. 下载 `sing-box` 核心二进制与 GeoIP 规则集

从 [SagerNet/sing-box Releases](https://github.com/SagerNet/sing-box/releases) 下载与 [`controller/resources/config/default.json`](controller/resources/config/default.json) 中 `"singbox-version"` 字段（当前为 `1.14.12`）一致的 `sing-box` 版本，并将二进制文件放置到 `controller/resources/sing-box/`：

- **Windows：** `controller/resources/sing-box/sing-box.exe`
- **macOS / Linux：** `controller/resources/sing-box/sing-box`

随后下载内置 GeoIP `.srs` 规则集至 `controller/resources/geoip/`：

```bash
npm --prefix singland run download:geoip
```

### 3. 安装依赖

```bash
npm --prefix controller ci
npm --prefix editor ci
npm --prefix singland ci
```

### 4. 启动开发服务器

```bash
cd singland
npm run dev
```

该命令会同时启动 `controller`（`http://localhost:8000`）与 `editor`（`http://localhost:8020`）的 Angular 开发服务器，并拉起支持热重载的 Tauri 桌面窗口。

### 5. 构建生产安装包

```bash
cd singland
npm run build
```

构建完成的安装包将输出至 `singland/src-tauri/target/release/bundle/`。

---

## 参与贡献

欢迎提交 Issue、Bug 反馈和 Pull Request！

1. Fork 本仓库并创建功能分支（`git checkout -b feat/your-feature`）。
2. 遵循仓库的代码规范并在本地验证改动。
3. 提交 [Pull Request](https://github.com/net-breaker/sing-land/pulls)，清晰说明改动内容与原因。

参与贡献前请先阅读我们的 [行为准则](.github/document/CODE_OF_CONDUCT.md)。

---

## 致谢

Singland 得益于 [sing-box](https://github.com/SagerNet/sing-box) 以及众多优秀开源项目的支持，包括：

- [sing-box](https://github.com/SagerNet/sing-box) — 通用代理平台核心
- [sing-geoip](https://github.com/SagerNet/sing-geoip) — 内置分发的官方 GeoIP 规则集（`.srs`）
- [Tauri](https://github.com/tauri-apps/tauri) — 跨平台轻量级桌面应用框架
- [Angular](https://github.com/angular/angular) — 前端应用框架
- [Monaco Editor](https://github.com/microsoft/monaco-editor) — 驱动内置 JSON 配置编辑器的代码编辑器

---

## 免责声明

> [!WARNING]
> 本软件及其相关资源仅供**学习与研究用途**。用户须自行确保对本软件的使用符合所在地区的法律法规。

---

## 开源协议

Copyright © 2023 Anonysoul `<service@anonysoul.com>`

Singland 采用 **MIT 许可证**（MIT X11 变体，完整条款及非背书声明请参见 [LICENSE](LICENSE)）。

> **简而言之：** 在保留版权与许可声明的前提下，您可以自由地将 Singland 用于个人或商业用途，并进行修改与再分发。本软件按“原样”提供，不附带任何形式的担保。可参考 [tldrlegal.com/license/mit-license](https://tldrlegal.com/license/mit-license) 查看通俗解读。
