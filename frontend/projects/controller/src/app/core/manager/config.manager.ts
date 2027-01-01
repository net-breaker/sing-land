import { ConfigInfrastructure } from "../infrastructure/config.infrastructure";

export class ConfigManager {
  constructor(private configInfrastructure: ConfigInfrastructure) {}

  get version(): string {
    return this.configInfrastructure.version;
  }

  get singboxVersionInPackage(): string {
    return this.configInfrastructure.singboxVersionInPackage;
  }

  get profilesDirectory(): string {
    return this.configInfrastructure.profilesDirectory;
  }

  get platform(): string {
    return this.configInfrastructure.platform;
  }

  get arch(): string {
    return this.configInfrastructure.arch;
  }

  get<T>(key: string, defaultValue?: T): T | undefined {
    return this.configInfrastructure.get(key, defaultValue) as T | undefined;
  }

  has(key: string): boolean {
    return this.configInfrastructure.has(key);
  }
}
