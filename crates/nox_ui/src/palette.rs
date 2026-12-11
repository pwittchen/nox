//! The command palette and pickers (SPEC §5.6): a floating panel below the title bar with a
//! search field, a fuzzy-filtered list with right-aligned hints, `↑` / `↓` to move, `↵` to run,
//! `Esc` to close. Theme / appearance pickers live-preview the highlighted entry. The same view
//! backs Switch Tab…, Switch Workspace…, the agents panel and the other pickers.

use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, Hsla,
    KeyBinding, ScrollStrategy, SharedString, Subscription, UniformListScrollHandle, Window, actions, div,
    prelude::*, px, uniform_list,
};

use crate::text_input::{InputEvent, TextInput};
use crate::theme::Theme;
use crate::util::fuzzy_score;

actions!(nox_palette, [SelectPrev, SelectNext, Confirm, Dismiss, NextTab, PrevTab]);

const CONTEXT: &str = "NoxPalette";

/// Width of the floating panel.
pub const PALETTE_WIDTH: f32 = 560.;
/// Rows shown before the list scrolls.
const MAX_ROWS: usize = 12;
const ROW_H: f32 = 32.;
/// Search field + list + footer at the most rows; used to center the panel.
pub const PALETTE_MAX_HEIGHT: f32 = 42. + 8. + MAX_ROWS as f32 * ROW_H + 28.;

pub fn bind_keys(cx: &mut App) {
    let c = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("up", SelectPrev, c),
        KeyBinding::new("down", SelectNext, c),
        KeyBinding::new("ctrl-p", SelectPrev, c),
        KeyBinding::new("ctrl-n", SelectNext, c),
        KeyBinding::new("enter", Confirm, c),
        KeyBinding::new("escape", Dismiss, c),
        KeyBinding::new("tab", NextTab, c),
        KeyBinding::new("shift-tab", PrevTab, c),
    ]);
}

pub type Action = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone, Default)]
pub struct PaletteItem {
    pub label: SharedString,
    /// Muted text after the label (cwd, workspace, last message).
    pub detail: Option<SharedString>,
    /// Right-aligned hint (shortcut, state, duration).
    pub hint: Option<SharedString>,
    pub icon: Option<SharedString>,
    pub icon_color: Option<Hsla>,
    /// A status dot / color swatch before the label.
    pub dot: Option<Hsla>,
    /// A color swatch (rounded square) before the dot, e.g. a workspace's color.
    pub swatch: Option<Hsla>,
    /// Extra text matched by the filter but not shown.
    pub keywords: Option<String>,
    /// A non-selectable group header.
    pub header: bool,
    pub on_select: Option<Action>,
    pub on_highlight: Option<Action>,
}

impl PaletteItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self { label: label.into(), ..Default::default() }
    }
    pub fn header(label: impl Into<SharedString>) -> Self {
        Self { label: label.into(), header: true, ..Default::default() }
    }
    #[must_use]
    pub fn detail(mut self, d: impl Into<SharedString>) -> Self {
        self.detail = Some(d.into());
        self
    }
    #[must_use]
    pub fn hint(mut self, h: impl Into<SharedString>) -> Self {
        self.hint = Some(h.into());
        self
    }
    #[must_use]
    pub fn icon(mut self, path: impl Into<SharedString>, color: Option<Hsla>) -> Self {
        self.icon = Some(path.into());
        self.icon_color = color;
        self
    }
    #[must_use]
    pub fn dot(mut self, c: Option<Hsla>) -> Self {
        self.dot = c;
        self
    }
    #[must_use]
    pub fn swatch(mut self, c: Option<Hsla>) -> Self {
        self.swatch = c;
        self
    }
    #[must_use]
    pub fn keywords(mut self, k: impl Into<String>) -> Self {
        self.keywords = Some(k.into());
        self
    }
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
    #[must_use]
    pub fn on_highlight(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_highlight = Some(Rc::new(f));
        self
    }
}

pub type Source = Rc<dyn Fn(usize, &mut App) -> Vec<PaletteItem>>;

pub enum PaletteEvent {
    Dismissed,
}

pub struct Palette {
    input: Entity<TextInput>,
    source: Source,
    tabs: Vec<SharedString>,
    tab: usize,
    items: Vec<PaletteItem>,
    filtered: Vec<usize>,
    selected: usize,
    on_cancel: Option<Action>,
    footer: SharedString,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    keep_order: bool,
    _sub: Subscription,
}

impl EventEmitter<PaletteEvent> for Palette {}

impl Focusable for Palette {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

pub struct PaletteOptions {
    pub placeholder: SharedString,
    pub tabs: Vec<SharedString>,
    pub on_cancel: Option<Action>,
    pub initial_query: String,
    pub footer: SharedString,
    /// Keep the source's order when filtering (pickers sorted by relevance already).
    pub keep_order: bool,
    pub preselect: Option<usize>,
}

impl Default for PaletteOptions {
    fn default() -> Self {
        Self {
            placeholder: "Type a command…".into(),
            tabs: vec![],
            on_cancel: None,
            initial_query: String::new(),
            footer: "↑↓ navigate   ↵ run   esc close".into(),
            keep_order: false,
            preselect: None,
        }
    }
}

impl Palette {
    pub fn new(source: Source, opts: PaletteOptions, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            let mut i = TextInput::new(cx, opts.placeholder.clone());
            i.set_text_cursor_end(opts.initial_query.clone(), cx);
            i
        });
        let sub =
            cx.subscribe_in(&input, window, |this: &mut Self, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Changed => {
                    this.refilter(cx);
                    this.highlight(window, cx);
                }
                InputEvent::Submit => this.confirm(&Confirm, window, cx),
                InputEvent::Cancel => this.dismiss(&Dismiss, window, cx),
                InputEvent::Blur => {}
            });
        input.read(cx).focus(window);
        let mut this = Self {
            input,
            source,
            tabs: opts.tabs,
            tab: 0,
            items: vec![],
            filtered: vec![],
            selected: 0,
            on_cancel: opts.on_cancel,
            footer: opts.footer,
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            keep_order: opts.keep_order,
            _sub: sub,
        };
        this.reload(cx);
        if let Some(i) = opts.preselect
            && let Some(pos) = this.filtered.iter().position(|&f| f == i)
        {
            this.selected = pos;
        }
        this
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.items = (self.source)(self.tab, cx);
        self.refilter(cx);
    }

    fn refilter(&mut self, cx: &mut Context<Self>) {
        let q = self.input.read(cx).text().to_string();
        let mut scored: Vec<(i32, usize)> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, it)| {
                if it.header {
                    return q.is_empty().then_some((0, i));
                }
                let hay = match &it.keywords {
                    Some(k) => {
                        format!(
                            "{} {} {}",
                            it.label,
                            it.detail.as_ref().map_or("", std::convert::AsRef::as_ref),
                            k
                        )
                    }
                    None => {
                        format!("{} {}", it.label, it.detail.as_ref().map_or("", std::convert::AsRef::as_ref))
                    }
                };
                fuzzy_score(&q, &hay).map(|s| (s, i))
            })
            .collect();
        if !q.is_empty() && !self.keep_order {
            scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        }
        self.filtered = scored.into_iter().map(|(_, i)| i).collect();
        self.selected = self.filtered.iter().position(|&i| !self.items[i].header).unwrap_or(0);
        cx.notify();
    }

    fn highlight(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(&i) = self.filtered.get(self.selected)
            && let Some(f) = self.items[i].on_highlight.clone()
        {
            f(window, cx);
        }
        self.scroll.scroll_to_item(self.selected, ScrollStrategy::Top);
    }

    fn move_by(&mut self, delta: i32, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.filtered.len();
        if n == 0 {
            return;
        }
        let mut idx = self.selected as i32;
        for _ in 0..n {
            idx = (idx + delta).rem_euclid(n as i32);
            if !self.items[self.filtered[idx as usize]].header {
                break;
            }
        }
        self.selected = idx as usize;
        self.highlight(window, cx);
        cx.notify();
    }

    fn select_prev(&mut self, _: &SelectPrev, window: &mut Window, cx: &mut Context<Self>) {
        self.move_by(-1, window, cx);
    }
    fn select_next(&mut self, _: &SelectNext, window: &mut Window, cx: &mut Context<Self>) {
        self.move_by(1, window, cx);
    }

    fn confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        let Some(&i) = self.filtered.get(self.selected) else { return };
        let Some(f) = self.items[i].on_select.clone() else { return };
        cx.emit(PaletteEvent::Dismissed);
        f(window, cx);
    }

    fn run_index(&mut self, pos: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = pos;
        self.confirm(&Confirm, window, cx);
    }

    fn dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(f) = self.on_cancel.clone() {
            f(window, cx);
        }
        cx.emit(PaletteEvent::Dismissed);
    }

    fn next_tab(&mut self, _: &NextTab, _: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.len() > 1 {
            self.tab = (self.tab + 1) % self.tabs.len();
            self.reload(cx);
        }
    }
    fn prev_tab(&mut self, _: &PrevTab, _: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.len() > 1 {
            self.tab = (self.tab + self.tabs.len() - 1) % self.tabs.len();
            self.reload(cx);
        }
    }

    /// The labels of the rows shown, headers included.
    #[cfg(test)]
    pub(crate) fn labels(&self) -> Vec<String> {
        self.filtered.iter().map(|&i| self.items[i].label.to_string()).collect()
    }

    #[cfg(test)]
    pub(crate) fn selected_label(&self) -> Option<String> {
        self.filtered.get(self.selected).map(|&i| self.items[i].label.to_string())
    }

    fn render_row(&self, pos: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = Theme::global(cx).clone();
        let item = &self.items[self.filtered[pos]];
        if item.header {
            return div()
                .id(("palette-header", pos))
                .h(px(28.))
                .px(px(12.))
                .pt(px(8.))
                .text_size(px(11.))
                .text_color(theme.text_muted)
                .child(item.label.clone())
                .into_any_element();
        }
        let selected = pos == self.selected;
        div()
            .id(("palette-row", pos))
            .h(px(32.))
            .w_full()
            .px(px(8.))
            .rounded(px(6.))
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .when(selected, |d| d.bg(theme.text.opacity(0.08)))
            .hover(|s| s.bg(theme.text.opacity(0.05)))
            .on_click(cx.listener(move |this, _, window, cx| this.run_index(pos, window, cx)))
            .children(item.swatch.map(|c| div().size(px(10.)).rounded(px(3.)).bg(c).flex_none()))
            .children(item.dot.map(|c| div().size(px(8.)).rounded_full().bg(c).flex_none()))
            .children(item.icon.clone().map(|p| {
                gpui::svg()
                    .path(p)
                    .size(px(14.))
                    .flex_none()
                    .text_color(item.icon_color.unwrap_or(theme.text_muted))
            }))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w(px(0.))
                    .gap_2()
                    .items_baseline()
                    .overflow_hidden()
                    .child(div().flex_none().text_color(theme.text).child(item.label.clone()))
                    .children(item.detail.clone().map(|d| {
                        div()
                            .text_color(theme.text_muted)
                            .text_size(px(11.))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(d)
                    })),
            )
            .children(
                item.hint
                    .clone()
                    .map(|h| div().flex_none().text_size(px(11.)).text_color(theme.text_muted).child(h)),
            )
            .into_any_element()
    }
}

impl Render for Palette {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::global(cx).clone();
        let count = self.filtered.len();
        let list_h = (count.min(MAX_ROWS) as f32 * ROW_H).max(ROW_H);
        let tabs = (!self.tabs.is_empty()).then(|| {
            div().flex().gap_1().children(self.tabs.iter().enumerate().map(|(i, t)| {
                let on = i == self.tab;
                div()
                    .id(("palette-tab", i))
                    .px(px(8.))
                    .py(px(2.))
                    .rounded(px(6.))
                    .text_size(px(11.))
                    .cursor_pointer()
                    .text_color(if on { theme.text } else { theme.text_muted })
                    .when(on, |d| d.bg(theme.text.opacity(0.08)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tab = i;
                        this.reload(cx);
                    }))
                    .child(t.clone())
            }))
        });
        div()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::select_prev))
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(Self::dismiss))
            .on_action(cx.listener(Self::next_tab))
            .on_action(cx.listener(Self::prev_tab))
            // A click anywhere outside closes it, like Esc (pickers restore their preview).
            .on_mouse_down_out(cx.listener(|this, _, window, cx| this.dismiss(&Dismiss, window, cx)))
            .w_full()
            .flex()
            .flex_col()
            .rounded(px(12.))
            .bg(theme.bg_elevated)
            .border_1()
            .border_color(theme.border)
            .shadow_lg()
            .text_size(px(13.))
            .text_color(theme.text)
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px(px(14.))
                    .h(px(42.))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(gpui::svg().path("icons/ui/search.svg").size(px(14.)).text_color(theme.text_muted))
                    .child(self.input.clone())
                    .children(tabs),
            )
            .child(div().py(px(4.)).child(if count == 0 {
                div()
                    .h(px(32.))
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .text_color(theme.text_muted)
                    .child("No matches")
                    .into_any_element()
            } else {
                uniform_list(
                    "palette-list",
                    count,
                    cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                        range.map(|i| this.render_row(i, cx)).collect::<Vec<_>>()
                    }),
                )
                .track_scroll(self.scroll.clone())
                .w_full()
                // The list insets the rows (a margin on a row is ignored), so the highlight keeps
                // the same gap on both sides and the labels line up with the search icon.
                .px(px(6.))
                .h(px(list_h))
                .into_any_element()
            }))
            .child(
                div()
                    .h(px(28.))
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .border_t_1()
                    .border_color(theme.border)
                    .text_size(px(11.))
                    .text_color(theme.text_muted)
                    .child(self.footer.clone()),
            )
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Modifiers, TestAppContext, VisualTestContext, point};

    use super::*;

    type Log = Rc<RefCell<Vec<String>>>;

    struct Host(Entity<Palette>);
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(div().w(px(PALETTE_WIDTH)).child(self.0.clone()))
        }
    }

    fn item(label: &str, log: &Log) -> PaletteItem {
        let (l1, l2) = (log.clone(), log.clone());
        let (s1, s2) = (label.to_string(), label.to_string());
        PaletteItem::new(label.to_string())
            .on_select(move |_, _| l1.borrow_mut().push(format!("select {s1}")))
            .on_highlight(move |_, _| l2.borrow_mut().push(format!("highlight {s2}")))
    }

    fn open(
        cx: &mut TestAppContext,
        source: impl Fn(usize, &Log) -> Vec<PaletteItem> + 'static,
        opts: impl FnOnce(&Log) -> PaletteOptions,
    ) -> (Entity<Palette>, &mut VisualTestContext, Log) {
        crate::test_support::init(cx);
        cx.update(bind_keys);
        let log: Log = Rc::default();
        let l = log.clone();
        let src: Source = Rc::new(move |tab, _| source(tab, &l));
        let opts = opts(&log);
        let (host, cx) =
            cx.add_window_view(|window, cx| Host(cx.new(|cx| Palette::new(src, opts, window, cx))));
        let palette = host.read_with(cx, |h, _| h.0.clone());
        let l = log.clone();
        cx.update(|_, cx| {
            cx.subscribe(&palette, move |_, ev: &PaletteEvent, _| match ev {
                PaletteEvent::Dismissed => l.borrow_mut().push("dismissed".into()),
            })
            .detach();
        });
        cx.run_until_parked();
        (palette, cx, log)
    }

    fn shown(p: &Entity<Palette>, cx: &mut VisualTestContext) -> Vec<String> {
        p.read_with(cx, |p, _| p.filtered.iter().map(|&i| p.items[i].label.to_string()).collect())
    }

    fn selected(p: &Entity<Palette>, cx: &mut VisualTestContext) -> String {
        p.read_with(cx, |p, _| p.items[p.filtered[p.selected]].label.to_string())
    }

    fn commands(_: usize, log: &Log) -> Vec<PaletteItem> {
        vec![
            item("New Tab", log).hint("⌘T"),
            item("Close Tab", log).hint("⌘⇧W").detail("current"),
            item("Split Vertically", log).icon("icons/ui/plus.svg", None),
            item("Toggle Sidebar", log).keywords("panel hide").dot(Some(gpui::red())),
        ]
    }

    #[gpui::test]
    fn fuzzy_filter_ranks_matches(cx: &mut TestAppContext) {
        let (p, cx, _) = open(cx, commands, |_| PaletteOptions::default());
        assert_eq!(shown(&p, cx), ["New Tab", "Close Tab", "Split Vertically", "Toggle Sidebar"]);
        cx.simulate_input("tab");
        assert_eq!(shown(&p, cx), ["New Tab", "Close Tab"]);
        assert_eq!(selected(&p, cx), "New Tab");
        // Hidden keywords and the detail match too.
        cx.simulate_keystrokes("cmd-a");
        cx.simulate_input("panel");
        assert_eq!(shown(&p, cx), ["Toggle Sidebar"]);
        cx.simulate_keystrokes("cmd-a");
        cx.simulate_input("current");
        assert_eq!(shown(&p, cx), ["Close Tab"]);
        cx.simulate_keystrokes("cmd-a");
        cx.simulate_input("zzzz");
        assert!(shown(&p, cx).is_empty());
        // Enter with no match does nothing.
        cx.simulate_keystrokes("enter");
        cx.simulate_keystrokes("cmd-a backspace");
        assert_eq!(shown(&p, cx).len(), 4);
    }

    #[gpui::test]
    fn arrows_wrap_and_enter_runs(cx: &mut TestAppContext) {
        let (p, cx, log) = open(cx, commands, |_| PaletteOptions::default());
        log.borrow_mut().clear();
        cx.simulate_keystrokes("down");
        assert_eq!(selected(&p, cx), "Close Tab");
        cx.simulate_keystrokes("ctrl-n down");
        assert_eq!(selected(&p, cx), "Toggle Sidebar");
        cx.simulate_keystrokes("down");
        assert_eq!(selected(&p, cx), "New Tab", "wraps to the top");
        cx.simulate_keystrokes("up");
        assert_eq!(selected(&p, cx), "Toggle Sidebar", "wraps to the bottom");
        cx.simulate_keystrokes("ctrl-p");
        assert_eq!(selected(&p, cx), "Split Vertically");
        cx.simulate_keystrokes("enter");
        assert_eq!(
            *log.borrow(),
            [
                "highlight Close Tab",
                "highlight Split Vertically",
                "highlight Toggle Sidebar",
                "highlight New Tab",
                "highlight Toggle Sidebar",
                "highlight Split Vertically",
                // The event is delivered after the handler ran.
                "select Split Vertically",
                "dismissed",
            ]
        );
    }

    #[gpui::test]
    fn typing_highlights_the_new_top_match(cx: &mut TestAppContext) {
        let (_, cx, log) = open(cx, commands, |_| PaletteOptions::default());
        log.borrow_mut().clear();
        cx.simulate_input("split");
        // Every keystroke highlights the top match; the last one is the only match.
        assert_eq!(log.borrow().len(), 5, "{:?}", log.borrow());
        assert_eq!(log.borrow().last().map(String::as_str), Some("highlight Split Vertically"));
    }

    #[gpui::test]
    fn escape_cancels(cx: &mut TestAppContext) {
        let (_, cx, log) = open(cx, commands, |log| {
            let l = log.clone();
            PaletteOptions {
                on_cancel: Some(Rc::new(move |_, _| l.borrow_mut().push("cancel".into()))),
                ..Default::default()
            }
        });
        cx.simulate_keystrokes("escape");
        assert_eq!(*log.borrow(), ["cancel", "dismissed"]);
    }

    #[gpui::test]
    fn click_outside_dismisses(cx: &mut TestAppContext) {
        let (_, cx, log) = open(cx, commands, |_| PaletteOptions::default());
        cx.simulate_click(point(px(PALETTE_WIDTH + 100.), px(700.)), Modifiers::none());
        assert_eq!(*log.borrow(), ["dismissed"]);
    }

    #[gpui::test]
    fn clicking_a_row_runs_it(cx: &mut TestAppContext) {
        let (p, cx, log) = open(cx, commands, |_| PaletteOptions::default());
        p.update_in(cx, |p, window, cx| p.run_index(2, window, cx));
        assert_eq!(*log.borrow(), ["select Split Vertically", "dismissed"]);
    }

    #[gpui::test]
    fn headers_are_skipped_and_hidden_while_filtering(cx: &mut TestAppContext) {
        let (p, cx, log) = open(
            cx,
            |_, log| {
                vec![
                    PaletteItem::header("Workspaces"),
                    item("alpha", log),
                    PaletteItem::header("Tabs"),
                    item("beta", log),
                    PaletteItem::new("gamma (no action)"),
                ]
            },
            |_| PaletteOptions::default(),
        );
        assert_eq!(selected(&p, cx), "alpha", "the first selectable row");
        cx.simulate_keystrokes("down");
        assert_eq!(selected(&p, cx), "beta");
        cx.simulate_keystrokes("down down");
        assert_eq!(selected(&p, cx), "alpha");
        cx.simulate_keystrokes("up");
        assert_eq!(selected(&p, cx), "gamma (no action)");
        // A row without an action doesn't run or close.
        log.borrow_mut().clear();
        cx.simulate_keystrokes("enter");
        assert!(log.borrow().is_empty());
        cx.simulate_input("a");
        assert!(!shown(&p, cx).iter().any(|l| l == "Workspaces" || l == "Tabs"));
    }

    #[gpui::test]
    fn keep_order_preselect_and_initial_query(cx: &mut TestAppContext) {
        let source = |_, log: &Log| vec![item("xa", log), item("abc", log), item("a", log)];
        let (p, cx, _) = open(cx, source, |_| PaletteOptions {
            keep_order: true,
            initial_query: "a".into(),
            preselect: Some(2),
            placeholder: "Pick".into(),
            footer: "footer".into(),
            ..Default::default()
        });
        assert_eq!(p.read_with(cx, |p, cx| p.input.read(cx).text().to_string()), "a");
        assert_eq!(shown(&p, cx), ["xa", "abc", "a"], "source order kept");
        assert_eq!(selected(&p, cx), "a", "preselected");
    }

    #[gpui::test]
    fn preselect_of_a_hidden_item_is_ignored(cx: &mut TestAppContext) {
        let source = |_, log: &Log| vec![item("one", log), item("two", log)];
        let (p, cx, _) = open(cx, source, |_| PaletteOptions {
            initial_query: "one".into(),
            preselect: Some(1),
            ..Default::default()
        });
        assert_eq!(selected(&p, cx), "one");
    }

    #[gpui::test]
    fn tabs_switch_the_source(cx: &mut TestAppContext) {
        let (p, cx, _) = open(
            cx,
            |tab, log| vec![item(&format!("tab {tab} item"), log)],
            |_| PaletteOptions {
                tabs: vec!["All".into(), "Agents".into(), "Shells".into()],
                ..Default::default()
            },
        );
        assert_eq!(shown(&p, cx), ["tab 0 item"]);
        cx.simulate_keystrokes("tab");
        assert_eq!(shown(&p, cx), ["tab 1 item"]);
        cx.simulate_keystrokes("tab tab");
        assert_eq!(shown(&p, cx), ["tab 0 item"], "wraps");
        cx.simulate_keystrokes("shift-tab");
        assert_eq!(shown(&p, cx), ["tab 2 item"]);
        p.update(cx, Palette::reload);
        assert_eq!(shown(&p, cx), ["tab 2 item"]);
    }

    #[gpui::test]
    fn tab_does_nothing_without_tabs(cx: &mut TestAppContext) {
        let (p, cx, _) =
            open(cx, |tab, log| vec![item(&format!("t{tab}"), log)], |_| PaletteOptions::default());
        cx.simulate_keystrokes("tab shift-tab");
        assert_eq!(shown(&p, cx), ["t0"]);
        p.read_with(cx, |p, _| assert_eq!(p.tab, 0));
    }

    #[gpui::test]
    fn long_lists_scroll(cx: &mut TestAppContext) {
        let (p, cx, _) = open(
            cx,
            |_, log| (0..40).map(|i| item(&format!("item {i:02}"), log)).collect(),
            |_| PaletteOptions::default(),
        );
        for _ in 0..30 {
            cx.simulate_keystrokes("down");
        }
        assert_eq!(selected(&p, cx), "item 30");
        // Hovering rows re-renders them without changing the selection.
        cx.simulate_mouse_move(point(px(10.), px(100.)), None, Modifiers::none());
        assert_eq!(selected(&p, cx), "item 30");
    }
}
