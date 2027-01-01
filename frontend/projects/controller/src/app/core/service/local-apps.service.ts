import { Injectable, inject, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import {
  QuickRuleMatch,
  findMatchingQuickRule,
  normalizeQuickRuleComparisonKey,
  splitRuleValues
} from "../../pages/connections/connection-quick-rule.util";
import { getLogger } from "../infrastructure/logger.infrastructure";
import { formatError } from "../utils/error.util";
import {
  AppMetadataDto,
  AppMetadataService,
  formatFallbackAppName,
  lookupAppMetadata,
  normalizeProcessPathKey
} from "./app-metadata.service";
import { ConnectionsService } from "./connections.service";
import { CustomRule, CustomRuleType } from "./rules.service";

export interface LocalAppCandidateDto {
  key: string;
  processName: string;
  processPath: string;
  displayName: string;
  iconDataUrl: string | null;
  isRunning: boolean;
  hasVisibleWindow: boolean;
  isBackgroundSystem: boolean;
  isRecent: boolean;
  hasActiveConnection: boolean;
  metadataResolved: boolean;
}

export type LocalAppFilterTab = "apps" | "recent" | "all";
export type ProcessRuleType = Extract<CustomRuleType, "process_name" | "process_path">;

export interface ExistingAppRuleMatch {
  match: QuickRuleMatch;
  matchedBy: ProcessRuleType;
}

export function isProcessRuleType(type: CustomRuleType): type is ProcessRuleType {
  return type === "process_name" || type === "process_path";
}

export function resolveCandidateDisplayName(
  candidate: LocalAppCandidateDto,
  metadataMap: ReadonlyMap<string, AppMetadataDto>
): string {
  const meta = lookupAppMetadata(candidate.processPath, metadataMap);
  if (meta?.displayName?.trim()) {
    return meta.displayName.trim();
  }
  if (candidate.displayName?.trim()) {
    return candidate.displayName.trim();
  }
  return formatFallbackAppName(candidate.processName);
}

export function resolveCandidateIconUrl(
  candidate: LocalAppCandidateDto,
  metadataMap: ReadonlyMap<string, AppMetadataDto>
): string | null {
  const meta = lookupAppMetadata(candidate.processPath, metadataMap);
  if (meta) {
    return meta.iconDataUrl ?? null;
  }
  return candidate.iconDataUrl ?? null;
}

export function candidateMatchesTab(
  candidate: LocalAppCandidateDto,
  tab: LocalAppFilterTab
): boolean {
  switch (tab) {
    case "recent":
      return candidate.isRecent || candidate.hasActiveConnection;
    case "apps":
      return (
        candidate.hasVisibleWindow ||
        candidate.hasActiveConnection ||
        candidate.isRecent ||
        (candidate.isRunning && !candidate.isBackgroundSystem)
      );
    case "all":
    default:
      return true;
  }
}

export function filterLocalAppCandidates(
  candidates: readonly LocalAppCandidateDto[],
  tab: LocalAppFilterTab,
  query: string,
  metadataMap: ReadonlyMap<string, AppMetadataDto>
): LocalAppCandidateDto[] {
  const trimmedQuery = query.trim().toLowerCase();
  return candidates.filter((candidate) => {
    if (!candidateMatchesTab(candidate, tab)) {
      return false;
    }
    if (!trimmedQuery) {
      return true;
    }
    const displayName = resolveCandidateDisplayName(candidate, metadataMap).toLowerCase();
    return (
      displayName.includes(trimmedQuery) ||
      candidate.processName.toLowerCase().includes(trimmedQuery) ||
      candidate.processPath.toLowerCase().includes(trimmedQuery)
    );
  });
}

export function getCandidateRuleValue(
  candidate: LocalAppCandidateDto,
  ruleType: ProcessRuleType
): string {
  return ruleType === "process_path" ? candidate.processPath.trim() : candidate.processName.trim();
}

export function isCandidateSelectedInValue(
  currentValue: string,
  ruleType: ProcessRuleType,
  candidate: LocalAppCandidateDto
): boolean {
  const target = getCandidateRuleValue(candidate, ruleType);
  if (!target) return false;
  const targetKey = normalizeQuickRuleComparisonKey(ruleType, target);
  const items = splitRuleValues(currentValue);
  return items.some((item) => normalizeQuickRuleComparisonKey(ruleType, item) === targetKey);
}

export function toggleProcessRuleValue(
  currentValue: string,
  ruleType: ProcessRuleType,
  candidate: LocalAppCandidateDto
): { nextValue: string; selected: boolean } {
  const target = getCandidateRuleValue(candidate, ruleType);
  if (!target) {
    return { nextValue: currentValue, selected: false };
  }

  const targetKey = normalizeQuickRuleComparisonKey(ruleType, target);
  const existing = splitRuleValues(currentValue);
  const remaining = existing.filter(
    (item) => normalizeQuickRuleComparisonKey(ruleType, item) !== targetKey
  );

  if (remaining.length !== existing.length) {
    return {
      nextValue: remaining.join(", "),
      selected: false
    };
  }

  return {
    nextValue: [...existing, target].join(", "),
    selected: true
  };
}

export function convertProcessRuleValues(
  currentValue: string,
  fromType: ProcessRuleType,
  toType: ProcessRuleType,
  candidates: readonly LocalAppCandidateDto[]
): string {
  if (fromType === toType) return currentValue;
  const items = splitRuleValues(currentValue);
  if (items.length === 0 || candidates.length === 0) return currentValue;

  const converted: string[] = [];
  const seenKeys = new Set<string>();

  for (const item of items) {
    const sourceKey = normalizeQuickRuleComparisonKey(fromType, item);
    const matched = candidates.find((candidate) => {
      const candidateVal = getCandidateRuleValue(candidate, fromType);
      return candidateVal && normalizeQuickRuleComparisonKey(fromType, candidateVal) === sourceKey;
    });

    const nextItem = matched ? getCandidateRuleValue(matched, toType) || item : item;
    const nextKey = normalizeQuickRuleComparisonKey(toType, nextItem);
    if (!seenKeys.has(nextKey)) {
      seenKeys.add(nextKey);
      converted.push(nextItem);
    }
  }

  return converted.join(", ");
}

export function findExistingAppRuleMatch(
  candidate: LocalAppCandidateDto,
  customRules: readonly CustomRule[],
  directOutbound = "direct"
): ExistingAppRuleMatch | null {
  if (candidate.processPath) {
    const byPath = findMatchingQuickRule(
      customRules,
      "process_path",
      candidate.processPath,
      directOutbound
    );
    if (byPath) {
      return { match: byPath, matchedBy: "process_path" };
    }
  }
  if (candidate.processName) {
    const byName = findMatchingQuickRule(
      customRules,
      "process_name",
      candidate.processName,
      directOutbound
    );
    if (byName) {
      return { match: byName, matchedBy: "process_name" };
    }
  }
  return null;
}

@Injectable({
  providedIn: "root"
})
export class LocalAppsService {
  private readonly logger = getLogger("LocalAppsService");
  private readonly appMetadataService = inject(AppMetadataService);
  private readonly connectionsService = inject(ConnectionsService);

  readonly candidates = signal<LocalAppCandidateDto[]>([]);
  readonly loading = signal(false);
  readonly error = signal<string | null>(null);

  private loadGeneration = 0;

  async loadCandidates(): Promise<void> {
    const generation = ++this.loadGeneration;
    this.loading.set(true);
    this.error.set(null);

    const extraRecentPaths = this.collectConnectionPaths();

    try {
      const result = await invoke<LocalAppCandidateDto[]>("list_local_apps", {
        extraRecentPaths
      });
      if (generation !== this.loadGeneration) return;

      const list = Array.isArray(result) ? result : [];
      this.candidates.set(list);
      this.seedResolvedMetadata(list);
    } catch (err: unknown) {
      if (generation !== this.loadGeneration) return;
      const message = formatError(err);
      this.error.set(message);
      this.logger.warn("Failed to enumerate local applications:", message);
    } finally {
      if (generation === this.loadGeneration) {
        this.loading.set(false);
      }
    }
  }

  async inspectExecutablePath(path: string): Promise<LocalAppCandidateDto | null> {
    const trimmed = path.trim();
    if (!trimmed) return null;

    try {
      const inspected = await invoke<LocalAppCandidateDto>("inspect_local_app", {
        path: trimmed
      });
      if (!inspected) return null;

      this.seedResolvedMetadata([inspected]);
      this.mergeCandidate(inspected);
      return inspected;
    } catch (err: unknown) {
      const message = formatError(err);
      this.error.set(message);
      this.logger.warn("Failed to inspect executable path:", trimmed, message);
      return null;
    }
  }

  async rememberPickedPaths(paths: readonly string[]): Promise<void> {
    const unique: string[] = [];
    const seen = new Set<string>();
    for (const raw of paths) {
      const trimmed = raw.trim();
      if (!trimmed) continue;
      const key = normalizeProcessPathKey(trimmed);
      if (!key || seen.has(key)) continue;
      seen.add(key);
      unique.push(trimmed);
    }
    if (unique.length === 0) return;

    try {
      await invoke<void>("record_recent_app_paths", { paths: unique });
    } catch (err: unknown) {
      this.logger.debug("Failed to record recent app paths:", formatError(err));
    }
  }

  private collectConnectionPaths(): string[] {
    const paths: string[] = [];
    const seen = new Set<string>();
    const push = (raw: string | undefined) => {
      const trimmed = (raw ?? "").trim();
      if (!trimmed) return;
      const key = normalizeProcessPathKey(trimmed);
      if (!key || seen.has(key)) return;
      seen.add(key);
      paths.push(trimmed);
    };

    for (const conn of this.connectionsService.activeConnections()) {
      push(conn.metadata.processPath);
    }
    for (const conn of this.connectionsService.closedConnections()) {
      push(conn.metadata.processPath);
    }
    return paths;
  }

  private seedResolvedMetadata(list: readonly LocalAppCandidateDto[]): void {
    const resolved: AppMetadataDto[] = [];
    for (const item of list) {
      if (!item.metadataResolved || !item.processPath) continue;
      resolved.push({
        processPath: item.processPath,
        displayName: item.displayName,
        iconDataUrl: item.iconDataUrl
      });
    }
    if (resolved.length > 0) {
      this.appMetadataService.seedMetadata(resolved);
    }
  }

  private mergeCandidate(inspected: LocalAppCandidateDto): void {
    const current = this.candidates();
    const idx = current.findIndex((item) => item.key === inspected.key);
    if (idx >= 0) {
      const existing = current[idx];
      const merged: LocalAppCandidateDto = {
        ...existing,
        displayName: inspected.displayName || existing.displayName,
        iconDataUrl: inspected.iconDataUrl ?? existing.iconDataUrl,
        isRecent: true,
        metadataResolved: true
      };
      this.candidates.set(current.map((item, i) => (i === idx ? merged : item)));
      return;
    }

    this.candidates.set([inspected, ...current]);
  }
}
