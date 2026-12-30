import { en } from "./locales/en";

export type Locale = "zh-CN" | "en";
export type LanguagePreference = "system" | Locale;

export interface LocaleOption {
  code: Locale;
  label: string;
  shortLabel: string;
}

export const SUPPORTED_LOCALES: readonly LocaleOption[] = [
  { code: "zh-CN", label: "简体中文", shortLabel: "中文" },
  { code: "en", label: "English", shortLabel: "EN" }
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
