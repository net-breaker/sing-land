<div align="center">

<img src="singland/icons/logo-256.png" width="110" alt="Singland Logo" />

# Singland

**A modern, lightweight cross-platform desktop GUI for [sing-box](https://github.com/SagerNet/sing-box).**

[![Build Status](https://img.shields.io/github/actions/workflow/status/net-breaker/sing-land/installer.yml?branch=main&style=flat-square&label=build)](https://github.com/net-breaker/sing-land/actions/workflows/installer.yml)
[![Release](https://img.shields.io/github/v/release/net-breaker/sing-land?include_prereleases&style=flat-square)](https://github.com/net-breaker/sing-land/releases)
[![sing-box](https://img.shields.io/badge/sing--box-1.14.12-37474F?style=flat-square)](https://github.com/SagerNet/sing-box)
[![Tauri](https://img.shields.io/badge/Tauri-v2-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app/)
[![Angular](https://img.shields.io/badge/Angular-22-DD0031?style=flat-square&logo=angular&logoColor=white)](https://angular.dev/)
[![License](https://img.shields.io/github/license/net-breaker/sing-land?style=flat-square)](LICENSE)

[Features](#features) · [Installation](#installation) · [Architecture](#architecture) · [Development](#development) · [Roadmap](#roadmap) · [Contributing](#contributing)

</div>

---

## Overview

**Singland** wraps the universal proxy platform [sing-box](https://github.com/SagerNet/sing-box) in a clean, native desktop interface powered by **Tauri v2**, **Rust**, and **Angular**. It brings together profile management, an integrated Monaco JSON editor, and real-time log inspection in a lightweight cross-platform package.

> [!NOTE]
> Singland is currently in active early development (`pre-alpha`). Breaking changes may occur between releases, and bug reports or feature suggestions are warmly welcomed via [GitHub Issues](https://github.com/net-breaker/sing-land/issues).

---

## Features

- **Lightweight Cross-Platform Shell** — Built on Tauri v2 and Rust for low memory usage and native integration across Windows, macOS (with native sidebar vibrancy), and Linux.
- **Managed `sing-box` Core & Built-in GeoIP** — Bundles `sing-box` (`v1.14.12`) and official `SagerNet/sing-geoip` `.srs` rule-sets, handles automatic binary/resource extraction and upgrades, gracefully terminates on exit, and automatically wires bundled GeoIP files as local/initial fallbacks.
- **Simple Profile Management** — Import JSON profiles via file picker or **drag-and-drop**, switch active profiles with one click, and manage configurations effortlessly.
- **Live Hot Reload** — Watches active profile files on disk and automatically reloads `sing-box` whenever changes are saved.
- **Built-in Monaco Code Editor** — Open any file profile in a dedicated JSON editor window powered by Monaco Editor, complete with dark theme, minimap, `Cmd/Ctrl+S` save shortcuts, external file-change sync, and unsaved-changes prompts.
- **Real-Time Log Viewer** — Streams and parses `sing-box` logs live with level filtering (`ALL`, `INFO`, `WARN`, `ERROR`, `DEBUG`, `TRACE`, `FATAL`) and one-click clearing.
- **System Tray & Window State** — Minimizes cleanly to the system tray (`System Proxy` / `Proxy Mode` / `Check for Updates` / `Open` / `Quit`) and restores window size and position across launches.
- **GitHub Updates** — Supports manual update checks, background auto-checks, optional silent background downloads, Minisign signature verification, and safe in-app install & restart from GitHub Releases.

---

## Installation

Pre-built installers are compiled for all major desktop platforms via GitHub Actions:

| Platform | Architecture | Package Formats |
| :--- | :--- | :--- |
| **Windows** | `x86_64` | `.exe` (NSIS), `.msi` |
| **macOS** | `arm64` / `x86_64` (10.15+) | `.dmg`, `.app.tar.gz` |
| **Linux** | `x86_64` | `.deb`, `.rpm`, `.AppImage` |

- **Tagged Releases:** Download from the [Releases](https://github.com/net-breaker/sing-land/releases) page.
- **Latest CI Builds:** Download build artifacts directly from the latest successful [Installer Workflow](https://github.com/net-breaker/sing-land/actions/workflows/installer.yml) run.

---

## Architecture

Singland is organized into three focused packages:

```text
sing-land/
├── controller/   # Main Angular 22 + NG-ZORRO desktop UI & bundled resources
├── editor/       # Standalone Angular 22 + Monaco Editor window for JSON profiles
└── singland/     # Tauri v2 desktop shell, Rust backend & bundle scripts
```

| Layer | Technologies |
| :--- | :--- |
| **Desktop Shell & Backend** | [Tauri v2](https://tauri.app/), [Rust](https://www.rust-lang.org/), Tokio, Reqwest, Notify, Tracing |
| **Core Engine** | [sing-box](https://github.com/SagerNet/sing-box) (`v1.14.12`) |
| **Controller UI** | [Angular 22](https://angular.dev/), [NG-ZORRO (Ant Design)](https://ng.ant.design/), RxJS, Less |
| **Profile Editor** | [Monaco Editor](https://microsoft.github.io/monaco-editor/), SweetAlert2 |
| **Build Tooling** | [Wireit](https://github.com/google/wireit), Node.js, npm |

<details>
<summary><strong>Runtime Data Directory (<code>~/.singland</code>)</strong></summary>

At runtime, Singland stores user configuration, profiles, extracted core binaries, and logs under `~/.singland`:

```text
~/.singland/
├── data/profiles/   # Stored JSON profiles
├── log/             # Application and sing-box logs
├── setting/         # Persisted application settings (config.json)
└── sing-box/        # Extracted sing-box runtime binary, working directory & built-in geoip/ rule-sets
```

</details>

---

## Development

### Prerequisites

- **Node.js** `24+` and **npm**
- **Rust** (stable toolchain via [rustup](https://rustup.rs/))
- **Tauri v2 system prerequisites** for your OS ([official guide](https://v2.tauri.app/start/prerequisites/))

<details>
<summary><strong>Linux (Ubuntu / Debian) system dependencies</strong></summary>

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

### 1. Clone the Repository

```bash
git clone https://github.com/net-breaker/sing-land.git
cd sing-land
```

### 2. Download the `sing-box` Core Binary & GeoIP Rule-Sets

Download the `sing-box` release matching `"singbox-version"` in [`controller/resources/config/default.json`](controller/resources/config/default.json) (currently `1.14.12`) from [SagerNet/sing-box Releases](https://github.com/SagerNet/sing-box/releases), and place the binary into `controller/resources/sing-box/`:

- **Windows:** `controller/resources/sing-box/sing-box.exe`
- **macOS / Linux:** `controller/resources/sing-box/sing-box`

Then download the bundled GeoIP `.srs` rule-sets into `controller/resources/geoip/`:

```bash
npm --prefix singland run download:geoip
```

### 3. Install Dependencies

```bash
npm --prefix controller ci
npm --prefix editor ci
npm --prefix singland ci
```

### 4. Start Development Server

```bash
cd singland
npm run dev
```

This starts the `controller` Angular dev server (`http://localhost:8000`), the `editor` Angular dev server (`http://localhost:8020`), and launches the Tauri desktop window with hot reload enabled.

### 5. Build Production Installer

```bash
cd singland
npm run build
```

Built installers are output to `singland/src-tauri/target/release/bundle/`.

---

## Roadmap

- [x] Cross-platform Tauri v2 desktop shell (Windows, macOS, Linux)
- [x] JSON profile management with drag-and-drop and hot reload
- [x] Built-in Monaco JSON editor window
- [x] Real-time `sing-box` log viewer with level filtering
- [x] System tray integration and window state persistence
- [x] System proxy toggle
- [ ] Launch minimized & launch on system startup
- [x] Automatic update checks and in-app updates

---

## Contributing

Contributions, bug reports, and pull requests are welcome!

1. Fork the repository and create a feature branch (`git checkout -b feat/your-feature`).
2. Follow the repository coding conventions and verify your changes locally.
3. Open a [Pull Request](https://github.com/net-breaker/sing-land/pulls) describing what changed and why.

Please review our [Code of Conduct](.github/document/CODE_OF_CONDUCT.md) before participating.

---

## Credits

Singland is made possible by [sing-box](https://github.com/SagerNet/sing-box) and the open-source ecosystem, including:

- [sing-box](https://github.com/SagerNet/sing-box) — Universal proxy platform
- [Tauri](https://github.com/tauri-apps/tauri) — Cross-platform desktop application framework
- [Angular](https://github.com/angular/angular) & [NG-ZORRO](https://github.com/NG-ZORRO/ng-zorro-antd) — Frontend framework and UI component library
- [Monaco Editor](https://github.com/microsoft/monaco-editor) — Code editor powering the built-in profile editor
- [Wireit](https://github.com/google/wireit) — Task runner for frontend builds

---

## Disclaimer

> [!WARNING]
> This software and its related resources are provided for **educational and research purposes only**. Users are solely responsible for ensuring that their use of this software complies with all applicable local laws and regulations.

---

## License

Copyright © 2023 Anonysoul `<service@anonysoul.com>`

Singland is licensed under the **MIT License** (MIT X11 variant — see [LICENSE](LICENSE) for the full text, including the non-endorsement clause).

> **TL;DR:** You may use, modify, and redistribute Singland privately or commercially as long as you preserve the copyright and license notice. The software is provided "as is", without warranty of any kind. See [tldrlegal.com/license/mit-license](https://tldrlegal.com/license/mit-license) for a plain-language summary.
