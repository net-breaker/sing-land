import { en } from "./locales/en";

export type Locale = "ar" | "en" | "es" | "hi" | "zh-CN" | "zh-TW";
export type LanguagePreference = "system" | Locale;

export interface LocaleOption {
  code: Locale;
  label: string;
  shortLabel: string;
}

export const SUPPORTED_LOCALES: readonly LocaleOption[] = [
  { code: "ar", label: "العربية", shortLabel: "AR" },
  { code: "en", label: "English", shortLabel: "EN" },
  { code: "es", label: "Español", shortLabel: "ES" },
  { code: "hi", label: "हिन्दी", shortLabel: "HI" },
  { code: "zh-CN", label: "简体中文", shortLabel: "简中" },
  { code: "zh-TW", label: "繁體中文", shortLabel: "繁中" }
];

type DeepStringRecord<T> = {
  [K in keyof T]: T[K] extends string ? string : DeepStringRecord<T[K]>;
};

export type TranslationSchema = DeepStringRecord<typeof en>;

type NestedKeyOf<T> = {
  [K in keyof T & string]: T[K] extends string ? K : `${K}.${NestedKeyOf<T[K]>}`;
}[keyof T & string];

export type TranslationKey = NestedKeyOf<typeof en>;

export type TranslationParams = Record<string, string | number>;
