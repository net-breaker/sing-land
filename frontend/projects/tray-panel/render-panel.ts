import type { TrayStrings } from "./i18n";
import { delayClass, esc, formatTerminalCommandLocal, isCoreBusy, statusLabel } from "./format";
import { ensureSelections, store } from "./state";
import { ICONS, TERMINAL_SHELLS, type TrayGroupItem, type TrayNodeItem, type TrayPanelState } from "./types";

function renderGroupToolbar(s: TrayPanelState, t: TrayStrings, activeGroup: TrayGroupItem): string {
  const triggerTooltip = activeGroup.now
    ? `${activeGroup.name} · ${activeGroup.now}`
    : activeGroup.name;

  const groupControl =
    s.groups.length > 1
      ? `<button
          type="button"
          class="group-select-trigger ${store.groupMenuOpen ? "is-open" : ""}"
          aria-haspopup="listbox"
          aria-expanded="${store.groupMenuOpen}"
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

  const isTestingThisGroup = store.testingGroup === activeGroup.name;
  const sortTooltip = store.sortByLatency ? t.sortDefault : t.sortByLatency;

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
      ${store.testingGroup !== null ? "disabled" : ""}
    >
      ${isTestingThisGroup ? `<span class="mini-spinner" aria-hidden="true"></span>` : ICONS.bolt}
    </button>
    <button
      type="button"
      class="btn btn-icon group-action-btn ${store.sortByLatency ? "is-active" : ""}"
      data-action="toggleSort"
      data-tooltip="${esc(sortTooltip)}"
      data-tooltip-placement="top"
      aria-label="${esc(sortTooltip)}"
      aria-pressed="${store.sortByLatency}"
    >
      ${ICONS.sort}
    </button>
  </div>`;
}

function renderGroupDropdown(s: TrayPanelState, t: TrayStrings, activeGroup: TrayGroupItem): string {
  const groupQueryNorm = store.groupQuery.trim().toLowerCase();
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
              value="${esc(store.groupQuery)}"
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

export function renderNodeDelayBadge(
  node: TrayNodeItem,
  t: TrayStrings,
  isNodeTesting: boolean
): string {
  if (isNodeTesting) {
    return `<button
      type="button"
      class="delay-pill testing"
      disabled
      aria-label="${esc(t.testingDelay)}"
    ><span class="mini-spinner mini-spinner-xs" aria-hidden="true"></span></button>`;
  }
  if (node.delayMs !== null && node.delayMs > 0) {
    return `<button
      type="button"
      class="delay-pill ${delayClass(node.delayMs)}"
      data-action="testNode"
      data-node="${esc(node.name)}"
      data-tooltip="${esc(t.testNodeDelay)}"
      data-tooltip-placement="top"
    >${node.delayMs} ms</button>`;
  }
  if (node.delayTested) {
    return `<button
      type="button"
      class="delay-pill timeout"
      data-action="testNode"
      data-node="${esc(node.name)}"
      data-tooltip="${esc(t.testNodeDelay)}"
      data-tooltip-placement="top"
    >${esc(t.delayTimeout)}</button>`;
  }
  return `<button
    type="button"
    class="delay-pill untested"
    data-action="testNode"
    data-node="${esc(node.name)}"
    data-tooltip="${esc(t.testNodeDelay)}"
    data-tooltip-placement="top"
    aria-label="${esc(t.testNodeDelay)}"
  >${ICONS.boltXs}</button>`;
}

/**
 * Patches a single node's delay badge in place without rebuilding the full panel DOM.
 * Returns true if the badge was patched in place, or false when a full re-render is needed.
 */
export function patchNodeDelayBadge(
  root: HTMLElement,
  node: TrayNodeItem,
  t: TrayStrings,
  isNodeTesting: boolean
): boolean {
  if (
    store.sortByLatency ||
    store.state?.viewMode === "card" ||
    store.activeTab !== "nodes" ||
    store.groupMenuOpen
  ) {
    return false;
  }
  const escaped = typeof CSS !== "undefined" && typeof CSS.escape === "function"
    ? CSS.escape(node.name)
    : node.name.replaceAll("\\", "\\\\").replaceAll('"', '\\"');
  const row = root.querySelector<HTMLElement>(`.list-row[data-node="${escaped}"]`);
  const pill = row?.querySelector<HTMLElement>(".delay-pill");
  if (!pill) {
    return false;
  }
  pill.outerHTML = renderNodeDelayBadge(node, t, isNodeTesting);
  return true;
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
  if (store.groupMenuOpen && s.groups.length > 1) {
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
            value="${esc(store.nodeQuery)}"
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
                store.testingNodes.has(node.name) ||
                (store.testingGroup === activeGroup.name && !store.batchCompletedNodes.has(node.name));
              const delayBadge = renderNodeDelayBadge(node, t, isNodeTesting);
              return `<div
                class="list-row ${selected ? "selected" : ""} ${store.pendingKey === "node" ? "is-disabled" : ""}"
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
          ${store.pendingKey === "profile" ? "disabled" : ""}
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

export function renderFullPanel(
  root: HTMLElement,
  s: TrayPanelState,
  t: TrayStrings,
  scheduleHeightReport: (force?: boolean) => void
): void {
  root.classList.remove("is-hover-card");
  ensureSelections(s);
  const running = s.coreStatus === "running";
  const busy = isCoreBusy(s.coreStatus);
  const selectedProfile = s.profiles.find((p) => p.selected);
  const statusClass = running ? "is-running" : busy ? "is-busy" : "is-stopped";
  const profileLabel = selectedProfile ? selectedProfile.name : t.noProfileSelected;

  const activeGroup = s.groups.find((g) => g.name === store.activeGroupName) ?? null;
  const queryNorm = store.nodeQuery.trim().toLowerCase();
  const filteredNodes = activeGroup
    ? queryNorm
      ? activeGroup.nodes.filter((n) => n.name.toLowerCase().includes(queryNorm))
      : [...activeGroup.nodes]
    : [];
  const visibleNodes = store.sortByLatency
    ? filteredNodes.sort((a, b) => {
        const aVal = a.delayMs !== null && a.delayMs > 0 ? a.delayMs : Number.POSITIVE_INFINITY;
        const bVal = b.delayMs !== null && b.delayMs > 0 ? b.delayMs : Number.POSITIVE_INFINITY;
        if (aVal !== bVal) return aVal - bVal;
        return 0;
      })
    : filteredNodes;

  const prevBrandIcon = root.querySelector<HTMLElement>(".panel-header .brand-icon");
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
    store.activeTab === "nodes"
      ? renderNodesSection(s, t, activeGroup, visibleNodes)
      : renderProfilesSection(s, t);

  root.innerHTML = `
    <header class="panel-header">
      <div class="brand-group">
        <div
          class="brand-icon ${statusClass}"
          data-status="${statusClass}"
          role="img"
          aria-label="${esc(statusLabel(s.coreStatus, t))}"
        >
          <span class="brand-icon-ring" aria-hidden="true"></span>
          <span class="brand-icon-core" aria-hidden="true">
            <img src="./logo.svg" alt="Singland" />
          </span>
          <span class="brand-status-dot" aria-hidden="true"></span>
        </div>
        <div class="brand-meta">
          <div class="brand-title-row">
            <span class="brand-name">Singland</span>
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
          ${!running || busy || store.pendingKey !== null ? "disabled" : ""}
        >${ICONS.restart}</button>
        <button
          type="button"
          class="btn ${running ? "btn-stop" : "btn-accent"}"
          data-action="${running ? "coreStop" : "coreStart"}"
          ${busy || store.pendingKey !== null || (!running && !selectedProfile) ? "disabled" : ""}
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
          ${store.pendingKey === "systemProxy" ? "disabled" : ""}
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
          ${store.pendingKey === "tun" ? "disabled" : ""}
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
              ${store.pendingKey === "mode" ? "disabled" : ""}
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
            class="seg-btn ${store.activeTab === "nodes" ? "active" : ""}"
            role="tab"
            aria-selected="${store.activeTab === "nodes"}"
            data-action="switchTab"
            data-tab="nodes"
          >
            <span>${esc(t.tabNodes)}</span>
            ${s.groups.length > 0 ? `<span class="seg-badge">${s.groups.length}</span>` : ""}
          </button>
          <button
            type="button"
            class="seg-btn ${store.activeTab === "profiles" ? "active" : ""}"
            role="tab"
            aria-selected="${store.activeTab === "profiles"}"
            data-action="switchTab"
            data-tab="profiles"
          >
            <span>${esc(t.tabProfiles)}</span>
            <span class="seg-badge">${s.profiles.length}</span>
          </button>
        </div>
        ${
          store.activeTab === "nodes"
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

    ${store.errorText ? `<div class="error-bar" role="alert">${esc(store.errorText)}</div>` : ""}

    <footer class="panel-footer">
      <div class="footer-group">
        <div class="shell-picker ${store.shellMenuOpen ? "is-open" : ""}">
          ${
            store.shellMenuOpen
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
            class="footer-btn ${store.copiedActive ? "copied" : ""} ${store.shellMenuOpen ? "is-open" : ""}"
            data-action="copyTerminal"
            aria-haspopup="menu"
            aria-expanded="${store.shellMenuOpen}"
          >
            ${store.copiedActive ? ICONS.check : ICONS.terminal}
            <span>${esc(store.copiedActive ? t.copied : s.shellLabel)}</span>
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

  if (prevBrandIcon) {
    const freshIcon = root.querySelector<HTMLElement>(".panel-header .brand-icon");
    if (freshIcon) {
      prevBrandIcon.setAttribute("aria-label", statusLabel(s.coreStatus, t));
      if (prevBrandIcon.dataset.status !== statusClass) {
        prevBrandIcon.classList.remove("is-running", "is-busy", "is-stopped");
        prevBrandIcon.classList.add(statusClass);
        prevBrandIcon.dataset.status = statusClass;
      }
      freshIcon.replaceWith(prevBrandIcon);
    }
  }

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
