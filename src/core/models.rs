use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const FAVORITE_TAB: &str = "FAVORITES";
pub const GAME_CATEGORY: &str = "GAMES";
pub const APP_CATEGORY: &str = "APPS";
pub const TABS: [&str; 3] = [FAVORITE_TAB, GAME_CATEGORY, APP_CATEGORY];
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

fn default_category() -> String {
    APP_CATEGORY.to_string()
}

fn default_tab() -> String {
    FAVORITE_TAB.to_string()
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct LauncherItem {
    #[serde(default = "Uuid::new_v4")]
    pub id: Uuid,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub executable_path: String,
    #[serde(default)]
    pub icon_path: String,
    #[serde(default)]
    pub is_favorite: bool,
    #[serde(default)]
    pub order: i32,
    #[serde(default = "default_category")]
    pub category: String,
}

impl Default for LauncherItem {
    fn default() -> Self {
        Self {
            id: Uuid::new_v4(),
            name: String::new(),
            executable_path: String::new(),
            icon_path: String::new(),
            is_favorite: false,
            order: 0,
            category: default_category(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct LauncherSettings {
    #[serde(default)]
    pub launchers: Vec<LauncherItem>,
    #[serde(default = "default_tab")]
    pub default_tab: String,
    #[serde(default)]
    pub is_light_theme: bool,
    #[serde(default = "default_true")]
    pub open_fullscreen_on_startup: bool,
    #[serde(default)]
    pub minimize_after_launch: bool,
}

impl Default for LauncherSettings {
    fn default() -> Self {
        Self {
            launchers: Vec::new(),
            default_tab: default_tab(),
            is_light_theme: false,
            open_fullscreen_on_startup: true,
            minimize_after_launch: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanOptions {
    pub scan_start_menu_and_desktop: bool,
    pub scan_user_profile: bool,
    pub scan_registry: bool,
    pub scan_drives: bool,
    pub scan_recent_software: bool,
    pub custom_path: String,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            scan_start_menu_and_desktop: true,
            scan_user_profile: true,
            scan_registry: true,
            scan_drives: false,
            scan_recent_software: true,
            custom_path: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanCandidate {
    pub name: String,
    pub executable_path: String,
    pub category: String,
    pub source: String,
    pub drive: String,
    pub icon_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanResultItem {
    pub candidate: ScanCandidate,
    pub is_selected: bool,
    pub icon_path: String,
}

impl ScanResultItem {
    pub fn from_candidate(candidate: ScanCandidate, default_icon: String) -> Self {
        let icon_path = if candidate.icon_path.trim().is_empty() {
            default_icon
        } else {
            candidate.icon_path.clone()
        };
        Self {
            candidate,
            is_selected: false,
            icon_path,
        }
    }
}

pub fn is_favorite_tab_empty(
    is_settings_page: bool,
    active_tab: &str,
    launchers: &[LauncherItem],
) -> bool {
    !is_settings_page
        && active_tab.eq_ignore_ascii_case(FAVORITE_TAB)
        && !launchers.iter().any(|item| item.is_favorite)
}
