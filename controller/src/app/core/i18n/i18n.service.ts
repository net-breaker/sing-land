import { Injectable, inject, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { SettingManager } from "../manager/setting.manager";
import { Locale, SUPPORTED_LOCALES, TranslationKey, TranslationParams, TranslationSchema } from "./i18n.types";
import { en } from "./locales/en";
import { zhCN } from "./locales/zh-cn";

const SETTING_KEY_LANGUAGE = "language";

const TRANSLATIONS: Record<Locale, TranslationSchema> = {
  en,
  "zh-CN": zhCN
};

export function normalizeLocale(input?: string | null): Locale {
  if (!input) return "en";
  const normalized = input.trim().toLowerCase().replace(/_/g, "-");
  if (normalized.startsWith("zh")) {
    return "zh-CN";
  }
  return "en";
}

function lookupTranslation(dict: TranslationSchema, key: string): string {
  const segments = key.split(".");
  let current: unknown = dict;
  for (const segment of segments) {
    if (current === null || typeof current !== "object") {
      return key;
    }
    current = (current as Record<string, unknown>)[segment];
  }
  return typeof current === "string" ? current : key;
}

function interpolate(template: string, params?: TranslationParams): string {
  if (!params) return template;
  return template.replace(/\{\{(\w+)\}\}/g, (_, name: string) => {
    const value = params[name];
    return value !== undefined ? String(value) : `{{${name}}}`;
  });
}

@Injectable({
  providedIn: "root"
})
export class I18nService {
  private readonly settingManager = inject(SettingManager);

  readonly locales = SUPPORTED_LOCALES;
  readonly locale = signal<Locale>("en");

  async init(): Promise<void> {
    const saved = this.settingManager.get<string>(SETTING_KEY_LANGUAGE);
    const initial = saved ? normalizeLocale(saved) : normalizeLocale(typeof navigator !== "undefined" ? navigator.language : "en");
    this.applyLocaleLocally(initial);
    await this.syncBackendLocale(initial);
  }

  setLocale(next: Locale): void {
    const normalized = normalizeLocale(next);
    if (this.locale() === normalized && this.settingManager.get<string>(SETTING_KEY_LANGUAGE) === normalized) {
      return;
    }
    this.applyLocaleLocally(normalized);
    this.settingManager.set(SETTING_KEY_LANGUAGE, normalized);
    void this.syncBackendLocale(normalized);
  }

  t(key: TranslationKey, params?: TranslationParams): string {
    const currentLocale = this.locale();
    const raw = lookupTranslation(TRANSLATIONS[currentLocale], key);
    return interpolate(raw, params);
  }

  dayjsLocale(): string {
    return this.locale() === "zh-CN" ? "zh-cn" : "en";
  }

  private applyLocaleLocally(locale: Locale): void {
    this.locale.set(locale);
    if (typeof document !== "undefined") {
      document.documentElement.lang = locale;
    }
  }

  private async syncBackendLocale(locale: Locale): Promise<void> {
    try {
      await invoke<string>("set_language", { language: locale });
    } catch {
      // ignore outside Tauri webview
    }
  }
}
