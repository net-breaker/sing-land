import { Injectable, OnDestroy, computed, inject, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { distinctUntilChanged, map } from "rxjs";
import {
  QuickRuleOutbounds,
  QuickRulePreset,
  findMatchingSingleValueRuleIndex,
  normalizeDomainHost,
  normalizeIpToCidr,
  resolveQuickRuleOutbounds
} from "../../pages/connections/connection-quick-rule.util";
import { I18nService } from "../i18n/i18n.service";
import { formatError } from "../utils/error.util";
import { getLogger } from "../infrastructure/logger.infrastructure";
import { SingboxStatus } from "../infrastructure/singbox.infrastructure";
import { NotificationProvider } from "../provider/notification.provider";
import { Profile, ProfilesService } from "./profiles.service";
import { SingboxService } from "./singbox.service";

export interface ClashRuleDto {
  type: string;
  payload: string;
  proxy: string;
}

export type RuleBadgeTone = "good" | "bad" | "warn" | "info" | "muted";

export interface ActiveRuleItem {
  id: string;
  index: number;
  isFinal: boolean;
  rawType: string;
  matcher: string;
  payload: string;
  rawProxy: string;
  action: string;
  target: string;
  tone: RuleBadgeTone;
}

export const CUSTOM_RULE_TYPES = [
  "domain_suffix",
  "domain",
  "domain_keyword",
  "domain_regex",
  "ip_cidr",
  "source_ip_cidr",
  "port",
  "process_name",
  "process_path",
  "rule_set"
] as const;

export type CustomRuleType = (typeof CUSTOM_RULE_TYPES)[number];

export const CUSTOM_RULE_ACTIONS = ["route", "reject"] as const;
export type CustomRuleAction = (typeof CUSTOM_RULE_ACTIONS)[number];

export interface CustomRule {
  id: string;
  enabled: boolean;
  ruleType: CustomRuleType;
  value: string;
  action: CustomRuleAction;
  outbound: string;
  invert: boolean;
  remark: string;
}

export interface RuleSetInfoDto {
  tag: string;
  ruleSetType: string;
  format: string;
  url: string;
  path: string;
  downloadDetour: string;
  updateInterval: string;
  rulesCount: number;
  builtinGeoip: boolean;
  builtinGeosite: boolean;
}

export interface OutboundSummaryDto {
  tag: string;
  outboundType: string;
}

export interface ProfileRulesOverviewDto {
  finalOutbound: string;
  ruleSets: RuleSetInfoDto[];
  outbounds: OutboundSummaryDto[];
  profileRulesCount: number;
}

export interface QuickCustomRuleRequest {
  ruleType: CustomRuleType;
  value: string;
  preset: QuickRulePreset;
  outbound?: string;
  remark?: string;
}

export interface QuickCustomRuleResult {
  ok: boolean;
  updated: boolean;
  rule: CustomRule | null;
}

export type RulesViewState = "stopped" | "connecting" | "ready" | "error";

const STARTUP_RETRY_DELAYS_MS = [250, 400, 600, 900, 1200];

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function mapSingboxStatus(status: SingboxStatus): "running" | "connecting" | "stopped" {
  if (status === "running") {
    return "running";
  }
  if (status === "starting" || status === "installing" || status === "restarting") {
    return "connecting";
  }
  return "stopped";
}

export function classifyTargetTone(action: string, target: string): RuleBadgeTone {
  const act = action.trim().toLowerCase();
  const tgt = target.trim().toLowerCase();
  if (act === "reject" || act.startsWith("reject(") || tgt === "reject" || tgt === "block") {
    return "bad";
  }
  if (tgt === "direct") {
    return "good";
  }
  if (act === "sniff" || act === "hijack-dns" || act === "resolve") {
    return "warn";
  }
  if (act === "route" && tgt) {
    return "info";
  }
  return "muted";
}

function parseRuleTarget(rawProxy: string): { action: string; target: string } {
  const trimmed = rawProxy.trim();
  const routeMatch = /^route\((.*)\)$/i.exec(trimmed);
  if (routeMatch) {
    const inner = routeMatch[1].trim();
    return { action: "route", target: inner || trimmed };
  }
  if (/^reject(?:\(.*\))?$/i.test(trimmed)) {
    return { action: "reject", target: trimmed };
  }
  if (/^(sniff|hijack-dns|resolve)(?:\(.*\))?$/i.test(trimmed)) {
    const base = trimmed.split("(")[0].toLowerCase();
    return { action: base, target: trimmed };
  }
  return { action: "route", target: trimmed };
}

function extractPrimaryMatcher(rawType: string, payload: string, action: string): string {
  const normalizedType = rawType.trim().toLowerCase();
  if (normalizedType === "logical") {
    return "logical";
  }
  const trimmedPayload = payload.trim();
  if (!trimmedPayload) {
    return action || normalizedType || "default";
  }
  const match = /^!?([a-z][a-z0-9_]*)=/i.exec(trimmedPayload);
  if (match) {
    return match[1].toLowerCase();
  }
  return normalizedType || "default";
}

export function buildActiveRuleItem(dto: ClashRuleDto, index: number): ActiveRuleItem {
  const rawType = (dto.type ?? "").trim() || "default";
  const payload = (dto.payload ?? "").trim();
  const rawProxy = (dto.proxy ?? "").trim();
  const { action, target } = parseRuleTarget(rawProxy);
  const matcher = extractPrimaryMatcher(rawType, payload, action);
  const tone = classifyTargetTone(action, target);

  return {
    id: `rule-${index}`,
    index,
    isFinal: false,
    rawType,
    matcher,
    payload,
    rawProxy,
    action,
    target: target || "--",
    tone
  };
}

function buildFinalRuleItem(finalOutbound: string): ActiveRuleItem {
  const target = finalOutbound.trim();
  return {
    id: "rule-final",
    index: 0,
    isFinal: true,
    rawType: "final",
    matcher: "final",
    payload: "",
    rawProxy: `route(${target})`,
    action: "route",
    target,
    tone: classifyTargetTone("route", target)
  };
}

@Injectable({
  providedIn: "root"
})
export class RulesService implements OnDestroy {
  private readonly logger = getLogger("RulesService");
  private readonly singboxService = inject(SingboxService);
  private readonly profilesService = inject(ProfilesService);
  private readonly notificationProvider = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);

  private readonly rawActiveRules = signal<ActiveRuleItem[]>([]);

  readonly connectionState = signal<RulesViewState>("stopped");
  readonly loading = signal(false);
  readonly error = signal<string | null>(null);

  readonly customRules = signal<CustomRule[]>([]);
  readonly savingCustomRules = signal(false);
  readonly savedFeedback = signal(false);

  readonly profileOverview = signal<ProfileRulesOverviewDto | null>(null);
  readonly profileOverviewLoading = signal(false);
  readonly profileOverviewError = signal<string | null>(null);
  readonly hasSelectedProfile = signal(false);

  readonly activeRules = computed<ActiveRuleItem[]>(() => {
    const base = this.rawActiveRules();
    const finalOutbound = this.profileOverview()?.finalOutbound?.trim();
    if (!finalOutbound || this.connectionState() !== "ready") {
      return base;
    }
    return [...base, buildFinalRuleItem(finalOutbound)];
  });

  readonly enabledCustomRulesCount = computed<number>(
    () => this.customRules().filter((r) => r.enabled).length
  );

  readonly availableOutbounds = computed<OutboundSummaryDto[]>(
    () => this.profileOverview()?.outbounds ?? []
  );

  readonly ruleSets = computed<RuleSetInfoDto[]>(() => this.profileOverview()?.ruleSets ?? []);

  readonly availableOutboundTagsLower = computed<ReadonlySet<string>>(() => {
    const set = new Set<string>();
    const outbounds = this.availableOutbounds();
    for (const ob of outbounds) {
      set.add(ob.tag.toLowerCase());
      if (ob.outboundType === "direct") {
        set.add("direct");
      }
    }
    // ProxySettings always ensures a direct outbound at runtime.
    set.add("direct");
    return set;
  });

  readonly availableRuleSetTags = computed<ReadonlySet<string>>(
    () => new Set(this.ruleSets().map((rs) => rs.tag))
  );

  readonly quickRuleOutbounds = computed<QuickRuleOutbounds>(() =>
    resolveQuickRuleOutbounds(this.profileOverview())
  );

  private effectiveStatus: "running" | "connecting" | "stopped" = "stopped";
  private activeProfile: Profile | undefined;
  private rulesLoadGeneration = 0;
  private overviewLoadGeneration = 0;
  private savedFeedbackTimer: ReturnType<typeof setTimeout> | null = null;
  private destroyed = false;
  private unlistenCustomChanged?: UnlistenFn;

  constructor() {
    void this.loadCustomRules();
    void this.listenCustomRulesChanged();

    this.profilesService.profileSelectedChanged$.subscribe((profile) => {
      this.activeProfile = profile;
      this.hasSelectedProfile.set(Boolean(profile));
      void this.loadProfileOverview(profile);
    });

    this.profilesService.profileHotReloaded$.subscribe((profile) => {
      if (this.activeProfile?.id === profile.id) {
        void this.loadProfileOverview(profile);
      }
    });

    this.singboxService.singboxStatusChanged$
      .pipe(map(mapSingboxStatus), distinctUntilChanged())
      .subscribe((status) => {
        this.effectiveStatus = status;
        switch (status) {
          case "running":
            void this.refreshActiveRules({ retryOnStartup: true });
            break;
          case "connecting":
            this.resetActiveRules("connecting");
            break;
          default:
            this.resetActiveRules("stopped");
            break;
        }
      });
  }

  ngOnDestroy(): void {
    this.destroyed = true;
    if (this.savedFeedbackTimer) {
      clearTimeout(this.savedFeedbackTimer);
      this.savedFeedbackTimer = null;
    }
    this.unlistenCustomChanged?.();
    this.unlistenCustomChanged = undefined;
  }

  private async listenCustomRulesChanged(): Promise<void> {
    try {
      const unlisten = await listen<CustomRule[]>("rules://custom-changed", (event) => {
        if (Array.isArray(event.payload)) {
          this.customRules.set(event.payload);
        }
      });
      if (this.destroyed) {
        unlisten();
        return;
      }
      this.unlistenCustomChanged = unlisten;
    } catch (err: unknown) {
      this.logger.warn("Failed to listen for rules://custom-changed:", formatError(err));
    }
  }

  private resetActiveRules(nextState: RulesViewState): void {
    this.rulesLoadGeneration++;
    this.rawActiveRules.set([]);
    this.loading.set(false);
    this.error.set(null);
    this.connectionState.set(nextState);
  }

  async loadCustomRules(): Promise<void> {
    try {
      const rules = await invoke<CustomRule[]>("get_custom_rules");
      this.customRules.set(Array.isArray(rules) ? rules : []);
    } catch (err: unknown) {
      this.logger.warn("Failed to load custom rules:", formatError(err));
    }
  }

  async loadProfileOverview(profile?: Profile): Promise<void> {
    const target = profile ?? this.activeProfile ?? this.profilesService.selectedProfile;
    const generation = ++this.overviewLoadGeneration;

    if (!target) {
      this.profileOverview.set(null);
      this.profileOverviewError.set(null);
      this.profileOverviewLoading.set(false);
      return;
    }

    this.profileOverviewLoading.set(true);
    this.profileOverviewError.set(null);

    try {
      const overview = await invoke<ProfileRulesOverviewDto>("get_profile_rules_overview", {
        profilePath: target.path
      });
      if (generation !== this.overviewLoadGeneration) return;
      this.profileOverview.set(overview);
      this.profileOverviewError.set(null);
    } catch (err: unknown) {
      if (generation !== this.overviewLoadGeneration) return;
      const message = formatError(err);
      this.profileOverview.set(null);
      this.profileOverviewError.set(message);
      this.logger.warn("Failed to inspect active profile rules:", message);
    } finally {
      if (generation === this.overviewLoadGeneration) {
        this.profileOverviewLoading.set(false);
      }
    }
  }

  async refreshActiveRules(options?: { retryOnStartup?: boolean }): Promise<void> {
    if (this.effectiveStatus !== "running") {
      this.resetActiveRules(this.effectiveStatus === "connecting" ? "connecting" : "stopped");
      return;
    }

    const generation = ++this.rulesLoadGeneration;
    const retryOnStartup = options?.retryOnStartup ?? false;
    const maxAttempts = retryOnStartup ? STARTUP_RETRY_DELAYS_MS.length + 1 : 1;

    this.loading.set(true);
    if (this.connectionState() === "stopped" || this.connectionState() === "connecting") {
      this.connectionState.set("connecting");
    }
    this.error.set(null);

    let lastError = "";
    for (let attempt = 0; attempt < maxAttempts; attempt++) {
      if (generation !== this.rulesLoadGeneration || this.effectiveStatus !== "running") return;

      if (attempt > 0) {
        await sleep(STARTUP_RETRY_DELAYS_MS[attempt - 1]);
        if (generation !== this.rulesLoadGeneration || this.effectiveStatus !== "running") return;
      }

      try {
        const dtos = await invoke<ClashRuleDto[]>("get_rules");
        if (generation !== this.rulesLoadGeneration) return;

        const parsed = (Array.isArray(dtos) ? dtos : []).map((dto, idx) =>
          buildActiveRuleItem(dto, idx + 1)
        );
        this.rawActiveRules.set(parsed);
        this.connectionState.set("ready");
        this.error.set(null);
        this.loading.set(false);
        return;
      } catch (err: unknown) {
        lastError = formatError(err);
      }
    }

    if (generation !== this.rulesLoadGeneration) return;
    this.loading.set(false);
    this.connectionState.set("error");
    this.error.set(lastError);
    this.logger.warn("Failed to fetch rules from Clash API:", lastError);
  }

  async refreshAll(): Promise<void> {
    await Promise.all([
      this.loadProfileOverview(),
      this.loadCustomRules(),
      this.effectiveStatus === "running" ? this.refreshActiveRules() : Promise.resolve()
    ]);
  }

  isCustomRuleTargetMissing(rule: CustomRule): boolean {
    if (!this.hasSelectedProfile() || !this.profileOverview()) {
      return false;
    }
    if (rule.ruleType === "rule_set") {
      const tags = rule.value
        .split(/[,，\n\r]/)
        .map((s) => s.trim())
        .filter(Boolean);
      const available = this.availableRuleSetTags();
      if (tags.some((t) => !available.has(t))) {
        return true;
      }
    }
    if (rule.action === "route") {
      const outboundLower = rule.outbound.trim().toLowerCase();
      if (outboundLower && !this.availableOutboundTagsLower().has(outboundLower)) {
        return true;
      }
    }
    return false;
  }

  async saveCustomRulesList(nextRules: CustomRule[]): Promise<boolean> {
    this.savingCustomRules.set(true);
    try {
      const saved = await invoke<CustomRule[]>("save_custom_rules", { rules: nextRules });
      this.customRules.set(saved);

      if (this.singboxService.currentStatus === "running") {
        try {
          await this.singboxService.reloadActiveProfile();
        } catch (err: unknown) {
          const message = formatError(err);
          this.logger.error("Failed to reload sing-box after saving custom rules:", message);
          await this.notificationProvider.notification(
            this.i18n.t("rules.notify.applyFailed"),
            message
          );
          return false;
        }
      }

      this.showSavedFeedback();
      return true;
    } catch (err: unknown) {
      const message = formatError(err);
      this.logger.error("Failed to save custom rules:", message);
      await this.notificationProvider.notification(this.i18n.t("rules.notify.saveFailed"), message);
      return false;
    } finally {
      this.savingCustomRules.set(false);
    }
  }

  async upsertCustomRule(rule: CustomRule): Promise<boolean> {
    const current = this.customRules();
    const existingIdx = current.findIndex((item) => item.id === rule.id);
    const next =
      existingIdx >= 0
        ? current.map((item, idx) => (idx === existingIdx ? rule : item))
        : [rule, ...current];
    return this.saveCustomRulesList(next);
  }

  async upsertQuickCustomRule(params: QuickCustomRuleRequest): Promise<QuickCustomRuleResult> {
    const trimmedValue = params.value.trim();
    if (!trimmedValue) {
      return { ok: false, updated: false, rule: null };
    }

    let normalizedValue = trimmedValue;
    if (params.ruleType === "domain" || params.ruleType === "domain_suffix") {
      normalizedValue = normalizeDomainHost(trimmedValue);
    } else if (params.ruleType === "ip_cidr" || params.ruleType === "source_ip_cidr") {
      normalizedValue = normalizeIpToCidr(trimmedValue) ?? trimmedValue;
    }

    const outbounds = this.quickRuleOutbounds();
    let action: CustomRuleAction;
    let outbound = "";

    if (params.preset === "reject") {
      action = "reject";
    } else if (params.preset === "direct") {
      action = "route";
      outbound = params.outbound?.trim() || outbounds.directOutbound;
    } else {
      const targetOutbound = params.outbound?.trim() || outbounds.defaultProxyOutbound || "";
      if (!targetOutbound) {
        return { ok: false, updated: false, rule: null };
      }
      action = "route";
      outbound = targetOutbound;
    }

    const current = this.customRules();
    const existingIdx = findMatchingSingleValueRuleIndex(current, params.ruleType, normalizedValue);
    const existing = existingIdx >= 0 ? current[existingIdx] : null;

    const rule: CustomRule = {
      id: existing?.id ?? crypto.randomUUID().replace(/-/g, ""),
      enabled: true,
      ruleType: params.ruleType,
      value: normalizedValue,
      action,
      outbound,
      invert: false,
      remark: existing?.remark || (params.remark?.trim() ?? "")
    };

    const next =
      existingIdx >= 0
        ? [rule, ...current.filter((_, idx) => idx !== existingIdx)]
        : [rule, ...current];

    const ok = await this.saveCustomRulesList(next);
    return { ok, updated: existingIdx >= 0, rule };
  }

  async deleteCustomRule(id: string): Promise<boolean> {
    const next = this.customRules().filter((item) => item.id !== id);
    return this.saveCustomRulesList(next);
  }

  async toggleCustomRule(id: string, enabled: boolean): Promise<boolean> {
    const next = this.customRules().map((item) =>
      item.id === id ? { ...item, enabled } : item
    );
    return this.saveCustomRulesList(next);
  }

  async moveCustomRule(id: string, direction: "up" | "down"): Promise<boolean> {
    const current = [...this.customRules()];
    const idx = current.findIndex((item) => item.id === id);
    if (idx < 0) return false;
    const swapIdx = direction === "up" ? idx - 1 : idx + 1;
    if (swapIdx < 0 || swapIdx >= current.length) return false;

    const [moved] = current.splice(idx, 1);
    current.splice(swapIdx, 0, moved);
    return this.saveCustomRulesList(current);
  }

  async reorderCustomRule(id: string, targetIndex: number): Promise<boolean> {
    const current = [...this.customRules()];
    if (current.length <= 1) return false;
    const fromIndex = current.findIndex((item) => item.id === id);
    if (fromIndex < 0) return false;

    const clampedTarget = Math.max(0, Math.min(current.length - 1, Math.trunc(targetIndex)));
    if (fromIndex === clampedTarget) return false;

    const [moved] = current.splice(fromIndex, 1);
    current.splice(clampedTarget, 0, moved);
    return this.saveCustomRulesList(current);
  }

  private showSavedFeedback(): void {
    this.savedFeedback.set(true);
    if (this.savedFeedbackTimer) {
      clearTimeout(this.savedFeedbackTimer);
    }
    this.savedFeedbackTimer = setTimeout(() => {
      this.savedFeedback.set(false);
      this.savedFeedbackTimer = null;
    }, 1800);
  }
}
