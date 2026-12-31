import { I18nService } from "../i18n/i18n.service";
import { ConfigManager } from "../manager/config.manager";
import { SettingManager } from "../manager/setting.manager";
import { NotificationProvider } from "../provider/notification.provider";
import { Profile, ProfilesService } from "./profiles.service";

class InMemorySettingManager {
  private store = new Map<string, unknown>();

  get<T>(key: string, defaultValue?: T): T | undefined {
    if (!this.store.has(key)) {
      return defaultValue;
    }
    return structuredClone(this.store.get(key)) as T;
  }

  set<T>(key: string, value: T | undefined): void {
    if (value === undefined) {
      this.store.delete(key);
      return;
    }
    this.store.set(key, structuredClone(value));
  }

  delete(key: string): void {
    this.store.delete(key);
  }

  has(key: string): boolean {
    return this.store.has(key);
  }
}

function makeProfile(id: string, name: string): Profile {
  return {
    id,
    name,
    type: "file",
    path: `/profiles/${id}.json`,
    createTimestamp: 1700000000000
  };
}

describe("ProfilesService.moveProfile", () => {
  let settingManager: InMemorySettingManager;
  let service: ProfilesService;

  beforeEach(() => {
    settingManager = new InMemorySettingManager();
    service = new ProfilesService(
      { notification: vi.fn() } as unknown as NotificationProvider,
      settingManager as unknown as SettingManager,
      { profilesDirectory: "/profiles" } as unknown as ConfigManager,
      { t: (key: string) => key } as unknown as I18nService
    );

    service.addProfile(makeProfile("a", "Alpha"));
    service.addProfile(makeProfile("b", "Beta"));
    service.addProfile(makeProfile("c", "Gamma"));
    settingManager.set("profile.selected", "b");
  });

  afterEach(() => {
    service.ngOnDestroy();
  });

  it("moves a profile downward, persists order, and emits updated list", () => {
    const emitted: string[][] = [];
    const sub = service.profiles$.subscribe((list) => {
      emitted.push(list.map((p) => p.id));
    });

    const moved = service.moveProfile("a", 2);
    expect(moved).toBe(true);
    expect(service.getProfiles().map((p) => p.id)).toEqual(["b", "c", "a"]);
    expect(service.getProfiles().map((p) => p.order)).toEqual([0, 1, 2]);
    expect(emitted[emitted.length - 1]).toEqual(["b", "c", "a"]);
    expect(service.selectedProfile?.id).toBe("b");

    sub.unsubscribe();
  });

  it("moves a profile upward and clamps out-of-range targets", () => {
    expect(service.moveProfile("c", -5)).toBe(true);
    expect(service.getProfiles().map((p) => p.id)).toEqual(["c", "a", "b"]);

    expect(service.moveProfile("c", 99)).toBe(true);
    expect(service.getProfiles().map((p) => p.id)).toEqual(["a", "b", "c"]);
  });

  it("returns false when moving to the same index or with unknown id", () => {
    expect(service.moveProfile("b", 1)).toBe(false);
    expect(service.moveProfile("missing", 0)).toBe(false);
    expect(service.getProfiles().map((p) => p.id)).toEqual(["a", "b", "c"]);
  });
});
