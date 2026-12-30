import { Injectable, inject, signal } from "@angular/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { SettingManager } from "../manager/setting.manager";

export type ThemePreference = "system" | "light" | "dark";

export const THEME_PREFERENCES: readonly ThemePreference[] = ["system", "light", "dark"];

const SETTING_KEY_THEME = "theme";

export function normalizeThemePreference(input?: string | null): ThemePreference {
  if (!input) return "system";
  const trimmed = input.trim().toLowerCase();
  if (trimmed === "light" || trimmed === "dark") {
    return trimmed;
  }
  return "system";
}

@Injectable({
  providedIn: "root"
})
export class ThemeService {
  private readonly settingManager = inject(SettingManager);

  readonly preference = signal<ThemePreference>("system");

  init(): void {
    const saved = this.settingManager.get<string>(SETTING_KEY_THEME);
    const pref = normalizeThemePreference(saved);
    this.preference.set(pref);
    this.applyTheme(pref);
  }

  setPreference(next: ThemePreference): void {
    const normalized = normalizeThemePreference(next);
    this.preference.set(normalized);
    this.settingManager.set(SETTING_KEY_THEME, normalized);
    this.applyTheme(normalized);
  }

  private applyTheme(pref: ThemePreference): void {
    if (typeof document !== "undefined") {
      if (pref === "system") {
        document.documentElement.removeAttribute("data-theme");
      } else {
        document.documentElement.setAttribute("data-theme", pref);
      }
    }
    void this.syncWindowTheme(pref);
  }

  private async syncWindowTheme(pref: ThemePreference): Promise<void> {
    try {
      await getCurrentWindow().setTheme(pref === "system" ? null : pref);
    } catch {
      // ignore outside Tauri webview or when unsupported
    }
  }
}
