import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getTrayStrings, type TrayStrings } from "./i18n";
import { AetherTooltipController } from "./tooltip";

interface TrayProfileItem {
  id: string;
  name: string;
  selected: boolean;
}

interface TrayNodeItem {
  name: string;
  delayMs: number | null;
  delayTested: boolean;
}

interface TrayDelayResultEvent {
  name: string;
  delayMs: number | null;
}

interface TrayGroupItem {
  name: string;
  now: string;
  nodes: TrayNodeItem[];
}

interface TrayLiveMetrics {
  downloadSpeed: number;
  uploadSpeed: number;
  downloadTotal: number;
  uploadTotal: number;
  activeConnections: number;
  memoryBytes: number;
}

type ViewMode = "card" | "panel";

interface TrayPanelState {
  viewMode: ViewMode;
  menuStyle: "panel" | "native";
  locale: string;
  theme: string;
  version: string;
  coreStatus: string;
  proxyMode: string;
  proxyPort: number;
  systemProxy: boolean;
  tunEnabled: boolean;
  shell: string;
  shellLabel: string;
  profiles: TrayProfileItem[];
  groups: TrayGroupItem[];
  liveMetrics: TrayLiveMetrics | null;
}

type ActiveTab = "nodes" | "profiles";

const ICONS = {
  play: `<svg width="11" height="11" viewBox="0 0 24 24" fill="currentColor"><polygon points="6 4 20 12 6 20 6 4"/></svg>`,
  stop: `<svg width="10" height="10" viewBox="0 0 24 24" fill="currentColor"><rect x="5" y="5" width="14" height="14" rx="2"/></svg>`,
  restart: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-2.64-6.36"/><polyline points="21 3 21 9 15 9"/></svg>`,
  check: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>`,
  chevron: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="6 9 12 15 18 9"/></svg>`,
  bolt: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/></svg>`,
  boltXs: `<svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/></svg>`,
  sort: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M11 5h10M11 9h7M11 13h4"/><path d="M3 17l3 3 3-3"/><path d="M6 18V4"/></svg>`,
  terminal: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/></svg>`,
  update: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v12"/><polyline points="7 10 12 15 17 10"/><path d="M5 21h14"/></svg>`,
  external: `<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/><polyline points="15 3 21 3 21 9"/><line x1="10" y1="14" x2="21" y2="3"/></svg>`,
  quit: `<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M18.36 6.64a9 9 0 1 1-12.73 0"/><line x1="12" y1="2" x2="12" y2="12"/></svg>`
};

let state: TrayPanelState | null = null;
let activeTab: ActiveTab | null = null;
let activeGroupName: string | null = null;
let groupMenuOpen = false;
let groupQuery = "";
let nodeQuery = "";
let sortByLatency = false;
let testingGroup: string | null = null;
const testingNodes = new Set<string>();
const batchCompletedNodes = new Set<string>();
let pendingKey: string | null = null;
let errorText: string | null = null;
let copiedTimer: number | null = null;
let copiedActive = false;
let shellMenuOpen = false;
let shellHoverOpenTimer: number | null = null;
let shellHoverCloseTimer: number | null = null;
let resizeRaf = 0;

const TERMINAL_SHELLS: readonly { id: string; label: string; hint: string }[] = [
  { id: "powershell", label: "PowerShell", hint: "$env:HTTP_PROXY" },
  { id: "cmd", label: "CMD", hint: "set HTTP_PROXY" },
  { id: "bash", label: "Bash / Zsh", hint: "export HTTP_PROXY" }
];
let lastReportedHeight = 0;
let lastReportedMode: ViewMode | null = null;

const root = document.getElementById("app") as HTMLElement;
const tooltip = new AetherTooltipController();

// Disable WebView native context menu (Back / Reload / Inspect) to match controller
document.addEventListener("contextmenu", (event) => {
  event.preventDefault();
});

function esc(value: string): string {
  return value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

function applyThemeAndLocale(s: TrayPanelState): void {
  const docEl = document.documentElement;
  if (s.theme === "light" || s.theme === "dark") {
    docEl.setAttribute("data-theme", s.theme);
  } else {
    docEl.removeAttribute("data-theme");
  }
  docEl.lang = s.locale || "en";
  docEl.dir = s.locale === "ar" ? "rtl" : "ltr";
}

function isCoreBusy(status: string): boolean {
  return (
    status === "starting" ||
    status === "installing" ||
    status === "restarting" ||
    status === "stopping"
  );
}

function statusLabel(status: string, t: TrayStrings): string {
  switch (status) {
    case "running":
      return t.statusRunning;
    case "starting":
    case "installing":
      return t.statusStarting;
    case "restarting":
      return t.statusRestarting;
    case "stopping":
      return t.statusStopping;
    default:
      return t.statusStopped;
  }
}

function formatTerminalCommandLocal(shell: string, port: number): string {
  if (shell === "cmd") {
    return `set HTTP_PROXY=http://127.0.0.1:${port} && set HTTPS_PROXY=http://127.0.0.1:${port} && set ALL_PROXY=socks5://127.0.0.1:${port}`;
  }
  if (shell === "bash") {
    return `export HTTP_PROXY=http://127.0.0.1:${port} HTTPS_PROXY=http://127.0.0.1:${port} ALL_PROXY=socks5://127.0.0.1:${port} http_proxy=http://127.0.0.1:${port} https_proxy=http://127.0.0.1:${port} all_proxy=socks5://127.0.0.1:${port}`;
  }
  return `$env:HTTP_PROXY="http://127.0.0.1:${port}"; $env:HTTPS_PROXY="http://127.0.0.1:${port}"; $env:ALL_PROXY="socks5://127.0.0.1:${port}"`;
}

function delayClass(delayMs: number | null): string {
  if (delayMs === null || delayMs <= 0) return "";
  if (delayMs < 150) return "good";
  if (delayMs < 400) return "warn";
  return "bad";
}

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx += 1;
  }
  const decimals = idx === 0 ? 0 : value >= 100 ? 0 : value >= 10 ? 1 : 2;
  return `${value.toFixed(decimals)} ${units[idx]}`;
}

function formatSpeed(bytesPerSec: number): string {
  return `${formatBytes(bytesPerSec)}/s`;
}

function modeLabel(mode: string, t: TrayStrings): string {
  if (mode === "global") return t.modeGlobal;
  if (mode === "direct") return t.modeDirect;
  return t.modeRule;
}

function scheduleHeightReport(force = false): void {
  if (resizeRaf) {
    cancelAnimationFrame(resizeRaf);
  }
  resizeRaf = requestAnimationFrame(() => {
    resizeRaf = 0;
    const height = Math.ceil(root.getBoundingClientRect().height);
    const mode: ViewMode = state?.viewMode === "card" ? "card" : "panel";
    if (height <= 0) return;
    if (!force && mode === lastReportedMode && Math.abs(height - lastReportedHeight) < 1) {
      return;
    }
    lastReportedHeight = height;
    lastReportedMode = mode;
    void invoke("tray_panel_resize", { height, mode });
  });
}

function ensureSelections(s: TrayPanelState): void {
  const runningWithGroups = s.coreStatus === "running" && s.groups.length > 0;
  if (activeTab === null) {
    activeTab = runningWithGroups ? "nodes" : "profiles";
  }
  if (s.groups.length === 0) {
    activeGroupName = null;
    groupMenuOpen = false;
  } else if (!activeGroupName || !s.groups.some((g) => g.name === activeGroupName)) {
    activeGroupName = s.groups[0].name;
  }
}

function renderHoverCard(s: TrayPanelState, t: TrayStrings): void {
  root.classList.add("is-hover-card");
  const running = s.coreStatus === "running";
  const busy = isCoreBusy(s.coreStatus);
  const statusTone = running ? "running" : busy ? "busy" : "";
  const selectedProfile = s.profiles.find((p) => p.selected);
  const profileLabel = selectedProfile ? selectedProfile.name : t.noProfileSelected;

  const primaryGroup = s.groups[0] ?? null;
  const activeNodeItem = primaryGroup
    ? primaryGroup.nodes.find((n) => n.name === primaryGroup.now) ?? null
    : null;
  const activeNodeName = primaryGroup?.now || "";

  const nodeBlock =
    running && activeNodeName
      ? `<div class="hover-divider"></div>
         <div class="hover-node-row">
           <div class="hover-node-text">
             <span class="hover-node-label">${esc(t.hoverNodeLabel)}</span>
             <span class="hover-node-name">${esc(activeNodeName)}</span>
           </div>
           ${
             activeNodeItem && activeNodeItem.delayMs !== null && activeNodeItem.delayMs > 0
               ? `<span class="delay-pill ${delayClass(activeNodeItem.delayMs)}">${activeNodeItem.delayMs} ms</span>`
               : ""
           }
         </div>`
      : "";

  const metricsBlock =
    running && s.liveMetrics
      ? `<div class="hover-divider"></div>
         <div class="hover-metrics">
           <div class="hover-speed-grid">
             <div class="hover-speed-cell down">
               <span class="hover-speed-arrow" aria-hidden="true">↓</span>
               <span>${esc(formatSpeed(s.liveMetrics.downloadSpeed))}</span>
             </div>
             <div class="hover-speed-cell up">
               <span class="hover-speed-arrow" aria-hidden="true">↑</span>
               <span>${esc(formatSpeed(s.liveMetrics.uploadSpeed))}</span>
             </div>
           </div>
           <div class="hover-meta-line">
             <span>${s.liveMetrics.activeConnections} ${esc(t.hoverConnectionsUnit)}</span>
             <span>${esc(t.hoverMemoryLabel)} ${esc(formatBytes(s.liveMetrics.memoryBytes))}</span>
           </div>
         </div>`
      : "";

  const rightHint = s.menuStyle === "native" ? t.hoverHintRightNative : t.hoverHintRightPanel;

  root.innerHTML = `
    <header class="hover-header">
      <div class="hover-brand">
        <div class="brand-icon" aria-hidden="true">
          <img src="./logo.svg" alt="Singland" />
        </div>
        <span class="brand-name">Singland</span>
        <span class="status-pill ${statusTone}">${esc(statusLabel(s.coreStatus, t))}</span>
      </div>
      ${running ? `<span class="port-badge">:${s.proxyPort}</span>` : ""}
    </header>

    <section class="card hover-card-body">
      <div class="hover-row">
        <span class="hover-profile-name ${selectedProfile ? "" : "is-empty"}">${esc(profileLabel)}</span>
        <span class="hover-mode-pill">${esc(modeLabel(s.proxyMode, t))}</span>
      </div>
      <div class="hover-flags">
        <span class="hover-flag ${s.systemProxy ? "on" : ""}">
          <span class="hover-flag-dot" aria-hidden="true"></span>
          <span>${esc(t.systemProxy)}</span>
        </span>
        <span class="hover-flag ${s.tunEnabled ? "on" : ""}">
          <span class="hover-flag-dot" aria-hidden="true"></span>
          <span>${esc(t.tunMode)}</span>
        </span>
      </div>
      ${nodeBlock}
      ${metricsBlock}
    </section>

    <div class="hover-hint">
      <span>${esc(t.hoverHintLeft)}</span>
      <span class="hover-hint-sep" aria-hidden="true">·</span>
      <span>${esc(rightHint)}</span>
    </div>
  `;

  scheduleHeightReport();
}

function render(): void {
  if (!state) return;
  const s = state;
  applyThemeAndLocale(s);
  tooltip.hide(true);

  const t = getTrayStrings(s.locale);
  if (s.viewMode === "card") {
    renderHoverCard(s, t);
    return;
  }

  root.classList.remove("is-hover-card");
  ensureSelections(s);
  const running = s.coreStatus === "running";
  const busy = isCoreBusy(s.coreStatus);
  const selectedProfile = s.profiles.find((p) => p.selected);
  const statusTone = running ? "running" : busy ? "busy" : "";
  const profileLabel = selectedProfile ? selectedProfile.name : t.noProfileSelected;
  const portBadge = running
    ? `<span
        class="port-badge"
        data-tooltip="${esc(`${t.portTooltip} (127.0.0.1:${s.proxyPort})`)}"
        data-tooltip-placement="bottom"
      >:${s.proxyPort}</span>`
    : "";

  const activeGroup = s.groups.find((g) => g.name === activeGroupName) ?? null;
  const queryNorm = nodeQuery.trim().toLowerCase();
  const filteredNodes = activeGroup
    ? queryNorm
      ? activeGroup.nodes.filter((n) => n.name.toLowerCase().includes(queryNorm))
      : [...activeGroup.nodes]
    : [];
  const visibleNodes = sortByLatency
    ? filteredNodes.sort((a, b) => {
        const aVal = a.delayMs !== null && a.delayMs > 0 ? a.delayMs : Number.POSITIVE_INFINITY;
        const bVal = b.delayMs !== null && b.delayMs > 0 ? b.delayMs : Number.POSITIVE_INFINITY;
        if (aVal !== bVal) return aVal - bVal;
        return 0;
      })
    : filteredNodes;

  const prevListScrollTop = root.querySelector<HTMLElement>(".list-scroll")?.scrollTop ?? 0;
  const prevDropdownScrollTop =
    root.querySelector<HTMLElement>(".group-dropdown-list")?.scrollTop ?? 0;

  const focusedId = document.activeElement?.id ?? "";
  const focusedSelStart =
    document.activeElement instanceof HTMLInputElement
      ? document.activeElement.selectionStart
      : null;
  const focusedSelEnd =
    document.activeElement instanceof HTMLInputElement
      ? document.activeElement.selectionEnd
      : null;

  const switcherBody =
    activeTab === "nodes"
      ? renderNodesSection(s, t, activeGroup, visibleNodes)
      : renderProfilesSection(s, t);

  root.innerHTML = `
    <header class="panel-header">
      <div class="brand-group">
        <div class="brand-icon" aria-hidden="true">
          <img src="./logo.svg" alt="Singland" />
        </div>
        <div class="brand-meta">
          <div class="brand-title-row">
            <span class="brand-name">Singland</span>
            <span class="status-pill ${statusTone}">${esc(statusLabel(s.coreStatus, t))}</span>
            ${portBadge}
          </div>
          <div
            class="brand-sub"
            data-tooltip="${esc(profileLabel)}"
            data-tooltip-truncated="true"
            data-tooltip-placement="bottom"
          >${esc(profileLabel)}</div>
        </div>
      </div>
      <div class="header-actions">
        <button
          type="button"
          class="btn btn-icon"
          data-action="coreRestart"
          data-tooltip="${esc(t.coreRestart)}"
          data-tooltip-placement="bottom"
          aria-label="${esc(t.coreRestart)}"
          ${!running || busy || pendingKey !== null ? "disabled" : ""}
        >${ICONS.restart}</button>
        <button
          type="button"
          class="btn ${running ? "btn-stop" : "btn-accent"}"
          data-action="${running ? "coreStop" : "coreStart"}"
          ${busy || pendingKey !== null || (!running && !selectedProfile) ? "disabled" : ""}
        >
          ${running ? ICONS.stop : ICONS.play}
          <span>${esc(running ? t.coreStop : t.coreStart)}</span>
        </button>
      </div>
    </header>

    <section class="card">
      <div class="toggles-grid">
        <button
          type="button"
          class="toggle-tile ${s.systemProxy ? "active" : ""}"
          role="switch"
          aria-checked="${s.systemProxy}"
          data-action="toggleSystemProxy"
          ${pendingKey === "systemProxy" ? "disabled" : ""}
        >
          <span class="toggle-label">${esc(t.systemProxy)}</span>
          <span class="switch-pill" aria-hidden="true"></span>
        </button>
        <button
          type="button"
          class="toggle-tile ${s.tunEnabled ? "active" : ""}"
          role="switch"
          aria-checked="${s.tunEnabled}"
          data-action="toggleTun"
          ${pendingKey === "tun" ? "disabled" : ""}
        >
          <span class="toggle-label">${esc(t.tunMode)}</span>
          <span class="switch-pill" aria-hidden="true"></span>
        </button>
      </div>

      <div class="seg-bar" role="radiogroup">
        ${(["rule", "global", "direct"] as const)
          .map((mode) => {
            const label =
              mode === "global" ? t.modeGlobal : mode === "direct" ? t.modeDirect : t.modeRule;
            const isActive = s.proxyMode === mode;
            return `<button
              type="button"
              class="seg-btn ${isActive ? "active" : ""}"
              role="radio"
              aria-checked="${isActive}"
              data-action="setMode"
              data-mode="${mode}"
              ${pendingKey === "mode" ? "disabled" : ""}
            >${esc(label)}</button>`;
          })
          .join("")}
      </div>
    </section>

    <section class="card">
      <div class="switcher-head">
        <div class="seg-bar two-col" role="tablist">
          <button
            type="button"
            class="seg-btn ${activeTab === "nodes" ? "active" : ""}"
            role="tab"
            aria-selected="${activeTab === "nodes"}"
            data-action="switchTab"
            data-tab="nodes"
          >
            <span>${esc(t.tabNodes)}</span>
            ${s.groups.length > 0 ? `<span class="seg-badge">${s.groups.length}</span>` : ""}
          </button>
          <button
            type="button"
            class="seg-btn ${activeTab === "profiles" ? "active" : ""}"
            role="tab"
            aria-selected="${activeTab === "profiles"}"
            data-action="switchTab"
            data-tab="profiles"
          >
            <span>${esc(t.tabProfiles)}</span>
            <span class="seg-badge">${s.profiles.length}</span>
          </button>
        </div>
        ${
          activeTab === "nodes"
            ? `<button
                type="button"
                class="btn open-nodes-btn"
                data-action="openNodes"
              >
                <span>${esc(t.openNodes)}</span>
                ${ICONS.external}
              </button>`
            : ""
        }
      </div>
      ${switcherBody}
    </section>

    ${errorText ? `<div class="error-bar" role="alert">${esc(errorText)}</div>` : ""}

    <footer class="panel-footer">
      <div class="footer-group">
        <div class="shell-picker ${shellMenuOpen ? "is-open" : ""}">
          ${
            shellMenuOpen
              ? `<div class="shell-popover" role="menu" aria-label="${esc(t.copyTerminal)}">
                  <div class="shell-popover-title">${esc(t.copyTerminal)}</div>
                  ${TERMINAL_SHELLS.map((item) => {
                    const isCurrent = s.shell === item.id;
                    return `<button
                      type="button"
                      class="shell-option ${isCurrent ? "selected" : ""}"
                      role="menuitemradio"
                      aria-checked="${isCurrent}"
                      data-action="copyTerminalShell"
                      data-shell="${item.id}"
                      data-tooltip="${esc(formatTerminalCommandLocal(item.id, s.proxyPort))}"
                      data-tooltip-placement="top"
                    >
                      <span class="shell-option-main">
                        <span class="row-check">${isCurrent ? ICONS.check : ""}</span>
                        <span class="shell-option-label">${esc(item.label)}</span>
                      </span>
                      <span class="shell-option-hint">${esc(item.hint)}</span>
                    </button>`;
                  }).join("")}
                </div>`
              : ""
          }
          <button
            type="button"
            class="footer-btn ${copiedActive ? "copied" : ""} ${shellMenuOpen ? "is-open" : ""}"
            data-action="copyTerminal"
            aria-haspopup="menu"
            aria-expanded="${shellMenuOpen}"
          >
            ${copiedActive ? ICONS.check : ICONS.terminal}
            <span>${esc(copiedActive ? t.copied : s.shellLabel)}</span>
            <span
              class="footer-chevron"
              data-action="toggleShellMenu"
              aria-hidden="true"
            >${ICONS.chevron}</span>
          </button>
        </div>
        <button
          type="button"
          class="footer-btn"
          data-action="checkUpdates"
          data-tooltip="${esc(t.checkUpdates)}"
          data-tooltip-placement="top"
        >
          ${ICONS.update}
          <span>${esc(t.checkUpdatesShort)}</span>
        </button>
      </div>
      <div class="footer-group">
        <button type="button" class="footer-btn" data-action="openMain">
          ${ICONS.external}
          <span>${esc(t.openApp)}</span>
        </button>
        <button
          type="button"
          class="footer-btn danger"
          data-action="quit"
        >
          ${ICONS.quit}
          <span>${esc(t.quit)}</span>
        </button>
      </div>
    </footer>
  `;

  if (focusedId === "tray-node-search" || focusedId === "tray-group-search") {
    const input = document.getElementById(focusedId) as HTMLInputElement | null;
    if (input) {
      input.focus();
      if (focusedSelStart !== null && focusedSelEnd !== null) {
        input.setSelectionRange(focusedSelStart, focusedSelEnd);
      }
    }
  }

  if (prevListScrollTop > 0) {
    const nextList = root.querySelector<HTMLElement>(".list-scroll");
    if (nextList) nextList.scrollTop = prevListScrollTop;
  }
  if (prevDropdownScrollTop > 0) {
    const nextDropdown = root.querySelector<HTMLElement>(".group-dropdown-list");
    if (nextDropdown) nextDropdown.scrollTop = prevDropdownScrollTop;
  }

  scheduleHeightReport();
}

function renderGroupToolbar(s: TrayPanelState, t: TrayStrings, activeGroup: TrayGroupItem): string {
  const triggerTooltip = activeGroup.now
    ? `${activeGroup.name} · ${activeGroup.now}`
    : activeGroup.name;

  const groupControl =
    s.groups.length > 1
      ? `<button
          type="button"
          class="group-select-trigger ${groupMenuOpen ? "is-open" : ""}"
          aria-haspopup="listbox"
          aria-expanded="${groupMenuOpen}"
          data-action="toggleGroupMenu"
          data-tooltip="${esc(triggerTooltip)}"
          data-tooltip-truncated="true"
          data-tooltip-placement="top"
        >
          <span class="group-select-text">
            <span class="group-select-name" data-truncate-target>${esc(activeGroup.name)}</span>
            ${activeGroup.now ? `<span class="group-select-now">${esc(activeGroup.now)}</span>` : ""}
          </span>
          <span class="group-select-right">
            <span class="seg-badge">${activeGroup.nodes.length}</span>
            <span class="group-select-chevron" aria-hidden="true">${ICONS.chevron}</span>
          </span>
        </button>`
      : `<div
          class="group-single-pill"
          data-tooltip="${esc(triggerTooltip)}"
          data-tooltip-truncated="true"
          data-tooltip-placement="top"
        >
          <span class="group-select-name" data-truncate-target>${esc(activeGroup.name)}</span>
          <span class="seg-badge">${activeGroup.nodes.length}</span>
        </div>`;

  const isTestingThisGroup = testingGroup === activeGroup.name;
  const sortTooltip = sortByLatency ? t.sortDefault : t.sortByLatency;

  return `<div class="group-toolbar">
    ${groupControl}
    <button
      type="button"
      class="btn btn-icon group-action-btn ${isTestingThisGroup ? "is-testing" : ""}"
      data-action="testGroup"
      data-group="${esc(activeGroup.name)}"
      data-tooltip="${esc(isTestingThisGroup ? t.testingDelay : t.testGroupDelay)}"
      data-tooltip-placement="top"
      aria-label="${esc(t.testGroupDelay)}"
      ${testingGroup !== null ? "disabled" : ""}
    >
      ${isTestingThisGroup ? `<span class="mini-spinner" aria-hidden="true"></span>` : ICONS.bolt}
    </button>
    <button
      type="button"
      class="btn btn-icon group-action-btn ${sortByLatency ? "is-active" : ""}"
      data-action="toggleSort"
      data-tooltip="${esc(sortTooltip)}"
      data-tooltip-placement="top"
      aria-label="${esc(sortTooltip)}"
      aria-pressed="${sortByLatency}"
    >
      ${ICONS.sort}
    </button>
  </div>`;
}

function renderGroupDropdown(s: TrayPanelState, t: TrayStrings, activeGroup: TrayGroupItem): string {
  const groupQueryNorm = groupQuery.trim().toLowerCase();
  const filteredGroups = groupQueryNorm
    ? s.groups.filter(
        (g) =>
          g.name.toLowerCase().includes(groupQueryNorm) ||
          g.now.toLowerCase().includes(groupQueryNorm)
      )
    : s.groups;

  return `<div class="group-dropdown" role="listbox" aria-label="${esc(t.selectGroup)}">
    ${
      s.groups.length > 8
        ? `<div class="search-box">
            <input
              id="tray-group-search"
              class="search-input"
              type="search"
              value="${esc(groupQuery)}"
              placeholder="${esc(t.searchGroups)}"
              autocomplete="off"
              spellcheck="false"
            />
          </div>`
        : ""
    }
    <div class="group-dropdown-list">
      ${
        filteredGroups.length === 0
          ? `<div class="empty-state"><span>${esc(t.nodesNoMatch)}</span></div>`
          : filteredGroups
              .map((g) => {
                const isSelected = g.name === activeGroup.name;
                return `<button
                  type="button"
                  class="group-option ${isSelected ? "selected" : ""}"
                  role="option"
                  aria-selected="${isSelected}"
                  data-action="selectGroup"
                  data-group="${esc(g.name)}"
                >
                  <span class="row-check">${isSelected ? ICONS.check : ""}</span>
                  <span class="group-option-meta">
                    <span class="group-option-name">${esc(g.name)}</span>
                    ${g.now ? `<span class="group-option-now">${esc(g.now)}</span>` : ""}
                  </span>
                  <span class="seg-badge">${g.nodes.length}</span>
                </button>`;
              })
              .join("")
      }
    </div>
  </div>`;
}

function renderNodesSection(
  s: TrayPanelState,
  t: TrayStrings,
  activeGroup: TrayGroupItem | null,
  visibleNodes: TrayNodeItem[]
): string {
  if (s.coreStatus !== "running") {
    return `<div class="empty-state"><span>${esc(t.nodesCoreStopped)}</span></div>`;
  }
  if (!activeGroup) {
    return `<div class="empty-state"><span>${esc(t.nodesEmpty)}</span></div>`;
  }

  const groupToolbar = renderGroupToolbar(s, t, activeGroup);
  if (groupMenuOpen && s.groups.length > 1) {
    return `<div class="group-picker">
      ${groupToolbar}
      <div class="nodes-stage">
        ${renderGroupDropdown(s, t, activeGroup)}
      </div>
    </div>`;
  }

  const searchBar =
    activeGroup.nodes.length > 8
      ? `<div class="search-box">
          <input
            id="tray-node-search"
            class="search-input"
            type="search"
            value="${esc(nodeQuery)}"
            placeholder="${esc(t.searchNodes)}"
            autocomplete="off"
            spellcheck="false"
          />
        </div>`
      : "";

  const rows =
    visibleNodes.length === 0
      ? `<div class="empty-state"><span>${esc(t.nodesNoMatch)}</span></div>`
      : `<div class="list-scroll" role="listbox">
          ${visibleNodes
            .map((node) => {
              const selected = activeGroup.now === node.name;
              const isNodeTesting =
                testingNodes.has(node.name) ||
                (testingGroup === activeGroup.name && !batchCompletedNodes.has(node.name));
              let delayBadge: string;
              if (isNodeTesting) {
                delayBadge = `<button
                  type="button"
                  class="delay-pill testing"
                  disabled
                  aria-label="${esc(t.testingDelay)}"
                ><span class="mini-spinner mini-spinner-xs" aria-hidden="true"></span></button>`;
              } else if (node.delayMs !== null && node.delayMs > 0) {
                delayBadge = `<button
                  type="button"
                  class="delay-pill ${delayClass(node.delayMs)}"
                  data-action="testNode"
                  data-node="${esc(node.name)}"
                  data-tooltip="${esc(t.testNodeDelay)}"
                  data-tooltip-placement="top"
                >${node.delayMs} ms</button>`;
              } else if (node.delayTested) {
                delayBadge = `<button
                  type="button"
                  class="delay-pill timeout"
                  data-action="testNode"
                  data-node="${esc(node.name)}"
                  data-tooltip="${esc(t.testNodeDelay)}"
                  data-tooltip-placement="top"
                >${esc(t.delayTimeout)}</button>`;
              } else {
                delayBadge = `<button
                  type="button"
                  class="delay-pill untested"
                  data-action="testNode"
                  data-node="${esc(node.name)}"
                  data-tooltip="${esc(t.testNodeDelay)}"
                  data-tooltip-placement="top"
                  aria-label="${esc(t.testNodeDelay)}"
                >${ICONS.boltXs}</button>`;
              }
              return `<div
                class="list-row ${selected ? "selected" : ""} ${pendingKey === "node" ? "is-disabled" : ""}"
                role="option"
                aria-selected="${selected}"
                tabindex="0"
                data-action="selectNode"
                data-group="${esc(activeGroup.name)}"
                data-node="${esc(node.name)}"
              >
                <span
                  class="row-main"
                  data-tooltip="${esc(node.name)}"
                  data-tooltip-truncated="true"
                  data-tooltip-placement="top"
                >
                  <span class="row-check">${selected ? ICONS.check : ""}</span>
                  <span class="row-name" data-truncate-target>${esc(node.name)}</span>
                </span>
                ${delayBadge}
              </div>`;
            })
            .join("")}
        </div>`;

  return `<div class="group-picker">
    ${groupToolbar}
    <div class="nodes-stage">
      ${searchBar}${rows}
    </div>
  </div>`;
}

function renderProfilesSection(s: TrayPanelState, t: TrayStrings): string {
  if (s.profiles.length === 0) {
    return `<div class="empty-state"><span>${esc(t.noProfiles)}</span></div>`;
  }
  return `<div class="list-scroll">
    ${s.profiles
      .map(
        (profile) => `<button
          type="button"
          class="list-row ${profile.selected ? "selected" : ""}"
          data-action="selectProfile"
          data-profile-id="${esc(profile.id)}"
          data-tooltip="${esc(profile.name)}"
          data-tooltip-truncated="true"
          data-tooltip-placement="top"
          ${pendingKey === "profile" ? "disabled" : ""}
        >
          <span class="row-main">
            <span class="row-check">${profile.selected ? ICONS.check : ""}</span>
            <span class="row-name" data-truncate-target>${esc(profile.name)}</span>
          </span>
        </button>`
      )
      .join("")}
  </div>`;
}

async function runAction(
  key: string | null,
  payload: Record<string, unknown>,
  onSuccess?: () => void
): Promise<void> {
  if (key && pendingKey !== null) return;
  errorText = null;
  if (key) {
    pendingKey = key;
    render();
  }
  try {
    await invoke("tray_panel_action", { action: payload });
    onSuccess?.();
  } catch (err: unknown) {
    const msg = err instanceof Error ? err.message : String(err);
    if (!msg.startsWith("PRIVILEGE_REQUIRED:")) {
      errorText = msg;
    }
  } finally {
    if (key) {
      pendingKey = null;
    }
    try {
      state = await invoke<TrayPanelState>("get_tray_panel_state");
    } catch {
      // ignore if window closing
    }
    render();
  }
}

function clearShellHoverTimers(): void {
  if (shellHoverOpenTimer !== null) {
    window.clearTimeout(shellHoverOpenTimer);
    shellHoverOpenTimer = null;
  }
  if (shellHoverCloseTimer !== null) {
    window.clearTimeout(shellHoverCloseTimer);
    shellHoverCloseTimer = null;
  }
}

function setShellMenuOpen(next: boolean): void {
  if (shellMenuOpen === next) return;
  shellMenuOpen = next;
  if (next) {
    tooltip.hide(true);
  }
  render();
}

function triggerCopyTerminal(shell?: string): void {
  clearShellHoverTimers();
  shellMenuOpen = false;
  void runAction(
    null,
    shell ? { type: "copyTerminalProxy", shell } : { type: "copyTerminalProxy" },
    () => {
      copiedActive = true;
      if (copiedTimer !== null) window.clearTimeout(copiedTimer);
      copiedTimer = window.setTimeout(() => {
        copiedActive = false;
        copiedTimer = null;
        render();
      }, 1800);
    }
  );
}

document.addEventListener("pointerdown", (event) => {
  const target = event.target as Element | null;
  if (groupMenuOpen && !target?.closest(".group-picker")) {
    groupMenuOpen = false;
    groupQuery = "";
    render();
  }
  if (shellMenuOpen && !target?.closest(".shell-picker")) {
    clearShellHoverTimers();
    shellMenuOpen = false;
    render();
  }
});

root.addEventListener("pointerover", (event) => {
  if (event.pointerType === "touch") return;
  const insideShell = (event.target as Element | null)?.closest(".shell-picker");
  if (!insideShell) return;
  if (shellHoverCloseTimer !== null) {
    window.clearTimeout(shellHoverCloseTimer);
    shellHoverCloseTimer = null;
  }
  if (!shellMenuOpen && shellHoverOpenTimer === null) {
    shellHoverOpenTimer = window.setTimeout(() => {
      shellHoverOpenTimer = null;
      setShellMenuOpen(true);
    }, 180);
  }
});

root.addEventListener("pointerout", (event) => {
  const leavingShell = (event.target as Element | null)?.closest(".shell-picker");
  if (!leavingShell) return;
  const enteringShell = (event.relatedTarget as Element | null)?.closest(".shell-picker");
  if (enteringShell) return;

  if (shellHoverOpenTimer !== null) {
    window.clearTimeout(shellHoverOpenTimer);
    shellHoverOpenTimer = null;
  }
  if (shellMenuOpen && shellHoverCloseTimer === null) {
    shellHoverCloseTimer = window.setTimeout(() => {
      shellHoverCloseTimer = null;
      setShellMenuOpen(false);
    }, 200);
  }
});

async function testGroupDelay(group: string): Promise<void> {
  if (testingGroup !== null) return;
  errorText = null;
  testingGroup = group;
  batchCompletedNodes.clear();
  render();
  try {
    await invoke("tray_panel_action", { action: { type: "testGroupDelay", group } });
  } catch (err: unknown) {
    errorText = err instanceof Error ? err.message : String(err);
  } finally {
    testingGroup = null;
    batchCompletedNodes.clear();
    try {
      state = await invoke<TrayPanelState>("get_tray_panel_state");
    } catch {
      // ignore if window closing
    }
    render();
  }
}

async function testSingleNodeDelay(node: string): Promise<void> {
  if (testingNodes.has(node)) return;
  errorText = null;
  testingNodes.add(node);
  render();
  try {
    await invoke("tray_panel_action", { action: { type: "testNodeDelay", node } });
  } catch (err: unknown) {
    errorText = err instanceof Error ? err.message : String(err);
  } finally {
    testingNodes.delete(node);
    render();
  }
}

root.addEventListener("click", (event) => {
  const target = (event.target as HTMLElement | null)?.closest<HTMLElement>("[data-action]");
  if (!target || !state) return;
  if (target instanceof HTMLButtonElement && target.disabled) return;
  if (target.classList.contains("is-disabled")) return;

  const action = target.dataset.action;
  switch (action) {
    case "coreStart":
      void runAction("core", { type: "coreStart" });
      break;
    case "coreStop":
      void runAction("core", { type: "coreStop" });
      break;
    case "coreRestart":
      void runAction("core", { type: "coreRestart" });
      break;
    case "toggleSystemProxy":
      void runAction("systemProxy", { type: "setSystemProxy", enabled: !state.systemProxy });
      break;
    case "toggleTun":
      void runAction("tun", { type: "setTunEnabled", enabled: !state.tunEnabled });
      break;
    case "setMode": {
      const mode = target.dataset.mode;
      if (mode && mode !== state.proxyMode) {
        void runAction("mode", { type: "setProxyMode", mode });
      }
      break;
    }
    case "switchTab": {
      const tab = target.dataset.tab as ActiveTab | undefined;
      if (tab && tab !== activeTab) {
        activeTab = tab;
        groupMenuOpen = false;
        groupQuery = "";
        nodeQuery = "";
        render();
      }
      break;
    }
    case "toggleGroupMenu": {
      groupMenuOpen = !groupMenuOpen;
      if (!groupMenuOpen) {
        groupQuery = "";
      }
      render();
      if (groupMenuOpen) {
        const groupSearch = document.getElementById("tray-group-search") as HTMLInputElement | null;
        groupSearch?.focus();
      }
      break;
    }
    case "selectGroup": {
      const group = target.dataset.group;
      groupMenuOpen = false;
      groupQuery = "";
      if (group && group !== activeGroupName) {
        activeGroupName = group;
        nodeQuery = "";
      }
      render();
      break;
    }
    case "selectNode": {
      const group = target.dataset.group;
      const node = target.dataset.node;
      if (group && node) {
        void runAction("node", { type: "selectNode", group, node });
      }
      break;
    }
    case "testGroup": {
      const group = target.dataset.group;
      if (group) {
        void testGroupDelay(group);
      }
      break;
    }
    case "testNode": {
      event.stopPropagation();
      const node = target.dataset.node;
      if (node) {
        void testSingleNodeDelay(node);
      }
      break;
    }
    case "toggleSort": {
      sortByLatency = !sortByLatency;
      render();
      break;
    }
    case "selectProfile": {
      const profileId = target.dataset.profileId;
      if (profileId) {
        void runAction("profile", { type: "selectProfile", profileId });
      }
      break;
    }
    case "copyTerminal":
      triggerCopyTerminal();
      break;
    case "toggleShellMenu":
      event.stopPropagation();
      clearShellHoverTimers();
      setShellMenuOpen(!shellMenuOpen);
      break;
    case "copyTerminalShell": {
      const shell = target.dataset.shell;
      if (shell) {
        triggerCopyTerminal(shell);
      }
      break;
    }
    case "checkUpdates":
      void runAction(null, { type: "checkUpdates" });
      break;
    case "openNodes":
      void runAction(null, { type: "openMain", route: "/nodes" });
      break;
    case "openMain":
      void runAction(null, { type: "openMain", route: null });
      break;
    case "quit":
      void runAction(null, { type: "quit" });
      break;
  }
});

root.addEventListener("input", (event) => {
  const input = event.target as HTMLInputElement | null;
  if (input?.id === "tray-node-search") {
    nodeQuery = input.value;
    render();
  } else if (input?.id === "tray-group-search") {
    groupQuery = input.value;
    render();
  }
});

window.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    event.preventDefault();
    if (shellMenuOpen) {
      clearShellHoverTimers();
      shellMenuOpen = false;
      render();
      return;
    }
    if (groupMenuOpen) {
      groupMenuOpen = false;
      groupQuery = "";
      render();
      return;
    }
    void invoke("tray_panel_hide");
    return;
  }

  // Block browser reload / history navigation shortcuts inside the popup webview
  if (
    event.key === "F5" ||
    ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "r") ||
    (event.altKey && (event.key === "ArrowLeft" || event.key === "ArrowRight"))
  ) {
    event.preventDefault();
  }
});

async function bootstrap(): Promise<void> {
  tooltip.attach(root);

  const resizeObserver = new ResizeObserver(() => {
    scheduleHeightReport();
  });
  resizeObserver.observe(root);

  await listen<TrayDelayResultEvent>("tray-panel://delay-result", (event) => {
    const { name, delayMs } = event.payload;
    if (!state || !name) return;
    testingNodes.delete(name);
    if (testingGroup !== null) {
      batchCompletedNodes.add(name);
    }
    let changed = false;
    for (const group of state.groups) {
      for (const node of group.nodes) {
        if (node.name === name) {
          node.delayMs = delayMs;
          node.delayTested = true;
          changed = true;
        }
      }
    }
    if (changed) {
      render();
    }
  });

  await listen<TrayPanelState>("tray-panel://state-updated", (event) => {
    state = event.payload;
    render();
  });

  await listen<string>("tray-panel://shown", (event) => {
    const shownMode: ViewMode = event.payload === "card" ? "card" : "panel";
    errorText = null;
    groupMenuOpen = false;
    clearShellHoverTimers();
    shellMenuOpen = false;
    groupQuery = "";
    nodeQuery = "";
    lastReportedMode = null;
    if (state) {
      state = { ...state, viewMode: shownMode };
      if (shownMode === "panel") {
        activeTab = state.coreStatus === "running" && state.groups.length > 0 ? "nodes" : "profiles";
      }
      render();
    }
    scheduleHeightReport(true);
  });

  state = await invoke<TrayPanelState>("get_tray_panel_state");
  render();
}

void bootstrap();
