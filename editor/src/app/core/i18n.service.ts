import { Injectable, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";

export type Locale = "ar" | "en" | "es" | "hi" | "zh-CN" | "zh-TW";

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

const ZH_TW_MESSAGES: Record<EditorTranslationKey, string> = {
  title: "編輯器",
  saveChangesTitle: "是否儲存所做的變更？",
  save: "儲存",
  reload: "重新載入",
  reloadTooltip: "從磁碟重新載入檔案",
  unsaved: "有未儲存的變更",
  dontSave: "不儲存",
  cancel: "取消",
  fileReloaded: "已從磁碟重新載入檔案",
  nothingChanged: "檔案內容未發生變化",
  fileSaved: "檔案儲存成功",
  minimize: "最小化",
  maximize: "最大化",
  restore: "還原",
  close: "關閉",
  // Smart editor toolbar
  outline: "大綱",
  outlineTooltip: "展開或收合設定結構大綱",
  snippets: "範本",
  snippetsTooltip: "插入 sing-box 1.14 設定片段",
  format: "格式化",
  formatTooltip: "使用 sing-box format 格式化（Shift+Alt+F）",
  formatSuccess: "已使用 sing-box 格式化",
  formatFailed: "格式化失敗：JSON 語法有誤",
  check: "驗證",
  checkTooltip: "執行 sing-box check 驗證設定（Ctrl+Shift+K）",
  checkPassed: "sing-box check 驗證通過",
  // Outline panel
  outlineTitle: "設定大綱",
  outlineEmpty: "有效的 JSON 設定結構將顯示於此",
  // Problems panel
  problemsTitle: "問題面板",
  problemsEmpty: "目前設定未發現任何問題。",
  filterAll: "全部",
  filterErrors: "錯誤",
  filterWarnings: "警告",
  fixAction: "一鍵修復",
  fixAllAction: "套用全部安全遷移",
  fixesApplied: "已套用遷移修復",
  migrationDocs: "遷移文件",
  // Status bar
  statusChecking: "驗證中...",
  statusValid: "設定有效",
  statusErrors: "錯誤",
  statusWarnings: "警告",
  schemaReady: "Schema",
  // Save guard
  saveGuardTitle: "目前設定存在驗證錯誤",
  saveGuardText: "sing-box check 偵測到錯誤，儲存無效設定可能導致執行中的代理熱重載失敗。",
  saveAnyway: "仍要儲存",
  cancelAndFix: "取消並修復"
};

const HI_MESSAGES: Record<EditorTranslationKey, string> = {
  title: "एडिटर",
  saveChangesTitle: "क्या आप किए गए परिवर्तन सहेजना चाहते हैं?",
  save: "सहेजें",
  reload: "पुनः लोड करें",
  reloadTooltip: "डिस्क से फ़ाइल पुनः लोड करें",
  unsaved: "असहेजे गए परिवर्तन",
  dontSave: "सहेजें नहीं",
  cancel: "रद्द करें",
  fileReloaded: "डिस्क से फ़ाइल पुनः लोड की गई",
  nothingChanged: "कुछ भी नहीं बदला है",
  fileSaved: "फ़ाइल सफलतापूर्वक सहेजी गई",
  minimize: "छोटा करें",
  maximize: "बड़ा करें",
  restore: "पुनर्स्थापित करें",
  close: "बंद करें",
  // Smart editor toolbar
  outline: "रूपरेखा",
  outlineTooltip: "कॉन्फ़िगरेशन रूपरेखा दिखाएँ या छिपाएँ",
  snippets: "स्निपेट्स",
  snippetsTooltip: "sing-box 1.14 कॉन्फ़िगरेशन स्निपेट डालें",
  format: "फ़ॉर्मेट",
  formatTooltip: "sing-box format से फ़ॉर्मेट करें (Shift+Alt+F)",
  formatSuccess: "sing-box से फ़ॉर्मेट किया गया",
  formatFailed: "फ़ॉर्मेट विफल: अमान्य JSON सिंटैक्स",
  check: "जाँचें",
  checkTooltip: "sing-box check चलाएँ (Ctrl+Shift+K)",
  checkPassed: "sing-box check सफल रहा",
  // Outline panel
  outlineTitle: "कॉन्फ़िग रूपरेखा",
  outlineEmpty: "मान्य JSON संरचना यहाँ दिखाई देगी",
  // Problems panel
  problemsTitle: "समस्याएँ",
  problemsEmpty: "इस कॉन्फ़िगरेशन में कोई समस्या नहीं मिली।",
  filterAll: "सभी",
  filterErrors: "त्रुटियाँ",
  filterWarnings: "चेतावनियाँ",
  fixAction: "त्वरित सुधार",
  fixAllAction: "सभी सुरक्षित सुधार लागू करें",
  fixesApplied: "माइग्रेशन सुधार लागू किए गए",
  migrationDocs: "माइग्रेशन गाइड",
  // Status bar
  statusChecking: "जाँच हो रही है...",
  statusValid: "मान्य",
  statusErrors: "त्रुटियाँ",
  statusWarnings: "चेतावनियाँ",
  schemaReady: "Schema",
  // Save guard
  saveGuardTitle: "कॉन्फ़िगरेशन में सत्यापन त्रुटियाँ हैं",
  saveGuardText: "sing-box check ने त्रुटियाँ बताई हैं। अमान्य सक्रिय प्रोफ़ाइल सहेजने से हॉट रीलोड विफल हो सकता है।",
  saveAnyway: "फिर भी सहेजें",
  cancelAndFix: "रद्द करें और सुधारें"
};

const ES_MESSAGES: Record<EditorTranslationKey, string> = {
  title: "Editor",
  saveChangesTitle: "¿Deseas guardar los cambios?",
  save: "Guardar",
  reload: "Recargar",
  reloadTooltip: "Recargar archivo desde el disco",
  unsaved: "Cambios sin guardar",
  dontSave: "No guardar",
  cancel: "Cancelar",
  fileReloaded: "Archivo recargado desde el disco",
  nothingChanged: "No ha cambiado nada",
  fileSaved: "Archivo guardado correctamente",
  minimize: "Minimizar",
  maximize: "Maximizar",
  restore: "Restaurar",
  close: "Cerrar",
  // Smart editor toolbar
  outline: "Esquema",
  outlineTooltip: "Alternar esquema de configuración",
  snippets: "Fragmentos",
  snippetsTooltip: "Insertar fragmento de configuración de sing-box 1.14",
  format: "Formatear",
  formatTooltip: "Formatear con sing-box format (Shift+Alt+F)",
  formatSuccess: "Formateado con sing-box",
  formatFailed: "Error al formatear: sintaxis JSON no válida",
  check: "Comprobar",
  checkTooltip: "Ejecutar sing-box check (Ctrl+Shift+K)",
  checkPassed: "sing-box check superado",
  // Outline panel
  outlineTitle: "Esquema de configuración",
  outlineEmpty: "La estructura JSON válida aparecerá aquí",
  // Problems panel
  problemsTitle: "Problemas",
  problemsEmpty: "No se detectaron problemas en esta configuración.",
  filterAll: "Todos",
  filterErrors: "Errores",
  filterWarnings: "Advertencias",
  fixAction: "Corrección rápida",
  fixAllAction: "Aplicar todas las correcciones seguras",
  fixesApplied: "Correcciones de migración aplicadas",
  migrationDocs: "Guía de migración",
  // Status bar
  statusChecking: "Comprobando...",
  statusValid: "Válido",
  statusErrors: "Errores",
  statusWarnings: "Advertencias",
  schemaReady: "Schema",
  // Save guard
  saveGuardTitle: "La configuración contiene errores de validación",
  saveGuardText: "sing-box check detectó errores. Guardar un perfil activo no válido puede hacer fallar la recarga en caliente.",
  saveAnyway: "Guardar de todos modos",
  cancelAndFix: "Cancelar y corregir"
};

const AR_MESSAGES: Record<EditorTranslationKey, string> = {
  title: "المحرر",
  saveChangesTitle: "هل تريد حفظ التغييرات؟",
  save: "حفظ",
  reload: "إعادة التحميل",
  reloadTooltip: "إعادة تحميل الملف من القرص",
  unsaved: "تغييرات غير محفوظة",
  dontSave: "عدم الحفظ",
  cancel: "إلغاء",
  fileReloaded: "تمت إعادة تحميل الملف من القرص",
  nothingChanged: "لم يتغير شيء",
  fileSaved: "تم حفظ الملف بنجاح",
  minimize: "تصغير",
  maximize: "تكبير",
  restore: "استعادة",
  close: "إغلاق",
  // Smart editor toolbar
  outline: "المخطط",
  outlineTooltip: "إظهار أو إخفاء مخطط الإعدادات",
  snippets: "المقتطفات",
  snippetsTooltip: "إدراج مقتطف إعداد لـ sing-box 1.14",
  format: "تنسيق",
  formatTooltip: "التنسيق باستخدام sing-box format (Shift+Alt+F)",
  formatSuccess: "تم التنسيق باستخدام sing-box",
  formatFailed: "فشل التنسيق: صيغة JSON غير صالحة",
  check: "فحص",
  checkTooltip: "تشغيل sing-box check (Ctrl+Shift+K)",
  checkPassed: "اجتاز فحص sing-box check بنجاح",
  // Outline panel
  outlineTitle: "مخطط الإعدادات",
  outlineEmpty: "ستظهر بنية JSON الصالحة هنا",
  // Problems panel
  problemsTitle: "المشكلات",
  problemsEmpty: "لم يتم اكتشاف أي مشكلات في هذا الإعداد.",
  filterAll: "الكل",
  filterErrors: "الأخطاء",
  filterWarnings: "التحذيرات",
  fixAction: "إصلاح سريع",
  fixAllAction: "تطبيق جميع الإصلاحات الآمنة",
  fixesApplied: "تم تطبيق إصلاحات الترحيل",
  migrationDocs: "دليل الترحيل",
  // Status bar
  statusChecking: "جارٍ الفحص...",
  statusValid: "صالح",
  statusErrors: "أخطاء",
  statusWarnings: "تحذيرات",
  schemaReady: "Schema",
  // Save guard
  saveGuardTitle: "يحتوي الإعداد على أخطاء تحقق",
  saveGuardText: "أبلغ sing-box check عن أخطاء. قد يؤدي حفظ ملف تعريف نشط غير صالح إلى فشل إعادة التحميل الفوري.",
  saveAnyway: "الحفظ على أي حال",
  cancelAndFix: "إلغاء وإصلاح"
};

const TRANSLATIONS: Record<Locale, Record<EditorTranslationKey, string>> = {
  ar: AR_MESSAGES,
  en: EN_MESSAGES,
  es: ES_MESSAGES,
  hi: HI_MESSAGES,
  "zh-CN": ZH_CN_MESSAGES,
  "zh-TW": ZH_TW_MESSAGES
};

function normalizeLocale(input?: string | null): Locale {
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
