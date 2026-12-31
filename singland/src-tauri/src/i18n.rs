use crate::editor;
use crate::settings::SettingsManager;
use crate::tray;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, State};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    Ar,
    En,
    Es,
    Hi,
    ZhCn,
    ZhTw,
}

impl Locale {
    pub fn from_code(code: &str) -> Self {
        let stripped = code
            .trim()
            .split(['.', '@'])
            .next()
            .unwrap_or("");
        let normalized = stripped.to_ascii_lowercase().replace('_', "-");
        let mut parts = normalized.split('-');
        let primary = parts.next().unwrap_or("");
        match primary {
            "ar" => Self::Ar,
            "es" => Self::Es,
            "hi" => Self::Hi,
            "zh" => {
                let subtags: Vec<&str> = parts.collect();
                if subtags.contains(&"hant") {
                    Self::ZhTw
                } else if subtags.contains(&"hans") {
                    Self::ZhCn
                } else if subtags.iter().any(|t| matches!(*t, "tw" | "hk" | "mo")) {
                    Self::ZhTw
                } else {
                    Self::ZhCn
                }
            }
            _ => Self::En,
        }
    }

    pub fn as_code(self) -> &'static str {
        match self {
            Self::Ar => "ar",
            Self::En => "en",
            Self::Es => "es",
            Self::Hi => "hi",
            Self::ZhCn => "zh-CN",
            Self::ZhTw => "zh-TW",
        }
    }

    pub fn strings(self) -> BackendStrings {
        match self {
            Self::Ar => BackendStrings {
                tray_open: "فتح",
                tray_quit: "خروج",
                tray_system_proxy: "وكيل النظام",
                tray_tun_mode: "وضع TUN",
                tray_check_updates: "التحقق من التحديثات",
                tray_mode_menu: "وضع الوكيل",
                tray_mode_rule: "القواعد",
                tray_mode_global: "شامل",
                tray_mode_direct: "مباشر",
                tray_core_start: "تشغيل النواة",
                tray_core_stop: "إيقاف النواة",
                tray_core_restart: "إعادة تشغيل النواة",
                tray_status_running: "يعمل",
                tray_status_starting: "جارٍ التشغيل...",
                tray_status_restarting: "جارٍ إعادة التشغيل...",
                tray_status_stopping: "جارٍ الإيقاف...",
                tray_status_stopped: "متوقف",
                tray_profiles_menu: "ملفات التكوين",
                tray_no_profiles: "لا توجد ملفات تكوين",
                tray_nodes_menu: "عقد الوكيل",
                tray_nodes_core_stopped: "النواة متوقفة",
                tray_nodes_empty: "لا توجد مجموعات قابلة للاختيار",
                tray_open_nodes: "فتح صفحة العقد...",
                tray_copy_terminal_proxy: "نسخ أمر وكيل الطرفية",
                notify_copied_title: "تم النسخ إلى الحافظة",
                notify_state_on: "مفعّل",
                notify_state_off: "معطّل",
                editor_title_prefix: "المحرر",
            },
            Self::En => BackendStrings {
                tray_open: "Open",
                tray_quit: "Quit",
                tray_system_proxy: "System Proxy",
                tray_tun_mode: "TUN Mode",
                tray_check_updates: "Check for Updates",
                tray_mode_menu: "Proxy Mode",
                tray_mode_rule: "Rule",
                tray_mode_global: "Global",
                tray_mode_direct: "Direct",
                tray_core_start: "Start Core",
                tray_core_stop: "Stop Core",
                tray_core_restart: "Restart Core",
                tray_status_running: "Running",
                tray_status_starting: "Starting...",
                tray_status_restarting: "Restarting...",
                tray_status_stopping: "Stopping...",
                tray_status_stopped: "Stopped",
                tray_profiles_menu: "Profiles",
                tray_no_profiles: "No profiles available",
                tray_nodes_menu: "Nodes",
                tray_nodes_core_stopped: "Core is stopped",
                tray_nodes_empty: "No selectable groups",
                tray_open_nodes: "Open Nodes...",
                tray_copy_terminal_proxy: "Copy Terminal Proxy Command",
                notify_copied_title: "Copied to Clipboard",
                notify_state_on: "ON",
                notify_state_off: "OFF",
                editor_title_prefix: "Editor",
            },
            Self::Es => BackendStrings {
                tray_open: "Abrir",
                tray_quit: "Salir",
                tray_system_proxy: "Proxy del sistema",
                tray_tun_mode: "Modo TUN",
                tray_check_updates: "Buscar actualizaciones",
                tray_mode_menu: "Modo proxy",
                tray_mode_rule: "Reglas",
                tray_mode_global: "Global",
                tray_mode_direct: "Directo",
                tray_core_start: "Iniciar núcleo",
                tray_core_stop: "Detener núcleo",
                tray_core_restart: "Reiniciar núcleo",
                tray_status_running: "En ejecución",
                tray_status_starting: "Iniciando...",
                tray_status_restarting: "Reiniciando...",
                tray_status_stopping: "Deteniendo...",
                tray_status_stopped: "Detenido",
                tray_profiles_menu: "Perfiles",
                tray_no_profiles: "Sin perfiles",
                tray_nodes_menu: "Nodos",
                tray_nodes_core_stopped: "El núcleo está detenido",
                tray_nodes_empty: "Sin grupos seleccionables",
                tray_open_nodes: "Abrir nodos...",
                tray_copy_terminal_proxy: "Copiar comando de proxy de terminal",
                notify_copied_title: "Copiado al portapapeles",
                notify_state_on: "Activado",
                notify_state_off: "Desactivado",
                editor_title_prefix: "Editor",
            },
            Self::Hi => BackendStrings {
                tray_open: "खोलें",
                tray_quit: "बाहर निकलें",
                tray_system_proxy: "सिस्टम प्रॉक्सी",
                tray_tun_mode: "TUN मोड",
                tray_check_updates: "अपडेट की जाँच करें",
                tray_mode_menu: "प्रॉक्सी मोड",
                tray_mode_rule: "नियम",
                tray_mode_global: "ग्लोबल",
                tray_mode_direct: "डायरेक्ट",
                tray_core_start: "कोर शुरू करें",
                tray_core_stop: "कोर बंद करें",
                tray_core_restart: "कोर पुनः शुरू करें",
                tray_status_running: "चालू",
                tray_status_starting: "शुरू हो रहा है...",
                tray_status_restarting: "पुनः शुरू हो रहा है...",
                tray_status_stopping: "बंद हो रहा है...",
                tray_status_stopped: "बंद",
                tray_profiles_menu: "प्रोफ़ाइल",
                tray_no_profiles: "कोई प्रोफ़ाइल नहीं",
                tray_nodes_menu: "नोड्स",
                tray_nodes_core_stopped: "कोर बंद है",
                tray_nodes_empty: "कोई चयन योग्य समूह नहीं",
                tray_open_nodes: "नोड्स खोलें...",
                tray_copy_terminal_proxy: "टर्मिनल प्रॉक्सी कमांड कॉपी करें",
                notify_copied_title: "क्लिपबोर्ड पर कॉपी किया गया",
                notify_state_on: "चालू",
                notify_state_off: "बंद",
                editor_title_prefix: "एडिटर",
            },
            Self::ZhCn => BackendStrings {
                tray_open: "打开",
                tray_quit: "退出",
                tray_system_proxy: "系统代理",
                tray_tun_mode: "TUN 模式",
                tray_check_updates: "检查更新",
                tray_mode_menu: "代理模式",
                tray_mode_rule: "规则",
                tray_mode_global: "全局",
                tray_mode_direct: "直连",
                tray_core_start: "启动内核",
                tray_core_stop: "停止内核",
                tray_core_restart: "重启内核",
                tray_status_running: "运行中",
                tray_status_starting: "启动中...",
                tray_status_restarting: "重启中...",
                tray_status_stopping: "停止中...",
                tray_status_stopped: "已停止",
                tray_profiles_menu: "配置文件",
                tray_no_profiles: "暂无配置",
                tray_nodes_menu: "代理节点",
                tray_nodes_core_stopped: "内核未运行",
                tray_nodes_empty: "暂无可切换分组",
                tray_open_nodes: "打开节点页...",
                tray_copy_terminal_proxy: "复制终端代理命令",
                notify_copied_title: "已复制到剪贴板",
                notify_state_on: "已开启",
                notify_state_off: "已关闭",
                editor_title_prefix: "编辑器",
            },
            Self::ZhTw => BackendStrings {
                tray_open: "開啟",
                tray_quit: "結束",
                tray_system_proxy: "系統代理",
                tray_tun_mode: "TUN 模式",
                tray_check_updates: "檢查更新",
                tray_mode_menu: "代理模式",
                tray_mode_rule: "規則",
                tray_mode_global: "全域",
                tray_mode_direct: "直連",
                tray_core_start: "啟動核心",
                tray_core_stop: "停止核心",
                tray_core_restart: "重新啟動核心",
                tray_status_running: "執行中",
                tray_status_starting: "啟動中...",
                tray_status_restarting: "重新啟動中...",
                tray_status_stopping: "停止中...",
                tray_status_stopped: "已停止",
                tray_profiles_menu: "設定檔",
                tray_no_profiles: "尚無設定檔",
                tray_nodes_menu: "代理節點",
                tray_nodes_core_stopped: "核心未執行",
                tray_nodes_empty: "尚無可切換群組",
                tray_open_nodes: "開啟節點頁...",
                tray_copy_terminal_proxy: "複製終端機代理命令",
                notify_copied_title: "已複製到剪貼簿",
                notify_state_on: "已開啟",
                notify_state_off: "已關閉",
                editor_title_prefix: "編輯器",
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BackendStrings {
    pub tray_open: &'static str,
    pub tray_quit: &'static str,
    pub tray_system_proxy: &'static str,
    pub tray_tun_mode: &'static str,
    pub tray_check_updates: &'static str,
    pub tray_mode_menu: &'static str,
    pub tray_mode_rule: &'static str,
    pub tray_mode_global: &'static str,
    pub tray_mode_direct: &'static str,
    pub tray_core_start: &'static str,
    pub tray_core_stop: &'static str,
    pub tray_core_restart: &'static str,
    pub tray_status_running: &'static str,
    pub tray_status_starting: &'static str,
    pub tray_status_restarting: &'static str,
    pub tray_status_stopping: &'static str,
    pub tray_status_stopped: &'static str,
    pub tray_profiles_menu: &'static str,
    pub tray_no_profiles: &'static str,
    pub tray_nodes_menu: &'static str,
    pub tray_nodes_core_stopped: &'static str,
    pub tray_nodes_empty: &'static str,
    pub tray_open_nodes: &'static str,
    pub tray_copy_terminal_proxy: &'static str,
    pub notify_copied_title: &'static str,
    pub notify_state_on: &'static str,
    pub notify_state_off: &'static str,
    pub editor_title_prefix: &'static str,
}

pub struct I18nState {
    locale: Mutex<Locale>,
}

impl I18nState {
    pub fn new(settings: &SettingsManager) -> Self {
        let locale = match settings.get_string("language") {
            Some(code) if !code.trim().is_empty() && !code.trim().eq_ignore_ascii_case("system") => {
                Locale::from_code(&code)
            }
            _ => detect_system_locale(),
        };
        Self {
            locale: Mutex::new(locale),
        }
    }

    pub fn current(&self) -> Locale {
        self.locale.lock().map(|g| *g).unwrap_or(Locale::En)
    }

    pub fn set(&self, locale: Locale) -> Locale {
        if let Ok(mut guard) = self.locale.lock() {
            *guard = locale;
        }
        locale
    }
}

fn detect_system_locale() -> Locale {
    if let Some(os_locale) = tauri_plugin_os::locale() {
        if !os_locale.trim().is_empty() {
            return Locale::from_code(&os_locale);
        }
    }
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(key) {
            if !val.trim().is_empty() {
                return Locale::from_code(&val);
            }
        }
    }
    Locale::En
}

#[tauri::command]
pub fn get_language(i18n: State<'_, I18nState>) -> String {
    i18n.current().as_code().to_string()
}

#[tauri::command]
pub fn set_language(
    language: String,
    app: AppHandle,
    i18n: State<'_, I18nState>,
) -> Result<String, String> {
    let locale = i18n.set(Locale::from_code(&language));
    tray::update_tray_menu(&app, locale).map_err(|e| e.to_string())?;
    editor::update_open_editors_locale(&app, locale);
    let _ = app.emit("app://language-changed", locale.as_code());
    Ok(locale.as_code().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_supported_locales() {
        assert_eq!(Locale::from_code("zh-CN"), Locale::ZhCn);
        assert_eq!(Locale::from_code("zh_cn"), Locale::ZhCn);
        assert_eq!(Locale::from_code("zh-Hans"), Locale::ZhCn);
        assert_eq!(Locale::from_code("zh-Hans-HK"), Locale::ZhCn);
        assert_eq!(Locale::from_code("zh-TW"), Locale::ZhTw);
        assert_eq!(Locale::from_code("zh_TW.UTF-8"), Locale::ZhTw);
        assert_eq!(Locale::from_code("zh-HK"), Locale::ZhTw);
        assert_eq!(Locale::from_code("zh-MO"), Locale::ZhTw);
        assert_eq!(Locale::from_code("zh-Hant"), Locale::ZhTw);
        assert_eq!(Locale::from_code("zh-Hant-TW"), Locale::ZhTw);
        assert_eq!(Locale::from_code("en"), Locale::En);
        assert_eq!(Locale::from_code("en-US"), Locale::En);
        assert_eq!(Locale::from_code("hi"), Locale::Hi);
        assert_eq!(Locale::from_code("hi_IN.UTF-8"), Locale::Hi);
        assert_eq!(Locale::from_code("es"), Locale::Es);
        assert_eq!(Locale::from_code("es-MX"), Locale::Es);
        assert_eq!(Locale::from_code("es_ES@euro"), Locale::Es);
        assert_eq!(Locale::from_code("ar"), Locale::Ar);
        assert_eq!(Locale::from_code("ar-SA"), Locale::Ar);
        assert_eq!(Locale::from_code("ar_EG.UTF-8"), Locale::Ar);
        assert_eq!(Locale::from_code("est"), Locale::En);
        assert_eq!(Locale::from_code("fr-FR"), Locale::En);
    }

    #[test]
    fn returns_localized_strings() {
        assert_eq!(Locale::En.strings().tray_open, "Open");
        assert_eq!(Locale::ZhCn.strings().tray_open, "打开");
        assert_eq!(Locale::ZhTw.strings().tray_open, "開啟");
        assert_eq!(Locale::Hi.strings().tray_open, "खोलें");
        assert_eq!(Locale::Es.strings().tray_open, "Abrir");
        assert_eq!(Locale::Ar.strings().tray_open, "فتح");

        assert_eq!(Locale::En.strings().tray_system_proxy, "System Proxy");
        assert_eq!(Locale::ZhCn.strings().tray_system_proxy, "系统代理");
        assert_eq!(Locale::ZhTw.strings().tray_system_proxy, "系統代理");
        assert_eq!(Locale::Hi.strings().tray_system_proxy, "सिस्टम प्रॉक्सी");
        assert_eq!(Locale::Es.strings().tray_system_proxy, "Proxy del sistema");
        assert_eq!(Locale::Ar.strings().tray_system_proxy, "وكيل النظام");

        assert_eq!(Locale::En.strings().tray_check_updates, "Check for Updates");
        assert_eq!(Locale::ZhCn.strings().tray_check_updates, "检查更新");
        assert_eq!(Locale::ZhTw.strings().tray_check_updates, "檢查更新");
        assert_eq!(Locale::Hi.strings().tray_check_updates, "अपडेट की जाँच करें");
        assert_eq!(Locale::Es.strings().tray_check_updates, "Buscar actualizaciones");
        assert_eq!(Locale::Ar.strings().tray_check_updates, "التحقق من التحديثات");

        assert_eq!(Locale::En.strings().editor_title_prefix, "Editor");
        assert_eq!(Locale::ZhCn.strings().editor_title_prefix, "编辑器");
        assert_eq!(Locale::ZhTw.strings().editor_title_prefix, "編輯器");
        assert_eq!(Locale::Hi.strings().editor_title_prefix, "एडिटर");
        assert_eq!(Locale::Es.strings().editor_title_prefix, "Editor");
        assert_eq!(Locale::Ar.strings().editor_title_prefix, "المحرر");
    }
}
