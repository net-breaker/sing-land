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
  close: "Close",
  // Smart editor toolbar
  outline: "Outline",
  outlineTooltip: "Toggle configuration outline",
  snippets: "Snippets",
  snippetsTooltip: "Insert sing-box 1.14 configuration snippet",
  format: "Format",
  formatTooltip: "Format with sing-box format (Shift+Alt+F)",
  formatSuccess: "Formatted with sing-box",
  formatFailed: "Format failed: invalid JSON syntax",
  check: "Check",
  checkTooltip: "Run sing-box check (Ctrl+Shift+K)",
  checkPassed: "sing-box check passed",
  // Outline panel
  outlineTitle: "Config Outline",
  outlineEmpty: "Valid JSON structure will appear here",
  // Problems panel
  problemsTitle: "Problems",
  problemsEmpty: "No problems detected in this configuration.",
  filterAll: "All",
  filterErrors: "Errors",
  filterWarnings: "Warnings",
  fixAction: "Quick Fix",
  fixAllAction: "Apply All Safe Fixes",
  fixesApplied: "Migration fixes applied",
  migrationDocs: "Migration Guide",
  // Status bar
  statusChecking: "Checking...",
  statusValid: "Valid",
  statusErrors: "Errors",
  statusWarnings: "Warnings",
  schemaReady: "Schema",
  // Save guard
  saveGuardTitle: "Configuration has validation errors",
  saveGuardText: "sing-box check reported errors. Saving an invalid active profile may fail hot reload.",
  saveAnyway: "Save Anyway",
  cancelAndFix: "Cancel & Fix"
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
  close: "关闭",
  // Smart editor toolbar
  outline: "大纲",
  outlineTooltip: "展开或收起配置结构大纲",
  snippets: "模板",
  snippetsTooltip: "插入 sing-box 1.14 配置片段",
  format: "格式化",
  formatTooltip: "使用 sing-box format 格式化（Shift+Alt+F）",
  formatSuccess: "已使用 sing-box 格式化",
  formatFailed: "格式化失败：JSON 语法有误",
  check: "校验",
  checkTooltip: "运行 sing-box check 校验配置（Ctrl+Shift+K）",
  checkPassed: "sing-box check 校验通过",
  // Outline panel
  outlineTitle: "配置大纲",
  outlineEmpty: "有效的 JSON 配置结构将显示在此处",
  // Problems panel
  problemsTitle: "问题面板",
  problemsEmpty: "当前配置未发现任何问题。",
  filterAll: "全部",
  filterErrors: "错误",
  filterWarnings: "警告",
  fixAction: "一键修复",
  fixAllAction: "应用全部安全迁移",
  fixesApplied: "已应用迁移修复",
  migrationDocs: "迁移文档",
  // Status bar
  statusChecking: "校验中...",
  statusValid: "配置有效",
  statusErrors: "错误",
  statusWarnings: "警告",
  schemaReady: "Schema",
  // Save guard
  saveGuardTitle: "当前配置存在校验错误",
  saveGuardText: "sing-box check 检测到错误，保存无效配置可能导致运行中的代理热重载失败。",
  saveAnyway: "仍要保存",
  cancelAndFix: "取消并修复"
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

    let initial: Locale = normalizeLocale(
      typeof navigator !== "undefined" ? navigator.language : "en"
    );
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
