# Local CLI & Automation Manual

**English** · [简体中文](cli.zh-CN.md) · [← Back to README](../README.md)

---

Singland includes a lightweight local CLI remote-control interface on **macOS and Linux** that talks directly to the running Singland desktop app (keeping the main window, system tray, and live `sing-box` core synchronized). It is built for seamless integration with **Raycast**, **Alfred**, **Waybar**, **SketchyBar**, shell scripts, and dotfiles.

> [!NOTE]
> Local CLI remote control uses a per-user Unix Domain Socket and is currently supported on **macOS and Linux** (see [Why Is Windows Not Supported?](#why-is-windows-not-supported)). Commands communicate with the running Singland desktop instance; when Singland is not running, commands return a structured offline error with exit code `3`.

---

## Contents

- [Entrypoints & Installation](#entrypoints--installation)
- [Global Options](#global-options)
- [Command Reference](#command-reference)
- [JSON Contract & Exit Codes](#json-contract--exit-codes)
- [Automation Recipes](#automation-recipes)
- [Security, Environment Variables & Troubleshooting](#security-environment-variables--troubleshooting)
- [Why Is Windows Not Supported?](#why-is-windows-not-supported)

---

## Entrypoints & Installation

Singland provides two equivalent CLI entrypoints sharing the exact same protocol, grammar, and output formatting:

| Entrypoint | Best For | Characteristics |
| :--- | :--- | :--- |
| **`singland-ctl ...`** *(Recommended)* | Waybar / SketchyBar polling, Raycast / Alfred, scripts | Pure Rust zero-GUI binary (~**2–5 ms** startup, no WebKit/GTK dynamic libs) |
| **`singland ctl ...`** | Quick ad-hoc commands on Linux installs | Intercepted in `main` before Tauri initializes; no extra command name required |

### Linux (`.deb` / `.rpm` / Arch `.pkg.tar.zst`)

Both entrypoints work out of the box after package installation:

- `/usr/bin/singland ctl ...`
- `/usr/local/bin/singland-ctl ...` *(symlinked automatically by installer hooks and cleaned up on removal)*

Verify installation:

```bash
singland-ctl --version
singland-ctl status
```

### macOS (`.dmg` / `Singland.app`)

**Option 1: One-click install in Singland Settings *(Recommended)***

Open Singland → **Settings** → **Shortcuts & Tools** → **Command-Line Tool** and click **Install CLI**:
- On Apple Silicon with Homebrew (`/opt/homebrew/bin`), it creates the symlink immediately with **no password prompt**.
- When installing into `/usr/local/bin`, macOS shows a standard administrator prompt once.
- You can update the link or uninstall it from the same row anytime.

**Option 2: Manual symlink**

```bash
# Apple Silicon (Homebrew PATH)
ln -sf /Applications/Singland.app/Contents/Resources/ctl/singland-ctl /opt/homebrew/bin/singland-ctl

# Intel or standard /usr/local/bin
sudo ln -sf /Applications/Singland.app/Contents/Resources/ctl/singland-ctl /usr/local/bin/singland-ctl
```

Optionally symlink the main binary as well if you also want `singland ctl ...`:

```bash
ln -sf /Applications/Singland.app/Contents/MacOS/singland /opt/homebrew/bin/singland
```

### Building From Source

```bash
npm -w singland run build:ctl
# Output: singland/resources/ctl/singland-ctl
```

---

## Global Options

Global flags may be placed **before or after** any subcommand (e.g. `singland-ctl --json status` and `singland-ctl status --json` are identical):

| Option | Description |
| :--- | :--- |
| `--json` | Emit compact single-line JSON to `stdout` (including structured JSON errors for `jq` pipelines) |
| `-q`, `--quiet` | Suppress human-readable output on success, keeping exit codes only (ignored when `--json` is set) |
| `--timeout <SECS>` | IPC response timeout in seconds (default `15`, or `30` for `node test`) |
| `-h`, `--help` | Show top-level or subcommand help (e.g. `singland-ctl node --help`) |
| `-V`, `--version` | Print CLI version |

---

## Command Reference

### 1. `status` — Inspect Runtime & Proxy Status

Returns app version/PID, `sing-box` core status, backend, proxy mode, local port, system proxy, TUN config, active profile, and active selector groups.

```bash
singland-ctl status
singland-ctl status --json
```

Example JSON output (running):

```json
{
  "ok": true,
  "data": {
    "appRunning": true,
    "appVersion": "1.1.0",
    "pid": 12345,
    "coreStatus": "running",
    "activeBackend": "service",
    "mode": "rule",
    "port": 7890,
    "allowLan": false,
    "systemProxy": true,
    "tun": {
      "enabled": false,
      "stack": "mixed",
      "strictRoute": true,
      "mtu": 9000
    },
    "profile": {
      "id": "1735689600000",
      "name": "My Airport"
    },
    "groups": [
      { "name": "Proxy", "now": "JP-01" }
    ]
  }
}
```

When Singland is not running, `singland-ctl status --json` still prints valid JSON and exits with code `3` so status-bar widgets never break on JSON parsing:

```json
{
  "ok": false,
  "error": {
    "code": "APP_NOT_RUNNING",
    "message": "Singland is not running"
  },
  "data": {
    "appRunning": false,
    "coreStatus": "stopped"
  }
}
```

---

### 2. `mode` — Get or Switch Proxy Mode

```bash
singland-ctl mode          # Show current mode (rule / global / direct)
singland-ctl mode rule     # Switch to rule mode
singland-ctl mode global   # Switch to global mode
singland-ctl mode direct   # Switch to direct mode
singland-ctl mode toggle   # Toggle between rule <-> global (matches global shortcut)
singland-ctl mode cycle    # Cycle rule -> global -> direct -> rule
```

---

### 3. `tun` — Get or Control TUN Mode

```bash
singland-ctl tun           # Show current TUN state
singland-ctl tun on        # Enable TUN (aliases: enable, true, 1)
singland-ctl tun off       # Disable TUN (aliases: disable, false, 0)
singland-ctl tun toggle    # Toggle TUN on/off
```

> [!TIP]
> If the core is running, toggling TUN restarts `sing-box` automatically. If the privileged helper service is not yet installed, the CLI returns error code `PRIVILEGE_REQUIRED` with exit code `4`.

---

### 4. `sysproxy` *(alias: `proxy`)* — Get or Control OS System Proxy

```bash
singland-ctl sysproxy          # Show current system proxy state
singland-ctl sysproxy on       # Enable system proxy (aliases: enable, true, 1)
singland-ctl sysproxy off      # Disable system proxy (aliases: disable, false, 0)
singland-ctl sysproxy toggle   # Toggle system proxy
singland-ctl proxy toggle      # Short alias
```

---

### 5. `core` — Control `sing-box` Lifecycle

```bash
singland-ctl core              # Same as `core status`
singland-ctl core status       # Show core status and active backend (service / direct / none)
singland-ctl core start        # Start the currently selected profile
singland-ctl core stop         # Stop the core and persist disabled state
singland-ctl core restart      # Restart the active profile
singland-ctl core toggle       # Stop if active, otherwise start
```

---

### 6. `profile` *(alias: `profiles`)* — List or Switch Saved Profiles

```bash
singland-ctl profile                  # List saved profiles (* marks active)
singland-ctl profile list --json      # List profiles as JSON
singland-ctl profile "My Airport"     # Switch by profile name
singland-ctl profile 1735689600000    # Switch by profile ID
singland-ctl profile use list         # Explicit `use` disambiguates literal names like "list" or "use"
```

**Resolution order:**
1. Exact profile `id`
2. Exact profile `name` (case-sensitive)
3. Case-insensitive `name` match (returns `AMBIGUOUS` with candidate IDs if multiple profiles match)

If the core is currently active, switching profiles restarts `sing-box` automatically.

---

### 7. `node` *(alias: `nodes`)* — Inspect Groups, Select Nodes & Test Latency

```bash
# List selector groups and nodes
singland-ctl node list
singland-ctl node list Proxy --json

# Select a node in a selector group (persisted and synced with tray & UI)
singland-ctl node select Proxy "JP-01"

# Measure latency for a single node or an entire group
singland-ctl node test "JP-01"
singland-ctl node test Proxy --group
singland-ctl node test "JP-01" --url https://www.gstatic.com/generate_204 --timeout-ms 5000 --json
```

> [!NOTE]
> `node test <target>` automatically detects proxy groups; pass `--group` to force group testing if a node and group share the same name.

---

### 8. `env` — Print Shell Proxy Export Command

In human mode, `env` prints **only** the shell export command so you can evaluate it directly:

```bash
# Bash / Zsh
eval "$(singland-ctl env)"
eval "$(singland-ctl env --shell zsh)"

# Fish
eval (singland-ctl env --shell fish)

# Other shells (bash / zsh / sh / fish / pwsh / powershell / cmd)
singland-ctl env --shell pwsh
singland-ctl env --json
```

---

### 9. `ui` *(alias: `open`)* — Focus Main Window & Navigate

```bash
singland-ctl ui              # Show and focus the Singland window
singland-ctl ui /nodes       # Open directly to the Nodes view
singland-ctl open /profiles  # Open directly to the Profiles view
```

Route paths must start with `/` (e.g. `/home`, `/profiles`, `/nodes`, `/rules`, `/connections`, `/logs`, `/endpoints`, `/dns`, `/setting`, including query parameters such as `/rules?tab=custom` or `/setting?section=tun`).

---

## JSON Contract & Exit Codes

### Envelope Format

All `--json` commands emit single-line JSON to `stdout`:

- Success: `{"ok":true,"data":{...}}`
- Failure: `{"ok":false,"error":{"code":"...","message":"..."}}` *(plus `"data":{"appRunning":false,"coreStatus":"stopped"}` for offline `status --json`)*

### Exit Codes

| Exit Code | Meaning | Associated `error.code` Values |
| :---: | :--- | :--- |
| `0` | Success | — |
| `1` | General execution / transport / auth failure | `INTERNAL_ERROR`, `TIMEOUT`, `UNAUTHORIZED`, `PROTOCOL_MISMATCH`, `UNSUPPORTED_PLATFORM` |
| `2` | Invalid CLI usage or arguments | `BAD_REQUEST` |
| `3` | Singland desktop app is not running | `APP_NOT_RUNNING` |
| `4` | Privileged service elevation required (e.g. TUN) | `PRIVILEGE_REQUIRED` |
| `5` | Resource not found or ambiguous | `NOT_FOUND`, `AMBIGUOUS` |

---

## Automation Recipes

### 1. Shell Helpers (`~/.zshrc` / `~/.bashrc`)

```bash
proxy_on()  { eval "$(singland-ctl env --shell bash)"; }
proxy_off() { unset HTTP_PROXY HTTPS_PROXY ALL_PROXY http_proxy https_proxy all_proxy; }
```

### 2. Waybar Custom Module (Linux)

`~/.config/waybar/config.jsonc`:

```jsonc
"custom/singland": {
  "exec": "~/.config/waybar/scripts/singland.sh",
  "return-type": "json",
  "interval": 2,
  "on-click": "singland-ctl mode toggle && pkill -RTMIN+8 waybar",
  "on-click-right": "singland-ctl tun toggle && pkill -RTMIN+8 waybar",
  "on-click-middle": "singland-ctl ui",
  "signal": 8
}
```

`~/.config/waybar/scripts/singland.sh` (`chmod +x`):

```bash
#!/usr/bin/env bash
out="$(singland-ctl status --json)"
app_running="$(jq -r '.data.appRunning // false' <<< "$out")"

if [ "$app_running" != "true" ]; then
  jq -cn '{text: "OFF", tooltip: "Singland is not running", class: "stopped"}'
  exit 0
fi

core="$(jq -r '.data.coreStatus' <<< "$out")"
mode="$(jq -r '.data.mode' <<< "$out")"
tun="$(jq -r '.data.tun.enabled' <<< "$out")"
profile="$(jq -r '.data.profile.name // "none"' <<< "$out")"

badge="${mode^^}"
[ "$tun" = "true" ] && badge="${badge}+TUN"
[ "$core" != "running" ] && badge="STOP"

jq -cn \
  --arg text "$badge" \
  --arg tip "Core: $core\nProfile: $profile\nMode: $mode\nTUN: $tun" \
  --arg cls "$core" \
  '{text: $text, tooltip: $tip, class: $cls}'
```

### 3. SketchyBar Plugin (macOS)

`~/.config/sketchybar/sketchybarrc`:

```bash
sketchybar --add item singland right \
  --set singland \
    update_freq=3 \
    script="$HOME/.config/sketchybar/plugins/singland.sh" \
    click_script="singland-ctl mode toggle && sketchybar --trigger singland_update"
```

`~/.config/sketchybar/plugins/singland.sh`:

```bash
#!/usr/bin/env bash
out="$(singland-ctl status --json)"
if [ "$(jq -r '.data.appRunning // false' <<< "$out")" != "true" ]; then
  sketchybar --set "$NAME" label="OFF"
  exit 0
fi

core="$(jq -r '.data.coreStatus' <<< "$out")"
mode="$(jq -r '.data.mode' <<< "$out")"
tun="$(jq -r '.data.tun.enabled' <<< "$out")"

if [ "$core" != "running" ]; then
  sketchybar --set "$NAME" label="STOP"
elif [ "$tun" = "true" ]; then
  sketchybar --set "$NAME" label="${mode^^} · TUN"
else
  sketchybar --set "$NAME" label="${mode^^}"
fi
```

### 4. Raycast Script Command (macOS)

```bash
#!/bin/bash
# Required parameters:
# @raycast.schemaVersion 1
# @raycast.title Toggle Singland Proxy Mode
# @raycast.mode silent
# @raycast.packageName Singland

next_mode="$(singland-ctl mode toggle)" || exit $?
echo "Singland mode: $next_mode"
```

### 5. Alfred Workflow (macOS)

In a **Run Script** (`/bin/zsh`) action:

```zsh
export PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"
singland-ctl profile "$1"
```

---

## Security, Environment Variables & Troubleshooting

### Security Model

- **No open TCP/HTTP ports**: Eliminates browser CSRF and DNS rebinding attack surfaces.
- **Owner-only filesystem permissions**: Both `~/.singland/ctl.sock` and `~/.singland/ctl.json` are created with mode `0600` (owner read/write only).
- **Per-session 256-bit secret**: Singland generates a fresh 64-char hex token on every launch, verifies every request in constant time, and cleans up `ctl.json` and `ctl.sock` on exit.

### Environment Overrides

| Variable | Default | Purpose |
| :--- | :--- | :--- |
| `SINGLAND_HOME` | `~/.singland` | Override Singland's user home directory |
| `SINGLAND_CTL_INFO` | `$SINGLAND_HOME/ctl.json` | Direct path to the connection metadata file |
| `SINGLAND_CTL_ENDPOINT` | `$SINGLAND_HOME/ctl.sock` | Override the Unix domain socket path |
| `SINGLAND_CTL_TOKEN` | Read from `ctl.json` | Explicit auth token (used together with `SINGLAND_CTL_ENDPOINT`) |

### Troubleshooting

- **Exit code `3` (`APP_NOT_RUNNING`)**: Ensure the Singland desktop app is running and verify `~/.singland/ctl.json` and `~/.singland/ctl.sock` exist. If you customized `home.directory` in `default.json`, export `SINGLAND_HOME`.
- **Exit code `4` (`PRIVILEGE_REQUIRED`)**: Enabling TUN requires the privileged daemon service. Install/authorize it once from the Singland GUI, then CLI TUN toggles will work seamlessly.
- **Exit code `5` (`AMBIGUOUS`)**: Multiple profiles share the same name. Run `singland-ctl profile list` to inspect IDs, then switch via `singland-ctl profile <id>`.

---

## Why Is Windows Not Supported?

Local CLI remote control is intentionally scoped to **macOS and Linux** in the current release for the following engineering and product reasons:

1. **Windows GUI subsystem constraints**: Release builds of `singland.exe` compile with `windows_subsystem = "windows"` so launching the desktop app never flashes an empty console window. As a result, `singland.exe` cannot natively provide synchronous shell execution, reliable `stdout` piping (e.g. `| jq`), or exit-code propagation in PowerShell/CMD.
2. **Extra OS-specific IPC & installer complexity**: Matching the same owner-only security and seamless `PATH` experience on Windows requires dedicated Win32 Token/SID FFI, per-user Named Pipe SDDL handling, and mutating/cleaning the Windows machine `PATH` inside the NSIS installer — adding noticeable maintenance risk and installer side effects.
3. **Target ecosystem & built-in Windows workflows**: The primary workflows for this CLI live in the macOS and Linux developer ecosystem (Waybar, SketchyBar, Raycast, Alfred, and shell dotfiles). On Windows, Singland already provides **global keyboard shortcuts** (mode, TUN, system proxy, and core toggles), the **interactive tray quick panel**, and **one-click PowerShell / CMD proxy command copy** from Overview and the tray.

> [!TIP]
> The CLI protocol, command grammar, and output formatting (`singland-ctl`) are already decoupled from both Tauri and OS-specific transports, so Windows transport support can still be added cleanly in the future without breaking the CLI contract if demand warrants it.
