use crate::core::models::GAME_CATEGORY;
use crate::state::app_state::{ContextMenuKind, LauncherApp};
use crate::ui::launcher_card::render_launcher_card;
use crate::ui::motion::{blend_hsla, hover_spring, named_id, smooth_scroll_y, tracked_hover_state};
use crate::ui::theme::ThemePalette;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub fn render_launcher_grid(
    app: &LauncherApp,
    palette: &ThemePalette,
    window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let indices = app.filtered_launcher_indices();
    let is_empty_results = indices.is_empty();
    let has_search = !app.search_text.trim().is_empty();
    let is_empty_fav = app.is_favorite_empty();
    let focused_id = app.focused_item_id;
    let dragging_id = app.dragging_item_id;

    let mut cards = Vec::with_capacity(indices.len());
    for idx in indices {
        let item = &app.launchers[idx];
        let icon_path = app.display_icon_path(&item.icon_path);
        let is_focused = focused_id == Some(item.id);
        let is_dragging = dragging_id == Some(item.id);
        cards.push(render_launcher_card(
            item,
            icon_path,
            is_focused,
            is_dragging,
            has_search,
            palette,
            window,
            cx,
        ));
    }

    let grid_content = div()
        .pt(px(14.0))
        .px(px(20.0))
        .pb(px(92.0))
        .w_full()
        .flex()
        .flex_wrap()
        .gap_x(px(16.0))
        .gap_y(px(14.0))
        .children(cards);

    div()
        .id("launcher-list-panel")
        .flex_1()
        .w_full()
        .bg(palette.root)
        .overflow_hidden()
        .relative()
        .child(smooth_scroll_y("launcher-grid-scroll", grid_content, window, cx))
        .when(is_empty_results, |this| {
            let empty_view = if has_search {
                render_empty_state(
                    "empty-search",
                    LucideIcon::SearchX,
                    "No matching applications",
                    "Try a different keyword or clear the search filter.",
                    Some((
                        "btn-empty-clear-search",
                        "Clear search",
                        cx.listener(|this, _, window, cx| this.clear_search(window, cx)),
                    )),
                    palette,
                    window,
                    cx,
                )
            } else if is_empty_fav {
                render_empty_state(
                    "empty-favorites",
                    LucideIcon::Star,
                    "No favorite applications yet.",
                    "Click the star on any card or right-click to pin it here.",
                    None::<(&'static str, &'static str, fn(&ClickEvent, &mut Window, &mut App))>,
                    palette,
                    window,
                    cx,
                )
            } else if app.active_tab.eq_ignore_ascii_case(GAME_CATEGORY) {
                render_empty_state(
                    "empty-games",
                    LucideIcon::Gamepad2,
                    "No games in your library",
                    "Drag & drop executables here or click + to add.",
                    Some((
                        "btn-empty-add-game",
                        "Add application",
                        cx.listener(|this, _, _, cx| this.add_file_prompt(cx)),
                    )),
                    palette,
                    window,
                    cx,
                )
            } else {
                render_empty_state(
                    "empty-apps",
                    LucideIcon::AppWindow,
                    "No apps in your library",
                    "Drag & drop executables here or click + to add.",
                    Some((
                        "btn-empty-add-app",
                        "Add application",
                        cx.listener(|this, _, _, cx| this.add_file_prompt(cx)),
                    )),
                    palette,
                    window,
                    cx,
                )
            };

            this.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(empty_view),
            )
        })
}

fn render_empty_state(
    id: &'static str,
    icon: LucideIcon,
    title: &'static str,
    subtitle: &'static str,
    action: Option<(&'static str, &'static str, impl Fn(&ClickEvent, &mut Window, &mut App) + 'static)>,
    palette: &ThemePalette,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    div()
        .id(id)
        .max_w(px(380.0))
        .px(px(24.0))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(10.0))
        .child(
            div()
                .w(px(52.0))
                .h(px(52.0))
                .rounded_full()
                .bg(palette.badge_bg)
                .border_1()
                .border_color(palette.list_border)
                .flex()
                .items_center()
                .justify_center()
                .text_color(palette.placeholder)
                .child(Icon::new(icon).size(px(22.0))),
        )
        .child(
            div()
                .text_size(px(15.0))
                .font_weight(FontWeight::BOLD)
                .text_color(palette.search_text)
                .text_center()
                .child(title),
        )
        .child(
            div()
                .text_size(px(13.0))
                .text_color(palette.placeholder)
                .text_center()
                .child(subtitle),
        )
        .when_some(action, |this, (btn_id, btn_label, on_click)| {
            let (hover_state, hovered) =
                tracked_hover_state(named_id(btn_id, "empty-hover"), window, cx);
            let p = hover_spring(named_id(btn_id, "empty-motion"), hovered, window, cx);
            let bg = blend_hsla(palette.button_secondary, palette.tab_hover_bg, p);
            this.child(
                div()
                    .id(btn_id)
                    .mt(px(4.0))
                    .h(px(34.0))
                    .px(px(16.0))
                    .rounded(px(8.0))
                    .bg(bg)
                    .border_1()
                    .border_color(palette.button_secondary_border)
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.button_secondary_text)
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_hover(move |entered, _, cx| {
                        hover_state.update(cx, |v, cx| {
                            if *v != *entered {
                                *v = *entered;
                                cx.notify();
                            }
                        });
                    })
                    .on_click(on_click)
                    .child(btn_label),
            )
        })
        .into_any_element()
}

pub fn render_fab(
    _app: &LauncherApp,
    palette: &ThemePalette,
    window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let (hover_state, hovered) = tracked_hover_state("fab-hover", window, cx);
    let p = hover_spring("fab-motion", hovered, window, cx);
    let fab_size = 52.0 + 4.0 * p;
    let offset = (fab_size - 52.0) * 0.5;

    div()
        .id("fab-add")
        .absolute()
        .right(px(34.0 - offset))
        .bottom(px(34.0 - offset + 2.0 * p))
        .w(px(fab_size))
        .h(px(fab_size))
        .rounded(px(fab_size * 0.5))
        .bg(palette.fab)
        .text_color(palette.fab_icon)
        .opacity(1.0 - 0.1 * p)
        .cursor_pointer()
        .shadow_lg()
        .flex()
        .items_center()
        .justify_center()
        .on_hover(move |entered, _, cx| {
            hover_state.update(cx, |v, cx| {
                if *v != *entered {
                    *v = *entered;
                    cx.notify();
                }
            });
        })
        .on_click(cx.listener(|this, _ev, _window, cx| {
            this.add_file_prompt(cx);
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|this, ev: &MouseDownEvent, _window, cx| {
                this.context_menu = Some(ContextMenuKind::Fab {
                    position: ev.position,
                });
                cx.notify();
                cx.stop_propagation();
            }),
        )
        .child(Icon::new(LucideIcon::Plus).size(px(26.0)))
}
