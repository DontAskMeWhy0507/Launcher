use crate::core::models::{
    APP_CATEGORY, APP_VERSION, FAVORITE_TAB, GAME_CATEGORY, LauncherItem, LauncherSettings,
    ScanCandidate, ScanOptions, ScanResultItem, TABS, is_favorite_tab_empty,
};
use crate::core::normalization::{normalize_category, normalize_tab};
use crate::core::paths;
use crate::core::scanner::{
    existing_launcher_keys, filter_new_candidates, find_installed_launcher_candidates,
};
use crate::core::settings::SettingsStore;
use crate::core::updater::{self, GitHubReleaseAsset};
use crate::core::validation::{clean_user_file_input, is_valid_item, looks_like_shell_command};
use crate::core::version::{
    format_release_version, format_version, format_version_number, parse_version,
};
use crate::platform::PlatformEvent;
use crate::platform::icon_extractor;
use crate::platform::icon_resample;
use crate::platform::lnk_parser;
use crate::platform::shell_launch;
use crate::platform::startup;
use crate::platform::win32_window::NativeWindowHandle;
use crate::ui::ripple_overlay::RippleOverlay;
use crate::ui::theme::ThemePalette;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AppContext, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Pixels, Point, Render, Styled, Subscription, Window, div,
    image_cache, retain_all,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedReceiver;
use uuid::Uuid;

fn tokio_rt() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("Failed to create tokio runtime")
    })
}

#[derive(Debug, Clone)]
pub enum ContextMenuKind {
    Card { item_id: Uuid, position: Point<Pixels> },
    Fab { position: Point<Pixels> },
}

#[derive(Debug, Clone)]
pub enum ActiveDialog {
    Message {
        title: String,
        message: String,
    },
    ConfirmDelete {
        item_id: Uuid,
        name: String,
    },
    ConfirmClean {
        invalid_ids: Vec<Uuid>,
        message: String,
    },
    EditLauncher {
        item_id: Uuid,
        category: String,
        error: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub struct DraggedLauncher {
    pub id: Uuid,
    pub name: String,
    pub icon_path: PathBuf,
}

pub struct DragPreview {
    pub name: String,
    pub icon_path: PathBuf,
}

impl Render for DragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        crate::ui::launcher_card::render_drag_shadow(&self.name, &self.icon_path)
    }
}

pub struct LauncherApp {
    store: SettingsStore,
    save_lock: Arc<Mutex<()>>,
    pub launchers: Vec<LauncherItem>,
    pub active_tab: String,
    pub search_text: String,
    pub is_light_theme: bool,
    pub open_fullscreen_on_startup: bool,
    pub minimize_after_launch: bool,
    pub start_with_windows: bool,
    pub is_settings_page: bool,

    // Cached icon paths (avoids per-frame fs::exists syscalls)
    default_icon_path: PathBuf,
    icon_path_cache: HashMap<String, PathBuf>,
    sized_icon_cache: HashMap<PathBuf, PathBuf>,
    sized_icon_px: u32,
    sized_icon_job_running: bool,

    // Scan state
    pub is_scanning: bool,
    pub scan_options: ScanOptions,
    pub scan_results: Vec<ScanResultItem>,
    pub scan_status: String,
    scan_cancel: Option<Arc<AtomicBool>>,

    // Update state
    pub is_updating: bool,
    pub update_status: String,
    pub has_update: bool,
    pending_update_installer: Option<GitHubReleaseAsset>,
    pending_update_version: String,

    // UI / Interaction state
    pub focused_item_id: Option<Uuid>,
    pub dragging_item_id: Option<Uuid>,

    pub ripple_overlay: Entity<RippleOverlay>,
    pub context_menu: Option<ContextMenuKind>,
    pub dialog: Option<ActiveDialog>,
    pub root_focus: FocusHandle,

    pub explicit_exit: Arc<AtomicBool>,
    pub native_hwnd: Option<NativeWindowHandle>,
    pub start_in_background: bool,

    // Inputs
    pub search_input: Entity<InputState>,
    pub scan_path_input: Entity<InputState>,
    pub edit_name_input: Entity<InputState>,
    pub edit_path_input: Entity<InputState>,
    _subscriptions: Vec<Subscription>,

    save_debounce_seq: u64,
    is_initializing: bool,
}

impl LauncherApp {
    pub fn new(
        start_in_background: bool,
        explicit_exit: Arc<AtomicBool>,
        mut event_rx: UnboundedReceiver<PlatformEvent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let store = SettingsStore::default();
        let loaded = store.load().unwrap_or_default();

        let _ = normalize_tab(Some(&loaded.default_tab));
        let mut should_save_norm = loaded.default_tab != FAVORITE_TAB;

        let mut launchers = loaded.launchers;
        launchers.sort_by_key(|item| item.order);
        for item in &mut launchers {
            let norm_cat = normalize_category(Some(&item.category));
            if item.category != norm_cat {
                item.category = norm_cat.to_string();
                should_save_norm = true;
            }
        }

        let is_light_theme = loaded.is_light_theme;
        Theme::change(
            if is_light_theme {
                ThemeMode::Light
            } else {
                ThemeMode::Dark
            },
            Some(window),
            cx,
        );

        let native_hwnd = NativeWindowHandle::from_gpui_window(window);
        if let Some(hwnd) = native_hwnd {
            hwnd.apply_round_corners();
            if start_in_background {
                hwnd.hide_to_tray();
            } else if loaded.open_fullscreen_on_startup {
                hwnd.maximize();
            }
        }

        let default_icon_path = paths::default_icon_path();
        let mut icon_path_cache = HashMap::with_capacity(launchers.len());
        for item in &launchers {
            let key = item.icon_path.trim().to_string();
            if !key.is_empty() && !icon_path_cache.contains_key(&key) {
                let resolved =
                    paths::resolve_icon_path(&key).unwrap_or_else(|| default_icon_path.clone());
                icon_path_cache.insert(key, resolved);
            }
        }

        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search applications or games..."));
        let scan_path_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Custom scan path (e.g., D:\\Games)"));
        let edit_name_input = cx.new(|cx| InputState::new(window, cx));
        let edit_path_input = cx.new(|cx| InputState::new(window, cx));
        let ripple_overlay = cx.new(|_| RippleOverlay::default());
        let root_focus = cx.focus_handle();

        let mut subscriptions = Vec::new();
        subscriptions.push(cx.subscribe(&search_input, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.search_text = input.read(cx).value().to_string();
                cx.notify();
            }
        }));
        subscriptions.push(cx.subscribe(&scan_path_input, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.scan_options.custom_path = input.read(cx).value().to_string();
                cx.notify();
            }
        }));

        let mut app = Self {
            store,
            save_lock: Arc::new(Mutex::new(())),
            launchers,
            active_tab: FAVORITE_TAB.to_string(),
            search_text: String::new(),
            is_light_theme,
            open_fullscreen_on_startup: loaded.open_fullscreen_on_startup,
            minimize_after_launch: loaded.minimize_after_launch,
            start_with_windows: false,
            is_settings_page: false,
            default_icon_path,
            icon_path_cache,
            sized_icon_cache: HashMap::new(),
            sized_icon_px: 0,
            sized_icon_job_running: false,
            is_scanning: false,
            scan_options: ScanOptions::default(),
            scan_results: Vec::new(),
            scan_status: "Scan has not started.".to_string(),
            scan_cancel: None,
            is_updating: false,
            update_status: "Ready to check for updates.".to_string(),
            has_update: false,
            pending_update_installer: None,
            pending_update_version: String::new(),
            focused_item_id: None,
            dragging_item_id: None,
            ripple_overlay,
            context_menu: None,
            dialog: None,
            root_focus: root_focus.clone(),
            explicit_exit,
            native_hwnd,
            start_in_background,
            search_input,
            scan_path_input,
            edit_name_input,
            edit_path_input,
            _subscriptions: subscriptions,
            save_debounce_seq: 0,
            is_initializing: true,
        };

        app.is_initializing = false;
        if should_save_norm {
            app.save_now(cx);
        }
        window.focus(&root_focus, cx);

        // Load Windows startup registry state asynchronously
        cx.spawn(async move |this, cx| {
            let enabled = cx
                .background_executor()
                .spawn(async move { startup::is_startup_enabled() })
                .await;
            let _ = this.update(cx, |state, cx| {
                state.start_with_windows = enabled;
                cx.notify();
            });
        })
        .detach();

        // Best-effort startup icon repair
        app.spawn_repair_missing_icons(cx);

        // Event-driven platform event listener (zero idle polling!)
        cx.spawn_in(window, async move |this, cx| {
            while let Some(first) = event_rx.recv().await {
                let mut batch = vec![first];
                while let Ok(more) = event_rx.try_recv() {
                    batch.push(more);
                }

                let mut show_requested = false;
                let mut exit_requested = false;
                for ev in batch {
                    match ev {
                        PlatformEvent::ShowWindow => show_requested = true,
                        PlatformEvent::ExitApp => exit_requested = true,
                    }
                }

                if exit_requested {
                    let _ = this.update(cx, |state, cx| {
                        state.explicit_exit.store(true, Ordering::SeqCst);
                        cx.quit();
                    });
                    break;
                }

                let alive = this.update_in(cx, |state, window, cx| {
                    if show_requested {
                        state.bring_to_front();
                        window.activate_window();
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();

        app
    }

    pub fn palette(&self) -> ThemePalette {
        ThemePalette::for_theme(self.is_light_theme)
    }

    pub fn cached_icon_path(&self, raw: &str) -> PathBuf {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return self.default_icon_path.clone();
        }
        self.icon_path_cache
            .get(trimmed)
            .cloned()
            .unwrap_or_else(|| self.default_icon_path.clone())
    }

    fn cache_icon_path(&mut self, raw: &str) {
        let trimmed = raw.trim();
        if trimmed.is_empty() || self.icon_path_cache.contains_key(trimmed) {
            return;
        }
        let resolved = paths::resolve_icon_path(trimmed)
            .unwrap_or_else(|| self.default_icon_path.clone());
        self.icon_path_cache.insert(trimmed.to_string(), resolved);
    }

    pub fn display_icon_path(&self, raw: &str) -> PathBuf {
        let src = self.cached_icon_path(raw);
        self.sized_icon_cache.get(&src).cloned().unwrap_or(src)
    }

    fn ensure_sized_icons(&mut self, px: u32, cx: &mut Context<Self>) {
        if px == 0 {
            return;
        }
        if px != self.sized_icon_px {
            self.sized_icon_cache.clear();
            self.sized_icon_px = px;
        }
        if self.sized_icon_job_running {
            return;
        }

        let mut seen = HashSet::new();
        let mut pending = Vec::new();
        for item in &self.launchers {
            let src = self.cached_icon_path(&item.icon_path);
            if !self.sized_icon_cache.contains_key(&src) && seen.insert(src.clone()) {
                pending.push(src);
            }
        }
        if pending.is_empty() {
            return;
        }

        self.sized_icon_job_running = true;
        cx.spawn(async move |this, cx| {
            let results = cx
                .background_executor()
                .spawn(async move {
                    pending
                        .into_iter()
                        .map(|src| {
                            let dst = icon_resample::ensure_sized_icon(&src, px);
                            (src, dst)
                        })
                        .collect::<Vec<_>>()
                })
                .await;

            let _ = this.update(cx, |state, cx| {
                state.sized_icon_job_running = false;
                if state.sized_icon_px == px {
                    for (src, opt_dst) in results {
                        let resolved = opt_dst.unwrap_or_else(|| src.clone());
                        state.sized_icon_cache.insert(src, resolved);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn current_version_badge(&self) -> String {
        let parsed = parse_version(Some(APP_VERSION));
        let num = format_version_number(parsed.as_ref()).unwrap_or_else(|| "5.0.0".to_string());
        format!("v{num}")
    }

    pub fn filtered_launcher_indices(&self) -> Vec<usize> {
        let query = self.search_text.trim().to_lowercase();
        self.launchers
            .iter()
            .enumerate()
            .filter_map(|(idx, item)| {
                if !query.is_empty() {
                    return item.name.to_lowercase().contains(&query).then_some(idx);
                }
                let matches_tab = match self.active_tab.as_str() {
                    FAVORITE_TAB => item.is_favorite,
                    GAME_CATEGORY => item.category.eq_ignore_ascii_case(GAME_CATEGORY),
                    _ => item.category.eq_ignore_ascii_case(APP_CATEGORY),
                };
                matches_tab.then_some(idx)
            })
            .collect()
    }

    pub fn is_favorite_empty(&self) -> bool {
        is_favorite_tab_empty(self.is_settings_page, &self.active_tab, &self.launchers)
    }

    pub fn bring_to_front(&self) {
        if let Some(hwnd) = self.native_hwnd {
            hwnd.bring_to_front();
        }
    }

    pub fn hide_to_tray(&mut self, cx: &mut Context<Self>) {
        self.context_menu = None;
        if let Some(hwnd) = self.native_hwnd {
            hwnd.hide_to_tray();
        }
        cx.notify();
    }

    pub fn minimize_window(&self) {
        if let Some(hwnd) = self.native_hwnd {
            hwnd.minimize();
        }
    }

    pub fn toggle_maximize(&self) {
        if let Some(hwnd) = self.native_hwnd {
            hwnd.toggle_maximize();
        }
    }

    pub fn select_tab(&mut self, tab: &str, cx: &mut Context<Self>) {
        self.active_tab = tab.to_string();
        self.is_settings_page = false;
        self.context_menu = None;
        self.schedule_debounced_save(cx);
        cx.notify();
    }

    pub fn open_settings(&mut self, cx: &mut Context<Self>) {
        self.is_settings_page = true;
        self.context_menu = None;
        cx.notify();
    }

    pub fn close_settings(&mut self, cx: &mut Context<Self>) {
        self.is_settings_page = false;
        self.context_menu = None;
        cx.notify();
    }

    pub fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_text.clear();
        self.search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.search_input.focus_handle(cx);
        window.focus(&handle, cx);
    }

    pub fn toggle_theme(&mut self, checked: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.is_light_theme = checked;
        Theme::change(
            if checked {
                ThemeMode::Light
            } else {
                ThemeMode::Dark
            },
            Some(window),
            cx,
        );
        self.save_now(cx);
        cx.notify();
    }

    pub fn toggle_start_with_windows(&mut self, checked: bool, cx: &mut Context<Self>) {
        self.start_with_windows = checked;
        cx.background_executor()
            .spawn(async move {
                startup::set_startup_enabled(checked);
            })
            .detach();
        cx.notify();
    }

    pub fn toggle_fullscreen_startup(&mut self, checked: bool, cx: &mut Context<Self>) {
        self.open_fullscreen_on_startup = checked;
        if checked && let Some(hwnd) = self.native_hwnd {
            hwnd.maximize();
        }
        self.save_now(cx);
        cx.notify();
    }

    pub fn toggle_minimize_after_launch(&mut self, checked: bool, cx: &mut Context<Self>) {
        self.minimize_after_launch = checked;
        self.save_now(cx);
        cx.notify();
    }

    pub fn launch_item(&mut self, item: &LauncherItem, cx: &mut Context<Self>) {
        self.context_menu = None;
        self.focused_item_id = None;
        self.ripple_overlay.update(cx, |r, cx| r.trigger(cx));
        cx.notify();

        let item_clone = item.clone();
        let minimize_after = self.minimize_after_launch;
        let hwnd = self.native_hwnd;

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { shell_launch::launch_item(&item_clone) })
                .await;

            if minimize_after
                && res.is_ok()
                && let Some(h) = hwnd
            {
                h.minimize();
            }

            if let Err(err) = res {
                let _ = this.update(cx, |state, cx| {
                    state.dialog = Some(ActiveDialog::Message {
                        title: "Launcher".to_string(),
                        message: err,
                    });
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn open_file_location(&mut self, item: &LauncherItem, cx: &mut Context<Self>) {
        self.context_menu = None;
        let item_clone = item.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { shell_launch::open_file_location(&item_clone) })
                .await;
            if let Err(err) = res {
                let _ = this.update(cx, |state, cx| {
                    state.dialog = Some(ActiveDialog::Message {
                        title: "Launcher".to_string(),
                        message: err,
                    });
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn add_file_prompt(&mut self, cx: &mut Context<Self>) {
        self.context_menu = None;
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move {
                    rfd::FileDialog::new()
                        .set_title("Select shortcut or executable")
                        .add_filter("Shortcut/Executable (*.lnk;*.exe)", &["lnk", "exe"])
                        .add_filter("All files (*.*)", &["*"])
                        .pick_file()
                })
                .await;

            if let Some(path) = picked {
                let path_str = path.to_string_lossy().to_string();
                let _ = this.update(cx, |state, cx| {
                    state.add_file(&path_str, None, cx);
                });
            }
        })
        .detach();
    }

    pub fn add_folder_prompt(&mut self, cx: &mut Context<Self>) {
        self.context_menu = None;
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move {
                    rfd::FileDialog::new()
                        .set_title("Select folder to add to launcher")
                        .pick_folder()
                })
                .await;

            if let Some(path) = picked {
                let path_str = path.to_string_lossy().to_string();
                let _ = this.update(cx, |state, cx| {
                    state.add_file(&path_str, None, cx);
                });
            }
        })
        .detach();
    }

    pub fn add_calculator(&mut self, cx: &mut Context<Self>) {
        self.context_menu = None;
        let system_dir = std::env::var("SystemRoot")
            .map(|r| Path::new(&r).join("System32\\calc.exe"))
            .unwrap_or_else(|_| Path::new(r"C:\Windows\System32\calc.exe").to_path_buf());
        let path_str = if system_dir.exists() {
            system_dir.to_string_lossy().to_string()
        } else {
            "calc.exe".to_string()
        };
        self.add_file(&path_str, Some("CALCULATOR"), cx);
    }

    pub fn add_clock(&mut self, cx: &mut Context<Self>) {
        self.context_menu = None;
        self.add_file("ms-clock:", Some("CLOCK"), cx);
    }

    pub fn add_file(&mut self, raw_path: &str, display_name: Option<&str>, cx: &mut Context<Self>) {
        let cleaned = clean_user_file_input(raw_path);
        if cleaned.is_empty() {
            return;
        }

        if !Path::new(&cleaned).exists() && !looks_like_shell_command(&cleaned) {
            self.dialog = Some(ActiveDialog::Message {
                title: "Error Adding Application".to_string(),
                message: format!(
                    "File or folder not found at path:\n\"{cleaned}\"\n\nPlease verify access permissions or the source file."
                ),
            });
            cx.notify();
            return;
        }

        let mut name = match display_name {
            Some(d) if !d.trim().is_empty() => d.trim().to_uppercase(),
            _ => Path::new(&cleaned)
                .file_stem()
                .or_else(|| Path::new(&cleaned).file_name())
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .trim()
                .to_uppercase(),
        };
        if Path::new(&cleaned)
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|f| f.eq_ignore_ascii_case("calc.exe"))
        {
            name = "CALCULATOR".to_string();
        }
        if name.is_empty() {
            name = "NEW APPLICATION".to_string();
        }

        let category = if self.active_tab == GAME_CATEGORY {
            GAME_CATEGORY.to_string()
        } else {
            APP_CATEGORY.to_string()
        };

        let id = Uuid::new_v4();
        let default_icon = self.default_icon_path.to_string_lossy().to_string();
        self.cache_icon_path(&default_icon);
        let new_item = LauncherItem {
            id,
            name,
            executable_path: cleaned.clone(),
            icon_path: default_icon,
            is_favorite: false,
            order: self.launchers.len() as i32,
            category,
        };
        self.launchers.push(new_item);
        self.save_now(cx);
        cx.notify();

        // Extract icon asynchronously
        cx.spawn(async move |this, cx| {
            let icon = cx
                .background_executor()
                .spawn(async move { icon_extractor::get_icon_path(&cleaned) })
                .await;
            let _ = this.update(cx, |state, cx| {
                state.cache_icon_path(&icon);
                if let Some(item) = state.launchers.iter_mut().find(|x| x.id == id) {
                    item.icon_path = icon;
                    state.save_now(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn add_dropped_paths(&mut self, paths_list: &[PathBuf], cx: &mut Context<Self>) {
        for p in paths_list {
            let s = p.to_string_lossy().to_string();
            self.add_file(&s, None, cx);
        }
    }

    pub fn toggle_favorite(&mut self, item_id: Uuid, cx: &mut Context<Self>) {
        self.context_menu = None;
        if let Some(item) = self.launchers.iter_mut().find(|x| x.id == item_id) {
            item.is_favorite = !item.is_favorite;
            self.save_now(cx);
            cx.notify();
        }
    }

    pub fn toggle_category(&mut self, item_id: Uuid, cx: &mut Context<Self>) {
        self.context_menu = None;
        if let Some(item) = self.launchers.iter_mut().find(|x| x.id == item_id) {
            item.category = if normalize_category(Some(&item.category)) == GAME_CATEGORY {
                APP_CATEGORY.to_string()
            } else {
                GAME_CATEGORY.to_string()
            };
            self.save_now(cx);
            cx.notify();
        }
    }

    pub fn request_delete_item(&mut self, item_id: Uuid, cx: &mut Context<Self>) {
        self.context_menu = None;
        if let Some(item) = self.launchers.iter().find(|x| x.id == item_id) {
            self.dialog = Some(ActiveDialog::ConfirmDelete {
                item_id,
                name: item.name.clone(),
            });
            cx.notify();
        }
    }

    pub fn confirm_delete_item(&mut self, item_id: Uuid, cx: &mut Context<Self>) {
        self.launchers.retain(|x| x.id != item_id);
        self.dialog = None;
        self.save_now(cx);
        cx.notify();
    }

    pub fn request_edit_item(
        &mut self,
        item_id: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = None;
        let Some(item) = self.launchers.iter().find(|x| x.id == item_id).cloned() else {
            return;
        };
        self.edit_name_input.update(cx, |input, cx| {
            input.set_value(item.name.clone(), window, cx);
        });
        self.edit_path_input.update(cx, |input, cx| {
            input.set_value(item.executable_path.clone(), window, cx);
        });
        self.dialog = Some(ActiveDialog::EditLauncher {
            item_id,
            category: normalize_category(Some(&item.category)).to_string(),
            error: None,
        });
        cx.notify();
    }

    pub fn save_edit_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(ActiveDialog::EditLauncher {
            item_id, category, ..
        }) = self.dialog.clone()
        else {
            return;
        };

        let edited_name = self.edit_name_input.read(cx).value().trim().to_string();
        let edited_path = self.edit_path_input.read(cx).value().trim().to_string();

        if edited_name.is_empty() {
            self.dialog = Some(ActiveDialog::EditLauncher {
                item_id,
                category,
                error: Some("Application name cannot be empty.".to_string()),
            });
            cx.notify();
            return;
        }
        if edited_path.is_empty() {
            self.dialog = Some(ActiveDialog::EditLauncher {
                item_id,
                category,
                error: Some("Executable path cannot be empty.".to_string()),
            });
            cx.notify();
            return;
        }

        let mut need_icon_refresh = false;
        if let Some(item) = self.launchers.iter_mut().find(|x| x.id == item_id) {
            let path_changed = item.executable_path != edited_path;
            item.name = edited_name;
            item.executable_path = edited_path.clone();
            item.category = normalize_category(Some(&category)).to_string();
            need_icon_refresh = path_changed && paths::should_refresh_launcher_icon(&item.icon_path);
        }

        self.dialog = None;
        self.save_now(cx);
        cx.notify();

        if need_icon_refresh {
            cx.spawn(async move |this, cx| {
                let icon = cx
                    .background_executor()
                    .spawn(async move { icon_extractor::get_icon_path(&edited_path) })
                    .await;
                let _ = this.update(cx, |state, cx| {
                    state.cache_icon_path(&icon);
                    if let Some(item) = state.launchers.iter_mut().find(|x| x.id == item_id) {
                        item.icon_path = icon;
                        state.save_now(cx);
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    pub fn edit_icon_prompt(&mut self, item_id: Uuid, cx: &mut Context<Self>) {
        self.context_menu = None;
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move {
                    rfd::FileDialog::new()
                        .set_title("Choose application icon")
                        .add_filter(
                            "Image files (*.png;*.jpg;*.jpeg;*.ico)",
                            &["png", "jpg", "jpeg", "ico"],
                        )
                        .add_filter("All files (*.*)", &["*"])
                        .pick_file()
                })
                .await;

            if let Some(path) = picked {
                let path_str = path.to_string_lossy().to_string();
                let _ = this.update(cx, |state, cx| {
                    state.cache_icon_path(&path_str);
                    if let Some(item) = state.launchers.iter_mut().find(|x| x.id == item_id) {
                        item.icon_path = path_str;
                        state.save_now(cx);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub fn reorder_items(&mut self, source_id: Uuid, target_id: Uuid, save: bool, cx: &mut Context<Self>) {
        if source_id == target_id {
            return;
        }
        let Some(old_idx) = self.launchers.iter().position(|x| x.id == source_id) else {
            return;
        };
        let Some(new_idx) = self.launchers.iter().position(|x| x.id == target_id) else {
            return;
        };
        let item = self.launchers.remove(old_idx);
        self.launchers.insert(new_idx, item);
        if save {
            self.save_now(cx);
        }
        cx.notify();
    }

    pub fn browse_scan_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move {
                    rfd::FileDialog::new()
                        .set_title("Select folder to scan")
                        .pick_folder()
                })
                .await;

            if let Some(path) = picked {
                let path_str = path.to_string_lossy().to_string();
                let _ = this.update_in(cx, |state, window, cx| {
                    state.scan_options.custom_path = path_str.clone();
                    state
                        .scan_path_input
                        .update(cx, |inp, cx| inp.set_value(path_str, window, cx));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn browse_edit_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move {
                    rfd::FileDialog::new()
                        .set_title("Select shortcut or executable")
                        .add_filter("Shortcut/Executable (*.lnk;*.exe)", &["lnk", "exe"])
                        .add_filter("All files (*.*)", &["*"])
                        .pick_file()
                })
                .await;

            if let Some(path) = picked {
                let path_str = path.to_string_lossy().to_string();
                let stem = path.file_stem().and_then(|s| s.to_str()).map(str::to_string);
                let _ = this.update_in(cx, |state, window, cx| {
                    state
                        .edit_path_input
                        .update(cx, |inp, cx| inp.set_value(path_str, window, cx));
                    if state.edit_name_input.read(cx).value().trim().is_empty()
                        && let Some(stem_val) = stem
                    {
                        state
                            .edit_name_input
                            .update(cx, |inp, cx| inp.set_value(stem_val, window, cx));
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn browse_edit_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move {
                    rfd::FileDialog::new()
                        .set_title("Select folder for application")
                        .pick_folder()
                })
                .await;

            if let Some(path) = picked {
                let path_str = path.to_string_lossy().to_string();
                let folder_name = path.file_name().and_then(|s| s.to_str()).map(str::to_string);
                let _ = this.update_in(cx, |state, window, cx| {
                    state
                        .edit_path_input
                        .update(cx, |inp, cx| inp.set_value(path_str, window, cx));
                    if state.edit_name_input.read(cx).value().trim().is_empty()
                        && let Some(name_val) = folder_name
                    {
                        state
                            .edit_name_input
                            .update(cx, |inp, cx| inp.set_value(name_val, window, cx));
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn start_scan(&mut self, cx: &mut Context<Self>) {
        if self.is_scanning {
            return;
        }
        self.is_scanning = true;
        self.scan_status = "Scanning...".to_string();
        self.scan_results.clear();

        let cancel = Arc::new(AtomicBool::new(false));
        self.scan_cancel = Some(cancel.clone());
        let options = self.scan_options.clone();
        let launchers_snapshot = self.launchers.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let existing_keys = existing_launcher_keys(
                        &launchers_snapshot,
                        &lnk_parser::resolve_shortcut_target_only,
                    );
                    let candidates = find_installed_launcher_candidates(
                        &options,
                        &cancel,
                        lnk_parser::resolve_shortcut_target_only,
                    )?;
                    let pending = filter_new_candidates(
                        candidates,
                        &existing_keys,
                        &lnk_parser::resolve_shortcut_target_only,
                    );
                    Ok::<Vec<ScanCandidate>, &'static str>(pending)
                })
                .await;

            match result {
                Ok(pending) => {
                    let total = pending.len();
                    let default_icon = paths::default_icon_path().to_string_lossy().to_string();
                    let shown: Vec<ScanResultItem> = pending
                        .into_iter()
                        .take(400)
                        .map(|c| ScanResultItem::from_candidate(c, default_icon.clone()))
                        .collect();
                    let shown_paths: Vec<(usize, String)> = shown
                        .iter()
                        .enumerate()
                        .map(|(i, item)| (i, item.candidate.executable_path.clone()))
                        .collect();

                    let cancel_ref = this
                        .update(cx, |state, cx| {
                            state.is_scanning = false;
                            state.scan_status = if total == 0 {
                                "No new applications or games found.".to_string()
                            } else {
                                format!(
                                    "Found {total} new item(s). Showing first {} item(s).",
                                    shown.len()
                                )
                            };
                            for r in &shown {
                                state.cache_icon_path(&r.icon_path);
                            }
                            state.scan_results = shown;
                            cx.notify();
                            state.scan_cancel.clone()
                        })
                        .ok()
                        .flatten();

                    if !shown_paths.is_empty() {
                        Self::load_scan_icons_async(this, shown_paths, cancel_ref, cx);
                    }
                }
                Err(_) => {
                    let _ = this.update(cx, |state, cx| {
                        state.is_scanning = false;
                        state.scan_status = "Scan stopped.".to_string();
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn load_scan_icons_async(
        this: gpui_kit::WeakEntity<Self>,
        paths_list: Vec<(usize, String)>,
        cancel: Option<Arc<AtomicBool>>,
        cx: &mut gpui_kit::AsyncApp,
    ) {
        let default_icon = paths::default_icon_path().to_string_lossy().to_string();
        cx.spawn(async move |cx| {
            use rayon::prelude::*;
            let batch_results: Vec<(usize, String)> = cx
                .background_executor()
                .spawn(async move {
                    let pool = rayon::ThreadPoolBuilder::new().num_threads(4).build().ok();
                    let work = || {
                        paths_list
                            .into_par_iter()
                            .filter_map(|(idx, exe)| {
                                if cancel.as_ref().is_some_and(|c| c.load(Ordering::Relaxed)) {
                                    return None;
                                }
                                let icon = icon_extractor::get_icon_path(&exe);
                                if icon != default_icon {
                                    Some((idx, icon))
                                } else {
                                    None
                                }
                            })
                            .collect::<Vec<_>>()
                    };
                    if let Some(p) = pool {
                        p.install(work)
                    } else {
                        work()
                    }
                })
                .await;

            let _ = this.update(cx, |state, cx| {
                for (idx, icon) in batch_results {
                    state.cache_icon_path(&icon);
                    if let Some(item) = state.scan_results.get_mut(idx) {
                        item.icon_path = icon;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn cancel_scan(&mut self, cx: &mut Context<Self>) {
        if let Some(ref flag) = self.scan_cancel {
            flag.store(true, Ordering::Relaxed);
        }
        self.scan_status = "Stopping scan...".to_string();
        cx.notify();
    }

    pub fn select_all_scan_results(&mut self, selected: bool, cx: &mut Context<Self>) {
        for r in &mut self.scan_results {
            r.is_selected = selected;
        }
        cx.notify();
    }

    pub fn add_selected_scan_results(&mut self, cx: &mut Context<Self>) {
        let selected: Vec<ScanCandidate> = self
            .scan_results
            .iter()
            .filter(|r| r.is_selected)
            .map(|r| {
                let mut c = r.candidate.clone();
                if c.icon_path.trim().is_empty() {
                    c.icon_path = r.icon_path.clone();
                }
                c
            })
            .collect();

        if selected.is_empty() {
            self.scan_status = "No items selected.".to_string();
            cx.notify();
            return;
        }

        let default_icon_str = self.default_icon_path.to_string_lossy().to_string();
        let mut added = 0usize;
        let mut to_extract = Vec::new();
        for c in selected {
            let id = Uuid::new_v4();
            let need_icon = c.icon_path.trim().is_empty() || c.icon_path == default_icon_str;
            let exe = c.executable_path.clone();
            self.cache_icon_path(&c.icon_path);
            self.launchers.push(LauncherItem {
                id,
                name: c.name,
                executable_path: c.executable_path,
                icon_path: c.icon_path,
                is_favorite: false,
                order: self.launchers.len() as i32,
                category: normalize_category(Some(&c.category)).to_string(),
            });
            if need_icon {
                to_extract.push((id, exe));
            }
            added += 1;
        }

        self.scan_results.retain(|r| !r.is_selected);
        self.scan_status = format!("Added {added} selected item(s).");
        self.save_now(cx);
        cx.notify();

        if !to_extract.is_empty() {
            cx.spawn(async move |this, cx| {
                let extracted = cx
                    .background_executor()
                    .spawn(async move {
                        to_extract
                            .into_iter()
                            .map(|(id, exe)| (id, icon_extractor::get_icon_path(&exe)))
                            .collect::<Vec<_>>()
                    })
                    .await;
                let _ = this.update(cx, |state, cx| {
                    for (id, icon) in extracted {
                        state.cache_icon_path(&icon);
                        if let Some(item) = state.launchers.iter_mut().find(|x| x.id == id) {
                            item.icon_path = icon;
                        }
                    }
                    state.save_now(cx);
                    cx.notify();
                });
            })
            .detach();
        }
    }

    pub fn clean_missing_apps(&mut self, cx: &mut Context<Self>) {
        let launchers = self.launchers.clone();
        cx.spawn(async move |this, cx| {
            let invalid: Vec<(Uuid, String, String)> = cx
                .background_executor()
                .spawn(async move {
                    launchers
                        .into_iter()
                        .filter(|item| {
                            !is_valid_item(item, lnk_parser::resolve_shortcut_target_only)
                        })
                        .map(|item| (item.id, item.name, item.executable_path))
                        .collect()
                })
                .await;

            let _ = this.update(cx, |state, cx| {
                if invalid.is_empty() {
                    state.dialog = Some(ActiveDialog::Message {
                        title: "Application Validation".to_string(),
                        message: "All applications and games in Launcher are valid. No missing or broken paths were found.".to_string(),
                    });
                } else {
                    let count = invalid.len();
                    let sample: Vec<String> = invalid
                        .iter()
                        .take(8)
                        .map(|(_, name, path)| format!("• {name} ({path})"))
                        .collect();
                    let extra = if count > 8 {
                        format!("\n... and {} more item(s).", count - 8)
                    } else {
                        String::new()
                    };
                    let msg = format!(
                        "Found {count} application(s) that no longer exist on this PC:\n\n{}{extra}\n\nDo you want to remove these items from Launcher?",
                        sample.join("\n")
                    );
                    let invalid_ids = invalid.into_iter().map(|(id, _, _)| id).collect();
                    state.dialog = Some(ActiveDialog::ConfirmClean {
                        invalid_ids,
                        message: msg,
                    });
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn confirm_clean_missing(&mut self, invalid_ids: Vec<Uuid>, cx: &mut Context<Self>) {
        let count = invalid_ids.len();
        self.launchers.retain(|item| !invalid_ids.contains(&item.id));
        self.dialog = Some(ActiveDialog::Message {
            title: "Finished".to_string(),
            message: format!("Successfully removed {count} missing application(s) from Launcher."),
        });
        self.save_now(cx);
        cx.notify();
    }

    pub fn check_for_update(&mut self, cx: &mut Context<Self>) {
        if self.is_updating {
            return;
        }
        self.is_updating = true;
        self.has_update = false;
        self.pending_update_installer = None;
        self.pending_update_version.clear();
        self.update_status = "Checking for updates...".to_string();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { tokio_rt().block_on(updater::fetch_latest_release()) })
                .await;

            let _ = this.update(cx, |state, cx| {
                state.is_updating = false;
                match res {
                    Err(err) => {
                        state.update_status = format!("Update check error: {err}");
                    }
                    Ok(None) => {
                        state.update_status = "Unable to read update information.".to_string();
                    }
                    Ok(Some(release)) => {
                        let latest_ver = parse_version(Some(&release.tag_name));
                        let current_ver = parse_version(Some(APP_VERSION));
                        if let (Some(latest), Some(current)) = (&latest_ver, &current_ver)
                            && latest <= current
                        {
                            state.update_status = format!(
                                "You are using the latest version: current {}, latest {}.",
                                format_version(Some(current)),
                                format_release_version(&release.tag_name, Some(latest))
                            );
                            cx.notify();
                            return;
                        }

                        if let Some(asset) = updater::find_setup_asset(&release) {
                            let ver_str =
                                format_release_version(&release.tag_name, latest_ver.as_ref());
                            state.pending_update_installer = Some(asset);
                            state.pending_update_version = ver_str.clone();
                            state.has_update = true;
                            state.update_status = format!(
                                "Update available: current {}, latest {}. Click UPDATE to download and install.",
                                format_version(current_ver.as_ref()),
                                ver_str
                            );
                        } else {
                            state.update_status =
                                "The latest release does not contain LauncherSetup.exe.".to_string();
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn update_launcher(&mut self, cx: &mut Context<Self>) {
        if self.is_updating {
            return;
        }
        let Some(asset) = self.pending_update_installer.clone() else {
            self.check_for_update(cx);
            return;
        };

        self.is_updating = true;
        let ver_label = if self.pending_update_version.trim().is_empty() {
            asset.name.clone()
        } else {
            self.pending_update_version.clone()
        };
        self.update_status = format!("Downloading {ver_label} ({})...", asset.name);
        cx.notify();

        cx.spawn(async move |this, cx| {
            let dl_res = cx
                .background_executor()
                .spawn(async move {
                    tokio_rt().block_on(updater::download_installer(
                        &asset.browser_download_url,
                        &asset.name,
                    ))
                })
                .await;

            match dl_res {
                Ok(installer_path) => {
                    let _ = this.update(cx, |state, cx| {
                        state.update_status = format!("Launching installer for {ver_label}...");
                        cx.notify();
                        if let Err(err) = shell_launch::launch_installer_silent(&installer_path) {
                            state.is_updating = false;
                            state.update_status = format!("Update failed: {err}");
                            cx.notify();
                        } else {
                            state.explicit_exit.store(true, Ordering::SeqCst);
                            cx.quit();
                        }
                    });
                }
                Err(err) => {
                    let _ = this.update(cx, |state, cx| {
                        state.is_updating = false;
                        state.update_status = format!("Update failed: {err}");
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn spawn_repair_missing_icons(&self, cx: &mut Context<Self>) {
        let icon_dir = paths::icon_dir();
        let items_to_repair: Vec<(Uuid, String, String, PathBuf)> = self
            .launchers
            .iter()
            .filter_map(|item| {
                let resolved = self.cached_icon_path(&item.icon_path);
                let needs_missing_repair = paths::should_repair_icon(&item.icon_path);
                let in_cache_dir = resolved.starts_with(&icon_dir);
                let is_legacy_cache = in_cache_dir
                    && !resolved
                        .file_name()
                        .and_then(|s| s.to_str())
                        .is_some_and(|n| n.ends_with("_v2.png"));
                if needs_missing_repair || is_legacy_cache {
                    Some((
                        item.id,
                        item.executable_path.clone(),
                        item.icon_path.clone(),
                        resolved,
                    ))
                } else {
                    None
                }
            })
            .collect();

        if items_to_repair.is_empty() {
            return;
        }

        cx.spawn(async move |this, cx| {
            let repaired = cx
                .background_executor()
                .spawn(async move {
                    items_to_repair
                        .into_iter()
                        .filter_map(|(id, exe, old_icon, resolved)| {
                            let force = paths::should_repair_icon(&old_icon)
                                || (Path::new(&exe).exists()
                                    && icon_extractor::has_opaque_black_corners(&resolved));
                            if !force {
                                return None;
                            }
                            let new_icon = icon_extractor::get_icon_path(&exe);
                            if new_icon == old_icon {
                                return None;
                            }
                            Some((id, new_icon))
                        })
                        .collect::<Vec<_>>()
                })
                .await;

            if repaired.is_empty() {
                return;
            }

            let _ = this.update(cx, |state, cx| {
                let mut changed = false;
                for (id, icon) in repaired {
                    state.cache_icon_path(&icon);
                    if let Some(item) = state.launchers.iter_mut().find(|x| x.id == id) {
                        item.icon_path = icon;
                        changed = true;
                    }
                }
                if changed {
                    state.schedule_debounced_save(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn cycle_tab(&mut self, dir: isize, cx: &mut Context<Self>) {
        let cur = TABS
            .iter()
            .position(|&t| t == self.active_tab)
            .unwrap_or(0) as isize;
        let next = (cur + dir + TABS.len() as isize) % (TABS.len() as isize);
        self.select_tab(TABS[next as usize], cx);
        let indices = self.filtered_launcher_indices();
        self.focused_item_id = indices.first().map(|&idx| self.launchers[idx].id);
        cx.notify();
    }

    fn move_focus_with_cols(
        &mut self,
        dx: isize,
        dy: isize,
        cols: isize,
        cx: &mut Context<Self>,
    ) {
        let indices = self.filtered_launcher_indices();
        if indices.is_empty() {
            return;
        }
        let cols = cols.max(1);
        let target_id = if let Some(cur_id) = self.focused_item_id {
            let cur_idx = indices
                .iter()
                .position(|&idx| self.launchers[idx].id == cur_id)
                .unwrap_or(0) as isize;
            let next_idx =
                (cur_idx + dx + dy * cols).clamp(0, (indices.len() as isize) - 1) as usize;
            self.launchers[indices[next_idx]].id
        } else {
            self.launchers[indices[0]].id
        };

        self.focused_item_id = Some(target_id);
        cx.notify();
    }

    fn schedule_debounced_save(&mut self, cx: &mut Context<Self>) {
        if self.is_initializing {
            return;
        }
        self.save_debounce_seq = self.save_debounce_seq.wrapping_add(1);
        let seq = self.save_debounce_seq;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1500))
                .await;
            let _ = this.update(cx, |state, cx| {
                if state.save_debounce_seq == seq {
                    state.save_now(cx);
                }
            });
        })
        .detach();
    }

    pub fn save_now(&mut self, cx: &mut Context<Self>) {
        if self.is_initializing {
            return;
        }
        for (idx, item) in self.launchers.iter_mut().enumerate() {
            item.order = idx as i32;
        }
        let settings = LauncherSettings {
            launchers: self.launchers.clone(),
            default_tab: self.active_tab.clone(),
            is_light_theme: self.is_light_theme,
            open_fullscreen_on_startup: self.open_fullscreen_on_startup,
            minimize_after_launch: self.minimize_after_launch,
        };
        let store = self.store.clone();
        let lock = self.save_lock.clone();
        cx.background_executor()
            .spawn(async move {
                let _guard = lock.lock();
                if let Err(err) = store.save(&settings) {
                    paths::append_error_log(&format!("Failed to save settings: {err}"));
                }
            })
            .detach();
    }
}

pub fn grid_columns_for_width(viewport_width: f32) -> isize {
    ((viewport_width - 72.0 + 16.0) / 172.0)
        .floor()
        .max(1.0) as isize
}

impl Render for LauncherApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let icon_px = (92.0 * window.scale_factor()).round() as u32;
        self.ensure_sized_icons(icon_px, cx);

        let palette = self.palette();
        let is_settings = self.is_settings_page;

        image_cache(retain_all("launcher-icon-cache"))
            .size_full()
            .child(
                div()
                    .id("launcher-root")
                    .track_focus(&self.root_focus)
                    .size_full()
                    .bg(palette.root)
                    .overflow_hidden()
                    .relative()
                    .flex()
                    .flex_col()
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                        let key = ev.keystroke.key.as_str();
                        let mods = ev.keystroke.modifiers;
                        if mods.control && key.eq_ignore_ascii_case("f") {
                            if !this.is_settings_page && this.dialog.is_none() {
                                this.context_menu = None;
                                this.focus_search(window, cx);
                                cx.stop_propagation();
                            }
                            return;
                        }
                        if key.eq_ignore_ascii_case("escape") {
                            if this.context_menu.is_some() {
                                this.context_menu = None;
                                cx.notify();
                                cx.stop_propagation();
                            } else if this.dialog.is_some() {
                                this.dialog = None;
                                cx.notify();
                                cx.stop_propagation();
                            } else if this.is_settings_page {
                                this.close_settings(cx);
                                cx.stop_propagation();
                            } else if !this.search_text.is_empty() {
                                this.clear_search(window, cx);
                                cx.stop_propagation();
                            } else if this.focused_item_id.is_some() {
                                this.focused_item_id = None;
                                cx.notify();
                                cx.stop_propagation();
                            }
                            return;
                        }

                        if this.is_settings_page
                            || this.dialog.is_some()
                            || this.context_menu.is_some()
                        {
                            return;
                        }

                        let search_focused = this.search_input.focus_handle(cx).is_focused(window);
                        let cols = grid_columns_for_width(window.viewport_size().width.as_f32());

                        if key.eq_ignore_ascii_case("tab")
                            && !mods.control
                            && !mods.alt
                            && !mods.shift
                        {
                            this.cycle_tab(1, cx);
                            cx.stop_propagation();
                        } else if key.eq_ignore_ascii_case("enter") {
                            let indices = this.filtered_launcher_indices();
                            let target_item = this
                                .focused_item_id
                                .and_then(|id| {
                                    indices
                                        .iter()
                                        .map(|&idx| &this.launchers[idx])
                                        .find(|item| item.id == id)
                                })
                                .or_else(|| {
                                    (!this.search_text.trim().is_empty())
                                        .then(|| indices.first().map(|&idx| &this.launchers[idx]))
                                        .flatten()
                                })
                                .cloned();
                            if let Some(item) = target_item {
                                this.launch_item(&item, cx);
                                cx.stop_propagation();
                            }
                        } else if key.eq_ignore_ascii_case("down") {
                            if search_focused {
                                window.focus(&this.root_focus, cx);
                                this.focused_item_id = this
                                    .filtered_launcher_indices()
                                    .first()
                                    .map(|&idx| this.launchers[idx].id);
                                cx.notify();
                            } else {
                                this.move_focus_with_cols(0, 1, cols, cx);
                            }
                            cx.stop_propagation();
                        } else if key.eq_ignore_ascii_case("up") && !search_focused {
                            this.move_focus_with_cols(0, -1, cols, cx);
                            cx.stop_propagation();
                        } else if key.eq_ignore_ascii_case("left") && !search_focused {
                            this.move_focus_with_cols(-1, 0, cols, cx);
                            cx.stop_propagation();
                        } else if key.eq_ignore_ascii_case("right") && !search_focused {
                            this.move_focus_with_cols(1, 0, cols, cx);
                            cx.stop_propagation();
                        }
                    }))
                    .on_drop(cx.listener(|this, paths_ev: &gpui_kit::ExternalPaths, _window, cx| {
                        this.add_dropped_paths(paths_ev.paths(), cx);
                    }))
                    .child(crate::ui::header::render_header(self, &palette, window, cx))
                    .when(!is_settings, |this| {
                        this.child(crate::ui::launcher_grid::render_launcher_grid(self, &palette, window, cx))
                    })
                    .when(is_settings, |this| {
                        this.child(crate::ui::settings_view::render_settings_view(self, &palette, window, cx))
                    })
                    .when(!is_settings, |this| {
                        this.child(crate::ui::launcher_grid::render_fab(self, &palette, window, cx))
                    })
                    .child(self.ripple_overlay.clone())
                    .when_some(self.context_menu.clone(), |this, menu| {
                        this.child(crate::ui::dialogs::render_context_menu(self, &menu, &palette, window, cx))
                    })
                    .when_some(self.dialog.clone(), |this, dialog| {
                        this.child(crate::ui::dialogs::render_dialog(self, &dialog, &palette, window, cx))
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::grid_columns_for_width;

    #[test]
    fn computes_responsive_grid_columns() {
        assert_eq!(grid_columns_for_width(300.0), 1);
        assert_eq!(grid_columns_for_width(980.0), 5);
        assert_eq!(grid_columns_for_width(1680.0), 9);
    }
}
