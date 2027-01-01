import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { formatError, isPrivilegeRequiredError, typedInvoke } from "../shared/src/lib/ipc/ipc-commands";
import { getTrayStrings } from "./i18n";
import { applyThemeAndLocale } from "./format";
import { renderHoverCard } from "./render-card";
import { patchNodeDelayBadge, renderFullPanel } from "./render-panel";
import { clearShellHoverTimers, store } from "./state";
import { AetherTooltipController } from "./tooltip";
import type { ActiveTab, TrayDelayResultEvent, TrayPanelState, ViewMode } from "./types";

const root = document.getElementById("app") as HTMLElement;
const tooltip = new AetherTooltipController();

// Disable WebView native context menu (Back / Reload / Inspect) to match controller
document.addEventListener("contextmenu", (event) => {
  event.preventDefault();
});

function scheduleHeightReport(force = false): void {
  if (store.resizeRaf) {
    cancelAnimationFrame(store.resizeRaf);
  }
  store.resizeRaf = requestAnimationFrame(() => {
    store.resizeRaf = 0;
    const height = Math.ceil(root.getBoundingClientRect().height);
    const mode: ViewMode = store.state?.viewMode === "card" ? "card" : "panel";
    if (height <= 0) return;
    if (!force && mode === store.lastReportedMode && Math.abs(height - store.lastReportedHeight) < 1) {
      return;
    }
    store.lastReportedHeight = height;
    store.lastReportedMode = mode;
    void typedInvoke("tray_panel_resize", { height, mode });
  });
}

function render(): void {
  if (!store.state) return;
  const s = store.state;
  applyThemeAndLocale(s);
  tooltip.hide(true);

  const t = getTrayStrings(s.locale);
  if (s.viewMode === "card") {
    renderHoverCard(root, s, t, scheduleHeightReport);
    return;
  }
  renderFullPanel(root, s, t, scheduleHeightReport);
}

async function runAction(
  key: string | null,
  payload: Record<string, unknown>,
  onSuccess?: () => void
): Promise<void> {
  if (key && store.pendingKey !== null) return;
  store.errorText = null;
  if (key) {
    store.pendingKey = key;
    render();
  }
  try {
    await typedInvoke("tray_panel_action", { action: payload });
    onSuccess?.();
  } catch (err: unknown) {
    if (!isPrivilegeRequiredError(err)) {
      store.errorText = formatError(err);
    }
  } finally {
    if (key) {
      store.pendingKey = null;
    }
    try {
      store.state = await invoke<TrayPanelState>("get_tray_panel_state");
    } catch {
      // ignore if window closing
    }
    render();
  }
}

function setShellMenuOpen(next: boolean): void {
  if (store.shellMenuOpen === next) return;
  store.shellMenuOpen = next;
  if (next) {
    tooltip.hide(true);
  }
  render();
}

function triggerCopyTerminal(shell?: string): void {
  clearShellHoverTimers();
  store.shellMenuOpen = false;
  void runAction(
    null,
    shell ? { type: "copyTerminalProxy", shell } : { type: "copyTerminalProxy" },
    () => {
      store.copiedActive = true;
      if (store.copiedTimer !== null) window.clearTimeout(store.copiedTimer);
      store.copiedTimer = window.setTimeout(() => {
        store.copiedActive = false;
        store.copiedTimer = null;
        render();
      }, 1800);
    }
  );
}

async function testGroupDelay(group: string): Promise<void> {
  if (store.testingGroup !== null) return;
  store.errorText = null;
  store.testingGroup = group;
  store.batchCompletedNodes.clear();
  render();
  try {
    await typedInvoke("tray_panel_action", { action: { type: "testGroupDelay", group } });
  } catch (err: unknown) {
    store.errorText = formatError(err);
  } finally {
    store.testingGroup = null;
    store.batchCompletedNodes.clear();
    try {
      store.state = await invoke<TrayPanelState>("get_tray_panel_state");
    } catch {
      // ignore if window closing
    }
    render();
  }
}

async function testSingleNodeDelay(node: string): Promise<void> {
  if (store.testingNodes.has(node)) return;
  store.errorText = null;
  store.testingNodes.add(node);
  render();
  try {
    await typedInvoke("tray_panel_action", { action: { type: "testNodeDelay", node } });
  } catch (err: unknown) {
    store.errorText = formatError(err);
  } finally {
    store.testingNodes.delete(node);
    render();
  }
}

document.addEventListener("pointerdown", (event) => {
  const target = event.target as Element | null;
  if (store.groupMenuOpen && !target?.closest(".group-picker")) {
    store.groupMenuOpen = false;
    store.groupQuery = "";
    render();
  }
  if (store.shellMenuOpen && !target?.closest(".shell-picker")) {
    clearShellHoverTimers();
    store.shellMenuOpen = false;
    render();
  }
});

root.addEventListener("pointerover", (event) => {
  if (event.pointerType === "touch") return;
  const insideShell = (event.target as Element | null)?.closest(".shell-picker");
  if (!insideShell) return;
  if (store.shellHoverCloseTimer !== null) {
    window.clearTimeout(store.shellHoverCloseTimer);
    store.shellHoverCloseTimer = null;
  }
  if (!store.shellMenuOpen && store.shellHoverOpenTimer === null) {
    store.shellHoverOpenTimer = window.setTimeout(() => {
      store.shellHoverOpenTimer = null;
      setShellMenuOpen(true);
    }, 180);
  }
});

root.addEventListener("pointerout", (event) => {
  const leavingShell = (event.target as Element | null)?.closest(".shell-picker");
  if (!leavingShell) return;
  const enteringShell = (event.relatedTarget as Element | null)?.closest(".shell-picker");
  if (enteringShell) return;

  if (store.shellHoverOpenTimer !== null) {
    window.clearTimeout(store.shellHoverOpenTimer);
    store.shellHoverOpenTimer = null;
  }
  if (store.shellMenuOpen && store.shellHoverCloseTimer === null) {
    store.shellHoverCloseTimer = window.setTimeout(() => {
      store.shellHoverCloseTimer = null;
      setShellMenuOpen(false);
    }, 200);
  }
});

root.addEventListener("click", (event) => {
  const target = (event.target as HTMLElement | null)?.closest<HTMLElement>("[data-action]");
  if (!target || !store.state) return;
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
      void runAction("systemProxy", { type: "setSystemProxy", enabled: !store.state.systemProxy });
      break;
    case "toggleTun":
      void runAction("tun", { type: "setTunEnabled", enabled: !store.state.tunEnabled });
      break;
    case "setMode": {
      const mode = target.dataset.mode;
      if (mode && mode !== store.state.proxyMode) {
        void runAction("mode", { type: "setProxyMode", mode });
      }
      break;
    }
    case "switchTab": {
      const tab = target.dataset.tab as ActiveTab | undefined;
      if (tab && tab !== store.activeTab) {
        store.activeTab = tab;
        store.groupMenuOpen = false;
        store.groupQuery = "";
        store.nodeQuery = "";
        render();
      }
      break;
    }
    case "toggleGroupMenu": {
      store.groupMenuOpen = !store.groupMenuOpen;
      if (!store.groupMenuOpen) {
        store.groupQuery = "";
      }
      render();
      if (store.groupMenuOpen) {
        const groupSearch = document.getElementById("tray-group-search") as HTMLInputElement | null;
        groupSearch?.focus();
      }
      break;
    }
    case "selectGroup": {
      const group = target.dataset.group;
      store.groupMenuOpen = false;
      store.groupQuery = "";
      if (group && group !== store.activeGroupName) {
        store.activeGroupName = group;
        store.nodeQuery = "";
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
      store.sortByLatency = !store.sortByLatency;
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
      setShellMenuOpen(!store.shellMenuOpen);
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
    store.nodeQuery = input.value;
    render();
  } else if (input?.id === "tray-group-search") {
    store.groupQuery = input.value;
    render();
  }
});

window.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    event.preventDefault();
    if (store.shellMenuOpen) {
      clearShellHoverTimers();
      store.shellMenuOpen = false;
      render();
      return;
    }
    if (store.groupMenuOpen) {
      store.groupMenuOpen = false;
      store.groupQuery = "";
      render();
      return;
    }
    void typedInvoke("tray_panel_hide");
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
    if (!store.state || !name) return;
    store.testingNodes.delete(name);
    if (store.testingGroup !== null) {
      store.batchCompletedNodes.add(name);
    }
    let changed = false;
    let updatedNode = null;
    for (const group of store.state.groups) {
      for (const node of group.nodes) {
        if (node.name === name) {
          node.delayMs = delayMs;
          node.delayTested = true;
          changed = true;
          if (group.name === store.activeGroupName) {
            updatedNode = node;
          }
        }
      }
    }
    if (changed) {
      const t = getTrayStrings(store.state.locale);
      if (!updatedNode || !patchNodeDelayBadge(root, updatedNode, t, false)) {
        render();
      }
    }
  });

  await listen<TrayPanelState>("tray-panel://state-updated", (event) => {
    store.state = event.payload;
    render();
  });

  await listen<string>("tray-panel://shown", (event) => {
    const shownMode: ViewMode = event.payload === "card" ? "card" : "panel";
    store.errorText = null;
    store.groupMenuOpen = false;
    clearShellHoverTimers();
    store.shellMenuOpen = false;
    store.groupQuery = "";
    store.nodeQuery = "";
    store.lastReportedMode = null;
    if (store.state) {
      store.state = { ...store.state, viewMode: shownMode };
      if (shownMode === "panel") {
        store.activeTab =
          store.state.coreStatus === "running" && store.state.groups.length > 0
            ? "nodes"
            : "profiles";
      }
      render();
    }
    scheduleHeightReport(true);
  });

  store.state = await invoke<TrayPanelState>("get_tray_panel_state");
  render();
}

void bootstrap();
