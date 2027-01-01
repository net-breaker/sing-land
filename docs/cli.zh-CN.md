# 本机 CLI 与自动化遥控使用手册

[English](cli.md) · **简体中文** · [← 返回 README](../README.zh-CN.md)

---

Singland 在 **macOS 与 Linux** 上内置了轻量级本机命令行遥控接口，可直接控制正在运行的 Singland 桌面客户端（并实时同步更新主界面、系统托盘与 `sing-box` 核心状态），方便接入 **Raycast**、**Alfred**、**Waybar**、**SketchyBar** 以及各类 Shell 脚本与 dotfiles 工作流。

> [!NOTE]
> 本机 CLI 遥控接口基于每用户私有 Unix Domain Socket 实现，当前仅支持 **macOS 与 Linux**（详见 [为什么暂未提供 Windows 支持？](#为什么暂未提供-windows-支持)）。命令需在 Singland 桌面应用运行期间执行；应用未运行时会返回标准化离线状态与退出码 `3`。

---

## 目录

- [双入口说明与安装配置](#双入口说明与安装配置)
- [全局选项](#全局选项)
- [命令速查与完整参考](#命令速查与完整参考)
- [JSON 输出格式与退出码约定](#json-输出格式与退出码约定)
- [常见自动化集成示例](#常见自动化集成示例)
- [安全机制、环境变量与排错](#安全机制环境变量与排错)
- [为什么暂未提供 Windows 支持？](#为什么暂未提供-windows-支持)

---

## 双入口说明与安装配置

Singland 同时提供两个等价的命令入口，共享同一套协议、参数与输出格式：

| 入口 | 适用场景 | 特点 |
| :--- | :--- | :--- |
| **`singland-ctl ...`**（推荐） | Waybar / SketchyBar 定时轮询、Raycast / Alfred、高频脚本 | 零 GUI / WebKit 依赖的纯 Rust 独立二进制，启动仅约 **2–5 ms** |
| **`singland ctl ...`** | 已安装 Linux 包、快速临时调用 | 由主程序在拉起 GUI 前直接拦截执行，无需额外命令名 |

### Linux（`.deb` / `.rpm` / Arch `.pkg.tar.zst`）

安装官方包后，以下两个入口均已**开箱即用**：

- `/usr/bin/singland ctl ...`
- `/usr/local/bin/singland-ctl ...`（由安装包自动创建软链接，卸载时自动清理）

验证安装：

```bash
singland-ctl --version
singland-ctl status
```

### macOS（`.dmg` / `Singland.app`）

**方式一：应用内一键安装（推荐）**

打开 Singland → **设置** → **快捷键与工具** → **命令行工具**，点击 **安装命令行工具**：
- Apple Silicon 上检测到 `/opt/homebrew/bin` 时会**免密直接创建软链**；
- 若安装到 `/usr/local/bin`，系统会弹出一次原生管理员授权框完成链接；
- 随时可在同一位置一键更新链接或卸载。

**方式二：手动创建软链**

```bash
# Apple Silicon（Homebrew 默认目录）
ln -sf /Applications/Singland.app/Contents/Resources/ctl/singland-ctl /opt/homebrew/bin/singland-ctl

# Intel 或通用目录
sudo ln -sf /Applications/Singland.app/Contents/Resources/ctl/singland-ctl /usr/local/bin/singland-ctl
```

如也希望使用 `singland ctl ...`，可同时软链主程序：

```bash
ln -sf /Applications/Singland.app/Contents/MacOS/singland /opt/homebrew/bin/singland
```

### 从源码本地构建

```bash
npm -w singland run build:ctl
# 产物位置：singland/resources/ctl/singland-ctl
```

---

## 全局选项

以下全局选项可放在子命令**之前或之后**（例如 `singland-ctl --json status` 与 `singland-ctl status --json` 完全等价）：

| 选项 | 说明 |
| :--- | :--- |
| `--json` | 以紧凑单行 JSON 格式输出到 `stdout`（出错时也会输出结构化 JSON，便于 `jq` 管道处理） |
| `-q`, `--quiet` | 成功时不输出人类可读文本，仅保留退出码（与 `--json` 同时使用时以 `--json` 为准） |
| `--timeout <SECS>` | IPC 等待响应超时秒数（默认 `15` 秒，`node test` 默认 `30` 秒） |
| `-h`, `--help` | 查看总帮助或指定子命令帮助（如 `singland-ctl node --help`） |
| `-V`, `--version` | 输出 CLI 版本号 |

---

## 命令速查与完整参考

### 1. `status` — 查看完整运行状态

查询应用状态、`sing-box` 核心状态、代理模式、端口、系统代理、TUN、当前配置与活动策略组。

```bash
singland-ctl status
singland-ctl status --json
```

JSON 输出示例（运行中）：

```json
{
  "ok": true,
  "data": {
    "appRunning": true,
    "appVersion": "0.3.0",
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

当 Singland 未运行时，`singland-ctl status --json` 仍会输出合法 JSON 并以退出码 `3` 退出，避免状态栏脚本解析崩溃：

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

### 2. `mode` — 查询或切换代理模式

```bash
singland-ctl mode          # 查询当前模式（rule / global / direct）
singland-ctl mode rule     # 切换为规则模式
singland-ctl mode global   # 切换为全局模式
singland-ctl mode direct   # 切换为直连模式
singland-ctl mode toggle   # 在 rule ↔ global 之间切换（与全局快捷键一致）
singland-ctl mode cycle    # 按 rule → global → direct → rule 循环切换
```

---

### 3. `tun` — 查询或开关 TUN 模式

```bash
singland-ctl tun           # 查询当前 TUN 状态
singland-ctl tun on        # 开启 TUN（别名：enable / true / 1）
singland-ctl tun off       # 关闭 TUN（别名：disable / false / 0）
singland-ctl tun toggle    # 切换 TUN 开关
```

> [!TIP]
> 若核心正在运行，切换 TUN 会自动重启 `sing-box` 使配置生效；若尚未安装特权后台服务，将返回错误码 `PRIVILEGE_REQUIRED` 与退出码 `4`。

---

### 4. `sysproxy`（别名 `proxy`）— 查询或开关系统代理

```bash
singland-ctl sysproxy          # 查询系统代理状态
singland-ctl sysproxy on       # 开启系统代理（别名：enable / true / 1）
singland-ctl sysproxy off      # 关闭系统代理（别名：disable / false / 0）
singland-ctl sysproxy toggle   # 切换系统代理开关
singland-ctl proxy toggle      # 使用短别名
```

---

### 5. `core` — 控制 `sing-box` 核心生命周期

```bash
singland-ctl core              # 等同于 core status
singland-ctl core status       # 查询核心运行状态与后端（service / direct / none）
singland-ctl core start        # 启动当前选中的配置
singland-ctl core stop         # 停止核心并持久化关闭状态
singland-ctl core restart      # 重启当前活动配置
singland-ctl core toggle       # 运行中则停止，已停止则启动
```

---

### 6. `profile`（别名 `profiles`）— 列出或切换配置文件

```bash
singland-ctl profile                  # 列出所有已保存配置（* 表示当前选中）
singland-ctl profile list --json      # 以 JSON 列出所有配置
singland-ctl profile "My Airport"     # 按名称切换配置
singland-ctl profile 1735689600000    # 按 ID 切换配置
singland-ctl profile use list         # 若配置文件名称恰好叫 "list" 或 "use"，用 `use` 显式指定
```

**目标匹配优先级：**
1. 精确匹配配置 `id`
2. 精确匹配配置 `name`（区分大小写）
3. 忽略大小写匹配 `name`（若命中多个同名配置，返回 `AMBIGUOUS` 并列出候选 ID，提示改用 ID 切换）

若核心当前正在运行，切换配置后会自动重启核心加载新配置。

---

### 7. `node`（别名 `nodes`）— 查看策略组、切换节点与测速

```bash
# 列出所有可选策略组与节点
singland-ctl node list
singland-ctl node list Proxy --json

# 切换指定策略组的当前节点（同时持久化并同步托盘与主界面）
singland-ctl node select Proxy "JP-01"

# 测速单个节点或整个策略组
singland-ctl node test "JP-01"
singland-ctl node test Proxy --group
singland-ctl node test "JP-01" --url https://www.gstatic.com/generate_204 --timeout-ms 5000 --json
```

> [!NOTE]
> `node test <target>` 会自动检测目标是否为策略组；若目标节点与策略组重名，可传入 `--group` 强制按策略组测速。

---

### 8. `env` — 输出终端代理环境变量命令

默认在人类可读模式下**仅输出纯环境变量命令本身**，可直接搭配 `eval` 为当前终端注入代理：

```bash
# Bash / Zsh
eval "$(singland-ctl env)"
eval "$(singland-ctl env --shell zsh)"

# Fish
eval (singland-ctl env --shell fish)

# 查看其他 Shell 语法（bash / zsh / sh / fish / pwsh / powershell / cmd）
singland-ctl env --shell pwsh
singland-ctl env --json
```

---

### 9. `ui`（别名 `open`）— 唤起主窗口并跳转页面

```bash
singland-ctl ui              # 显示并聚焦 Singland 主窗口
singland-ctl ui /nodes       # 唤起主窗口并跳转到节点页
singland-ctl open /profiles  # 唤起主窗口并跳转到配置页
```

路由参数必须以 `/` 开头（如 `/home`、`/profiles`、`/nodes`、`/rules`、`/connections`、`/logs`、`/endpoints`、`/dns`、`/setting`，亦支持 `/rules?tab=custom` 或 `/setting?section=tun` 等定位参数）。

---

## JSON 输出格式与退出码约定

### 统一 JSON 包络

所有带 `--json` 的命令均向 `stdout` 输出单行 JSON：

- 成功：`{"ok":true,"data":{...}}`
- 失败：`{"ok":false,"error":{"code":"...","message":"..."}}`（`status --json` 离线时额外附带 `"data":{"appRunning":false,"coreStatus":"stopped"}`）

### 退出码

| 退出码 | 含义 | 对应错误码 (`error.code`) |
| :---: | :--- | :--- |
| `0` | 执行成功 | — |
| `1` | 一般执行错误 / 超时 / 鉴权失败 | `INTERNAL_ERROR`、`TIMEOUT`、`UNAUTHORIZED`、`PROTOCOL_MISMATCH`、`UNSUPPORTED_PLATFORM` |
| `2` | 命令行参数错误 | `BAD_REQUEST` |
| `3` | Singland 桌面应用未运行 | `APP_NOT_RUNNING` |
| `4` | 需要安装或授权特权服务（例如开启 TUN） | `PRIVILEGE_REQUIRED` |
| `5` | 目标不存在或名称不唯一 | `NOT_FOUND`、`AMBIGUOUS` |

---

## 常见自动化集成示例

### 1. Shell 快捷代理函数（Zsh / Bash）

加入 `~/.zshrc` 或 `~/.bashrc`：

```bash
# 一键为当前终端开启代理
proxy_on()  { eval "$(singland-ctl env --shell bash)"; }

# 一键取消当前终端代理
proxy_off() { unset HTTP_PROXY HTTPS_PROXY ALL_PROXY http_proxy https_proxy all_proxy; }
```

### 2. Waybar 状态栏模块（Linux）

`~/.config/waybar/config.jsonc`：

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

`~/.config/waybar/scripts/singland.sh`（记得 `chmod +x`）：

```bash
#!/usr/bin/env bash
out="$(singland-ctl status --json)"
app_running="$(jq -r '.data.appRunning // false' <<< "$out")"

if [ "$app_running" != "true" ]; then
  jq -cn '{text: "OFF", tooltip: "Singland 未运行", class: "stopped"}'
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

### 3. SketchyBar 插件（macOS）

`~/.config/sketchybar/sketchybarrc`：

```bash
sketchybar --add item singland right \
  --set singland \
    update_freq=3 \
    script="$HOME/.config/sketchybar/plugins/singland.sh" \
    click_script="singland-ctl mode toggle && sketchybar --trigger singland_update"
```

`~/.config/sketchybar/plugins/singland.sh`：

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

### 4. Raycast Script Command（macOS）

保存为 `singland-toggle-mode.sh` 并添加到 Raycast Script Commands：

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

### 5. Alfred Workflow（macOS）

在 Alfred Workflow 的 **Run Script**（`/bin/zsh`）节点中使用：

```zsh
export PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"
singland-ctl profile "$1"
```

---

## 安全机制、环境变量与排错

### 安全设计

- **不监听任何本地 TCP/HTTP 端口**：彻底避免浏览器 CSRF 或 DNS Rebinding 攻击面。
- **仅限当前用户访问**：Unix Socket（`~/.singland/ctl.sock`）与发现元数据文件（`~/.singland/ctl.json`）均在创建时强制设为 `0600`（仅所有者可读写）。
- **每会话 256-bit 随机令牌**：Singland 每次启动都会生成新的 64 位十六进制随机 Secret，所有控制请求都经过常量时间校验（constant-time comparison），退出时自动清理元数据与 Socket 文件。

### 环境变量覆盖

| 变量 | 默认值 | 用途 |
| :--- | :--- | :--- |
| `SINGLAND_HOME` | `~/.singland` | 覆盖 Singland 用户数据目录 |
| `SINGLAND_CTL_INFO` | `$SINGLAND_HOME/ctl.json` | 直接指定连接元数据文件路径 |
| `SINGLAND_CTL_ENDPOINT` | `$SINGLAND_HOME/ctl.sock` | 覆盖 Unix Socket 路径 |
| `SINGLAND_CTL_TOKEN` | 从 `ctl.json` 读取 | 配合 `SINGLAND_CTL_ENDPOINT` 显式提供鉴权 Token |

### 常见问题排查

- **返回退出码 `3`（`APP_NOT_RUNNING`）**：请确认 Singland 桌面应用已启动，并检查 `~/.singland/ctl.json` 与 `~/.singland/ctl.sock` 是否存在；如果你修改了 `default.json` 中的 `home.directory`，请设置 `SINGLAND_HOME` 指向对应目录。
- **返回退出码 `4`（`PRIVILEGE_REQUIRED`）**：开启 TUN 需要特权后台服务，请先在 Singland 图形界面中完成一次特权服务安装授权，之后即可通过 CLI 自由开关 TUN。
- **返回退出码 `5`（`AMBIGUOUS`）**：存在多个同名配置文件，先运行 `singland-ctl profile list` 查看对应 ID，再执行 `singland-ctl profile <id>`。

---

## 为什么暂未提供 Windows 支持？

当前版本有意将本机 CLI 遥控接口聚焦在 **macOS 与 Linux**，暂未提供 Windows 版本，主要基于以下工程与产品权衡：

1. **Windows GUI 子系统限制**：为避免双击启动桌面端时闪烁黑色控制台窗口，Windows 发布版 `singland.exe` 使用 `windows_subsystem = "windows"` 编译，无法像 Unix 可执行文件那样在命令行中原生支持同步等待、`stdout` 管道重定向（如 `| jq`）与准确退出码。
2. **额外的系统权限与安装器复杂度**：在 Windows 上实现同等级别的每用户隔离控制通道，需要额外维护 Win32 Token/SID FFI、Named Pipe SDDL 访问控制以及 NSIS 安装器对系统 `PATH` 环境变量的读写与卸载清理逻辑，会显著增加安装包副作用与维护成本。
3. **目标生态与 Windows 已有替代方案**：该功能的主要受益场景集中在 macOS 与 Linux 开发者工具链（Waybar、SketchyBar、Raycast、Alfred、Shell dotfiles）。在 Windows 上，Singland 已内置**全局快捷键**（随时一键切换模式 / TUN / 系统代理 / 核心）、**托盘快捷面板**以及概览页/托盘**一键复制 PowerShell / CMD 终端代理命令**，可覆盖绝大多数日常快捷操作。

> [!TIP]
> CLI 的协议定义、参数解析与输出格式化模块（`singland-ctl`）本身已完全与 GUI 和操作系统解耦。如果未来有明确的 Windows 自动化集成需求，可在不改动现有协议与命令规范的前提下补充 Windows 传输层支持。
