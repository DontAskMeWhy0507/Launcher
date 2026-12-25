use crate::state::app_state::LauncherApp;
use crate::ui::motion::{blend_hsla, hover_spring};
use crate::ui::theme::ThemePalette;
use gpui_kit::component::input::Input;
use gpui_kit::component::{Icon, IconName};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub fn render_search_bar(
    app: &LauncherApp,
    palette: &ThemePalette,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let is_focused = app.search_input.focus_handle(cx).is_focused(window);
    let focus_p = hover_spring("search-bar-focus", is_focused, window, cx);
    let border_col = blend_hsla(palette.search_border, palette.accent_blue, focus_p);
    let icon_col = blend_hsla(palette.placeholder, palette.accent_blue, focus_p);

    let match_count = app.filtered_launcher_indices().len();
    let count_label = if match_count == 1 {
        "1 item".to_string()
    } else {
        format!("{match_count} items")
    };
    let show_shortcut_hint = app.search_text.trim().is_empty() && !is_focused;

    div()
        .flex_1()
        .max_w(px(460.0))
        .h(px(38.0))
        .rounded(px(10.0))
        .bg(palette.search)
        .border_1()
        .border_color(border_col)
        .px(px(12.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .text_color(icon_col)
                .flex()
                .items_center()
                .child(Icon::new(IconName::Search).size(px(16.0))),
        )
        .child(
            div().flex_1().min_w(px(80.0)).child(
                Input::new(&app.search_input)
                    .appearance(false)
                    .cleanable(true)
                    .text_color(palette.search_text)
                    .text_size(px(14.0)),
            ),
        )
        .when(show_shortcut_hint, |this| {
            this.child(
                div()
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(5.0))
                    .bg(palette.badge_bg)
                    .border_1()
                    .border_color(palette.list_border)
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.badge_fg)
                    .child("Ctrl+F"),
            )
        })
        .child(
            div()
                .px(px(8.0))
                .py(px(2.0))
                .rounded(px(5.0))
                .bg(palette.badge_bg)
                .text_size(px(11.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.badge_fg)
                .child(count_label),
        )
}
