# Architecture & Development

**English** · [简体中文](development.zh-CN.md) · [← Back to README](../README.md)

---

## Architecture

Singland is organized into two focused packages alongside a dedicated documentation directory:

```text
sing-land/
├── docs/         # Project documentation and referenced images (docs/images/)
├── frontend/     # Angular 22 multi-project workspace (controller, editor, shared)
└── singland/     # Tauri v2 desktop shell, Rust backend, runtime resources, privileged service & bundle scripts
```

| Layer | Technologies |
| :--- | :--- |
| **Desktop Shell & Backend** | [Tauri v2](https://tauri.app/), [Rust](https://www.rust-lang.org/), Tokio, Reqwest, Notify, Tracing |
| **Core Engine** | [sing-box](https://github.com/SagerNet/sing-box) (`v1.14.12`) |
| **Controller UI** | [Angular 22](https://angular.dev/), RxJS, Less |
| **Profile Editor** | [Monaco Editor](https://microsoft.github.io/monaco-editor/) |
| **Build Tooling** | [Wireit](https://github.com/google/wireit), Node.js, npm |

<details>
<summary><strong>Runtime Data Directory (<code>~/.singland</code>)</strong></summary>

At runtime, Singland stores user configuration, profiles, extracted core binaries, and logs under `~/.singland`:

```text
~/.singland/
├── data/profiles/   # Stored JSON profiles
├── log/             # Application and sing-box logs
├── setting/         # Persisted application settings (config.json)
└── sing-box/        # Extracted sing-box runtime binary, working directory & built-in geoip/ + geosite/ rule-sets
```

</details>

---

## Local Development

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

### 2. Download the `sing-box` Core Binary & GeoIP / Geosite Rule-Sets

Download the `sing-box` release matching `"singbox-version"` in [`singland/resources/config/default.json`](../singland/resources/config/default.json) (currently `1.14.12`) from [SagerNet/sing-box Releases](https://github.com/SagerNet/sing-box/releases), and place the binary into `singland/resources/sing-box/`:

- **Windows:** `singland/resources/sing-box/sing-box.exe`
- **macOS / Linux:** `singland/resources/sing-box/sing-box`

Then download the bundled GeoIP and core Geosite `.srs` rule-sets into `singland/resources/geoip/` and `singland/resources/geosite/`:

```bash
npm --prefix singland run download:rulesets
```

### 3. Install Dependencies

```bash
npm ci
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
