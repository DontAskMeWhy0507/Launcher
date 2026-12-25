use gpui_kit::base::{Spring, spring};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::{
    AnyElement, App, Div, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, Rgba,
    ScrollDelta, ScrollEvent, ScrollHandle, SpringConfig, SpringState, StatefulInteractiveElement,
    Styled, Window, div, point, px,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub fn named_id(base: &'static str, channel: &'static str) -> ElementId {
    ElementId::NamedChild(Arc::new(ElementId::from(base)), channel.into())
}

/// Critically damped spring value in `0.0..=1.0` for hover/focus/tab transitions.
pub fn hover_spring(id: impl Into<ElementId>, active: bool, window: &mut Window, cx: &mut App) -> f32 {
    if cx.reduce_motion() {
        return if active { 1.0 } else { 0.0 };
    }
    let policy = Spring::new(Duration::from_millis(160))
        .with_damping(1.0)
        .with_epsilon(0.008);
    spring(
        id.into(),
        if active { 1.0_f32 } else { 0.0_f32 },
        policy,
        window,
        cx,
    )
    .clamp(0.0, 1.0)
}

/// Helper that tracks element hover in keyed window state and drives a VSync spring `0.0..=1.0`.
pub fn tracked_hover_state(
    id: impl Into<ElementId>,
    window: &mut Window,
    cx: &mut App,
) -> (gpui_kit::Entity<bool>, bool) {
    let state = window.use_keyed_state(id.into(), cx, |_, _| false);
    let hovered = *state.read(cx);
    (state, hovered)
}

pub fn blend_hsla(from: Hsla, to: Hsla, t: f32) -> Hsla {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return from;
    }
    if t >= 1.0 {
        return to;
    }
    let a = Rgba::from(from);
    let b = Rgba::from(to);
    Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
    .into()
}

struct SmoothScrollState {
    handle: ScrollHandle,
    spring: SpringState,
    target: f32,
    active: bool,
    updated_at: Instant,
}

impl Default for SmoothScrollState {
    fn default() -> Self {
        Self {
            handle: ScrollHandle::default(),
            spring: SpringState::default(),
            target: 0.0,
            active: false,
            updated_at: Instant::now(),
        }
    }
}

/// Vertical scroll container with smooth VSync spring interpolation for stepped mouse-wheel lines.
pub fn smooth_scroll_y(
    id: impl Into<ElementId>,
    content: Div,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id: ElementId = id.into();
    let state_entity = window.use_keyed_state((id.clone(), "smooth-scroll"), cx, |_, _| {
        SmoothScrollState::default()
    });

    let scroll_handle = {
        let st = state_entity.read(cx);
        let handle = st.handle.clone();
        let active = st.active;

        if active {
            let max_y = handle.max_offset().y.as_f32().max(0.0);
            let cur_offset = handle.offset();
            let cur_y = cur_offset.y.as_f32();
            let omega = std::f32::consts::TAU / 0.19;
            let cfg = SpringConfig::new(omega * omega, 2.0 * omega, 1.0);
            let now = Instant::now();

            state_entity.update(cx, |s, _| {
                if (cur_y - s.spring.position).abs() > 1.5 {
                    // External scroll (scrollbar drag or trackpad pixel scroll) took over.
                    s.active = false;
                    s.spring.velocity = 0.0;
                    return;
                }
                let dt = now.duration_since(s.updated_at).as_secs_f32().clamp(0.0, 0.05);
                s.updated_at = now;
                s.target = s.target.clamp(-max_y, 0.0);
                s.spring = cfg.step(s.spring, s.target, dt);
                s.spring.position = s.spring.position.clamp(-max_y, 0.0);

                if cfg.is_settled(s.spring, s.target, 0.35) {
                    s.spring = SpringState {
                        position: s.target,
                        velocity: 0.0,
                    };
                    s.active = false;
                    handle.set_offset(point(cur_offset.x, px(s.target)));
                } else {
                    handle.set_offset(point(cur_offset.x, px(s.spring.position)));
                    window.request_animation_frame();
                }
            });
        }
        handle
    };

    let view = window.current_view();
    let handle_for_wheel = scroll_handle.clone();
    let state_for_wheel = state_entity.clone();

    let wrapped_content = div()
        .id((id.clone(), "content"))
        .flex_none()
        .w_full()
        .min_h_full()
        .flex()
        .flex_col()
        .child(content)
        .on_scroll(move |ev: &ScrollEvent, window, cx| {
            if cx.reduce_motion() || !matches!(ev.delta, ScrollDelta::Lines(_)) {
                state_for_wheel.update(cx, |s, _| {
                    s.active = false;
                    s.spring.velocity = 0.0;
                });
                return;
            }

            let max_y = handle_for_wheel.max_offset().y.as_f32().max(0.0);
            if max_y <= 0.0 {
                return;
            }

            let dy = ev.delta.pixel_delta(window.line_height()).y.as_f32();
            if dy.abs() < f32::EPSILON {
                return;
            }

            let cur_y = handle_for_wheel.offset().y.as_f32();
            let mut handled = false;
            state_for_wheel.update(cx, |s, _| {
                let base_target = if s.active { s.target } else { cur_y };
                let at_top = dy > 0.0 && base_target >= -0.25;
                let at_bottom = dy < 0.0 && base_target <= -(max_y - 0.25);
                if at_top || at_bottom {
                    return;
                }
                if !s.active {
                    s.spring = SpringState {
                        position: cur_y,
                        velocity: 0.0,
                    };
                    s.target = cur_y;
                    s.updated_at = Instant::now();
                    s.active = true;
                }
                s.target = (s.target + dy).clamp(-max_y, 0.0);
                handled = true;
            });

            if handled {
                cx.stop_propagation();
                cx.notify(view);
            }
        });

    div()
        .id(id.clone())
        .size_full()
        .relative()
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(
            div()
                .id((id, "area"))
                .size_full()
                .flex()
                .flex_col()
                .track_scroll(&scroll_handle)
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .child(wrapped_content),
        )
        .vertical_scrollbar(&scroll_handle)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::rgb;

    #[test]
    fn blend_hsla_clamps_endpoints_and_interpolates_midpoint() {
        let black: Hsla = rgb(0x000000).into();
        let white: Hsla = rgb(0xFFFFFF).into();
        assert_eq!(blend_hsla(black, white, -0.5), black);
        assert_eq!(blend_hsla(black, white, 1.5), white);
        let mid: Rgba = blend_hsla(black, white, 0.5).into();
        assert!((mid.r - 0.5).abs() < 0.02);
        assert!((mid.g - 0.5).abs() < 0.02);
        assert!((mid.b - 0.5).abs() < 0.02);
    }

    #[test]
    fn smooth_scroll_spring_converges_without_overshoot() {
        let omega = std::f32::consts::TAU / 0.19;
        let cfg = SpringConfig::new(omega * omega, 2.0 * omega, 1.0);
        let mut st = SpringState {
            position: 0.0,
            velocity: 0.0,
        };
        for _ in 0..40 {
            st = cfg.step(st, -120.0, 1.0 / 60.0);
            assert!(st.position <= 0.0 && st.position >= -120.5);
        }
        assert!(cfg.is_settled(st, -120.0, 0.35));
    }
}
