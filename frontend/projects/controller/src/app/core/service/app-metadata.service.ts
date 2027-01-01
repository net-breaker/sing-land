import { Injectable, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { getLogger } from "../infrastructure/logger.infrastructure";

export interface AppMetadataDto {
  processPath: string;
  displayName: string;
  iconDataUrl: string | null;
}

export interface AppAvatarVisual {
  initial: string;
  toneIndex: number;
}

const MAX_BATCH_SIZE = 64;
const AVATAR_TONE_COUNT = 6;

export function normalizeProcessPathKey(path: string): string {
  const trimmed = path.trim();
  if (!trimmed) return "";
  // Windows paths have a drive prefix or backslash separators and are case-insensitive.
  if (trimmed.includes("\\") || /^[a-zA-Z]:/.test(trimmed)) {
    return trimmed.replace(/\//g, "\\").toLowerCase();
  }
  return trimmed;
}

export function formatFallbackAppName(processName: string): string {
  const trimmed = processName.trim();
  if (!trimmed) return "";
  if (trimmed.length > 4 && trimmed.toLowerCase().endsWith(".exe")) {
    const stem = trimmed.slice(0, -4).trim();
    if (stem) return stem;
  }
  return trimmed;
}

export function getAppAvatarVisual(displayName: string): AppAvatarVisual {
  const trimmed = displayName.trim();
  if (!trimmed) {
    return { initial: "?", toneIndex: 0 };
  }
  const firstChar = Array.from(trimmed)[0] ?? "?";
  const initial = firstChar.toUpperCase();
  let hash = 0;
  for (let i = 0; i < trimmed.length; i++) {
    hash = (hash * 31 + trimmed.charCodeAt(i)) | 0;
  }
  const toneIndex = Math.abs(hash) % AVATAR_TONE_COUNT;
  return { initial, toneIndex };
}

export function lookupAppMetadata(
  processPath: string | undefined,
  metadataMap: ReadonlyMap<string, AppMetadataDto>
): AppMetadataDto | null {
  if (!processPath || metadataMap.size === 0) return null;
  const key = normalizeProcessPathKey(processPath);
  if (!key) return null;
  return metadataMap.get(key) ?? null;
}

export function resolveAppDisplayName(
  processPath: string | undefined,
  processName: string | undefined,
  metadataMap: ReadonlyMap<string, AppMetadataDto>
): string {
  const meta = lookupAppMetadata(processPath, metadataMap);
  if (meta?.displayName?.trim()) {
    return meta.displayName.trim();
  }
  return formatFallbackAppName(processName ?? "");
}

export function resolveAppIconDataUrl(
  processPath: string | undefined,
  metadataMap: ReadonlyMap<string, AppMetadataDto>
): string | null {
  return lookupAppMetadata(processPath, metadataMap)?.iconDataUrl ?? null;
}

@Injectable({
  providedIn: "root"
})
export class AppMetadataService {
  private readonly logger = getLogger("AppMetadataService");
  private readonly requestedKeys = new Set<string>();

  readonly metadataByPath = signal<ReadonlyMap<string, AppMetadataDto>>(new Map());

  seedMetadata(entries: readonly AppMetadataDto[]): void {
    if (entries.length === 0) return;

    let changed = false;
    const next = new Map(this.metadataByPath());
    for (const dto of entries) {
      const normalized = normalizeProcessPathKey(dto.processPath ?? "");
      if (!normalized) continue;
      this.requestedKeys.add(normalized);
      const prev = next.get(normalized);
      if (
        !prev ||
        prev.displayName !== dto.displayName ||
        prev.iconDataUrl !== dto.iconDataUrl
      ) {
        next.set(normalized, dto);
        changed = true;
      }
    }

    if (changed) {
      this.metadataByPath.set(next);
    }
  }

  ensureResolved(paths: readonly string[]): void {
    const toFetch: string[] = [];
    for (const raw of paths) {
      const trimmed = raw.trim();
      if (!trimmed) continue;
      const key = normalizeProcessPathKey(trimmed);
      if (!key || this.requestedKeys.has(key)) continue;
      this.requestedKeys.add(key);
      toFetch.push(trimmed);
    }

    if (toFetch.length === 0) return;

    for (let i = 0; i < toFetch.length; i += MAX_BATCH_SIZE) {
      const batch = toFetch.slice(i, i + MAX_BATCH_SIZE);
      void this.fetchBatch(batch);
    }
  }

  private async fetchBatch(batch: string[]): Promise<void> {
    try {
      const response = await invoke<Record<string, AppMetadataDto>>("resolve_app_metadata", {
        paths: batch
      });
      if (!response || typeof response !== "object") return;

      const entries = Object.entries(response);
      if (entries.length === 0) return;

      const next = new Map(this.metadataByPath());
      for (const [key, dto] of entries) {
        if (!dto) continue;
        if (key) {
          next.set(key, dto);
        }
        const normalized = normalizeProcessPathKey(dto.processPath ?? "");
        if (normalized) {
          next.set(normalized, dto);
        }
      }
      this.metadataByPath.set(next);
    } catch (err: unknown) {
      const message = err instanceof Error ? err.message : String(err);
      this.logger.debug("Failed to resolve app metadata batch:", message);
    }
  }
}
