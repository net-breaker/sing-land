use crate::editor;
use crate::settings::SettingsManager;
use crate::tray;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, State};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    En,
    ZhCn,
}

impl Locale {
    pub fn from_code(code: &str) -> Self {
        let normalized = code.trim().to_ascii_lowercase().replace('_', "-");
        if normalized.starts_with("zh") {
            Self::ZhCn
        } else {
            Self::En
        }
    }

    pub fn as_code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::ZhCn => "zh-CN",
        }
    }

    pub fn strings(self) -> BackendStrings {
        match self {
            Self::En => BackendStrings {
                tray_open: "Open",
                tray_quit: "Quit",
                tray_system_proxy: "System Proxy",
                tray_check_updates: "Check for Updates",
                tray_mode_menu: "Proxy Mode",
                tray_mode_rule: "Rule",
                tray_mode_global: "Global",
                tray_mode_direct: "Direct",
                editor_title_prefix: "Editor",
            },
            Self::ZhCn => BackendStrings {
                tray_open: "打开",
                tray_quit: "退出",
                tray_system_proxy: "系统代理",
                tray_check_updates: "检查更新",
                tray_mode_menu: "代理模式",
                tray_mode_rule: "规则",
                tray_mode_global: "全局",
                tray_mode_direct: "直连",
                editor_title_prefix: "编辑器",
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BackendStrings {
    pub tray_open: &'static str,
    pub tray_quit: &'static str,
    pub tray_system_proxy: &'static str,
    pub tray_check_updates: &'static str,
    pub tray_mode_menu: &'static str,
    pub tray_mode_rule: &'static str,
    pub tray_mode_global: &'static str,
    pub tray_mode_direct: &'static str,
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
        assert_eq!(Locale::from_code("en"), Locale::En);
        assert_eq!(Locale::from_code("en-US"), Locale::En);
        assert_eq!(Locale::from_code("fr-FR"), Locale::En);
    }

    #[test]
    fn returns_localized_strings() {
        assert_eq!(Locale::En.strings().tray_open, "Open");
        assert_eq!(Locale::ZhCn.strings().tray_open, "打开");
        assert_eq!(Locale::En.strings().tray_system_proxy, "System Proxy");
        assert_eq!(Locale::ZhCn.strings().tray_system_proxy, "系统代理");
        assert_eq!(Locale::En.strings().tray_check_updates, "Check for Updates");
        assert_eq!(Locale::ZhCn.strings().tray_check_updates, "检查更新");
        assert_eq!(Locale::En.strings().editor_title_prefix, "Editor");
        assert_eq!(Locale::ZhCn.strings().editor_title_prefix, "编辑器");
    }
}
