use crate::core::models::{APP_CATEGORY, FAVORITE_TAB, GAME_CATEGORY};
use crate::state::app_state::LauncherApp;
use crate::ui::search_bar::render_search_bar;
use crate::ui::theme::ThemePalette;
use gpui_kit::component::{Icon, IconName};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub fn render_header(
    app: &LauncherApp,
    palette: &ThemePalette,
    window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let active_tab = app.active_tab.clone();
    let is_settings = app.is_settings_page;
    let is_light = app.is_light_theme;

    div()
        .id("header-bar")
        .h(px(62.0))
        .w_full()
        .bg(palette.header)
        .border_b_1()
        .border_color(palette.list_border)
        .px(px(16.0))
        .flex()
        .items_center()
        .gap(px(12.0))
        .child(
            div()
                .h(px(40.0))
                .px(px(3.0))
                .rounded(px(20.0))
                .bg(palette.header_pill)
                .border_1()
                .border_color(palette.header_pill_border)
                .flex()
                .items_center()
                .gap(px(2.0))
                .child(render_tab_button("tab-favorites", "FAVORITES", FAVORITE_TAB, &active_tab, palette, window, cx))
                .child(render_tab_button("tab-games", "GAMES", GAME_CATEGORY, &active_tab, palette, window, cx))
                .child(render_tab_button("tab-apps", "APPS", APP_CATEGORY, &active_tab, palette, window, cx)),
        )
        .child(header_drag_spacer("header-drag-left", cx))
        .when(!is_settings, |this| {
            this.child(render_search_bar(app, palette, window, cx))
        })
        .child(header_drag_spacer("header-drag-right", cx))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(header_action_button(
                    "btn-quick-theme",
                    palette.header_action_fg,
                    palette.header_action_hover_bg,
                    palette.header_action_hover_fg,
                    false,
                    cx.listener(|this, _, window, cx| this.toggle_theme(!this.is_light_theme, window, cx)),
                    Icon::new(if is_light {
                        IconName::Moon
                    } else {
                        IconName::Sun
                    })
                    .size(px(17.0)),
                    window,
                    cx,
                ))
                .child(header_action_button(
                    "btn-settings",
                    palette.header_action_fg,
                    palette.header_action_hover_bg,
                    palette.header_action_hover_fg,
                    is_settings,
                    cx.listener(|this, _, _, cx| {
                        if this.is_settings_page {
                            this.close_settings(cx);
                        } else {
                            this.open_settings(cx);
                        }
                    }),
                    Icon::new(IconName::Settings).size(px(17.0)),
                    window,
                    cx,
                ))
                .child(header_action_button(
                    "btn-minimize",
                    palette.header_action_fg,
                    palette.header_action_hover_bg,
                    palette.header_action_hover_fg,
                    false,
                    cx.listener(|this, _, _, _| this.minimize_window()),
                    Icon::new(IconName::WindowMinimize).size(px(15.0)),
                    window,
                    cx,
                ))
                .child(header_action_button(
                    "btn-maximize",
                    palette.header_action_fg,
                    palette.header_action_hover_bg,
                    palette.header_action_hover_fg,
                    false,
                    cx.listener(|this, _, _, _| this.toggle_maximize()),
                    Icon::new(IconName::WindowMaximize).size(px(14.0)),
                    window,
                    cx,
                ))
                .child(header_action_button(
                    "btn-close",
                    palette.header_action_fg,
                    palette.header_close_hover_bg,
                    palette.header_close_hover_fg,
                    false,
                    cx.listener(|this, _, _, cx| this.hide_to_tray(cx)),
                    Icon::new(IconName::WindowClose).size(px(15.0)),
                    window,
                    cx,
                )),
        )
}

fn header_drag_spacer(id: &'static str, cx: &mut Context<LauncherApp>) -> impl IntoElement {
    div()
        .id(id)
        .flex_1()
        .min_w(px(12.0))
        .h_full()
        .window_control_area(WindowControlArea::Drag)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, ev: &MouseDownEvent, _window, _cx| {
                if ev.click_count >= 2 {
                    this.toggle_maximize();
                }
            }),
        )
}

#[allow(clippy::too_many_arguments)]
fn header_action_button(
    id: &'static str,
    normal_fg: Hsla,
    hover_bg: Hsla,
    hover_fg: Hsla,
    is_active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    content: impl IntoElement,
    _window: &mut Window,
    _cx: &mut App,
) -> AnyElement {
    let base_bg = if is_active {
        hover_bg
    } else {
        gpui_kit::transparent_black()
    };
    let base_fg = if is_active { hover_fg } else { normal_fg };

    div()
        .id(id)
        .w(px(36.0))
        .h(px(34.0))
        .rounded(px(8.0))
        .bg(base_bg)
        .text_color(base_fg)
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .on_click(on_click)
        .child(content)
        .into_any_element()
}

fn render_tab_button(
    id: &'static str,
    label: &'static str,
    tab_value: &'static str,
    active_tab: &str,
    palette: &ThemePalette,
    _window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let is_checked = active_tab.eq_ignore_ascii_case(tab_value);
    let hover_fg = palette.tab_hover_fg;

    div()
        .id(id)
        .h(px(32.0))
        .min_w(px(96.0))
        .px(px(16.0))
        .rounded(px(16.0))
        .when(is_checked, |s| {
            s.bg(palette.tab_checked_bg)
                .text_color(palette.tab_checked_fg)
                .when(palette.is_light, |s| s.shadow_sm())
        })
        .when(!is_checked, |s| {
            s.text_color(palette.tab_fg)
                .hover(move |style| style.text_color(hover_fg))
        })
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.5))
        .font_weight(FontWeight::BOLD)
        .on_click(cx.listener(move |this, _, _, cx| this.select_tab(tab_value, cx)))
        .child(label)
}
