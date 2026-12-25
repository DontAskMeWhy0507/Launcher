use gpui_kit::*;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct RippleOverlay {
    started_at: Option<Instant>,
}

impl RippleOverlay {
    pub fn trigger(&mut self, cx: &mut Context<Self>) {
        self.started_at = Some(Instant::now());
        cx.notify();
    }
}

impl Render for RippleOverlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(started) = self.started_at else {
            return div();
        };

        if cx.reduce_motion() {
            self.started_at = None;
            return div();
        }

        let total = Duration::from_millis(680);
        let progress = (started.elapsed().as_secs_f32() / total.as_secs_f32()).min(1.0);
        if progress >= 1.0 {
            self.started_at = None;
            return div();
        }

        window.request_animation_frame();

        let ease_out = 1.0 - (1.0 - progress).powi(3);
        let ring_size = 18.0 + 132.0 * ease_out;
        let ring_alpha = ((1.0 - progress).powi(2) * 0.65).clamp(0.0, 1.0);

        let core_t = (progress / 0.55).min(1.0);
        let core_ease = 1.0 - (1.0 - core_t).powi(3);
        let core_size = 12.0 + 12.0 * core_ease;
        let core_alpha = ((1.0 - core_t) * 0.9).clamp(0.0, 1.0);

        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(180.0))
                    .h(px(180.0))
                    .relative()
                    .child(
                        div()
                            .absolute()
                            .left(px(90.0 - ring_size * 0.5))
                            .top(px(90.0 - ring_size * 0.5))
                            .w(px(ring_size))
                            .h(px(ring_size))
                            .rounded_full()
                            .border_2()
                            .border_color(hsla(217.0 / 360.0, 0.91, 0.60, ring_alpha))
                            .bg(hsla(217.0 / 360.0, 0.91, 0.60, 0.14 * ring_alpha)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(90.0 - core_size * 0.5))
                            .top(px(90.0 - core_size * 0.5))
                            .w(px(core_size))
                            .h(px(core_size))
                            .rounded_full()
                            .bg(hsla(217.0 / 360.0, 0.91, 0.60, core_alpha)),
                    ),
            )
    }
}
