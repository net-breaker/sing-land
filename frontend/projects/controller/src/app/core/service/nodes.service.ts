import { Injectable, OnDestroy, computed, inject, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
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

export type OutboundCategory = "proxy" | "group" | "builtin";

export interface ProfileOutboundDto {
  index: number;
  tag: string;
  outboundType: string;
  category: OutboundCategory;
  server: string;
  serverPort?: number | null;
  detour: string;
  tlsEnabled: boolean;
  transportType: string;
  members: string[];
  defaultMember: string;
  url: string;
  interval: string;
  rawJson: Record<string, unknown>;
}

export interface ProfileOutboundsResultDto {
  outbounds: ProfileOutboundDto[];
  endpoints: string[];
}

type SavedNodeSelections = Record<string, Record<string, string>>;

interface NodeDelayResultEvent {
  testId?: string | null;
  name: string;
  delay?: number | null;
}

const SAVED_SELECTIONS_KEY = "profile.selectedNodes";
const STARTUP_RETRY_DELAYS_MS = [250, 400, 600, 900, 1200];
const NON_TESTABLE_PROXY_TYPES = new Set(["reject", "block", "dns", "compatible", "pass"]);

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function isNonTestableProxyType(type: string | undefined): boolean {
  return NON_TESTABLE_PROXY_TYPES.has((type ?? "").trim().toLowerCase());
}

function collectUniqueLeafNodes(
  proxies: Record<string, ProxyNodeDto>,
  rootNames: readonly string[]
): string[] {
  const visitedGroups = new Set<string>();
  const seenLeaves = new Set<string>();
  const leaves: string[] = [];

  const walk = (name: string): void => {
    const entry = proxies[name];
    if (!entry) return;
    if (Array.isArray(entry.all) && entry.all.length > 0) {
      if (visitedGroups.has(name)) return;
      visitedGroups.add(name);
      for (const child of entry.all) {
        walk(child);
      }
      return;
    }
    if (!isNonTestableProxyType(entry.type) && !seenLeaves.has(name)) {
      seenLeaves.add(name);
      leaves.push(name);
    }
  };

  for (const root of rootNames) {
    walk(root);
  }
  return leaves;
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
export class NodesService implements OnDestroy {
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

  // Active profile outbound configuration state (available even when sing-box is stopped)
  readonly selectedProfile = signal<Profile | undefined>(undefined);
  readonly profileOutbounds = signal<ProfileOutboundDto[]>([]);
  readonly profileEndpoints = signal<string[]>([]);
  readonly profileOutboundsLoading = signal(false);
  readonly profileOutboundsError = signal<string | null>(null);
  readonly savingOutbound = signal(false);
  readonly savedOutboundFeedback = signal(false);
  readonly profileOutboundsByTag = computed<ReadonlyMap<string, ProfileOutboundDto>>(() => {
    const map = new Map<string, ProfileOutboundDto>();
    for (const item of this.profileOutbounds()) {
      if (item.tag) {
        map.set(item.tag, item);
      }
    }
    return map;
  });

  private cacheFileEnabled = false;
  private effectiveStatus: "running" | "connecting" | "stopped" = "stopped";
  private activeProfile: Profile | undefined;
  private pendingAutoDelayTest = false;
  private loadGeneration = 0;
  private profileLoadSeq = 0;
  private savedFeedbackTimer?: ReturnType<typeof setTimeout>;
  private batchTestSeq = 0;
  private readonly activeBatchTests = new Map<string, { generation: number; pending: Set<string> }>();
  private readonly nodeTestRefCounts = new Map<string, number>();

  constructor() {
    this.initDelayResultListener();

    this.profilesService.profileSelectedChanged$.subscribe((profile) => {
      this.activeProfile = profile;
      this.selectedProfile.set(profile);
      this.pendingAutoDelayTest = Boolean(profile);
      if (!profile) {
        this.resetState("stopped");
        this.profileOutbounds.set([]);
        this.profileEndpoints.set([]);
        this.profileOutboundsError.set(null);
      } else {
        void this.loadProfileOutbounds(profile.path);
      }
    });

    this.profilesService.profileHotReloaded$.subscribe((profile) => {
      if (this.activeProfile && profile.id === this.activeProfile.id) {
        this.selectedProfile.set(profile);
        void this.loadProfileOutbounds(profile.path);
      }
    });

    this.singboxService.singboxStatusChanged$
      .pipe(
        map((status): "running" | "connecting" | "stopped" => {
          if (status === "running") {
            return "running";
          }
          if (status === "starting" || status === "installing" || status === "restarting") {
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

  private destroyed = false;
  private unlistenDelayResult?: UnlistenFn;

  ngOnDestroy(): void {
    this.destroyed = true;
    this.unlistenDelayResult?.();
    this.unlistenDelayResult = undefined;
    if (this.savedFeedbackTimer) {
      clearTimeout(this.savedFeedbackTimer);
      this.savedFeedbackTimer = undefined;
    }
  }

  async loadProfileOutbounds(profilePath?: string): Promise<void> {
    const targetPath = profilePath ?? this.selectedProfile()?.path ?? this.profilesService.selectedProfile?.path;
    if (!targetPath) {
      this.profileOutbounds.set([]);
      this.profileEndpoints.set([]);
      this.profileOutboundsError.set(null);
      this.profileOutboundsLoading.set(false);
      return;
    }

    const seq = ++this.profileLoadSeq;
    this.profileOutboundsLoading.set(true);
    this.profileOutboundsError.set(null);

    try {
      const res = await invoke<ProfileOutboundsResultDto>("get_profile_outbounds", {
        profilePath: targetPath
      });
      if (seq !== this.profileLoadSeq) return;
      this.profileOutbounds.set(res.outbounds ?? []);
      this.profileEndpoints.set(res.endpoints ?? []);
      this.profileOutboundsError.set(null);
    } catch (err: any) {
      if (seq !== this.profileLoadSeq) return;
      const message = err?.message ?? String(err);
      this.profileOutboundsError.set(message);
      this.logger.warn("Failed to load profile outbounds:", message);
    } finally {
      if (seq === this.profileLoadSeq) {
        this.profileOutboundsLoading.set(false);
      }
    }
  }

  async saveProfileOutbound(
    originalTag: string | null,
    outbound: Record<string, unknown>,
    joinGroups?: string[]
  ): Promise<{ ok: boolean; error?: string }> {
    const profile = this.selectedProfile() ?? this.profilesService.selectedProfile;
    if (!profile) {
      return { ok: false, error: this.i18n.t("nodes.config.noProfileTitle") };
    }

    this.savingOutbound.set(true);
    try {
      const res = await invoke<ProfileOutboundsResultDto>("upsert_profile_outbound", {
        profilePath: profile.path,
        originalTag,
        outbound,
        joinGroups: joinGroups ?? null
      });
      this.profileOutbounds.set(res.outbounds ?? []);
      this.profileEndpoints.set(res.endpoints ?? []);
      this.profileOutboundsError.set(null);
      this.flashSavedFeedback();
      return { ok: true };
    } catch (err: any) {
      const message = err?.message ?? String(err);
      this.logger.error("Failed to save profile outbound:", message);
      return { ok: false, error: message };
    } finally {
      this.savingOutbound.set(false);
    }
  }

  async deleteProfileOutbound(tag: string): Promise<{ ok: boolean; error?: string }> {
    const profile = this.selectedProfile() ?? this.profilesService.selectedProfile;
    if (!profile) {
      return { ok: false, error: this.i18n.t("nodes.config.noProfileTitle") };
    }

    this.savingOutbound.set(true);
    try {
      const res = await invoke<ProfileOutboundsResultDto>("delete_profile_outbound", {
        profilePath: profile.path,
        tag
      });
      this.profileOutbounds.set(res.outbounds ?? []);
      this.profileEndpoints.set(res.endpoints ?? []);
      this.profileOutboundsError.set(null);
      this.flashSavedFeedback();
      return { ok: true };
    } catch (err: any) {
      const message = err?.message ?? String(err);
      this.logger.error("Failed to delete profile outbound:", tag, message);
      await this.notificationProvider.notification(this.i18n.t("nodes.notify.deleteFailed"), message);
      return { ok: false, error: message };
    } finally {
      this.savingOutbound.set(false);
    }
  }

  async openProfileInEditor(focusTag?: string): Promise<void> {
    const profile = this.selectedProfile() ?? this.profilesService.selectedProfile;
    if (!profile) return;
    try {
      await invoke<void>("open_editor", {
        filePath: profile.path,
        focus: focusTag ? { section: "outbounds", tag: focusTag } : null
      });
    } catch (err: any) {
      const msg = err?.message ?? String(err);
      await this.notificationProvider.notification(this.i18n.t("profiles.notify.openEditorFailed"), msg);
    }
  }

  private flashSavedFeedback(): void {
    this.savedOutboundFeedback.set(true);
    if (this.savedFeedbackTimer) {
      clearTimeout(this.savedFeedbackTimer);
    }
    this.savedFeedbackTimer = setTimeout(() => {
      this.savedFeedbackTimer = undefined;
      this.savedOutboundFeedback.set(false);
    }, 2200);
  }

  private initDelayResultListener(): void {
    try {
      void listen<NodeDelayResultEvent>("nodes://delay-result", (event) => {
        const payload = event.payload;
        if (!payload?.name || !payload.testId || !this.isConnectedStatus()) return;
        const batch = this.activeBatchTests.get(payload.testId);
        if (!batch || batch.generation !== this.loadGeneration) return;

        if (batch.pending.delete(payload.name)) {
          this.releaseTestingNodes([payload.name]);
        }
        this.updateNodeDelay(payload.name, typeof payload.delay === "number" && payload.delay > 0 ? payload.delay : 0);
      })
        .then((unlisten) => {
          if (this.destroyed) {
            unlisten();
            return;
          }
          this.unlistenDelayResult = unlisten;
        })
        .catch(() => {
          // Ignore outside Tauri runtime
        });
    } catch {
      // Ignore outside Tauri runtime
    }
  }

  private resetState(nextState: NodesConnectionState): void {
    this.loadGeneration++;
    this.activeBatchTests.clear();
    this.nodeTestRefCounts.clear();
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
    this.activeBatchTests.clear();
    this.nodeTestRefCounts.clear();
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

        // Preserve client-measured delays on manual refresh within the same running session
        // when sing-box's internal history has no entry (direct SOCKS5 HTTP probes bypass Clash API history).
        if (!retryOnStartup) {
          const prevRaw = this.rawProxiesSignal();
          const nowIso = new Date().toISOString();
          for (const [name, freshEntry] of Object.entries(response.proxies)) {
            const freshDelay = getLatestDelay(freshEntry);
            const prevDelay = getLatestDelay(prevRaw[name]);
            if (freshDelay === undefined && prevDelay !== undefined) {
              freshEntry.history = [...(freshEntry.history ?? []), { time: nowIso, delay: prevDelay }];
            }
          }
        }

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
    this.acquireTestingNodes([nodeName]);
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
        this.releaseTestingNodes([nodeName]);
      }
    }
  }

  async testGroupDelay(groupName: string, options?: { silent?: boolean }): Promise<void> {
    if (!this.isConnectedStatus() || this.testingAll() || this.testingGroups().has(groupName)) return;
    const targetGroup = this.groups().find((g) => g.name === groupName);
    if (!targetGroup) return;

    const leafNodes = collectUniqueLeafNodes(this.rawProxiesSignal(), [groupName]);
    if (leafNodes.length === 0) return;

    const generation = this.loadGeneration;
    this.setTestingGroup(groupName, true);
    try {
      await this.runLeafBatchDelayTest(leafNodes, generation, {
        silent: options?.silent,
        label: groupName
      });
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

    const leafNodes = collectUniqueLeafNodes(
      this.rawProxiesSignal(),
      currentGroups.map((group) => group.name)
    );
    if (leafNodes.length === 0) return;

    const generation = this.loadGeneration;
    this.testingAll.set(true);
    try {
      await this.runLeafBatchDelayTest(leafNodes, generation, {
        silent: options?.silent,
        label: "all"
      });
    } finally {
      if (generation === this.loadGeneration) {
        this.testingAll.set(false);
      }
    }
  }

  private async runLeafBatchDelayTest(
    leafNodes: string[],
    generation: number,
    options?: { silent?: boolean; label?: string }
  ): Promise<void> {
    const testId = `${generation}-${++this.batchTestSeq}`;
    const pending = new Set(leafNodes);
    this.activeBatchTests.set(testId, { generation, pending });
    this.acquireTestingNodes(leafNodes);

    try {
      const delays = await invoke<Record<string, number>>("test_nodes_delay", {
        names: leafNodes,
        url: null,
        timeoutMs: null,
        testId
      });
      if (generation !== this.loadGeneration) return;

      for (const nodeName of leafNodes) {
        const measured = delays[nodeName];
        this.updateNodeDelay(nodeName, typeof measured === "number" && measured > 0 ? measured : 0);
      }

      // Refresh silently once so URLTest groups reflect updated `now` selections and group delays.
      try {
        const fresh = await invoke<ProxiesResponseDto>("get_proxies");
        if (generation !== this.loadGeneration) return;
        const testedSet = new Set(leafNodes);
        const prevRaw = this.rawProxiesSignal();
        const nowIso = new Date().toISOString();

        for (const [name, freshEntry] of Object.entries(fresh.proxies)) {
          if (testedSet.has(name)) {
            const measured = delays[name];
            const finalDelay = typeof measured === "number" && measured > 0 ? measured : 0;
            freshEntry.history = [...(freshEntry.history ?? []), { time: nowIso, delay: finalDelay }];
            continue;
          }

          if (Array.isArray(freshEntry.all) && freshEntry.all.length > 0) {
            const leaf = resolveLeafNode(fresh.proxies, freshEntry.now);
            if (leaf && testedSet.has(leaf)) {
              const leafMeasured = delays[leaf];
              const finalDelay = typeof leafMeasured === "number" && leafMeasured > 0 ? leafMeasured : 0;
              freshEntry.history = [...(freshEntry.history ?? []), { time: nowIso, delay: finalDelay }];
            }
            continue;
          }

          const freshDelay = getLatestDelay(freshEntry);
          const prevDelay = getLatestDelay(prevRaw[name]);
          if (freshDelay === undefined && prevDelay !== undefined) {
            freshEntry.history = [...(freshEntry.history ?? []), { time: nowIso, delay: prevDelay }];
          }
        }
        this.rawProxiesSignal.set(fresh.proxies);
      } catch {
        // Keep the already-updated delay map if silent refresh fails.
      }
    } catch (err: any) {
      if (generation !== this.loadGeneration) return;
      const message = err?.message ?? String(err);
      this.logger.warn("Test group delay failed:", options?.label ?? "batch", message);
      if (!options?.silent) {
        await this.notificationProvider.notification(this.i18n.t("nodes.notify.delayFailed"), message);
      }
    } finally {
      const batch = this.activeBatchTests.get(testId);
      this.activeBatchTests.delete(testId);
      if (batch && generation === this.loadGeneration && batch.pending.size > 0) {
        this.releaseTestingNodes([...batch.pending]);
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

  private acquireTestingNodes(names: readonly string[]): void {
    if (names.length === 0) return;
    const next = new Set(this.testingNodes());
    for (const name of names) {
      const count = (this.nodeTestRefCounts.get(name) ?? 0) + 1;
      this.nodeTestRefCounts.set(name, count);
      next.add(name);
    }
    this.testingNodes.set(next);
  }

  private releaseTestingNodes(names: readonly string[]): void {
    if (names.length === 0) return;
    const next = new Set(this.testingNodes());
    for (const name of names) {
      const currentCount = this.nodeTestRefCounts.get(name) ?? 0;
      if (currentCount <= 1) {
        this.nodeTestRefCounts.delete(name);
        next.delete(name);
      } else {
        this.nodeTestRefCounts.set(name, currentCount - 1);
      }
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
