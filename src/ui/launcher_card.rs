use crate::core::models::LauncherItem;
use crate::state::app_state::{ContextMenuKind, DragPreview, DraggedLauncher, LauncherApp};
use crate::ui::motion::{blend_hsla, hover_spring, tracked_hover_state};
use crate::ui::theme::ThemePalette;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::path::{Path, PathBuf};

pub fn render_drag_shadow(name: &str, icon: &Path) -> impl IntoElement {
    div()
        .w(px(120.0))
        .h(px(160.0))
        .rounded(px(10.0))
        .bg(rgb(0x1A1A26))
        .border_1()
        .border_color(rgba(0xFFFFFFF2))
        .opacity(0.85)
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(
            div()
                .flex_1()
                .bg(rgb(0x12121A))
                .flex()
                .items_center()
                .justify_center()
                .child(img(icon.to_path_buf()).w(px(72.0)).h(px(72.0)).object_fit(ObjectFit::Contain)),
        )
        .child(
            div()
                .h(px(36.0))
                .bg(rgb(0x0D0D13))
                .px(px(6.0))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0xFFFFFF))
                        .truncate()
                        .child(name.to_string()),
                ),
        )
}

#[allow(clippy::too_many_arguments)]
pub fn render_launcher_card(
    item: &LauncherItem,
    icon_path: PathBuf,
    is_focused: bool,
    is_dragging: bool,
    show_category_badge: bool,
    palette: &ThemePalette,
    window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> AnyElement {
    let item_id = item.id;
    let card_u64 = item.id.as_u128() as u64;
    let item_for_click = item.clone();
    let drag_payload = DraggedLauncher {
        id: item.id,
        name: item.name.clone(),
        icon_path: icon_path.clone(),
    };
    let hover_border = palette.card_hover_border;
    let corner_accent = palette.card_corner_accent;
    let play_btn = palette.play_button;
    let play_icon = palette.play_icon;
    let is_favorite = item.is_favorite;
    let cat_label = item.category.clone();

    let (hover_state, is_hovered) = tracked_hover_state(("card-hover", card_u64), window, cx);
    let p = hover_spring(("card-motion", card_u64), is_focused || is_hovered, window, cx);

    let play_size = 42.0 * (0.86 + 0.14 * p);
    let play_icon_size = 19.0 * (0.86 + 0.14 * p);
    let corner_len = 8.0 + 5.0 * p;
    let border_col = blend_hsla(palette.card_border, hover_border, p);
    let mut hover_scrim = palette.card_hover_scrim;
    hover_scrim.a *= p;
    let star_alpha = if is_favorite { 1.0 } else { p };

    div()
        .id(("launcher-card", card_u64))
        .w(px(156.0))
        .h(px(186.0))
        .my(px(2.0))
        .when(is_dragging, |s| s.opacity(0.15))
        .cursor_pointer()
        .relative()
        .on_hover(move |entered, _, cx| {
            hover_state.update(cx, |v, cx| {
                if *v != *entered {
                    *v = *entered;
                    cx.notify();
                }
            });
        })
        .on_click(cx.listener(move |this, _ev, _window, cx| {
            this.launch_item(&item_for_click, cx);
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, ev: &MouseDownEvent, _window, cx| {
                this.context_menu = Some(ContextMenuKind::Card {
                    item_id,
                    position: ev.position,
                });
                cx.notify();
                cx.stop_propagation();
            }),
        )
        .on_drag(drag_payload, |dragged, _offset, _window, cx| {
            cx.new(|_| DragPreview {
                name: dragged.name.clone(),
                icon_path: dragged.icon_path.clone(),
            })
        })
        .drag_over::<DraggedLauncher>(move |style, _dragged, _window, _cx| {
            style.border_color(hover_border)
        })
        .on_drop(cx.listener(move |this, dragged: &DraggedLauncher, _window, cx| {
            if dragged.id != item_id {
                this.reorder_items(dragged.id, item_id, true, cx);
            }
        }))
        .child(
            // Inner card body shifts smoothly (-4px) on hover/focus without moving flex neighbors or shrinking outer hitbox
            div()
                .id(("launcher-card-body", card_u64))
                .size_full()
                .rounded(px(12.0))
                .bg(palette.card)
                .border_1()
                .border_color(border_col)
                .when(palette.is_light, |s| s.shadow_sm())
                .when(p > 0.15, |s| s.shadow_md())
                .overflow_hidden()
                .relative()
                .top(px(-4.0 * p))
                .flex()
                .flex_col()
                .child(
                    // Top Icon Surface (136px)
                    div()
                        .h(px(136.0))
                        .w_full()
                        .bg(palette.card_icon)
                        .relative()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .w(px(92.0))
                                .h(px(92.0))
                                .rounded(px(18.0))
                                .overflow_hidden()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    img(icon_path)
                                        .size_full()
                                        .object_fit(ObjectFit::Contain),
                                ),
                        )
                        .when(show_category_badge, |this| {
                            this.child(
                                div()
                                    .absolute()
                                    .top(px(8.0))
                                    .left(px(8.0))
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(5.0))
                                    .bg(palette.badge_bg)
                                    .text_size(px(9.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(palette.badge_fg)
                                    .child(cat_label),
                            )
                        })
                        .when(p > 0.01, |this| {
                            this.child(
                                // Subtle hover scrim + circular Play glyph
                                div()
                                    .id(("launcher-card-play", card_u64))
                                    .absolute()
                                    .inset_0()
                                    .bg(hover_scrim)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        div()
                                            .w(px(play_size))
                                            .h(px(play_size))
                                            .rounded_full()
                                            .bg(play_btn)
                                            .border_1()
                                            .border_color(palette.card_border)
                                            .opacity(p)
                                            .shadow_md()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .pl(px(2.0))
                                            .text_color(play_icon)
                                            .child(Icon::new(LucideIcon::Play).size(px(play_icon_size))),
                                    ),
                            )
                        })
                        .when(star_alpha > 0.05, |this| {
                            this.child(
                                div()
                                    .id(("launcher-card-fav", card_u64))
                                    .absolute()
                                    .top(px(8.0))
                                    .right(px(8.0))
                                    .w(px(24.0))
                                    .h(px(24.0))
                                    .rounded_full()
                                    .bg(palette.star_badge_bg)
                                    .border_1()
                                    .border_color(palette.card_border)
                                    .opacity(star_alpha)
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(if is_favorite {
                                        palette.star_active
                                    } else {
                                        palette.star_inactive
                                    })
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.toggle_favorite(item_id, cx);
                                    }))
                                    .child(
                                        Icon::new(if is_favorite {
                                            LucideIcon::StarFill
                                        } else {
                                            LucideIcon::Star
                                        })
                                        .size(px(12.0)),
                                    ),
                            )
                        }),
                )
                .child(
                    // Bottom Footer (50px)
                    div()
                        .h(px(50.0))
                        .w_full()
                        .bg(palette.card_footer)
                        .px(px(10.0))
                        .pb(px(4.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .w_full()
                                .line_clamp(2)
                                .text_ellipsis()
                                .text_center()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(palette.card_name)
                                .line_height(px(15.0))
                                .child(item.name.clone()),
                        ),
                )
                .when(p > 0.01, |this| {
                    this.child(
                        div()
                            .id(("launcher-card-accent", card_u64))
                            .absolute()
                            .inset_0()
                            .rounded(px(12.0))
                            .border_color(hover_border)
                            .border_2()
                            .opacity(p)
                            .when(!palette.is_light, |dark| {
                                dark.child(
                                    div()
                                        .absolute()
                                        .top(px(8.0))
                                        .left(px(8.0))
                                        .w(px(corner_len))
                                        .h(px(2.0))
                                        .bg(corner_accent),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .top(px(8.0))
                                        .left(px(8.0))
                                        .w(px(2.0))
                                        .h(px(corner_len))
                                        .bg(corner_accent),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .bottom(px(8.0))
                                        .right(px(8.0))
                                        .w(px(corner_len))
                                        .h(px(2.0))
                                        .bg(corner_accent),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .bottom(px(8.0))
                                        .right(px(8.0))
                                        .w(px(2.0))
                                        .h(px(corner_len))
                                        .bg(corner_accent),
                                )
                            }),
                    )
                }),
        )
        .into_any_element()
}
