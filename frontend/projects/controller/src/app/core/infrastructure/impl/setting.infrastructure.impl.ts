import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { SettingInfrastructure } from "../setting.infrastructure";

interface ExternalSettingChangedPayload {
  key: string;
  value: unknown;
}

export class SettingInfrastructureImpl implements SettingInfrastructure {
  private cache: Record<string, unknown> = {};
  private writeQueue: Promise<void> = Promise.resolve();
  private listeningExternal = false;

  async init(): Promise<void> {
    const dataPromise = invoke<Record<string, unknown>>("get_all_settings");
    const listenPromise = !this.listeningExternal
      ? ((this.listeningExternal = true),
        listen<ExternalSettingChangedPayload>("settings://external-changed", (event) => {
          const payload = event.payload;
          if (!payload?.key) return;
          if (payload.value === null || payload.value === undefined) {
            this.deleteDotValue(payload.key);
          } else {
            this.setDotValue(payload.key, structuredClone(payload.value));
          }
        }).catch(() => {
          // Ignore outside Tauri runtime
        }))
      : Promise.resolve();

    const [data] = await Promise.all([dataPromise, listenPromise]);
    this.cache = data && typeof data === "object" ? data : {};
  }

  getSingboxInstalledVersion(): string | undefined {
    return this.get<string>("singbox-version");
  }

  setSingboxInstalledVersion(version: string): void {
    this.set("singbox-version", version);
  }

  get<T>(key: string, defaultValue?: T): T | undefined {
    const value = this.getDotValue(key);
    if (value === undefined) {
      return defaultValue;
    }
    return structuredClone(value) as T;
  }

  set<T>(key: string, v: T | undefined): void {
    if (v === undefined) {
      this.delete(key);
      return;
    }
    const cloned = structuredClone(v);
    this.setDotValue(key, cloned);
    this.enqueuePersist(() => invoke<void>("set_setting", { key, value: cloned }));
  }

  delete(key: string): void {
    this.deleteDotValue(key);
    this.enqueuePersist(() => invoke<void>("delete_setting", { key }));
  }

  has(key: string): boolean {
    return this.getDotValue(key) !== undefined;
  }

  private enqueuePersist(task: () => Promise<void>): void {
    this.writeQueue = this.writeQueue.then(task).catch((err) => {
      console.error("[SettingInfrastructure] Failed to persist setting:", err);
    });
  }

  private getDotValue(key: string): unknown {
    const segments = key.split(".");
    let current: unknown = this.cache;
    for (const segment of segments) {
      if (current === null || typeof current !== "object") {
        return undefined;
      }
      current = (current as Record<string, unknown>)[segment];
    }
    return current;
  }

  private setDotValue(key: string, value: unknown): void {
    const segments = key.split(".");
    let current = this.cache;
    for (let i = 0; i < segments.length - 1; i++) {
      const seg = segments[i];
      const next = current[seg];
      if (next === null || typeof next !== "object" || Array.isArray(next)) {
        current[seg] = {};
      }
      current = current[seg] as Record<string, unknown>;
    }
    current[segments[segments.length - 1]] = value;
  }

  private deleteDotValue(key: string): void {
    const segments = key.split(".");
    let current = this.cache;
    for (let i = 0; i < segments.length - 1; i++) {
      const next = current[segments[i]];
      if (next === null || typeof next !== "object" || Array.isArray(next)) {
        return;
      }
      current = next as Record<string, unknown>;
    }
    delete current[segments[segments.length - 1]];
  }
}
