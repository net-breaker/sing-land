import type { ActiveTab, TrayPanelState, ViewMode } from "./types";

export interface PanelUIStore {
  state: TrayPanelState | null;
  activeTab: ActiveTab | null;
  activeGroupName: string | null;
  groupMenuOpen: boolean;
  groupQuery: string;
  nodeQuery: string;
  sortByLatency: boolean;
  testingGroup: string | null;
  testingNodes: Set<string>;
  batchCompletedNodes: Set<string>;
  pendingKey: string | null;
  errorText: string | null;
  copiedTimer: number | null;
  copiedActive: boolean;
  shellMenuOpen: boolean;
  shellHoverOpenTimer: number | null;
  shellHoverCloseTimer: number | null;
  resizeRaf: number;
  lastReportedHeight: number;
  lastReportedMode: ViewMode | null;
}

export const store: PanelUIStore = {
  state: null,
  activeTab: null,
  activeGroupName: null,
  groupMenuOpen: false,
  groupQuery: "",
  nodeQuery: "",
  sortByLatency: false,
  testingGroup: null,
  testingNodes: new Set<string>(),
  batchCompletedNodes: new Set<string>(),
  pendingKey: null,
  errorText: null,
  copiedTimer: null,
  copiedActive: false,
  shellMenuOpen: false,
  shellHoverOpenTimer: null,
  shellHoverCloseTimer: null,
  resizeRaf: 0,
  lastReportedHeight: 0,
  lastReportedMode: null
};

export function ensureSelections(s: TrayPanelState): void {
  const runningWithGroups = s.coreStatus === "running" && s.groups.length > 0;
  if (store.activeTab === null) {
    store.activeTab = runningWithGroups ? "nodes" : "profiles";
  }
  if (s.groups.length === 0) {
    store.activeGroupName = null;
    store.groupMenuOpen = false;
  } else if (!store.activeGroupName || !s.groups.some((g) => g.name === store.activeGroupName)) {
    store.activeGroupName = s.groups[0].name;
  }
}

export function clearShellHoverTimers(): void {
  if (store.shellHoverOpenTimer !== null) {
    window.clearTimeout(store.shellHoverOpenTimer);
    store.shellHoverOpenTimer = null;
  }
  if (store.shellHoverCloseTimer !== null) {
    window.clearTimeout(store.shellHoverCloseTimer);
    store.shellHoverCloseTimer = null;
  }
}
