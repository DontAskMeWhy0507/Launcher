use crate::core::models::{APP_CATEGORY, GAME_CATEGORY};
use crate::core::normalization::normalize_category;
use crate::state::app_state::{ActiveDialog, ContextMenuKind, LauncherApp};
use crate::ui::motion::{blend_hsla, hover_spring, named_id, tracked_hover_state};
use crate::ui::theme::ThemePalette;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::Icon;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::time::Duration;

fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

pub fn render_context_menu(
    app: &LauncherApp,
    menu: &ContextMenuKind,
    palette: &ThemePalette,
    window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let pos = match menu {
        ContextMenuKind::Card { position, .. } | ContextMenuKind::Fab { position } => *position,
    };

    let mut sep_count = 0usize;
    let mut item_count = 4usize;

    let mut entries: Vec<AnyElement> = vec![
        menu_item(
            "ctx-add-app",
            Some(LucideIcon::Plus),
            "Add application",
            false,
            palette,
            cx.listener(|this, _, _, cx| this.add_file_prompt(cx)),
            window,
            cx,
        )
        .into_any_element(),
        menu_item(
            "ctx-add-folder",
            Some(LucideIcon::FolderPlus),
            "Add folder",
            false,
            palette,
            cx.listener(|this, _, _, cx| this.add_folder_prompt(cx)),
            window,
            cx,
        )
        .into_any_element(),
        menu_item(
            "ctx-add-calc",
            Some(LucideIcon::Calculator),
            "Add Calculator",
            false,
            palette,
            cx.listener(|this, _, _, cx| this.add_calculator(cx)),
            window,
            cx,
        )
        .into_any_element(),
        menu_item(
            "ctx-add-clock",
            Some(LucideIcon::Clock),
            "Add Clock",
            false,
            palette,
            cx.listener(|this, _, _, cx| this.add_clock(cx)),
            window,
            cx,
        )
        .into_any_element(),
    ];

    if let ContextMenuKind::Card { item_id, .. } = menu
        && let Some(item) = app.launchers.iter().find(|x| x.id == *item_id).cloned()
    {
        let id = item.id;
        let move_label = if normalize_category(Some(&item.category)) == GAME_CATEGORY {
            "Move to APPS"
        } else {
            "Move to GAMES"
        };
        let fav_label = if item.is_favorite {
            "Remove from Favorites"
        } else {
            "Add to Favorites"
        };
        let fav_icon = if item.is_favorite {
            LucideIcon::StarFill
        } else {
            LucideIcon::Star
        };

        entries.push(menu_separator(palette).into_any_element());
        entries.push(
            menu_item(
                "ctx-edit",
                Some(LucideIcon::Pencil),
                "Edit application",
                false,
                palette,
                cx.listener(move |this, _, window, cx| this.request_edit_item(id, window, cx)),
                window,
                cx,
            )
            .into_any_element(),
        );
        entries.push(
            menu_item(
                "ctx-icon",
                Some(LucideIcon::Image),
                "Change icon",
                false,
                palette,
                cx.listener(move |this, _, _, cx| this.edit_icon_prompt(id, cx)),
                window,
                cx,
            )
            .into_any_element(),
        );
        entries.push(
            menu_item(
                "ctx-cat",
                Some(LucideIcon::ArrowLeftRight),
                move_label,
                false,
                palette,
                cx.listener(move |this, _, _, cx| this.toggle_category(id, cx)),
                window,
                cx,
            )
            .into_any_element(),
        );
        entries.push(
            menu_item(
                "ctx-loc",
                Some(LucideIcon::FolderOpen),
                "Open file location",
                false,
                palette,
                cx.listener(move |this, _, _, cx| this.open_file_location(&item, cx)),
                window,
                cx,
            )
            .into_any_element(),
        );
        entries.push(
            menu_item(
                "ctx-fav",
                Some(fav_icon),
                fav_label,
                false,
                palette,
                cx.listener(move |this, _, _, cx| this.toggle_favorite(id, cx)),
                window,
                cx,
            )
            .into_any_element(),
        );
        entries.push(menu_separator(palette).into_any_element());
        entries.push(
            menu_item(
                "ctx-del",
                Some(LucideIcon::Trash),
                "Delete application",
                true,
                palette,
                cx.listener(move |this, _, _, cx| this.request_delete_item(id, cx)),
                window,
                cx,
            )
            .into_any_element(),
        );
        sep_count += 2;
        item_count += 6;
    }

    let menu_width = px(210.0);
    let menu_height = px(12.0 + (item_count as f32) * 32.0 + (sep_count as f32) * 9.0);
    let viewport = window.viewport_size();
    let max_left = (viewport.width - menu_width - px(12.0)).max(px(12.0));
    let max_top = (viewport.height - menu_height - px(12.0)).max(px(12.0));
    let left = pos.x.clamp(px(12.0), max_left);
    let top = pos.y.clamp(px(12.0), max_top);

    let menu_anim_id = SharedString::from(format!(
        "ctx-menu-enter-{}-{}",
        left.as_f32() as i32,
        top.as_f32() as i32
    ));

    div()
        .id("context-menu-backdrop")
        .absolute()
        .inset_0()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                this.context_menu = None;
                cx.notify();
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|this, _, _, cx| {
                this.context_menu = None;
                cx.notify();
            }),
        )
        .child(
            div()
                .id("context-menu-box")
                .absolute()
                .left(left)
                .top(top)
                .w(px(210.0))
                .py(px(6.0))
                .rounded(px(10.0))
                .bg(palette.dialog_panel)
                .border_1()
                .border_color(palette.dialog_border)
                .shadow_lg()
                .flex()
                .flex_col()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .children(entries)
                .with_animation(
                    menu_anim_id,
                    Animation::new(Duration::from_millis(140)).with_easing(ease_out_cubic),
                    move |el, p| el.top(top + px(6.0 * (1.0 - p))).opacity(p),
                ),
        )
}

#[allow(clippy::too_many_arguments)]
fn menu_item(
    id: &'static str,
    icon: Option<LucideIcon>,
    label: &'static str,
    is_destructive: bool,
    palette: &ThemePalette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (hover_state, hovered) = tracked_hover_state(named_id(id, "ctx-hover"), window, cx);
    let p = hover_spring(named_id(id, "ctx-motion"), hovered, window, cx);
    let bg = blend_hsla(
        gpui_kit::transparent_black(),
        if is_destructive {
            palette.clean_button_bg
        } else {
            palette.tab_hover_bg
        },
        p,
    );
    let fg = if is_destructive {
        palette.clean_button_text
    } else {
        palette.dialog_text
    };

    div()
        .id(id)
        .h(px(34.0))
        .mx(px(4.0))
        .px(px(10.0))
        .rounded(px(6.0))
        .bg(bg)
        .flex()
        .items_center()
        .gap(px(9.0))
        .text_size(px(13.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .cursor_pointer()
        .on_hover(move |entered, _, cx| {
            hover_state.update(cx, |v, cx| {
                if *v != *entered {
                    *v = *entered;
                    cx.notify();
                }
            });
        })
        .on_click(on_click)
        .when_some(icon, |this, ic| this.child(Icon::new(ic).size(px(14.5))))
        .child(label)
        .into_any_element()
}

fn menu_separator(palette: &ThemePalette) -> impl IntoElement {
    div()
        .my(px(4.0))
        .mx(px(8.0))
        .h(px(1.0))
        .bg(palette.dialog_border)
}

pub fn render_dialog(
    app: &LauncherApp,
    dialog: &ActiveDialog,
    palette: &ThemePalette,
    window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let anim_key = match dialog {
        ActiveDialog::Message { .. } => "dlg-enter-msg",
        ActiveDialog::ConfirmDelete { .. } => "dlg-enter-del",
        ActiveDialog::ConfirmClean { .. } => "dlg-enter-clean",
        ActiveDialog::EditLauncher { .. } => "dlg-enter-edit",
    };

    let allow_backdrop_dismiss = !matches!(dialog, ActiveDialog::EditLauncher { .. });
    let content = match dialog {
        ActiveDialog::Message { title, message } => {
            render_message_dialog(title, message, palette, window, cx).into_any_element()
        }
        ActiveDialog::ConfirmDelete { item_id, name } => render_confirm_dialog(
            "Delete Application",
            &format!("Delete {name}?"),
            "Delete",
            true,
            palette,
            cx.listener({
                let id = *item_id;
                move |this, _, _, cx| this.confirm_delete_item(id, cx)
            }),
            window,
            cx,
        )
        .into_any_element(),
        ActiveDialog::ConfirmClean {
            invalid_ids,
            message,
        } => render_confirm_dialog(
            "Clean Missing Applications",
            message,
            "Confirm",
            false,
            palette,
            cx.listener({
                let ids = invalid_ids.clone();
                move |this, _, _, cx| this.confirm_clean_missing(ids.clone(), cx)
            }),
            window,
            cx,
        )
        .into_any_element(),
        ActiveDialog::EditLauncher {
            item_id,
            category,
            error,
        } => render_edit_dialog(app, *item_id, category, error.as_deref(), palette, window, cx)
            .into_any_element(),
    };

    div()
        .id("modal-backdrop")
        .absolute()
        .inset_0()
        .bg(hsla(0.0, 0.0, 0.0, 0.6))
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                if allow_backdrop_dismiss {
                    this.dialog = None;
                    cx.notify();
                }
                cx.stop_propagation();
            }),
        )
        .child(
            div()
                .relative()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(content)
                .with_animation(
                    anim_key,
                    Animation::new(Duration::from_millis(180)).with_easing(ease_out_cubic),
                    |el, p| el.top(px(12.0 * (1.0 - p))).opacity(p),
                ),
        )
        .with_animation(
            (anim_key, 1usize),
            Animation::new(Duration::from_millis(160)).with_easing(ease_out_cubic),
            |el, p| el.bg(hsla(0.0, 0.0, 0.0, 0.6 * p)),
        )
}

fn render_message_dialog(
    title: &str,
    message: &str,
    palette: &ThemePalette,
    window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    div()
        .w(px(500.0))
        .rounded(px(12.0))
        .bg(palette.dialog_bg)
        .border_1()
        .border_color(palette.dialog_border)
        .p(px(20.0))
        .shadow_lg()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(
            div()
                .text_size(px(16.0))
                .font_weight(FontWeight::BOLD)
                .text_color(palette.dialog_text)
                .child(title.to_string()),
        )
        .child(
            div()
                .text_size(px(13.5))
                .line_height(px(20.0))
                .text_color(palette.dialog_text)
                .child(message.to_string()),
        )
        .child(
            div()
                .flex()
                .justify_end()
                .child(dialog_button(
                    "dlg-ok",
                    "OK",
                    true,
                    false,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.dialog = None;
                        cx.notify();
                    }),
                    window,
                    cx,
                )),
        )
}

#[allow(clippy::too_many_arguments)]
fn render_confirm_dialog(
    title: &str,
    message: &str,
    primary_label: &'static str,
    is_destructive: bool,
    palette: &ThemePalette,
    on_confirm: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    div()
        .w(px(500.0))
        .rounded(px(12.0))
        .bg(palette.dialog_bg)
        .border_1()
        .border_color(palette.dialog_border)
        .p(px(20.0))
        .shadow_lg()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(
            div()
                .text_size(px(16.0))
                .font_weight(FontWeight::BOLD)
                .text_color(palette.dialog_text)
                .child(title.to_string()),
        )
        .child(
            div()
                .max_h(px(320.0))
                .overflow_hidden()
                .text_size(px(14.0))
                .line_height(px(20.0))
                .text_color(palette.dialog_text)
                .child(message.to_string()),
        )
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.0))
                .child(dialog_button(
                    "dlg-cancel",
                    "Cancel",
                    false,
                    false,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.dialog = None;
                        cx.notify();
                    }),
                    window,
                    cx,
                ))
                .child(dialog_button(
                    "dlg-confirm",
                    primary_label,
                    true,
                    is_destructive,
                    palette,
                    on_confirm,
                    window,
                    cx,
                )),
        )
}

fn render_edit_dialog(
    app: &LauncherApp,
    item_id: uuid::Uuid,
    category: &str,
    error: Option<&str>,
    palette: &ThemePalette,
    window: &mut Window,
    cx: &mut Context<LauncherApp>,
) -> impl IntoElement {
    let is_games = category.eq_ignore_ascii_case(GAME_CATEGORY);

    div()
        .w(px(560.0))
        .rounded(px(12.0))
        .bg(palette.dialog_bg)
        .border_1()
        .border_color(palette.dialog_border)
        .p(px(20.0))
        .shadow_lg()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .text_size(px(16.0))
                .font_weight(FontWeight::BOLD)
                .text_color(palette.dialog_text)
                .child("Edit Application"),
        )
        // Name
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.dialog_text)
                        .child("Name"),
                )
                .child(
                    div()
                        .h(px(36.0))
                        .px(px(10.0))
                        .rounded(px(6.0))
                        .bg(palette.dialog_panel)
                        .border_1()
                        .border_color(palette.dialog_border)
                        .flex()
                        .items_center()
                        .child(
                            Input::new(&app.edit_name_input)
                                .appearance(false)
                                .text_color(palette.dialog_text),
                        ),
                ),
        )
        // Path
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.dialog_text)
                        .child("Path"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex_1()
                                .h(px(36.0))
                                .px(px(10.0))
                                .rounded(px(6.0))
                                .bg(palette.dialog_panel)
                                .border_1()
                                .border_color(palette.dialog_border)
                                .flex()
                                .items_center()
                                .child(
                                    Input::new(&app.edit_path_input)
                                        .appearance(false)
                                        .text_color(palette.dialog_text),
                                ),
                        )
                        .child(dialog_button(
                            "dlg-browse-file",
                            "Browse File",
                            false,
                            false,
                            palette,
                            cx.listener(|this, _, window, cx| this.browse_edit_file(window, cx)),
                            window,
                            cx,
                        ))
                        .child(dialog_button(
                            "dlg-browse-folder",
                            "Browse Folder",
                            false,
                            false,
                            palette,
                            cx.listener(|this, _, window, cx| this.browse_edit_folder(window, cx)),
                            window,
                            cx,
                        )),
                ),
        )
        // Category selector
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.dialog_text)
                        .child("Category"),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(dialog_button(
                            "dlg-cat-games",
                            GAME_CATEGORY,
                            is_games,
                            false,
                            palette,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(ActiveDialog::EditLauncher { category, .. }) =
                                    &mut this.dialog
                                {
                                    *category = GAME_CATEGORY.to_string();
                                    cx.notify();
                                }
                                let _ = item_id;
                            }),
                            window,
                            cx,
                        ))
                        .child(dialog_button(
                            "dlg-cat-apps",
                            APP_CATEGORY,
                            !is_games,
                            false,
                            palette,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(ActiveDialog::EditLauncher { category, .. }) =
                                    &mut this.dialog
                                {
                                    *category = APP_CATEGORY.to_string();
                                    cx.notify();
                                }
                            }),
                            window,
                            cx,
                        )),
                ),
        )
        .when_some(error, |this, err| {
            this.child(
                div()
                    .text_size(px(12.5))
                    .text_color(rgb(0xEF4444))
                    .child(err.to_string()),
            )
        })
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.0))
                .mt(px(4.0))
                .child(dialog_button(
                    "dlg-edit-cancel",
                    "Cancel",
                    false,
                    false,
                    palette,
                    cx.listener(|this, _, _, cx| {
                        this.dialog = None;
                        cx.notify();
                    }),
                    window,
                    cx,
                ))
                .child(dialog_button(
                    "dlg-edit-save",
                    "Save",
                    true,
                    false,
                    palette,
                    cx.listener(|this, _, _, cx| this.save_edit_dialog(cx)),
                    window,
                    cx,
                )),
        )
}

#[allow(clippy::too_many_arguments)]
fn dialog_button(
    id: &'static str,
    label: &'static str,
    is_primary: bool,
    is_destructive: bool,
    palette: &ThemePalette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (hover_state, hovered) = tracked_hover_state(named_id(id, "dlg-btn-hover"), window, cx);
    let p = hover_spring(named_id(id, "dlg-btn-motion"), hovered, window, cx);
    let primary_bg: Hsla = if is_destructive {
        rgb(0xDC2626).into()
    } else {
        palette.accent_blue
    };

    div()
        .id(id)
        .min_w(px(86.0))
        .h(px(34.0))
        .px(px(12.0))
        .rounded(px(6.0))
        .bg(if is_primary {
            primary_bg
        } else {
            palette.dialog_panel
        })
        .border_1()
        .border_color(if is_primary {
            primary_bg
        } else {
            palette.dialog_border
        })
        .text_color(if is_primary {
            rgb(0xFFFFFF).into()
        } else {
            palette.dialog_text
        })
        .opacity(1.0 - 0.12 * p)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(13.0))
        .font_weight(FontWeight::SEMIBOLD)
        .on_hover(move |entered, _, cx| {
            hover_state.update(cx, |v, cx| {
                if *v != *entered {
                    *v = *entered;
                    cx.notify();
                }
            });
        })
        .on_click(on_click)
        .child(label)
        .into_any_element()
}
