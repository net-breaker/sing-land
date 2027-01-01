<div align="center">

<img src="singland/icons/logo-256.png" width="110" alt="Singland Logo" />

# Singland

**A modern, lightweight cross-platform desktop GUI for [sing-box](https://github.com/SagerNet/sing-box).**

[![Build Status](https://img.shields.io/github/actions/workflow/status/anonysoul/Singland/installer.yml?branch=main&style=flat-square&label=build)](https://github.com/anonysoul/Singland/actions/workflows/installer.yml)
[![Release](https://img.shields.io/github/v/release/anonysoul/Singland?include_prereleases&style=flat-square)](https://github.com/anonysoul/Singland/releases)
[![sing-box](https://img.shields.io/badge/sing--box-1.14.13-37474F?style=flat-square)](https://github.com/SagerNet/sing-box)
[![Tauri](https://img.shields.io/badge/Tauri-v2-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app/)
[![Angular](https://img.shields.io/badge/Angular-22-DD0031?style=flat-square&logo=angular&logoColor=white)](https://angular.dev/)
[![License](https://img.shields.io/github/license/anonysoul/Singland?style=flat-square)](LICENSE)

**English** · [简体中文](README.zh-CN.md)

[Features](#features) · [Installation](#installation) · [CLI & Automation](docs/cli.md) · [Architecture & Development](docs/development.md)

<br />

<img src="docs/images/hero.png" alt="Singland — Home, Nodes, and Endpoints in Dark & Light Themes" width="100%" />

</div>

---

## Overview

**Singland** is a ready-to-use cross-platform desktop client for [sing-box](https://github.com/SagerNet/sing-box) across Windows, macOS, and Linux. It brings everyday proxying, latency testing, routing rules, connection monitoring, and built-in Tailscale / WireGuard mesh networking together in one lightweight native app, so you can get started smoothly without tinkering with configs.

---

## Features

- **Mesh VPN, Diagnostics & Proxy Without Conflicts** — Built-in **Tailscale** (including self-hosted **Headscale**) and **WireGuard** share the same core with TUN proxy mode so routes never fight; supports automatic browser sign-in links, direct WireGuard `.conf` import and `.conf` / QR export, one-click keypair generation, and built-in TCP / HTTP / DNS endpoint diagnostics.
- **Original Configs Untouched, Plus Runtime DNS & Custom Hosts** — Local profiles and remote subscriptions on disk are never overwritten; port, TUN, custom system-proxy bypass rules, runtime DNS / FakeIP overrides (with one-click TUN enable and cache flush), **runtime Custom Hosts** (with batch `/etc/hosts` import), custom routing rules, and mesh endpoints layer on automatically and survive subscription updates.
- **Dedicated Profiles & Ready for Clash / Legacy Configs** — Drag-and-drop config files anywhere in the window, batch **Update All** subscriptions, reorder profiles via drag handles, or import via `clash://` and `singland://` links with automatic Clash YAML conversion and legacy `sing-box` syntax upgrades; bundled core + GeoIP/Geosite rule-sets work offline from day one.
- **Single-Screen Overview & Smooth Node Management** — Overview brings active profile, active node with quick latency probe, live traffic chart, and quick proxy toggles into one screen; Nodes supports parallel latency tests (with follow-up checks for slower first-handshake protocols), **Hide Timeout**, persistent group collapse / collapse-all, global-mode focus, and floating hover bookmarks.
- **Visual App Routing, Traffic Insights & Searchable Logs** — Custom rules feature a **visual local app picker** (match by process name or path), drag-to-reorder priority, and delete confirmation; Connections offers one-click Active / Closed / All switching, native app icons, app/domain traffic aggregation, close-all confirmation, and one-click Direct/Proxy/Reject rules; Logs supports **keyword search, pause/resume snapshot, per-line copy**, and export.
- **Interactive Tray Quick Panel & Hover Card** — Hover over the tray icon to glance at live speeds and status without opening the main window, or right-click to open a custom quick panel for core start/stop/restart, TUN toggle, profile/node switching, and live latency tests (with native menu fallback).
- **Developer, CLI & LAN Sharing Tools** — Built-in local CLI (`singland-ctl` on macOS & Linux) for Raycast, Alfred, Waybar, SketchyBar, and shell scripts; split one-click terminal proxy command copy (PowerShell, CMD, Bash / Zsh); offline LAN sharing QR guide when Allow LAN is enabled; customizable global shortcuts.
- **Smart Built-In `sing-box` Editor** — Dedicated code editor with version-accurate autocomplete, real line-by-line config validation, outdated-option hints, one-click formatting, and instant hot reload on save.
- **Safer TUN Mode & Lightweight Native Experience** — Isolates privileged networking in a tiny background service (Windows / macOS / Linux) while keeping the app unprivileged and restoring system proxy on exit; built on Tauri v2 + Rust with low memory usage, Light/Dark/System themes, 6 languages, launch at startup, core version visibility, and signed in-app manual & automatic updates.

---

## Installation

Pre-built installers are compiled for all major desktop platforms via GitHub Actions:

| Platform | Architecture | Package Formats |
| :--- | :--- | :--- |
| **Windows** | `x86_64` / `arm64` | `.exe`, `.msi` |
| **macOS** (10.15+) | `x86_64` / `arm64` | `.dmg`, `.app.tar.gz` |
| **Linux** | `x86_64` / `arm64` | `.deb`, `.rpm`, `.AppImage`, `.pkg.tar.zst` |

Download installers from the [Releases](https://github.com/anonysoul/Singland/releases) page.

---

## Credits

Singland is made possible by [sing-box](https://github.com/SagerNet/sing-box) and the open-source ecosystem, including:

- [sing-box](https://github.com/SagerNet/sing-box) — Universal proxy platform core
- [sing-geoip](https://github.com/SagerNet/sing-geoip) — Official GeoIP rule-sets (`.srs`) bundled with Singland
- [sing-geosite](https://github.com/SagerNet/sing-geosite) — Curated core Geosite rule-sets (`.srs`) bundled with Singland
- [Tauri](https://github.com/tauri-apps/tauri) — Cross-platform desktop application framework
- [Angular](https://github.com/angular/angular) — Frontend application framework
- [Monaco Editor](https://github.com/microsoft/monaco-editor) — Code editor powering the built-in JSON profile editor

---

## Disclaimer

> [!WARNING]
> This software and its related resources are provided for **educational and research purposes only**. Users are solely responsible for ensuring that their use of this software complies with all applicable local laws and regulations.

---

## License

Copyright © 2023 Anonysoul `<service@anonysoul.com>`

Singland is licensed under the **MIT License** — see [LICENSE](LICENSE) for the full text.

> **TL;DR:** You may use, modify, and redistribute Singland privately or commercially as long as you preserve the copyright and license notice. The software is provided "as is", without warranty of any kind. See [tldrlegal.com/license/mit-license](https://tldrlegal.com/license/mit-license) for a plain-language summary.
