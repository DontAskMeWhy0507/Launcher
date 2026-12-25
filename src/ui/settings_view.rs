use crate::state::app_state::LauncherApp;
use crate::ui::motion::{hover_spring, named_id, smooth_scroll_y, tracked_hover_state};
use crate::ui::theme::ThemePalette;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::Icon;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::switch::Switch;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::time::Duration;

pub fn render_settings_view(
    app: &LauncherApp,
    palette: &ThemePalette,
    window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let version_badge = app.current_version_badge();
    let (back_hover_state, back_hovered) = tracked_hover_state("btn-back-hover", window, cx);
    let back_p = hover_spring("btn-back-motion", back_hovered, window, cx);

    let settings_content = div().px(px(28.0)).py(px(24.0)).child(
        div()
            .max_w(px(820.0))
            .w_full()
            .mx_auto()
            .flex()
            .flex_col()
            // Top Header
            .child(
                div()
                    .flex()
                    .items_center()
                    .mb(px(8.0))
                    .child(
                        div()
                            .id("btn-settings-back")
                            .w(px(40.0))
                            .h(px(36.0))
                            .mr(px(14.0))
                            .rounded(px(8.0))
                            .bg(palette.button_secondary)
                            .border_1()
                            .border_color(palette.button_secondary_border)
                            .text_color(palette.button_secondary_text)
                            .opacity(1.0 - 0.15 * back_p)
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_hover(move |entered, _, cx| {
                                back_hover_state.update(cx, |v, cx| {
                                    if *v != *entered {
                                        *v = *entered;
                                        cx.notify();
                                    }
                                });
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.close_settings(cx)))
                            .child(Icon::new(LucideIcon::ArrowLeft).size(px(18.0))),
                    )
                    .child(
                        div()
                            .text_size(px(22.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(palette.search_text)
                            .child("System Settings"),
                    ),
            )
            .child(
                div()
                    .text_size(px(13.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.placeholder)
                    .mb(px(24.0))
                    .child("Manage your game & app library and customize Launcher behavior."),
            )
            // ================= SECTION 1: LIBRARY & APP MANAGEMENT =================
            .child(render_section_header(
                LucideIcon::LayoutGrid,
                rgb(0x3B82F6).into(),
                "LIBRARY & APP MANAGEMENT",
                palette,
            ))
            .child(render_library_card(app, palette, window, cx))
            // ================= SECTION 2: BEHAVIOR & STARTUP =================
            .child(render_section_header(
                LucideIcon::SlidersHorizontal,
                rgb(0x10B981).into(),
                "BEHAVIOR & STARTUP",
                palette,
            ))
            .child(render_toggle_card(
                "toggle-startup",
                "Start with Windows",
                "Automatically open Launcher when logging into Windows.",
                app.start_with_windows,
                palette,
                cx.listener(|this, checked: &bool, _window, cx| {
                    this.toggle_start_with_windows(*checked, cx);
                }),
            ))
            .child(render_toggle_card(
                "toggle-fullscreen",
                "Launch in Fullscreen",
                "Launcher will automatically maximize to full screen upon startup.",
                app.open_fullscreen_on_startup,
                palette,
                cx.listener(|this, checked: &bool, _window, cx| {
                    this.toggle_fullscreen_startup(*checked, cx);
                }),
            ))
            .child(
                div().mb(px(10.0)).child(render_toggle_card(
                    "toggle-minimize-after",
                    "Minimize After Launch",
                    "Launcher will automatically minimize to the taskbar after opening a game or app.",
                    app.minimize_after_launch,
                    palette,
                    cx.listener(|this, checked: &bool, _window, cx| {
                        this.toggle_minimize_after_launch(*checked, cx);
                    }),
                )),
            )
            // ================= SECTION 3: APPEARANCE & UPDATES =================
            .child(render_section_header(
                LucideIcon::Palette,
                rgb(0x8B5CF6).into(),
                "APPEARANCE & UPDATES",
                palette,
            ))
            .child(render_toggle_card(
                "toggle-light-theme",
                "Light Theme",
                "Switch between sleek dark mode and elegant light mode.",
                app.is_light_theme,
                palette,
                cx.listener(|this, checked: &bool, window, cx| {
                    this.toggle_theme(*checked, window, cx);
                }),
            ))
            .child(render_updates_card(app, &version_badge, palette, window, cx)),
    );

    div()
        .id("settings-panel")
        .flex_1()
        .mx(px(16.0))
        .mt(px(14.0))
        .mb(px(16.0))
        .rounded(px(12.0))
        .bg(palette.list_panel)
        .border_1()
        .border_color(palette.list_border)
        .overflow_hidden()
        .child(smooth_scroll_y("settings-scroll", settings_content, window, cx))
}

fn render_section_header(
    icon: LucideIcon,
    icon_color: Hsla,
    title: &'static str,
    palette: &ThemePalette,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .mb(px(10.0))
        .child(div().text_color(icon_color).child(Icon::new(icon).size(px(17.0))))
        .child(
            div()
                .text_size(px(12.0))
                .font_weight(FontWeight::BOLD)
                .text_color(palette.section_header)
                .child(title),
        )
}

fn render_library_card(
    app: &LauncherApp,
    palette: &ThemePalette,
    window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let selected_count = app.scan_results.iter().filter(|r| r.is_selected).count();
    let has_scan_results = !app.scan_results.is_empty();

    let scan_list_content = div()
        .p(px(10.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .children(app.scan_results.iter().enumerate().map(|(idx, result)| {
            let icon = app.cached_icon_path(&result.icon_path);
            let checked = result.is_selected;
            let subtitle = format!(
                "{} · {} · {}",
                result.candidate.category,
                result.candidate.source,
                result.candidate.executable_path
            );
            div()
                .id(("scan-res", idx))
                .w_full()
                .px(px(8.0))
                .py(px(8.0))
                .rounded(px(8.0))
                .border_b_1()
                .border_color(palette.setting_card_border)
                .hover(|s| s.bg(palette.tab_hover_bg))
                .flex()
                .items_center()
                .gap(px(10.0))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(item) = this.scan_results.get_mut(idx) {
                        item.is_selected = !item.is_selected;
                        cx.notify();
                    }
                }))
                .child(
                    Checkbox::new(("chk-res", idx))
                        .checked(checked)
                        .on_click(cx.listener(move |this, val: &bool, _, cx| {
                            if let Some(item) = this.scan_results.get_mut(idx) {
                                item.is_selected = *val;
                                cx.notify();
                            }
                        })),
                )
                .child(
                    div()
                        .w(px(32.0))
                        .h(px(32.0))
                        .rounded(px(8.0))
                        .bg(palette.card_icon)
                        .overflow_hidden()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            img(icon)
                                .w(px(24.0))
                                .h(px(24.0))
                                .object_fit(ObjectFit::Contain),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(palette.search_text)
                                .truncate()
                                .child(result.candidate.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(palette.placeholder)
                                .truncate()
                                .child(subtitle),
                        ),
                )
        }));

    div()
        .rounded(px(12.0))
        .bg(palette.setting_card)
        .border_1()
        .border_color(palette.setting_card_border)
        .when(palette.is_light, |s| s.shadow_sm())
        .p(px(20.0))
        .mb(px(22.0))
        .flex()
        .flex_col()
        // Top row: title/status + action buttons
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(16.0))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(16.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(palette.search_text)
                                .child("Auto-Scan & Cleanup Applications"),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(palette.placeholder)
                                .mt(px(5.0))
                                .child(app.scan_status.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(render_danger_button(
                            "btn-clean-missing",
                            LucideIcon::Trash,
                            "CLEAN MISSING APPS",
                            palette,
                            cx.listener(|this, _, _, cx| this.clean_missing_apps(cx)),
                            window,
                            cx,
                        ))
                        .child(render_primary_button(
                            "btn-auto-scan",
                            Some(LucideIcon::Search),
                            "AUTO SCAN",
                            palette,
                            cx.listener(|this, _, _, cx| this.start_scan(cx)),
                            window,
                            cx,
                        ))
                        .child(
                            div()
                                .when(!app.is_scanning, |s| s.opacity(0.45))
                                .child(render_secondary_button(
                                    "btn-stop-scan",
                                    Some(LucideIcon::Square),
                                    "STOP",
                                    palette,
                                    cx.listener(|this, _, _, cx| this.cancel_scan(cx)),
                                    window,
                                    cx,
                                )),
                        ),
                ),
        )
        // Checkboxes row
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_x(px(18.0))
                .gap_y(px(8.0))
                .mt(px(16.0))
                .mb(px(12.0))
                .text_color(palette.search_text)
                .child(
                    Checkbox::new("chk-start-menu")
                        .label("Start Menu & Desktop")
                        .checked(app.scan_options.scan_start_menu_and_desktop)
                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                            this.scan_options.scan_start_menu_and_desktop = *checked;
                            cx.notify();
                        })),
                )
                .child(
                    Checkbox::new("chk-recent")
                        .label("Recent Software")
                        .checked(app.scan_options.scan_recent_software)
                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                            this.scan_options.scan_recent_software = *checked;
                            cx.notify();
                        })),
                )
                .child(
                    Checkbox::new("chk-registry")
                        .label("Windows Registry")
                        .checked(app.scan_options.scan_registry)
                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                            this.scan_options.scan_registry = *checked;
                            cx.notify();
                        })),
                )
                .child(
                    Checkbox::new("chk-profile")
                        .label("User Profile")
                        .checked(app.scan_options.scan_user_profile)
                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                            this.scan_options.scan_user_profile = *checked;
                            cx.notify();
                        })),
                )
                .child(
                    Checkbox::new("chk-drives")
                        .label("Game Drives (Steam/Epic/D:)")
                        .checked(app.scan_options.scan_drives)
                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                            this.scan_options.scan_drives = *checked;
                            cx.notify();
                        })),
                ),
        )
        // Progress bar when scanning (VSync animated)
        .when(app.is_scanning, |this| {
            this.child(
                div()
                    .h(px(4.0))
                    .w_full()
                    .rounded(px(2.0))
                    .bg(palette.button_secondary)
                    .mb(px(14.0))
                    .relative()
                    .overflow_hidden()
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .w(relative(0.35))
                            .rounded(px(2.0))
                            .bg(rgb(0x3B82F6))
                            .with_animation(
                                "scan-progress-anim",
                                Animation::new(Duration::from_millis(1200))
                                    .repeat()
                                    .with_easing(ease_in_out),
                                |el, t| el.left(relative(-0.35 + 1.35 * t)),
                            ),
                    ),
            )
        })
        // Custom scan path input + browse
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .mb(px(14.0))
                .child(
                    div()
                        .flex_1()
                        .h(px(36.0))
                        .px(px(10.0))
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(palette.search_border)
                        .flex()
                        .items_center()
                        .child(
                            Input::new(&app.scan_path_input)
                                .appearance(false)
                                .text_color(palette.search_text)
                                .text_size(px(13.0)),
                        ),
                )
                .child(render_secondary_button(
                    "btn-browse-scan-path",
                    Some(LucideIcon::FolderOpen),
                    "BROWSE FOLDER",
                    palette,
                    cx.listener(|this, _, window, cx| this.browse_scan_path(window, cx)),
                    window,
                    cx,
                )),
        )
        // Select All / Deselect All / Add Selected
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .mb(px(12.0))
                .child(render_secondary_button(
                    "btn-select-all",
                    None,
                    "SELECT ALL",
                    palette,
                    cx.listener(|this, _, _, cx| this.select_all_scan_results(true, cx)),
                    window,
                    cx,
                ))
                .child(render_secondary_button(
                    "btn-deselect-all",
                    None,
                    "DESELECT ALL",
                    palette,
                    cx.listener(|this, _, _, cx| this.select_all_scan_results(false, cx)),
                    window,
                    cx,
                ))
                .child(render_primary_button(
                    "btn-add-selected",
                    Some(LucideIcon::Plus),
                    "ADD SELECTED",
                    palette,
                    cx.listener(|this, _, _, cx| this.add_selected_scan_results(cx)),
                    window,
                    cx,
                ))
                .when(has_scan_results, |this| {
                    this.child(
                        div()
                            .px(px(10.0))
                            .py(px(4.0))
                            .rounded(px(6.0))
                            .bg(palette.badge_bg)
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.badge_fg)
                            .child(format!("{selected_count} selected")),
                    )
                }),
        )
        // Scan Results Scrollable List
        .child(
            div()
                .h(px(if has_scan_results { 260.0 } else { 110.0 }))
                .w_full()
                .rounded(px(10.0))
                .bg(palette.list_panel)
                .border_1()
                .border_color(palette.setting_card_border)
                .overflow_hidden()
                .relative()
                .when(has_scan_results, |this| {
                    this.child(smooth_scroll_y("scan-results-scroll", scan_list_content, window, cx))
                })
                .when(!has_scan_results, |this| {
                    this.child(
                        div()
                            .size_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(6.0))
                            .text_color(palette.placeholder)
                            .child(Icon::new(LucideIcon::Search).size(px(20.0)))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Click AUTO SCAN to discover installed apps & games."),
                            ),
                    )
                }),
        )
}

fn render_toggle_card(
    id: &'static str,
    title: &'static str,
    description: &'static str,
    checked: bool,
    palette: &ThemePalette,
    on_click: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .rounded(px(12.0))
        .bg(palette.setting_card)
        .border_1()
        .border_color(palette.setting_card_border)
        .when(palette.is_light, |s| s.shadow_sm())
        .px(px(18.0))
        .py(px(16.0))
        .mb(px(12.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(20.0))
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(palette.search_text)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.placeholder)
                        .mt(px(4.0))
                        .child(description),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if checked {
                            rgb(0x3B82F6).into()
                        } else {
                            palette.placeholder
                        })
                        .child(if checked { "ON" } else { "OFF" }),
                )
                .child(Switch::new(id).checked(checked).on_click(on_click)),
        )
}

fn render_updates_card(
    app: &LauncherApp,
    version_badge: &str,
    palette: &ThemePalette,
    window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    div()
        .rounded(px(12.0))
        .bg(palette.setting_card)
        .border_1()
        .border_color(palette.setting_card_border)
        .when(palette.is_light, |s| s.shadow_sm())
        .px(px(18.0))
        .py(px(16.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(20.0))
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(palette.search_text)
                                .child("Launcher Updates"),
                        )
                        .child(
                            div()
                                .rounded(px(6.0))
                                .bg(rgb(0x1D4ED8))
                                .px(px(6.0))
                                .py(px(2.0))
                                .text_size(px(11.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xFFFFFF))
                                .child(version_badge.to_string()),
                        ),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.placeholder)
                        .mt(px(6.0))
                        .child(app.update_status.clone()),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(render_secondary_button(
                    "btn-check-update",
                    Some(LucideIcon::RefreshCw),
                    "CHECK NOW",
                    palette,
                    cx.listener(|this, _, _, cx| this.check_for_update(cx)),
                    window,
                    cx,
                ))
                .child(
                    div()
                        .when(!app.has_update, |s| s.opacity(0.55))
                        .child(render_primary_button(
                            "btn-apply-update",
                            Some(LucideIcon::Download),
                            "UPDATE",
                            palette,
                            cx.listener(|this, _, _, cx| this.update_launcher(cx)),
                            window,
                            cx,
                        )),
                ),
        )
}

#[derive(Clone, Copy)]
struct ActionButtonStyle {
    bg: Hsla,
    border: Option<Hsla>,
    fg: Hsla,
    weight: FontWeight,
    hover_opacity_drop: f32,
}

fn render_action_button(
    id: &'static str,
    icon: Option<LucideIcon>,
    label: &'static str,
    style: ActionButtonStyle,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (hover_state, hovered) = tracked_hover_state(named_id(id, "set-btn-hover"), window, cx);
    let p = hover_spring(named_id(id, "set-btn-motion"), hovered, window, cx);

    div()
        .id(id)
        .h(px(34.0))
        .px(px(14.0))
        .rounded(px(8.0))
        .bg(style.bg)
        .when_some(style.border, |this, b| this.border_1().border_color(b))
        .text_color(style.fg)
        .opacity(1.0 - style.hover_opacity_drop * p)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .on_hover(move |entered, _, cx| {
            hover_state.update(cx, |v, cx| {
                if *v != *entered {
                    *v = *entered;
                    cx.notify();
                }
            });
        })
        .on_click(on_click)
        .when_some(icon, |this, ic| this.child(Icon::new(ic).size(px(15.0))))
        .child(
            div()
                .text_size(px(11.5))
                .font_weight(style.weight)
                .child(label),
        )
        .into_any_element()
}

fn render_primary_button(
    id: &'static str,
    icon: Option<LucideIcon>,
    label: &'static str,
    palette: &ThemePalette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    render_action_button(
        id,
        icon,
        label,
        ActionButtonStyle {
            bg: palette.button_primary,
            border: None,
            fg: rgb(0xFFFFFF).into(),
            weight: FontWeight::BOLD,
            hover_opacity_drop: 0.12,
        },
        on_click,
        window,
        cx,
    )
}

fn render_secondary_button(
    id: &'static str,
    icon: Option<LucideIcon>,
    label: &'static str,
    palette: &ThemePalette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    render_action_button(
        id,
        icon,
        label,
        ActionButtonStyle {
            bg: palette.button_secondary,
            border: Some(palette.button_secondary_border),
            fg: palette.button_secondary_text,
            weight: FontWeight::SEMIBOLD,
            hover_opacity_drop: 0.15,
        },
        on_click,
        window,
        cx,
    )
}

fn render_danger_button(
    id: &'static str,
    icon: LucideIcon,
    label: &'static str,
    palette: &ThemePalette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    render_action_button(
        id,
        Some(icon),
        label,
        ActionButtonStyle {
            bg: palette.clean_button_bg,
            border: Some(palette.clean_button_border),
            fg: palette.clean_button_text,
            weight: FontWeight::BOLD,
            hover_opacity_drop: 0.15,
        },
        on_click,
        window,
        cx,
    )
}
