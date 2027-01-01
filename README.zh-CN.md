<div align="center">

<img src="singland/icons/logo-256.png" width="110" alt="Singland Logo" />

# Singland

**现代化、轻量级的跨平台 [sing-box](https://github.com/SagerNet/sing-box) 桌面图形客户端。**

[![Build Status](https://img.shields.io/github/actions/workflow/status/anonysoul/Singland/installer.yml?branch=main&style=flat-square&label=build)](https://github.com/anonysoul/Singland/actions/workflows/installer.yml)
[![Release](https://img.shields.io/github/v/release/anonysoul/Singland?include_prereleases&style=flat-square)](https://github.com/anonysoul/Singland/releases)
[![sing-box](https://img.shields.io/badge/sing--box-1.14.13-37474F?style=flat-square)](https://github.com/SagerNet/sing-box)
[![Tauri](https://img.shields.io/badge/Tauri-v2-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app/)
[![Angular](https://img.shields.io/badge/Angular-22-DD0031?style=flat-square&logo=angular&logoColor=white)](https://angular.dev/)
[![License](https://img.shields.io/github/license/anonysoul/Singland?style=flat-square)](LICENSE)

[English](README.md) · **简体中文**

[功能特性](#功能特性) · [安装下载](#安装下载) · [CLI 与自动化手册](docs/cli.zh-CN.md) · [项目架构与开发](docs/development.zh-CN.md)

<br />

<img src="docs/images/hero.png" alt="Singland 界面预览 — 深色与浅色主题" width="100%" />

</div>

---

## 简介

**Singland** 是一款开箱即用的跨平台 [sing-box](https://github.com/SagerNet/sing-box) 桌面客户端，覆盖 Windows、macOS 与 Linux。它将日常代理、节点测速、分流规则、连接监控与 Tailscale / WireGuard 内网组网整合在同一个轻量原生界面中，无需折腾配置就能顺畅上手。

---

## 功能特性

- **内网组网与代理共存不打架** — 原生内置 **Tailscale**（兼容自建 **Headscale**）与 **WireGuard**，和 TUN 代理共用同一内核、不再抢网卡；支持自动弹出浏览器登录授权、一键导入 `.conf` 配置及生成密钥对。
- **不改坏原配置文件** — 原始配置与订阅始终保持原样；代理端口、TUN、自定义系统代理绕过、运行时 DNS / FakeIP 覆盖（含一键清缓存）、自定义分流规则和组网配置均在运行时自动叠加，切换配置或更新订阅都不丢。
- **Clash 订阅与老配置开箱即用** — 支持拖放导入、定时更新订阅与浏览器 `clash://` / `singland://` 一键导入，自动转换 Clash YAML；老版本 `sing-box` 写法自动升级，内置核心与常用 GeoIP / Geosite 规则文件，弱网也能顺利启动。
- **托盘快捷面板与悬停实时卡片** — 无需打开主窗口，悬停托盘即可预览实时网速与状态，右键呼出定制快捷面板直接开关 TUN、切换配置与节点并实时测速，也可切回系统原生菜单。
- **顺手的开发者与共享工具** — 首页和托盘支持一键复制终端代理命令（PowerShell / CMD / Bash / Zsh 随时切换）；开启局域网共享时自动识别本机 IP 并生成离线二维码引导；支持自定义全局快捷键，随时一键切换代理或 TUN。
- **连接聚合洞察与一键加规则** — 并发测速实时刷新（对首次握手较慢的新协议自动复测），首页展示实时网速曲线；网络连接自动识别软件图标与名称，支持按应用或域名汇总流量占比，点一下就能为目标一键添加直连/代理/拦截规则并热生效，日志支持筛选导出。
- **内置懂 `sing-box` 的智能编辑器** — 自带独立代码编辑器，按当前内核版本提供自动补全、逐行错误检查、过期写法提醒与一键排版，保存即自动热重载。
- **开 TUN 更安心，轻巧跨平台** — 仅将高权限网络部分拆为轻量后台服务（Windows / macOS / Linux），界面保持普通权限，退出自动还原系统代理；基于 Tauri v2 + Rust 打造，内存低、支持深浅主题、6 种语言、开机自启与带签名校验的应用内自动更新。

---

## 安装下载

项目通过 GitHub Actions 为主流桌面平台自动编译预构建安装包：

| 平台 | 架构 | 安装包格式 |
| :--- | :--- | :--- |
| **Windows** | `x86_64` / `arm64` | `.exe`、`.msi` |
| **macOS**（10.15+） | `x86_64` / `arm64` | `.dmg`、`.app.tar.gz` |
| **Linux** | `x86_64` / `arm64` | `.deb`、`.rpm`、`.AppImage`、`.pkg.tar.zst` |

前往 [Releases](https://github.com/anonysoul/Singland/releases) 页面下载安装包。

---

## 致谢

Singland 得益于 [sing-box](https://github.com/SagerNet/sing-box) 以及众多优秀开源项目的支持，包括：

- [sing-box](https://github.com/SagerNet/sing-box) — 通用代理平台核心
- [sing-geoip](https://github.com/SagerNet/sing-geoip) — 内置分发的官方 GeoIP 规则集（`.srs`）
- [sing-geosite](https://github.com/SagerNet/sing-geosite) — 内置分发的常用核心 Geosite 规则集（`.srs`）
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

Singland 采用 **MIT 许可证**，完整条款请参见 [LICENSE](LICENSE)。

> **简而言之：** 在保留版权与许可声明的前提下，您可以自由地将 Singland 用于个人或商业用途，并进行修改与再分发。本软件按“原样”提供，不附带任何形式的担保。可参考 [tldrlegal.com/license/mit-license](https://tldrlegal.com/license/mit-license) 查看通俗解读。
