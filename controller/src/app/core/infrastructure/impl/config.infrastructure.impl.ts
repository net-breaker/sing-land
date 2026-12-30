import { invoke } from "@tauri-apps/api/core";
import { ConfigInfrastructure } from "../config.infrastructure";

interface AppConfigDto {
  raw: Record<string, unknown>;
  version: string;
  singboxVersionInPackage: string;
  logLevel: string;
  loggerDirectory: string;
  singboxDirectory: string;
  profilesDirectory: string;
  settingDirectory: string;
  platform: string;
  arch: string;
}

export class ConfigInfrastructureImpl implements ConfigInfrastructure {
  private dto: AppConfigDto = {
    raw: {},
    version: "unknown",
    singboxVersionInPackage: "unknown",
    logLevel: "info",
    loggerDirectory: "",
    singboxDirectory: "",
    profilesDirectory: "",
    settingDirectory: "",
    platform: "linux",
    arch: "unknown"
  };

  async init(): Promise<void> {
    this.dto = await invoke<AppConfigDto>("get_app_config");
  }

  get version(): string {
    return this.dto.version;
  }

  get singboxVersionInPackage(): string {
    return this.dto.singboxVersionInPackage;
  }

  get logLevel(): string {
    return this.dto.logLevel;
  }

  get platform(): string {
    return this.dto.platform;
  }

  get arch(): string {
    return this.dto.arch;
  }

  get loggerDirectory(): string {
    return this.dto.loggerDirectory;
  }

  get singboxDirectory(): string {
    return this.dto.singboxDirectory;
  }

  get profilesDirectory(): string {
    return this.dto.profilesDirectory;
  }

  get settingDirectory(): string {
    return this.dto.settingDirectory;
  }

  get<T>(key: string, defaultValue?: T): T {
    const value = this.resolvePath(key);
    if (value !== undefined) {
      return value as T;
    }
    if (defaultValue !== undefined) {
      return defaultValue;
    }
    throw new Error(`unknown config option: ${key}`);
  }

  has(key: string): boolean {
    return this.resolvePath(key) !== undefined;
  }

  private resolvePath(key: string): unknown {
    const segments = key.split(".");
    let current: unknown = this.dto.raw;
    for (const segment of segments) {
      if (current === null || typeof current !== "object") {
        return undefined;
      }
      current = (current as Record<string, unknown>)[segment];
    }
    return current;
  }
}
