# Architecture & Development

**English** · [简体中文](development.zh-CN.md) · [← Back to README](../README.md)

---

## Architecture

Singland is organized into two focused packages alongside a dedicated documentation directory:

```text
Singland/
├── docs/         # Project documentation and referenced images (docs/images/)
├── frontend/     # Angular 22 multi-project workspace (controller, editor, shared, tray-panel)
└── singland/     # Tauri v2 desktop shell, Rust backend, runtime resources, privileged service, singland-ctl & bundle scripts
```

| Layer | Technologies |
| :--- | :--- |
| **Desktop Shell & Backend** | [Tauri v2](https://tauri.app/), [Rust](https://www.rust-lang.org/), Tokio, Reqwest, Notify, Tracing |
| **Core Engine** | [sing-box](https://github.com/SagerNet/sing-box) (`v1.14.13`) |
| **Controller & Tray UI** | [Angular 22](https://angular.dev/), RxJS, Less, lightweight TypeScript tray panel (`tray-panel`) |
| **Profile Editor** | [Monaco Editor](https://microsoft.github.io/monaco-editor/) |
| **Build & Testing** | Node.js, npm Workspaces, Concurrently, Vitest, ESLint |

<details>
<summary><strong>Runtime Data Directory (<code>~/.singland</code>)</strong></summary>

At runtime, Singland stores user configuration, profiles, extracted core binaries, and logs under `~/.singland`:

```text
~/.singland/
├── ctl.json / ctl.sock  # Local CLI discovery metadata & Unix socket (macOS / Linux while running)
├── data/profiles/       # Stored JSON profiles
├── log/                 # Application and sing-box logs
├── setting/             # Persisted application settings (config.json)
└── sing-box/            # Extracted sing-box runtime binary, working directory & built-in geoip/ + geosite/ rule-sets
```

</details>

---

## Local Development

### Prerequisites

- **Node.js** `22+` and **npm**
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
git clone https://github.com/anonysoul/Singland.git
cd Singland
```

### 2. Download the `sing-box` Core Binary & GeoIP / Geosite Rule-Sets

Download the `sing-box` release matching `"singbox-version"` in [`singland/resources/config/default.json`](../singland/resources/config/default.json) (currently `1.14.13`) from [SagerNet/sing-box Releases](https://github.com/SagerNet/sing-box/releases), and place the binary into `singland/resources/sing-box/`:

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

This starts the `controller` (`http://localhost:8000`), `editor` (`http://localhost:8020`), and `tray-panel` (`http://localhost:8030`) dev servers, compiles debug builds of the privileged service and `singland-ctl`, and launches the Tauri desktop window with hot reload enabled.

### 5. Run Tests & Linting

```bash
npm -w frontend run test:controller   # Controller unit tests (Vitest)
npm -w frontend run test              # Editor unit tests (Vitest)
npm -w frontend run lint              # ESLint checks
npm -w frontend run build:controller  # Standalone controller production build
```

### 6. Build Production Installer

```bash
cd singland
npm run build
```

Built installers are output to `singland/src-tauri/target/release/bundle/`.
