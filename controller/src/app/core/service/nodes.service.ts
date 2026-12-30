import { Injectable, computed, inject, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { distinctUntilChanged, map } from "rxjs";
import { I18nService } from "../i18n/i18n.service";
import { getLogger } from "../infrastructure/logger.infrastructure";
import { SettingManager } from "../manager/setting.manager";
import { NotificationProvider } from "../provider/notification.provider";
import { Profile, ProfilesService } from "./profiles.service";
import { ProxyMode, ProxySettingsService } from "./proxy-settings.service";
import { SingboxService } from "./singbox.service";

export interface ProxyHistoryItem {
  time: string;
  delay: number;
}

export interface ProxyNodeDto {
  name: string;
  type: string;
  now?: string;
  all: string[];
  history: ProxyHistoryItem[];
  udp: boolean;
}

export interface ProxiesResponseDto {
  proxies: Record<string, ProxyNodeDto>;
  cacheFileEnabled: boolean;
}

export interface ProxyNode {
  name: string;
  type: string;
  /** undefined = untested, 0 = timeout, >0 = latency in ms */
  delay?: number;
  udp: boolean;
  isGroup: boolean;
  resolvedNow?: string;
}

export interface ProxyGroup {
  name: string;
  type: string;
  now: string;
  resolvedNow?: string;
  selectable: boolean;
  nodes: ProxyNode[];
}

export type NodesConnectionState = "stopped" | "connecting" | "ready" | "error";

type SavedNodeSelections = Record<string, Record<string, string>>;

const SAVED_SELECTIONS_KEY = "profile.selectedNodes";
const STARTUP_RETRY_DELAYS_MS = [250, 400, 600, 900, 1200];

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function getLatestDelay(item: ProxyNodeDto | undefined): number | undefined {
  if (!item?.history || item.history.length === 0) return undefined;
  const last = item.history[item.history.length - 1];
  return typeof last?.delay === "number" ? last.delay : undefined;
}

function resolveLeafNode(
  proxies: Record<string, ProxyNodeDto>,
  startName: string | undefined
): string | undefined {
  if (!startName) return undefined;
  const visited = new Set<string>();
  let current = startName;
  while (current && !visited.has(current)) {
    visited.add(current);
    const entry = proxies[current];
    if (!entry || !entry.all || entry.all.length === 0 || !entry.now) {
      return current;
    }
    current = entry.now;
  }
  return current;
}

export function buildProxyGroups(
  proxies: Record<string, ProxyNodeDto>,
  mode: ProxyMode = "rule"
): ProxyGroup[] {
  const isGroupEntry = (entry: ProxyNodeDto | undefined): entry is ProxyNodeDto =>
    entry !== undefined && Array.isArray(entry.all) && entry.all.length > 0;

  const isHiddenSyntheticGlobal = (name: string, entry: ProxyNodeDto): boolean =>
    name === "GLOBAL" && entry.type.toLowerCase() === "fallback";

  const otherNames: string[] = [];
  const seen = new Set<string>();

  const globalEntry = proxies["GLOBAL"];
  const hasRealGlobal = isGroupEntry(globalEntry) && !isHiddenSyntheticGlobal("GLOBAL", globalEntry);

  if (globalEntry?.all?.length) {
    for (const candidate of globalEntry.all) {
      if (candidate === "GLOBAL") continue;
      const entry = proxies[candidate];
      if (isGroupEntry(entry) && !seen.has(candidate)) {
        seen.add(candidate);
        otherNames.push(candidate);
      }
    }
  }

  for (const [name, entry] of Object.entries(proxies)) {
    if (name === "GLOBAL") continue;
    if (isGroupEntry(entry) && !seen.has(name)) {
      seen.add(name);
      otherNames.push(name);
    }
  }

  const orderedNames: string[] = [];
  if (hasRealGlobal && (mode === "global" || otherNames.length === 0)) {
    orderedNames.push("GLOBAL");
  }
  orderedNames.push(...otherNames);

  return orderedNames.map((groupName) => {
    const groupEntry = proxies[groupName];
    const now = groupEntry.now ?? "";
    const resolvedLeaf = resolveLeafNode(proxies, now);
    const resolvedNow = resolvedLeaf && resolvedLeaf !== now ? resolvedLeaf : undefined;

    const nodes: ProxyNode[] = groupEntry.all.map((childName) => {
      const child = proxies[childName];
      const childIsGroup = isGroupEntry(child);
      const childLeaf = childIsGroup ? resolveLeafNode(proxies, child.now) : undefined;
      return {
        name: childName,
        type: child?.type ?? "Unknown",
        delay: getLatestDelay(child),
        udp: child?.udp ?? false,
        isGroup: childIsGroup,
        resolvedNow: childLeaf
      };
    });

    return {
      name: groupName,
      type: groupEntry.type,
      now,
      resolvedNow,
      selectable: groupEntry.type.toLowerCase() === "selector",
      nodes
    };
  });
}

@Injectable({
  providedIn: "root"
})
export class NodesService {
  private readonly logger = getLogger("NodesService");
  private readonly singboxService = inject(SingboxService);
  private readonly profilesService = inject(ProfilesService);
  private readonly proxySettingsService = inject(ProxySettingsService);
  private readonly settingManager = inject(SettingManager);
  private readonly notificationProvider = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);

  private readonly rawProxiesSignal = signal<Record<string, ProxyNodeDto>>({});

  readonly connectionState = signal<NodesConnectionState>("stopped");
  readonly groups = computed<ProxyGroup[]>(() =>
    buildProxyGroups(this.rawProxiesSignal(), this.proxySettingsService.mode())
  );
  readonly loading = signal(false);
  readonly error = signal<string | null>(null);
  readonly switchingGroup = signal<string | null>(null);
  readonly testingGroups = signal<ReadonlySet<string>>(new Set());
  readonly testingNodes = signal<ReadonlySet<string>>(new Set());
  readonly testingAll = signal(false);

  private cacheFileEnabled = false;
  private effectiveStatus: "running" | "connecting" | "stopped" = "stopped";
  private activeProfile: Profile | undefined;
  private pendingAutoDelayTest = false;
  private loadGeneration = 0;

  constructor() {
    this.profilesService.profileSelectedChanged$.subscribe((profile) => {
      this.activeProfile = profile;
      this.pendingAutoDelayTest = Boolean(profile);
      if (!profile) {
        this.resetState("stopped");
      }
    });

    this.singboxService.singboxStatusChanged$
      .pipe(
        map((status): "running" | "connecting" | "stopped" => {
          if (status === "running") {
            return "running";
          }
          if (status === "starting" || status === "installing") {
            return "connecting";
          }
          return "stopped";
        }),
        distinctUntilChanged()
      )
      .subscribe((status) => {
        this.effectiveStatus = status;
        switch (status) {
          case "running": {
            const autoTestDelays = this.pendingAutoDelayTest;
            this.pendingAutoDelayTest = false;
            void this.refresh({
              retryOnStartup: true,
              restoreSavedSelections: true,
              autoTestDelays
            });
            break;
          }
          case "connecting":
            this.resetState("connecting");
            break;
          default:
            this.resetState("stopped");
            break;
        }
      });
  }

  private resetState(nextState: NodesConnectionState): void {
    this.loadGeneration++;
    this.rawProxiesSignal.set({});
    this.error.set(null);
    this.loading.set(false);
    this.switchingGroup.set(null);
    this.testingGroups.set(new Set());
    this.testingNodes.set(new Set());
    this.testingAll.set(false);
    this.connectionState.set(nextState);
  }

  private isConnectedStatus(): boolean {
    return this.effectiveStatus === "running";
  }

  async refresh(options?: { retryOnStartup?: boolean; restoreSavedSelections?: boolean; autoTestDelays?: boolean }): Promise<void> {
    if (!this.isConnectedStatus()) {
      this.resetState("stopped");
      return;
    }

    const generation = ++this.loadGeneration;
    const retryOnStartup = options?.retryOnStartup ?? false;
    const restoreSavedSelections = options?.restoreSavedSelections ?? false;
    const autoTestDelays = options?.autoTestDelays ?? false;
    const maxAttempts = retryOnStartup ? STARTUP_RETRY_DELAYS_MS.length + 1 : 1;

    this.loading.set(true);
    this.switchingGroup.set(null);
    this.testingGroups.set(new Set());
    this.testingNodes.set(new Set());
    this.testingAll.set(false);
    if (this.connectionState() === "stopped" || this.connectionState() === "connecting") {
      this.connectionState.set("connecting");
    }
    this.error.set(null);

    let lastError = "";
    for (let attempt = 0; attempt < maxAttempts; attempt++) {
      if (generation !== this.loadGeneration || !this.isConnectedStatus()) return;

      if (attempt > 0) {
        await sleep(STARTUP_RETRY_DELAYS_MS[attempt - 1]);
        if (generation !== this.loadGeneration || !this.isConnectedStatus()) return;
      }

      try {
        const response = await invoke<ProxiesResponseDto>("get_proxies");
        if (generation !== this.loadGeneration) return;

        this.rawProxiesSignal.set(response.proxies);
        this.cacheFileEnabled = response.cacheFileEnabled;
        this.connectionState.set("ready");
        this.error.set(null);
        this.loading.set(false);

        if (restoreSavedSelections && !this.cacheFileEnabled) {
          await this.restoreSavedSelections(generation);
        }
        if (autoTestDelays && generation === this.loadGeneration && this.groups().length > 0) {
          void this.testAllDelays({ silent: true });
        }
        return;
      } catch (err: any) {
        lastError = err?.message ?? String(err);
      }
    }

    if (generation !== this.loadGeneration) return;
    this.loading.set(false);
    this.connectionState.set("error");
    this.error.set(lastError);
    this.logger.warn("Failed to fetch proxies from Clash API:", lastError);
  }

  async selectNode(groupName: string, nodeName: string): Promise<void> {
    const group = this.groups().find((g) => g.name === groupName);
    if (!group || !group.selectable || group.now === nodeName) return;
    if (this.switchingGroup() === groupName) return;

    const generation = this.loadGeneration;
    this.switchingGroup.set(groupName);
    try {
      await invoke<void>("select_proxy", {
        group: groupName,
        node: nodeName
      });
      if (generation !== this.loadGeneration) return;

      const currentRaw = this.rawProxiesSignal();
      if (currentRaw[groupName]) {
        this.rawProxiesSignal.set({
          ...currentRaw,
          [groupName]: {
            ...currentRaw[groupName],
            now: nodeName
          }
        });
      }

      this.persistNodeSelection(groupName, nodeName);
    } catch (err: any) {
      if (generation !== this.loadGeneration) return;
      const message = err?.message ?? String(err);
      this.logger.error("Failed to select node:", groupName, nodeName, message);
      await this.notificationProvider.notification(this.i18n.t("nodes.notify.selectFailed"), message);
    } finally {
      if (generation === this.loadGeneration && this.switchingGroup() === groupName) {
        this.switchingGroup.set(null);
      }
    }
  }

  async testNodeDelay(nodeName: string): Promise<void> {
    if (!this.isConnectedStatus() || this.testingNodes().has(nodeName)) return;

    const generation = this.loadGeneration;
    this.setTestingNode(nodeName, true);
    try {
      const delay = await invoke<number | null>("test_proxy_delay", {
        name: nodeName,
        url: null,
        timeoutMs: null
      });
      if (generation !== this.loadGeneration) return;

      this.updateNodeDelay(nodeName, delay ?? 0);
    } catch (err: any) {
      if (generation !== this.loadGeneration) return;
      this.updateNodeDelay(nodeName, 0);
      this.logger.warn("Test node delay failed:", nodeName, err?.message ?? String(err));
    } finally {
      if (generation === this.loadGeneration) {
        this.setTestingNode(nodeName, false);
      }
    }
  }

  async testGroupDelay(groupName: string, options?: { silent?: boolean }): Promise<void> {
    if (!this.isConnectedStatus() || this.testingGroups().has(groupName)) return;
    const targetGroup = this.groups().find((g) => g.name === groupName);
    if (!targetGroup) return;

    const generation = this.loadGeneration;
    this.setTestingGroup(groupName, true);
    try {
      const delays = await invoke<Record<string, number>>("test_group_delay", {
        group: groupName,
        url: null,
        timeoutMs: null
      });
      if (generation !== this.loadGeneration) return;

      for (const node of targetGroup.nodes) {
        const measured = delays[node.name];
        this.updateNodeDelay(node.name, typeof measured === "number" && measured > 0 ? measured : 0);
      }

      // Refresh silently so URLTest groups reflect any updated `now` selection.
      try {
        const fresh = await invoke<ProxiesResponseDto>("get_proxies");
        if (generation !== this.loadGeneration) return;
        const timedOutInGroup = new Set(
          targetGroup.nodes
            .filter((node) => !(typeof delays[node.name] === "number" && delays[node.name] > 0))
            .map((node) => node.name)
        );
        const prevRaw = this.rawProxiesSignal();
        // Preserve freshly measured timeout (0) for nodes whose history didn't record a timeout
        for (const [name, freshEntry] of Object.entries(fresh.proxies)) {
          const freshDelay = getLatestDelay(freshEntry);
          const prevDelay = getLatestDelay(prevRaw[name]);
          if (timedOutInGroup.has(name) || (freshDelay === undefined && prevDelay === 0)) {
            freshEntry.history = [...(freshEntry.history ?? []), { time: new Date().toISOString(), delay: 0 }];
          }
        }
        this.rawProxiesSignal.set(fresh.proxies);
      } catch {
        // Keep the already-updated delay map if silent refresh fails.
      }
    } catch (err: any) {
      if (generation !== this.loadGeneration) return;
      const message = err?.message ?? String(err);
      this.logger.warn("Test group delay failed:", groupName, message);
      if (!options?.silent) {
        await this.notificationProvider.notification(this.i18n.t("nodes.notify.delayFailed"), message);
      }
    } finally {
      if (generation === this.loadGeneration) {
        this.setTestingGroup(groupName, false);
      }
    }
  }

  async testAllDelays(options?: { silent?: boolean }): Promise<void> {
    if (!this.isConnectedStatus() || this.testingAll()) return;
    const currentGroups = this.groups();
    if (currentGroups.length === 0) return;

    const generation = this.loadGeneration;
    this.testingAll.set(true);
    try {
      await Promise.all(currentGroups.map((group) => this.testGroupDelay(group.name, options)));
    } finally {
      if (generation === this.loadGeneration) {
        this.testingAll.set(false);
      }
    }
  }

  private updateNodeDelay(nodeName: string, delay: number): void {
    const current = this.rawProxiesSignal();
    const existing = current[nodeName];
    if (!existing) return;
    this.rawProxiesSignal.set({
      ...current,
      [nodeName]: {
        ...existing,
        history: [...(existing.history ?? []), { time: new Date().toISOString(), delay }]
      }
    });
  }

  private setTestingGroup(groupName: string, testing: boolean): void {
    const next = new Set(this.testingGroups());
    if (testing) {
      next.add(groupName);
    } else {
      next.delete(groupName);
    }
    this.testingGroups.set(next);
  }

  private setTestingNode(nodeName: string, testing: boolean): void {
    const next = new Set(this.testingNodes());
    if (testing) {
      next.add(nodeName);
    } else {
      next.delete(nodeName);
    }
    this.testingNodes.set(next);
  }

  private persistNodeSelection(groupName: string, nodeName: string): void {
    if (this.cacheFileEnabled) return;
    const profile = this.activeProfile ?? this.profilesService.selectedProfile;
    if (!profile) return;

    const allSaved = { ...(this.settingManager.get<SavedNodeSelections>(SAVED_SELECTIONS_KEY, {}) ?? {}) };
    allSaved[profile.id] = {
      ...(allSaved[profile.id] ?? {}),
      [groupName]: nodeName
    };
    this.settingManager.set(SAVED_SELECTIONS_KEY, allSaved);
  }

  private async restoreSavedSelections(generation: number): Promise<void> {
    const profile = this.activeProfile ?? this.profilesService.selectedProfile;
    if (!profile) return;

    const allSaved = this.settingManager.get<SavedNodeSelections>(SAVED_SELECTIONS_KEY, {});
    const savedForProfile = allSaved?.[profile.id];
    if (!savedForProfile) return;

    const nextRaw = { ...this.rawProxiesSignal() };
    let changed = false;
    for (const [groupName, savedNode] of Object.entries(savedForProfile)) {
      if (generation !== this.loadGeneration) return;
      const entry = nextRaw[groupName];
      if (!entry || entry.type.toLowerCase() !== "selector") continue;
      if (!entry.all?.includes(savedNode) || entry.now === savedNode) continue;

      try {
        await invoke<void>("select_proxy", {
          group: groupName,
          node: savedNode
        });
        nextRaw[groupName] = {
          ...entry,
          now: savedNode
        };
        changed = true;
      } catch (err: any) {
        this.logger.warn("Failed to restore saved node selection:", groupName, savedNode, err?.message ?? String(err));
      }
    }

    if (changed && generation === this.loadGeneration) {
      this.rawProxiesSignal.set(nextRaw);
    }
  }
}
