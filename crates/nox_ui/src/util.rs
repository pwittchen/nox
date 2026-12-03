//! Small shared helpers.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyView, App, AppContext as _, Bounds, Context, Corner, InteractiveElement as _, IntoElement,
    ParentElement, Pixels, Render, SharedString, Styled, Window, WindowHandle, anchored, canvas, deferred,
    div, point, px,
};

use crate::theme::Theme;

/// How long overlays (palette, sheets) take to appear (SPEC §5.1 Motion).
pub const APPEAR_DURATION: Duration = Duration::from_millis(140);
/// How far they slide down while fading in.
pub const APPEAR_SLIDE: f32 = 8.;

/// Fades `el` in while sliding it down by [`APPEAR_SLIDE`]: `slide(el, offset)` applies an
/// offset that goes from `-APPEAR_SLIDE` to 0 (ease-out). The animation restarts whenever the
/// element appears again (GPUI drops the state of an element that isn't rendered). Under Reduce
/// Motion, `el` is shown as is (offset 0).
pub fn fade_slide_in(
    id: impl Into<gpui::ElementId>,
    reduce_motion: bool,
    el: gpui::Div,
    slide: impl Fn(gpui::Div, f32) -> gpui::Div + 'static,
) -> gpui::AnyElement {
    use gpui::AnimationExt as _;
    if reduce_motion {
        return slide(el, 0.).into_any_element();
    }
    let anim = gpui::Animation::new(APPEAR_DURATION).with_easing(ease_out_cubic);
    el.with_animation(id, anim, move |el, d| slide(el, -APPEAR_SLIDE * (1. - d)).opacity(d))
        .into_any_element()
}

fn ease_out_cubic(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}

/// For single-instance windows (Settings, About): brings `handle`'s window to the front if it is
/// still open and returns whether it was. Activation is deferred, because the action that asks
/// for it may be dispatched while that very window is being updated (it's the key window), and
/// a nested update would fail.
pub fn activate_if_open<V: 'static>(handle: Option<WindowHandle<V>>, cx: &mut App) -> bool {
    let Some(h) = handle else { return false };
    if !cx.windows().iter().any(|w| w.window_id() == h.window_id()) {
        return false;
    }
    cx.defer(move |cx| {
        let _ = h.update(cx, |_, window, _| window.activate_window());
    });
    true
}

/// `4m 12s`, `30s`, `2h 5m`.
#[must_use]
pub fn short_duration(d: Duration) -> String {
    let s = d.as_secs();
    if s < 60 {
        format!("{s}s")
    } else if s < 3600 {
        format!("{}m {}s", s / 60, s % 60)
    } else {
        format!("{}h {}m", s / 3600, (s % 3600) / 60)
    }
}

struct Tooltip {
    text: String,
}

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::global(cx);
        div()
            .px(px(8.))
            .py(px(4.))
            .rounded(px(6.))
            .bg(theme.bg_elevated)
            .border_1()
            .border_color(theme.border)
            .text_size(px(11.))
            .text_color(theme.text)
            .children(self.text.lines().map(|l| div().child(l.to_string())).collect::<Vec<_>>())
    }
}

pub fn tooltip(text: String, _window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Tooltip { text }).into()
}

/// Where a one-line label is clipped: the bounds of its box when its text is wider than the box,
/// `None` when it fits. [`overflow_probe`] writes it on every frame.
#[derive(Clone, Default)]
pub struct Overflow(Rc<Cell<Option<Bounds<Pixels>>>>);

impl Overflow {
    #[must_use]
    pub fn clipped(&self) -> Option<Bounds<Pixels>> {
        self.0.get()
    }
}

/// Measures `text` in the inherited text style against the box of its parent (which must be
/// `relative()`) and records in `overflow` whether it is clipped. Paints nothing.
#[must_use]
pub fn overflow_probe(text: SharedString, overflow: Overflow) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            let style = window.text_style();
            let size = style.font_size.to_pixels(window.rem_size());
            let text: SharedString = text.replace('\n', " ").into();
            let run = style.to_run(text.len());
            let width = window.text_system().shape_line(text, size, &[run], None).width;
            overflow.0.set((width > bounds.size.width + px(0.5)).then_some(bounds));
        },
        |_, (), _, _| {},
    )
    .absolute()
    .inset_0()
}

/// A one-line hint showing the whole `text` of a clipped label, floating just outside its
/// parent's box (which must be `relative()`), aligned with the box's left edge: below it, or
/// above it when `above` (the tab bar at the window's bottom edge).
#[must_use]
pub fn label_hint(text: String, above: bool, theme: &Theme) -> impl IntoElement {
    const GAP: f32 = 4.;
    let hint = div()
        .occlude()
        .max_w(px(640.))
        .px(px(8.))
        .py(px(4.))
        .rounded(px(6.))
        .bg(theme.bg_elevated)
        .border_1()
        .border_color(theme.border)
        .shadow_md()
        .text_size(px(11.))
        .text_color(theme.text)
        .whitespace_nowrap()
        .overflow_hidden()
        .text_ellipsis()
        .child(text);
    let (corner, offset) = if above { (Corner::BottomLeft, -GAP) } else { (Corner::TopLeft, GAP) };
    let at = div().absolute().left_0().size_0();
    let at = if above { at.top_0() } else { at.bottom_0() };
    at.child(
        deferred(
            anchored()
                .anchor(corner)
                .offset(point(px(0.), px(offset)))
                .snap_to_window_with_margin(px(4.))
                .child(hint),
        )
        .with_priority(1),
    )
}

/// Fuzzy subsequence match; higher is better, `None` = no match.
#[must_use]
pub fn fuzzy_score(query: &str, text: &str) -> Option<i32> {
    if query.is_empty() {
        return Some(0);
    }
    let q: Vec<char> = query.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let mut score = 0i32;
    let mut ti = 0usize;
    let mut last_match: Option<usize> = None;
    for qc in q {
        let mut found = false;
        while ti < t.len() {
            if t[ti] == qc {
                score += 10;
                if last_match.is_some_and(|l| l + 1 == ti) {
                    score += 15; // consecutive
                }
                if ti == 0 || matches!(t[ti - 1], ' ' | '/' | '-' | '_' | '.' | ':') {
                    score += 20; // word start
                }
                last_match = Some(ti);
                ti += 1;
                found = true;
                break;
            }
            ti += 1;
        }
        if !found {
            return None;
        }
    }
    score -= t.len() as i32 / 4;
    Some(score)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy() {
        assert!(fuzzy_score("spv", "Split Vertically").is_some());
        assert!(fuzzy_score("xyz", "Split Vertically").is_none());
        assert!(
            fuzzy_score("new tab", "New Tab").unwrap() > fuzzy_score("new tab", "New Agent Tab").unwrap()
        );
    }

    #[test]
    fn durations() {
        assert_eq!(short_duration(Duration::from_secs(30)), "30s");
        assert_eq!(short_duration(Duration::from_secs(252)), "4m 12s");
        assert_eq!(short_duration(Duration::from_mins(125)), "2h 5m");
    }

    #[test]
    fn fuzzy_prefers_word_starts_and_runs() {
        assert_eq!(fuzzy_score("", "anything"), Some(0));
        assert!(fuzzy_score("st", "Split Tab").unwrap() > fuzzy_score("st", "Last").unwrap(), "word starts");
        assert!(fuzzy_score("ab", "ab").unwrap() > fuzzy_score("ab", "a-x-b").unwrap() - 20, "consecutive");
        assert!(fuzzy_score("ba", "ab").is_none(), "order matters");
        assert_eq!(short_duration(Duration::from_secs(0)), "0s");
        assert_eq!(short_duration(Duration::from_secs(3600)), "1h 0m");
    }

    /// Two 120 px labels: a short title and a long one.
    struct Labels(Overflow, Overflow);

    impl Render for Labels {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let label = |text: &'static str, o: &Overflow| {
                div()
                    .relative()
                    .w(px(120.))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(text)
                    .child(overflow_probe(text.into(), o.clone()))
            };
            div()
                .text_size(px(12.))
                .child(label("1 ~", &self.0))
                .child(label("2 a very long tab title that cannot possibly fit in a pill", &self.1))
        }
    }

    #[gpui::test]
    fn overflow_probes_flag_only_clipped_labels(cx: &mut gpui::TestAppContext) {
        crate::test_support::init(cx);
        let (short, long) = (Overflow::default(), Overflow::default());
        let (s, l) = (short.clone(), long.clone());
        let (_, cx) = cx.add_window_view(|_, _| Labels(s, l));
        cx.run_until_parked();
        assert!(short.clipped().is_none());
        let b = long.clipped().expect("long title is clipped");
        assert_eq!(b.size.width, px(120.));
    }

    #[gpui::test]
    fn single_instance_windows_are_activated(cx: &mut gpui::TestAppContext) {
        crate::test_support::init(cx);
        assert!(!cx.update(|cx| activate_if_open::<Tooltip>(None, cx)));
        let handle = cx.add_window(|_, _| Tooltip { text: "line one\nline two".into() });
        cx.run_until_parked();
        assert!(cx.update(|cx| activate_if_open(Some(handle), cx)));
        cx.run_until_parked();
        cx.update(|cx| handle.update(cx, |_, window, _| window.remove_window())).unwrap();
        cx.run_until_parked();
        assert!(!cx.update(|cx| activate_if_open(Some(handle), cx)), "closed windows aren't");
    }

    #[gpui::test]
    fn tooltips_render_each_line(cx: &mut gpui::TestAppContext) {
        crate::test_support::init(cx);
        let cx = cx.add_empty_window();
        let view = cx.update(|window, cx| tooltip("a\nb".into(), window, cx));
        assert_eq!(view.entity_type(), std::any::TypeId::of::<Tooltip>());
        let _ = cx.draw(
            gpui::point(gpui::px(0.), gpui::px(0.)),
            gpui::size(gpui::px(200.), gpui::px(100.)),
            |_, _| view,
        );
    }
}
