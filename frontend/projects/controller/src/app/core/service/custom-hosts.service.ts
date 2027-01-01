import { Injectable, computed, inject, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { I18nService } from "../i18n/i18n.service";
import { getLogger } from "../infrastructure/logger.infrastructure";
import { NotificationProvider } from "../provider/notification.provider";

export interface CustomHostEntry {
  id: string;
  enabled: boolean;
  domain: string;
  ips: string[];
  remark: string;
}

export function normalizeHostDomainInput(raw: string): string {
  return raw.trim().replace(/\.+$/, "").toLowerCase();
}

export function splitIpListInput(raw: string): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const part of raw.split(/[,，;\s]+/)) {
    const trimmed = part.trim();
    if (!trimmed) continue;
    if (!seen.has(trimmed)) {
      seen.add(trimmed);
      out.push(trimmed);
    }
  }
  return out;
}

/**
 * Merges newly imported custom host entries into an existing list by domain (case-insensitive).
 * Existing domains receive deduplicated merged IPs and keep their existing ID; new domains are appended.
 */
export function mergeCustomHostEntries(
  existing: readonly CustomHostEntry[],
  incoming: readonly CustomHostEntry[]
): CustomHostEntry[] {
  const result = existing.map((item) => ({
    ...item,
    ips: [...item.ips]
  }));
  const indexByDomain = new Map<string, number>();
  result.forEach((item, idx) => {
    indexByDomain.set(item.domain.toLowerCase(), idx);
  });

  for (const next of incoming) {
    const domain = normalizeHostDomainInput(next.domain);
    if (!domain) continue;
    const existingIdx = indexByDomain.get(domain);
    if (existingIdx !== undefined) {
      const target = result[existingIdx];
      const mergedIps = [...target.ips];
      for (const ip of next.ips) {
        if (!mergedIps.includes(ip)) {
          mergedIps.push(ip);
        }
      }
      result[existingIdx] = {
        ...target,
        enabled: true,
        ips: mergedIps,
        remark: target.remark || next.remark
      };
    } else {
      indexByDomain.set(domain, result.length);
      result.push({
        ...next,
        domain,
        ips: [...next.ips]
      });
    }
  }

  return result;
}

export function formatCustomHostsAsText(entries: readonly CustomHostEntry[]): string {
  const lines: string[] = [];
  for (const entry of entries) {
    const prefix = entry.enabled ? "" : "# ";
    const remarkSuffix = entry.remark.trim() ? ` # ${entry.remark.trim()}` : "";
    for (const ip of entry.ips) {
      lines.push(`${prefix}${ip} ${entry.domain}${remarkSuffix}`);
    }
  }
  return lines.join("\n");
}

@Injectable({
  providedIn: "root"
})
export class CustomHostsService {
  private readonly logger = getLogger("CustomHostsService");
  private readonly notificationProvider = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);

  private readonly _entries = signal<CustomHostEntry[]>([]);
  private readonly _loading = signal<boolean>(false);
  private readonly _applying = signal<boolean>(false);
  private readonly _savedFeedback = signal<boolean>(false);
  private readonly _errorMessage = signal<string | null>(null);

  readonly entries = this._entries.asReadonly();
  readonly loading = this._loading.asReadonly();
  readonly applying = this._applying.asReadonly();
  readonly savedFeedback = this._savedFeedback.asReadonly();
  readonly errorMessage = this._errorMessage.asReadonly();

  readonly totalCount = computed(() => this._entries().length);
  readonly enabledCount = computed(() => this._entries().filter((e) => e.enabled).length);
  readonly enabledDomains = computed(() =>
    this._entries()
      .filter((e) => e.enabled)
      .map((e) => e.domain)
  );

  private unlistenUpdated?: UnlistenFn;
  private savedTimer?: ReturnType<typeof setTimeout>;

  constructor() {
    void this.load();

    void listen<CustomHostEntry[]>("custom-hosts://updated", (event) => {
      this._entries.set(event.payload ?? []);
    }).then((unlisten) => {
      this.unlistenUpdated = unlisten;
    });
  }

  async load(): Promise<void> {
    this._loading.set(true);
    this._errorMessage.set(null);
    try {
      const list = await invoke<CustomHostEntry[]>("get_custom_hosts");
      this._entries.set(list ?? []);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.logger.error("Failed to load custom hosts:", err);
      this._errorMessage.set(msg);
    } finally {
      this._loading.set(false);
    }
  }

  async saveEntries(next: CustomHostEntry[]): Promise<boolean> {
    this._applying.set(true);
    this._errorMessage.set(null);
    try {
      const saved = await invoke<CustomHostEntry[]>("save_custom_hosts", { entries: next });
      this._entries.set(saved ?? []);
      this.flashSaved();
      return true;
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.logger.error("Failed to save custom hosts:", err);
      this._errorMessage.set(msg);
      this.notificationProvider.notification(this.i18n.t("dns.hosts.notify.saveFailedTitle"), msg);
      return false;
    } finally {
      this._applying.set(false);
    }
  }

  async addEntry(entry: CustomHostEntry): Promise<boolean> {
    return this.saveEntries([...this._entries(), entry]);
  }

  async updateEntry(entry: CustomHostEntry): Promise<boolean> {
    const next = this._entries().map((item) => (item.id === entry.id ? entry : item));
    return this.saveEntries(next);
  }

  async toggleEntry(id: string, enabled: boolean): Promise<boolean> {
    const next = this._entries().map((item) => (item.id === id ? { ...item, enabled } : item));
    return this.saveEntries(next);
  }

  async deleteEntry(id: string): Promise<boolean> {
    const next = this._entries().filter((item) => item.id !== id);
    return this.saveEntries(next);
  }

  async parseHostsText(content: string): Promise<CustomHostEntry[]> {
    return invoke<CustomHostEntry[]>("parse_hosts_text", { content });
  }

  async importEntries(incoming: CustomHostEntry[]): Promise<boolean> {
    const merged = mergeCustomHostEntries(this._entries(), incoming);
    return this.saveEntries(merged);
  }

  private flashSaved(): void {
    this._savedFeedback.set(true);
    if (this.savedTimer) {
      clearTimeout(this.savedTimer);
    }
    this.savedTimer = setTimeout(() => {
      this._savedFeedback.set(false);
    }, 2200);
  }

  destroy(): void {
    this.unlistenUpdated?.();
    if (this.savedTimer) {
      clearTimeout(this.savedTimer);
    }
  }
}
