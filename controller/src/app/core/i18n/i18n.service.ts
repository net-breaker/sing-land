import { Injectable, inject, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { locale as getOsLocale } from "@tauri-apps/plugin-os";
import { SettingManager } from "../manager/setting.manager";
import {
  LanguagePreference,
  Locale,
  SUPPORTED_LOCALES,
  TranslationKey,
  TranslationParams,
  TranslationSchema
} from "./i18n.types";
import { ar } from "./locales/ar";
import { en } from "./locales/en";
import { es } from "./locales/es";
import { hi } from "./locales/hi";
import { zhCN } from "./locales/zh-cn";
import { zhTW } from "./locales/zh-tw";

const SETTING_KEY_LANGUAGE = "language";

const TRANSLATIONS: Record<Locale, TranslationSchema> = {
  ar,
  en,
  es,
  hi,
  "zh-CN": zhCN,
  "zh-TW": zhTW
};

export function normalizeLocale(input?: string | null): Locale {
  if (!input) return "en";
  const normalized = input.trim().toLowerCase().split(/[.@]/)[0].replace(/_/g, "-");
  const parts = normalized.split("-");
  const primary = parts[0];
  switch (primary) {
    case "ar":
      return "ar";
    case "es":
      return "es";
    case "hi":
      return "hi";
    case "zh": {
      const subtags = parts.slice(1);
      if (subtags.includes("hant")) return "zh-TW";
      if (subtags.includes("hans")) return "zh-CN";
      if (subtags.some((t) => t === "tw" || t === "hk" || t === "mo")) {
        return "zh-TW";
      }
      return "zh-CN";
    }
    default:
      return "en";
  }
}

export function normalizeLanguagePreference(input?: string | null): LanguagePreference {
  if (!input) return "system";
  const trimmed = input.trim().toLowerCase();
  if (!trimmed || trimmed === "system") {
    return "system";
  }
  return normalizeLocale(trimmed);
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
  readonly preference = signal<LanguagePreference>("system");
  readonly systemLocale = signal<Locale>("en");
  readonly locale = signal<Locale>("en");

  async init(): Promise<void> {
    const detected = await this.detectSystemLocale();
    this.systemLocale.set(detected);

    const saved = this.settingManager.get<string>(SETTING_KEY_LANGUAGE);
    const pref = normalizeLanguagePreference(saved);
    this.preference.set(pref);

    const resolved = pref === "system" ? detected : pref;
    this.applyLocaleLocally(resolved);
    await this.syncBackendLocale(resolved);
  }

  setPreference(next: LanguagePreference): void {
    const normalized = normalizeLanguagePreference(next);
    const resolved = normalized === "system" ? this.systemLocale() : normalized;
    this.preference.set(normalized);
    this.settingManager.set(SETTING_KEY_LANGUAGE, normalized);
    if (this.locale() !== resolved) {
      this.applyLocaleLocally(resolved);
      void this.syncBackendLocale(resolved);
    }
  }

  setLocale(next: Locale): void {
    this.setPreference(next);
  }

  getLocaleLabel(code: Locale): string {
    return this.locales.find((item) => item.code === code)?.label ?? code;
  }

  t(key: TranslationKey, params?: TranslationParams): string {
    const currentLocale = this.locale();
    const raw = lookupTranslation(TRANSLATIONS[currentLocale], key);
    return interpolate(raw, params);
  }

  dayjsLocale(): string {
    switch (this.locale()) {
      case "ar":
        return "ar";
      case "es":
        return "es";
      case "hi":
        return "hi";
      case "zh-CN":
        return "zh-cn";
      case "zh-TW":
        return "zh-tw";
      default:
        return "en";
    }
  }

  private async detectSystemLocale(): Promise<Locale> {
    try {
      const osLocale = await getOsLocale();
      if (osLocale) {
        return normalizeLocale(osLocale);
      }
    } catch {
      // ignore outside Tauri webview
    }
    return normalizeLocale(typeof navigator !== "undefined" ? navigator.language : "en");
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
