import { Injectable, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";

export type Locale = "zh-CN" | "en";

const EN_MESSAGES = {
  title: "Editor",
  saveChangesTitle: "Do you want to save the changes?",
  save: "Save",
  reload: "Reload",
  reloadTooltip: "Reload file from disk",
  unsaved: "Unsaved changes",
  dontSave: "Don't save",
  cancel: "Cancel",
  fileReloaded: "File reloaded from disk",
  nothingChanged: "Nothing has been changed",
  fileSaved: "File saved successfully",
  minimize: "Minimize",
  maximize: "Maximize",
  restore: "Restore",
  close: "Close"
} as const;

export type EditorTranslationKey = keyof typeof EN_MESSAGES;

const ZH_CN_MESSAGES: Record<EditorTranslationKey, string> = {
  title: "编辑器",
  saveChangesTitle: "是否保存所做的更改？",
  save: "保存",
  reload: "重新加载",
  reloadTooltip: "从磁盘重新加载",
  unsaved: "有未保存的更改",
  dontSave: "不保存",
  cancel: "取消",
  fileReloaded: "已从磁盘重新加载文件",
  nothingChanged: "文件内容未发生变化",
  fileSaved: "文件保存成功",
  minimize: "最小化",
  maximize: "最大化",
  restore: "还原",
  close: "关闭"
};

const TRANSLATIONS: Record<Locale, Record<EditorTranslationKey, string>> = {
  en: EN_MESSAGES,
  "zh-CN": ZH_CN_MESSAGES
};

function normalizeLocale(input?: string | null): Locale {
  if (!input) return "en";
  const normalized = input.trim().toLowerCase().replace(/_/g, "-");
  return normalized.startsWith("zh") ? "zh-CN" : "en";
}

@Injectable({
  providedIn: "root"
})
export class I18nService {
  readonly locale = signal<Locale>("en");
  private unlisten?: UnlistenFn;
  private initialized = false;

  async init(): Promise<void> {
    if (this.initialized) return;
    this.initialized = true;

    let initial: Locale = normalizeLocale(typeof navigator !== "undefined" ? navigator.language : "en");
    try {
      const backendLang = await invoke<string>("get_language");
      initial = normalizeLocale(backendLang);
    } catch {
      // ignore outside Tauri webview
    }
    this.applyLocale(initial);

    try {
      this.unlisten = await listen<string>("app://language-changed", (event) => {
        this.applyLocale(normalizeLocale(event.payload));
      });
    } catch {
      // ignore outside Tauri webview
    }
  }

  t(key: EditorTranslationKey): string {
    return TRANSLATIONS[this.locale()][key];
  }

  private applyLocale(locale: Locale): void {
    this.locale.set(locale);
    if (typeof document !== "undefined") {
      document.documentElement.lang = locale;
      document.title = TRANSLATIONS[locale].title;
    }
  }

  dispose(): void {
    this.unlisten?.();
    this.unlisten = undefined;
  }
}
