# 项目架构与本地开发

[English](development.md) · **简体中文** · [← 返回 README](../README.zh-CN.md)

---

## 项目架构

Singland 由两个职责清晰的核心模块与独立的文档目录组成：

```text
sing-land/
├── docs/         # 项目文档与文档引用的图片资源（docs/images/）
├── frontend/     # Angular 22 多项目工作区（controller、editor、shared）
└── singland/     # Tauri v2 桌面壳、Rust 后端、运行时资源、特权服务与打包脚本
```

| 层级 | 技术栈 |
| :--- | :--- |
| **桌面壳与后端** | [Tauri v2](https://tauri.app/)、[Rust](https://www.rust-lang.org/)、Tokio、Reqwest、Notify、Tracing |
| **核心引擎** | [sing-box](https://github.com/SagerNet/sing-box)（`v1.14.12`） |
| **主控界面** | [Angular 22](https://angular.dev/)、RxJS、Less |
| **配置编辑器** | [Monaco Editor](https://microsoft.github.io/monaco-editor/) |
| **构建工具** | [Wireit](https://github.com/google/wireit)、Node.js、npm |

<details>
<summary><strong>运行时数据目录（<code>~/.singland</code>）</strong></summary>

Singland 运行时会将用户设置、配置文件、释放的核心二进制及日志存放在 `~/.singland` 目录下：

```text
~/.singland/
├── data/profiles/   # 已导入的 JSON 配置文件
├── log/             # 应用与 sing-box 运行日志
├── setting/         # 持久化应用配置（config.json）
└── sing-box/        # 释放的 sing-box 可执行文件、工作目录与内置 geoip/、geosite/ 规则集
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

### 2. 下载 `sing-box` 核心二进制与 GeoIP / Geosite 规则集

从 [SagerNet/sing-box Releases](https://github.com/SagerNet/sing-box/releases) 下载与 [`singland/resources/config/default.json`](../singland/resources/config/default.json) 中 `"singbox-version"` 字段（当前为 `1.14.12`）一致的 `sing-box` 版本，并将二进制文件放置到 `singland/resources/sing-box/`：

- **Windows：** `singland/resources/sing-box/sing-box.exe`
- **macOS / Linux：** `singland/resources/sing-box/sing-box`

随后下载内置 GeoIP 与核心 Geosite `.srs` 规则集至 `singland/resources/geoip/` 和 `singland/resources/geosite/`：

```bash
npm --prefix singland run download:rulesets
```

### 3. 安装依赖

```bash
npm ci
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
