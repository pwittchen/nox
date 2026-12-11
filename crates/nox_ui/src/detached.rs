//! Tabs in their own windows (SPEC §6.8). A detached tab stays in its workspace (order, index,
//! status, session) and keeps its panes running; only where it is drawn changes. The main window
//! greys its pill / row and shows a placeholder in its place; the tab's window draws its panes
//! and handles the pane-level shortcuts, forwarding everything else to the main window.
//!
//! `Root` owns all state: [`Root::detached`] maps each detached tab to its window. The window's
//! view only reads `Root` while rendering and changes it through the main window handle, so
//! `Root` is never updated re-entrantly.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, AnyWindowHandle, AppContext as _, Context, Entity, FocusHandle, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, Subscription, TitlebarOptions, WeakEntity,
    Window, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowOptions, div, point, prelude::*,
    px, size, svg,
};
use nox_layout::{Direction, PaneId, Rect, Size, SplitDirection, SplitPath, TabId};

use crate::actions::{
    AgentsPanel, BringTabBack, ClosePane, CloseTab, CommandPalette, EqualizePanes, FocusPaneDown,
    FocusPaneLeft, FocusPaneRight, FocusPaneUp, FontBigger, FontReset, FontSmaller, MoveTabToNewWindow,
    NewAgentTab, NewTab, NewWorkspace, NextAgent, NextPane, PreviousPane, ROOT, RenameTab, ResizePaneDown,
    ResizePaneLeft, ResizePaneRight, ResizePaneUp, Skills, SplitHorizontal, SplitVertical, Subagents,
    SwitchTab, SwitchWorkspace, ToggleMaximizePane,
};
use crate::pane::Pane;
use crate::root::{DIVIDER_PX, LayoutOp, Root, TITLEBAR_SLIM_PX, TRAFFIC_LIGHTS_PX};
use crate::settings_state::Settings;
use crate::theme::Theme;

/// Where a tab's panes are laid out: the layout area and the cell / padding sizes that bound
/// splits and resizes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geom {
    pub area: Rect,
    pub cell: Size,
    pub pad: Size,
}

impl Geom {
    #[must_use]
    pub fn min(&self) -> Size {
        nox_layout::min_pane_size(self.cell, self.pad)
    }
}

/// A detached tab's window, as `Root` keeps it.
pub struct Detached {
    pub handle: WindowHandle<DetachedWindow>,
    /// The window's layout geometry, written by each of its renders.
    pub geom: Rc<Cell<Option<Geom>>>,
    /// The window is the key window.
    pub active: bool,
}

/// A tab being dragged: GPUI doesn't expose the payload of an active drag, and a release
/// outside the window needs to know it.
#[derive(Clone)]
pub struct TabDrag {
    pub tab: TabId,
    /// What the drag shows, also shown by the floating preview outside the window.
    pub preview: Entity<TabDragPreview>,
    /// Where the pointer is in the preview (GPUI draws the drag at the pointer minus this).
    pub grab: Point<Pixels>,
}

thread_local! {
    static DRAGGED_TAB: std::cell::RefCell<Option<TabDrag>> = const { std::cell::RefCell::new(None) };
    /// The preview's own window while a tab is dragged outside the main window, with its
    /// native view (`None` in tests).
    static FLOATER: Cell<Option<(WindowHandle<FloatingPreview>, Option<crate::window_bg::NativeView>)>> =
        const { Cell::new(None) };
    /// Where the floating preview moves next (see [`schedule_move`]).
    static FLOAT_TO: Cell<Option<Point<Pixels>>> = const { Cell::new(None) };
}

/// Records what the drag that is starting carries (`None`: not a tab).
pub fn note_drag(drag: Option<TabDrag>) {
    DRAGGED_TAB.with(|d| *d.borrow_mut() = drag);
}

/// The tab of the drag that just ended, if it was one. Closes the floating preview.
pub fn take_drag(cx: &mut gpui::App) -> Option<TabId> {
    close_floater(cx);
    DRAGGED_TAB.with(|d| d.borrow_mut().take()).map(|d| d.tab)
}

/// Margin around the preview in its floating window, so its shadow isn't cut.
const FLOAT_MARGIN: f32 = 16.;

/// A tab drag moved to `at` (main window coordinates): past the window's edge the preview moves
/// to a borderless, click-through window of its own that follows the pointer (GPUI draws drags
/// only inside the window they started in); back inside, that window closes.
pub fn drag_moved(at: Point<Pixels>, window: &Window, cx: &mut gpui::App) {
    let Some(drag) = DRAGGED_TAB.with(|d| d.borrow().clone()) else { return };
    let vp = window.viewport_size();
    let inside = at.x >= px(0.) && at.y >= px(0.) && at.x < vp.width && at.y < vp.height;
    if inside {
        close_floater(cx);
        return;
    }
    let margin = point(px(FLOAT_MARGIN), px(FLOAT_MARGIN));
    let origin = window.bounds().origin + at - drag.grab - margin;
    if let Some((_, view)) = FLOATER.with(Cell::get) {
        if view.is_some() {
            schedule_move(origin);
        }
        return;
    }
    let height = drag.preview.read(cx).height + PREVIEW_CHIP_H + 2. * FLOAT_MARGIN;
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(gpui::Bounds::new(
            origin,
            size(px(PREVIEW_W + 2. * FLOAT_MARGIN), px(height)),
        ))),
        titlebar: None,
        focus: false,
        // Shown once restyled (below).
        show: false,
        kind: gpui::WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        app_id: Some("nox".into()),
        ..Default::default()
    };
    let preview = drag.preview;
    let view = Rc::new(Cell::new(None));
    let v = view.clone();
    match cx.open_window(opts, move |w, cx| {
        v.set(crate::window_bg::NativeView::of(w));
        cx.new(|_| FloatingPreview { preview })
    }) {
        Ok(h) => {
            let view = view.get();
            FLOATER.with(|f| f.set(Some((h, view))));
            // Restyled and shown on the next run-loop turn: `AppKit` reports the style change
            // to GPUI at once, which it can't take while it handles the drag event.
            nox_mac::dispatch_main(Box::new(|| {
                if let Some((_, Some(view))) = FLOATER.with(Cell::get) {
                    view.make_overlay();
                }
            }));
        }
        Err(e) => log::warn!("opening the tab drag preview: {e}"),
    }
}

/// Moves the floating preview to `origin` on the next run-loop turn: `AppKit` reports a move to
/// GPUI at once, and GPUI can't take it while it handles the drag event. Only the latest target
/// counts, and a preview closed meanwhile isn't touched.
fn schedule_move(origin: Point<Pixels>) {
    if FLOAT_TO.with(|p| p.replace(Some(origin))).is_some() {
        return;
    }
    nox_mac::dispatch_main(Box::new(|| {
        if let Some(to) = FLOAT_TO.with(Cell::take)
            && let Some((_, Some(view))) = FLOATER.with(Cell::get)
        {
            view.move_to(to);
        }
    }));
}

fn close_floater(cx: &mut gpui::App) {
    if let Some((h, _)) = FLOATER.with(Cell::take) {
        cx.defer(move |cx| {
            let _ = h.update(cx, |_, w, _| w.remove_window());
        });
    }
}

/// The window of a tab preview dragged outside the main window.
pub struct FloatingPreview {
    preview: Entity<TabDragPreview>,
}

impl Render for FloatingPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(FLOAT_MARGIN)).child(self.preview.clone())
    }
}

/// Smallest size of a tab's window.
const MIN_W: f32 = 320.;
const MIN_H: f32 = 200.;

fn remove_window_later(handle: WindowHandle<DetachedWindow>, cx: &mut gpui::App) {
    cx.defer(move |cx| {
        let _ = handle.update(cx, |_, w, _| w.remove_window());
    });
}

impl Root {
    #[must_use]
    pub fn is_detached(&self, tab: TabId) -> bool {
        self.detached.contains_key(&tab)
    }

    /// The window pane `pane` is drawn in, when that isn't the main window.
    #[must_use]
    pub fn pane_window(&self, pane: PaneId) -> Option<AnyWindowHandle> {
        let (w, t) = self.ws.find_pane(pane)?;
        self.detached.get(&self.ws.list[w].tabs[t].id).map(|d| d.handle.into())
    }

    /// Move tab `tab` to a window of its own: under the pointer at `at` (screen coordinates,
    /// from a tab dragged out of the main window), or offset from the main window. A tab that is
    /// already detached brings its window to the front. `window` is the main window.
    pub fn detach_tab(
        &mut self,
        tab: TabId,
        at: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((w, t)) = self.ws.find_tab(tab) else { return };
        if let Some(d) = self.detached.get(&tab) {
            let h = d.handle;
            cx.defer(move |cx| {
                let _ = h.update(cx, |_, w, _| w.activate_window());
            });
            return;
        }
        let Some(main) = window.window_handle().downcast::<Root>() else { return };
        let b = window.bounds();
        let side = if self.sidebar_shown(cx) { self.sidebar_width(cx) } else { 0. };
        let wsize = size(px((f32::from(b.size.width) - side).max(MIN_W)), b.size.height.max(px(MIN_H)));
        let origin = match at {
            // The pointer lands on the new window's title bar, just right of the traffic lights.
            Some(p) => p - point(px(TRAFFIC_LIGHTS_PX + 24.), px(TITLEBAR_SLIM_PX / 2.)),
            None => b.origin + point(px(36.), px(36.)),
        };
        let title = self.tab_title(&self.ws.list[w].tabs[t], t, cx);
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(gpui::Bounds::new(origin, wsize))),
            titlebar: Some(TitlebarOptions {
                title: Some(title.into()),
                appears_transparent: true,
                traffic_light_position: Some(crate::root::traffic_light_position(TITLEBAR_SLIM_PX)),
            }),
            window_background: WindowBackgroundAppearance::Opaque,
            window_min_size: Some(size(px(MIN_W), px(MIN_H))),
            app_id: Some("nox".into()),
            ..Default::default()
        };
        // Opening a window renders it at once, and its render reads `Root`: open it once this
        // update is over.
        let root = cx.entity();
        cx.defer(move |cx| {
            let geom = Rc::new(Cell::new(None));
            let g = geom.clone();
            let r = root.clone();
            let opened = cx.open_window(opts, move |win, cx| {
                crate::window_bg::apply(win, Theme::global(cx), Settings::global(cx));
                crate::window_bg::take_over_window_drag(win);
                cx.new(|cx| DetachedWindow::new(&r, main, tab, g, win, cx))
            });
            let handle = match opened {
                Ok(h) => h,
                Err(e) => {
                    log::warn!("opening a window for a tab: {e}");
                    return;
                }
            };
            let _ = main.update(cx, |r, window, cx| {
                if r.ws.find_tab(tab).is_none() || r.detached.contains_key(&tab) {
                    remove_window_later(handle, cx);
                    return;
                }
                r.detached.insert(tab, Detached { handle, geom, active: true });
                r.rename = None;
                r.focus_active(window, cx);
                cx.notify();
            });
        });
    }

    /// Put detached tab `tab` back into the main window (`window`), select it there and bring
    /// the main window to the front; its own window closes.
    pub fn bring_back(&mut self, tab: TabId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = self.detached.remove(&tab) else { return };
        remove_window_later(d.handle, cx);
        self.reveal_tab(tab, window, cx);
        window.activate_window();
    }

    /// The window of detached tab `tab` was closed by the user: the tab goes back.
    pub fn detached_window_closed(&mut self, tab: TabId, window: &mut Window, cx: &mut Context<Self>) {
        if self.detached.remove(&tab).is_some() {
            self.reveal_tab(tab, window, cx);
        }
    }

    /// Select tab `tab` in the main window, switching workspace if needed.
    pub fn reveal_tab(&mut self, tab: TabId, window: &mut Window, cx: &mut Context<Self>) {
        let Some((w, t)) = self.ws.find_tab(tab) else {
            cx.notify();
            return;
        };
        if w != self.ws.active {
            self.ws.switch_to(w);
            self.ensure_started(w, window, cx);
        }
        self.ws.list[w].select_tab(t);
        self.after_tab_switch(window, cx);
    }

    /// Close the windows of detached tabs that no longer exist (closed, or their workspace was).
    pub fn prune_detached(&mut self, cx: &mut Context<Self>) {
        let gone: Vec<TabId> =
            self.detached.keys().copied().filter(|t| self.ws.find_tab(*t).is_none()).collect();
        for t in gone {
            if let Some(d) = self.detached.remove(&t) {
                remove_window_later(d.handle, cx);
            }
        }
    }

    /// Bring the window of detached tab `tab` to the front.
    pub fn show_detached(&self, tab: TabId, cx: &mut Context<Self>) {
        if let Some(d) = self.detached.get(&tab) {
            let h = d.handle;
            cx.defer(move |cx| {
                let _ = h.update(cx, |_, w, _| w.activate_window());
            });
        }
    }

    fn set_detached_active(&mut self, tab: TabId, active: bool, cx: &mut Context<Self>) {
        if let Some(d) = self.detached.get_mut(&tab) {
            d.active = active;
        }
        if active {
            self.mark_visible_seen(cx);
        }
        cx.notify();
    }
}

/// Width of a dragged tab's thumbnail; its height follows the window's proportions.
pub const PREVIEW_W: f32 = 220.;
/// Height of the preview's title chip plus the gap below it.
const PREVIEW_CHIP_H: f32 = 34.;

/// What a dragged tab shows under the pointer (SPEC §6.8): its title in a chip and, below, a
/// miniature of its panes as they were when the drag started.
pub struct TabDragPreview {
    label: SharedString,
    icon: nox_agents::Icon,
    /// Each pane's place in the tab (fractions of its area) and its screen.
    panes: Rc<Vec<(Rect, crate::terminal_element::MiniScreen)>>,
    /// Height of the miniature (the chip comes on top).
    pub height: f32,
}

impl TabDragPreview {
    /// `layout`: the tab's visible panes, placed in the unit square. `aspect`: height / width of
    /// the area they share.
    pub fn new(
        label: SharedString,
        icon: nox_agents::Icon,
        layout: &[(Rect, Entity<Pane>)],
        aspect: f32,
        cx: &mut gpui::App,
    ) -> Self {
        let theme = Theme::global(cx).clone();
        let panes = layout
            .iter()
            .filter_map(|(r, p)| crate::terminal_element::mini_screen(p.read(cx), &theme).map(|m| (*r, m)))
            .collect();
        Self { label, icon, panes: Rc::new(panes), height: (PREVIEW_W * aspect).clamp(90., 170.) }
    }
}

impl Render for TabDragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::global(cx).clone();
        let panes = self.panes.clone();
        let (bg, line) = (theme.bg, theme.border);
        let mini = gpui::canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                window.paint_quad(gpui::fill(bounds, line));
                let (x0, y0) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
                let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                for (r, m) in panes.iter() {
                    let (px0, py0, pw, ph) =
                        (x0 + r.x * w + 0.5, y0 + r.y * h + 0.5, r.w * w - 1., r.h * h - 1.);
                    let rect = |x: f32, y: f32, w: f32, h: f32| {
                        gpui::Bounds::new(point(px(x), px(y)), size(px(w.max(0.5)), px(h.max(0.5))))
                    };
                    window.paint_quad(gpui::fill(rect(px0, py0, pw, ph), bg));
                    if m.cols == 0 || m.rows == 0 {
                        continue;
                    }
                    // A little inner padding, as in the real pane.
                    let (ix, iy) = (px0 + 3., py0 + 3.);
                    let cw = (pw - 6.) / m.cols as f32;
                    let ch = (ph - 6.) / m.rows as f32;
                    for &(row, col, len, c) in &m.bg {
                        let b = rect(ix + col as f32 * cw, iy + row as f32 * ch, len as f32 * cw, ch);
                        window.paint_quad(gpui::fill(b, c));
                    }
                    for &(row, col, len, c) in &m.text {
                        let b = rect(
                            ix + col as f32 * cw,
                            iy + row as f32 * ch + ch * 0.2,
                            len as f32 * cw,
                            ch * 0.6,
                        );
                        window.paint_quad(gpui::fill(b, c.opacity(0.85)));
                    }
                }
            },
        )
        .size_full();
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(6.))
            .opacity(0.95)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(10.))
                    .py(px(4.))
                    .h(px(PREVIEW_CHIP_H - 6.))
                    .rounded(px(6.))
                    .bg(theme.bg_elevated)
                    .border_1()
                    .border_color(theme.border)
                    .text_size(px(12.))
                    .text_color(theme.text)
                    .max_w(px(PREVIEW_W))
                    .child(crate::icons::icon_element(&self.icon, 13., theme.text_muted, cx))
                    .child(
                        div().whitespace_nowrap().overflow_hidden().text_ellipsis().child(self.label.clone()),
                    ),
            )
            .child(
                div()
                    .w(px(PREVIEW_W))
                    .h(px(self.height))
                    .rounded(px(8.))
                    // Stronger than `border`: the preview mostly floats over a terminal of the
                    // same background.
                    .border_1()
                    .border_color(theme.text_muted.opacity(0.6))
                    .overflow_hidden()
                    .shadow_lg()
                    .child(mini),
            )
    }
}

/// The tab's visible panes placed in the unit square, for [`TabDragPreview`].
#[must_use]
pub fn preview_layout(root: &Root, tab: &nox_layout::Tab) -> Vec<(Rect, Entity<Pane>)> {
    const UNIT: f32 = 1000.;
    tab.visible_rects(Rect::new(0., 0., UNIT, UNIT), 0.)
        .into_iter()
        .filter_map(|(p, r)| {
            let r = Rect::new(r.x / UNIT, r.y / UNIT, r.w / UNIT, r.h / UNIT);
            root.panes.get(&p).map(|e| (r, e.clone()))
        })
        .collect()
}

/// The small button on a detached tab's pill / row that brings it back.
pub fn bring_back_button(tab: TabId, theme: &Theme, cx: &mut Context<Root>) -> AnyElement {
    div()
        .id(SharedString::from(format!("bring-back-{tab}")))
        .size(px(18.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .hover(|s| s.bg(theme.text.opacity(0.1)))
        .child(svg().path("icons/ui/window-return.svg").size(px(12.)).text_color(theme.text_muted))
        .tooltip(|window, cx| crate::util::tooltip("Bring Tab Back".into(), window, cx))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |root, _, window, cx| {
            cx.stop_propagation();
            root.bring_back(tab, window, cx);
        }))
        .into_any_element()
}

/// What the main window's card shows for a detached tab.
pub fn placeholder(tab: TabId, theme: &Theme, cx: &mut Context<Root>) -> AnyElement {
    let button = |id: &'static str, label: &'static str, primary: bool| {
        div()
            .id(id)
            .px(px(12.))
            .py(px(5.))
            .rounded(px(6.))
            .text_size(px(12.))
            .cursor_pointer()
            .when(primary, |d| d.bg(theme.accent).text_color(theme.bg))
            .when(!primary, |d| {
                d.border_1()
                    .border_color(theme.border)
                    .text_color(theme.text)
                    .hover(|s| s.bg(theme.bg_elevated))
            })
            .child(label)
    };
    div()
        .debug_selector(|| "detached-placeholder".into())
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .child(svg().path("icons/ui/window.svg").size(px(28.)).text_color(theme.text_muted))
        .child(div().text_size(px(13.)).text_color(theme.text_muted).child("This tab is in another window"))
        .child(
            div()
                .flex()
                .gap(px(8.))
                .child(
                    button("detached-show", "Show Window", true)
                        .on_click(cx.listener(move |root, _, _, cx| root.show_detached(tab, cx))),
                )
                .child(
                    button("detached-bring-back", "Bring Back", false)
                        .on_click(cx.listener(move |root, _, window, cx| root.bring_back(tab, window, cx))),
                ),
        )
        .into_any_element()
}

/// The window of a detached tab: a slim title bar and the tab's pane card.
pub struct DetachedWindow {
    root: WeakEntity<Root>,
    main: WindowHandle<Root>,
    pub tab: TabId,
    geom: Rc<Cell<Option<Geom>>>,
    drag_divider: Option<SplitPath>,
    /// The pane last focused here: a different focused pane in the tab moves the focus.
    focused: Option<PaneId>,
    title: String,
    focus_handle: FocusHandle,
    /// Focus listeners of the tab's panes in this window.
    pane_focus: HashMap<PaneId, [Subscription; 2]>,
    _subs: Vec<Subscription>,
}

impl DetachedWindow {
    fn new(
        root: &Entity<Root>,
        main: WindowHandle<Root>,
        tab: TabId,
        geom: Rc<Cell<Option<Geom>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let subs = vec![
            cx.observe_in(root, window, |this: &mut Self, _, window, cx| {
                this.sync(window, cx);
                cx.notify();
            }),
            cx.observe_global_in::<Settings>(window, |_, window, cx| {
                crate::window_bg::apply(window, Theme::global(cx), Settings::global(cx));
            }),
            cx.observe_global_in::<Theme>(window, |_, window, cx| {
                crate::window_bg::apply(window, Theme::global(cx), Settings::global(cx));
            }),
            cx.observe_window_activation(window, move |this: &mut Self, window, cx| {
                let active = window.is_window_active();
                let tab = this.tab;
                if let Some(root) = this.root.upgrade() {
                    root.update(cx, |r, cx| r.set_detached_active(tab, active, cx));
                }
            }),
        ];
        window.on_window_should_close(cx, move |_, cx| {
            let _ = main.update(cx, |root, window, cx| root.detached_window_closed(tab, window, cx));
            true
        });
        // `Root` is being updated while this window opens: look at it once that's done.
        cx.defer_in(window, |this: &mut Self, window, cx| this.sync(window, cx));
        Self {
            root: root.downgrade(),
            main,
            tab,
            geom,
            drag_divider: None,
            focused: None,
            title: String::new(),
            focus_handle: cx.focus_handle(),
            pane_focus: HashMap::new(),
            _subs: subs,
        }
    }

    /// Follow the tab: watch focus on its panes here, and focus its focused pane when that
    /// changed (or nothing here has focus).
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.root.upgrade() else { return };
        let (panes, focused): (Vec<(PaneId, Entity<Pane>)>, Option<PaneId>) = {
            let r = root.read(cx);
            let Some((w, t)) = r.ws.find_tab(self.tab) else { return };
            let tab = &r.ws.list[w].tabs[t];
            let panes =
                tab.panes().into_iter().filter_map(|p| r.panes.get(&p).map(|e| (p, e.clone()))).collect();
            (panes, Some(tab.focused))
        };
        self.pane_focus.retain(|id, _| panes.iter().any(|(p, _)| p == id));
        for (id, pane) in &panes {
            if !self.pane_focus.contains_key(id) {
                let subs = pane.update(cx, |p, cx| {
                    let h = p.focus_handle.clone();
                    Pane::watch_focus(&h, window, cx)
                });
                self.pane_focus.insert(*id, subs);
            }
        }
        let target = focused.and_then(|f| panes.iter().find(|(p, _)| *p == f));
        if let Some((id, pane)) = target
            && (self.focused != Some(*id) || window.focused(cx).is_none())
        {
            self.focused = Some(*id);
            let h = pane.read(cx).focus_handle.clone();
            window.focus(&h);
        }
    }

    /// Run `f` on `Root` with the main window.
    fn with_root<R>(
        &self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Root, &mut Window, &mut Context<Root>) -> R,
    ) -> Option<R> {
        self.main.update(cx, f).ok()
    }

    fn op(&mut self, op: LayoutOp, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.tab;
        self.with_root(cx, |r, w, cx| r.layout_op(tab, op, w, cx));
        self.sync(window, cx);
    }

    fn split(&mut self, dir: SplitDirection, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.tab;
        self.with_root(cx, |r, w, cx| {
            let ws = r.ws.find_tab(tab)?.0;
            r.split_tab(ws, tab, dir, None, w, cx)
        });
        self.sync(window, cx);
    }

    /// Run `action` in the main window, which comes to the front.
    fn forward(&mut self, action: &dyn gpui::Action, raise: bool, cx: &mut Context<Self>) {
        let action = action.boxed_clone();
        self.with_root(cx, |_, w, cx| {
            if raise {
                w.activate_window();
            }
            w.dispatch_action(action, cx);
        });
    }

    fn on_mouse_move(&mut self, ev: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.drag_divider.clone() else { return };
        if ev.pressed_button != Some(MouseButton::Left) {
            self.drag_divider = None;
            cx.notify();
            return;
        }
        let Some(g) = self.geom.get() else { return };
        let pos = nox_layout::Point::new(f32::from(ev.position.x), f32::from(ev.position.y));
        let tab = self.tab;
        if let Some(root) = self.root.upgrade() {
            root.update(cx, |r, cx| {
                if let Some((w, _)) = r.ws.find_tab(tab)
                    && let Some(t) = r.ws.list[w].tab_mut(tab)
                    && let Some(ratio) = t.layout.ratio_for_drag(&path, pos, g.area, DIVIDER_PX)
                {
                    t.layout.set_ratio(&path, ratio, g.area, DIVIDER_PX, g.min());
                    cx.notify();
                }
            });
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.drag_divider.take().is_some() {
            if let Some(root) = self.root.upgrade() {
                root.update(cx, Root::session_changed);
            }
            cx.notify();
        }
    }

    fn render_titlebar(&self, icon: &nox_agents::Icon, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let tab = self.tab;
        div()
            .id("detached-titlebar")
            .h(px(TITLEBAR_SLIM_PX))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(7.))
            .pl(px(TRAFFIC_LIGHTS_PX))
            .pr(px(6.))
            .text_size(px(12.))
            .text_color(theme.text_muted)
            .on_mouse_down(MouseButton::Left, |ev: &MouseDownEvent, window, _| {
                if ev.click_count == 2 {
                    window.titlebar_double_click();
                } else {
                    crate::window_bg::start_move(window);
                }
            })
            .child(crate::icons::icon_element(icon, 13., theme.text_muted, cx))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(self.title.clone()),
            )
            .child(
                crate::chrome::icon_button("detached-bring-back-title", "icons/ui/window-return.svg", theme)
                    .tooltip(|window, cx| crate::util::tooltip("Bring Tab Back".into(), window, cx))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.with_root(cx, |r, w, cx| r.bring_back(tab, w, cx));
                    })),
            )
            .into_any_element()
    }
}

macro_rules! op {
    ($el:expr, $cx:expr, $action:ty, $op:expr) => {
        $el.on_action(
            $cx.listener(|this: &mut DetachedWindow, _: &$action, window, cx| this.op($op, window, cx)),
        )
    };
}

macro_rules! forward {
    ($el:expr, $cx:expr, $raise:expr, $($action:ty),+) => {{
        let el = $el;
        $(let el = el.on_action($cx.listener(|this: &mut DetachedWindow, a: &$action, _, cx| {
            this.forward(a, $raise, cx)
        }));)+
        el
    }};
}

impl Render for DetachedWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = crate::window_bg::chrome_theme(cx);
        let settings = Settings::global(cx).clone();
        let base = div()
            .id("nox-detached")
            .key_context(ROOT)
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(crate::window_bg::chrome_bg(&theme, &settings))
            .text_color(theme.text)
            .font_family(settings.ui_font.clone())
            .text_size(px(13.));
        let Some(root) = self.root.upgrade() else { return base };
        let pad = settings.config.ui.window_padding as f32;
        let vp = window.viewport_size();
        let area = Rect::new(
            pad + 1.,
            TITLEBAR_SLIM_PX + 1.,
            (f32::from(vp.width) - 2. * pad - 2.).max(1.),
            (f32::from(vp.height) - TITLEBAR_SLIM_PX - pad - 2.).max(1.),
        );
        let (titlebar, mut children, hits) = {
            let r = root.read(cx);
            let Some((w, t)) = r.ws.find_tab(self.tab) else { return base };
            let tab = r.ws.list[w].tabs[t].clone();
            let (cell, pad) = r.cell_and_padding(window, cx);
            self.geom.set(Some(Geom { area, cell, pad }));
            let title = r.tab_title(&tab, t, cx);
            if title != self.title {
                window.set_window_title(&title);
                self.title = title;
            }
            let (children, hits) =
                crate::chrome::layout_children(r, &tab, area, self.drag_divider.as_ref(), &theme);
            let icon =
                r.panes.get(&tab.focused).map_or(nox_agents::Icon::TERMINAL, |p| p.read(cx).icon.clone());
            (icon, children, hits)
        };
        let titlebar = self.render_titlebar(&titlebar, &theme, cx);
        for (d, hit) in hits {
            let path = d.path.clone();
            children.push(
                crate::chrome::divider_hit(&d, hit)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            if ev.click_count == 2 {
                                let (tab, path, g) = (this.tab, path.clone(), this.geom.get());
                                if let (Some(root), Some(g)) = (this.root.upgrade(), g) {
                                    root.update(cx, |r, cx| {
                                        if let Some((w, _)) = r.ws.find_tab(tab)
                                            && let Some(t) = r.ws.list[w].tab_mut(tab)
                                        {
                                            t.layout.equalize_at(&path);
                                            t.layout.clamp_to_min_sizes(g.area, DIVIDER_PX, g.min());
                                        }
                                        r.session_changed(cx);
                                        cx.notify();
                                    });
                                }
                            } else {
                                this.drag_divider = Some(path.clone());
                            }
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
            );
        }

        let el = base
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_action(cx.listener(|this, _: &SplitVertical, window, cx| {
                this.split(SplitDirection::Vertical, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SplitHorizontal, window, cx| {
                this.split(SplitDirection::Horizontal, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ClosePane, _, cx| {
                let tab = this.tab;
                this.with_root(cx, |r, w, cx| {
                    let (ws, t) = r.ws.find_tab(tab)?;
                    let pane = r.ws.list[ws].tabs[t].focused;
                    r.request_close_pane(pane, w, cx);
                    Some(())
                });
            }))
            .on_action(cx.listener(|this, _: &CloseTab, _, cx| {
                let tab = this.tab;
                this.with_root(cx, |r, w, cx| {
                    let ws = r.ws.find_tab(tab)?.0;
                    r.request_close_tab(ws, tab, w, cx);
                    Some(())
                });
            }))
            .on_action(cx.listener(|this, _: &BringTabBack, _, cx| {
                let tab = this.tab;
                this.with_root(cx, |r, w, cx| r.bring_back(tab, w, cx));
            }))
            .on_action(cx.listener(|this, _: &RenameTab, _, cx| {
                let tab = this.tab;
                this.with_root(cx, |r, w, cx| {
                    w.activate_window();
                    r.reveal_tab(tab, w, cx);
                    r.start_rename(crate::root::RenameTarget::Tab(tab), w, cx);
                });
            }))
            .on_action(cx.listener(|_, _: &MoveTabToNewWindow, _, _| {}));
        let el = op!(el, cx, FocusPaneLeft, LayoutOp::Focus(Direction::Left));
        let el = op!(el, cx, FocusPaneRight, LayoutOp::Focus(Direction::Right));
        let el = op!(el, cx, FocusPaneUp, LayoutOp::Focus(Direction::Up));
        let el = op!(el, cx, FocusPaneDown, LayoutOp::Focus(Direction::Down));
        let el = op!(el, cx, PreviousPane, LayoutOp::Previous);
        let el = op!(el, cx, NextPane, LayoutOp::Next);
        let el = op!(el, cx, ResizePaneLeft, LayoutOp::Resize(Direction::Left));
        let el = op!(el, cx, ResizePaneRight, LayoutOp::Resize(Direction::Right));
        let el = op!(el, cx, ResizePaneUp, LayoutOp::Resize(Direction::Up));
        let el = op!(el, cx, ResizePaneDown, LayoutOp::Resize(Direction::Down));
        let el = op!(el, cx, EqualizePanes, LayoutOp::Equalize);
        let el = op!(el, cx, ToggleMaximizePane, LayoutOp::ToggleMaximize);
        // Commands about tabs, workspaces and agents happen in the main window.
        let el = forward!(
            el,
            cx,
            true,
            NewTab,
            NewAgentTab,
            NewWorkspace,
            CommandPalette,
            SwitchTab,
            SwitchWorkspace,
            AgentsPanel,
            NextAgent,
            Skills,
            Subagents
        );
        let el = forward!(el, cx, false, FontBigger, FontSmaller, FontReset);
        el.child(titlebar).child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.))
                .px(px(pad))
                .pb(px(pad))
                .child(crate::chrome::card(&theme).children(children)),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, TestAppContext, VisualTestContext};

    use super::*;
    use crate::actions::{BringTabBack, MoveTabToNewWindow};
    use crate::root::tests::{open, quiet_config};

    fn handle(root: &Entity<Root>, tab: TabId, cx: &mut VisualTestContext) -> WindowHandle<DetachedWindow> {
        root.read_with(cx, |r, _| r.detached[&tab].handle)
    }

    fn tab_panes(root: &Entity<Root>, tab: TabId, cx: &mut VisualTestContext) -> usize {
        root.read_with(cx, |r, _| {
            let (w, t) = r.ws.find_tab(tab).unwrap();
            r.ws.list[w].tabs[t].panes().len()
        })
    }

    /// Dispatch `action` in the detached window of `tab`.
    fn dispatch_in(root: &Entity<Root>, tab: TabId, action: impl gpui::Action, cx: &mut VisualTestContext) {
        let h = handle(root, tab, cx);
        cx.update(|_, app| {
            h.update(app, |_, w, cx| w.dispatch_action(Box::new(action), cx)).unwrap();
        });
        cx.run_until_parked();
    }

    #[gpui::test]
    fn a_tab_moves_to_its_own_window_and_back(cx: &mut TestAppContext) {
        let (root, cx) = open(cx, quiet_config());
        root.update_in(cx, Root::new_tab);
        cx.run_until_parked();
        let (first, second) = root.read_with(cx, |r, _| (r.ws.active().tabs[0].id, r.ws.active().tabs[1].id));

        cx.dispatch_action(MoveTabToNewWindow);
        cx.run_until_parked();
        assert_eq!(cx.update(|_, app| app.windows().len()), 2);
        root.read_with(cx, |r, _| {
            assert!(r.is_detached(second));
            assert_eq!(r.active_tab().unwrap().id, second, "still selected in the main window");
            assert_eq!(r.focused_pane_id(), None, "nothing of it is focused in the main window");
        });
        assert!(cx.debug_bounds("detached-placeholder").is_some());

        // Pane commands in its window act on it, sized for that window.
        dispatch_in(&root, second, SplitVertical, cx);
        assert_eq!(tab_panes(&root, second, cx), 2);
        let focused = root.read_with(cx, |r, _| {
            let (w, t) = r.ws.find_tab(second).unwrap();
            r.ws.list[w].tabs[t].focused
        });
        dispatch_in(&root, second, PreviousPane, cx);
        root.read_with(cx, |r, _| {
            let (w, t) = r.ws.find_tab(second).unwrap();
            assert_ne!(r.ws.list[w].tabs[t].focused, focused);
        });
        // … while the main window's pane commands leave it alone.
        cx.dispatch_action(SplitVertical);
        cx.run_until_parked();
        assert_eq!(tab_panes(&root, second, cx), 2);
        assert_eq!(tab_panes(&root, first, cx), 1);

        // Its pane is looked at while its window is the key window.
        let pane = root.read_with(cx, |r, _| r.ws.active().tabs[1].focused);
        root.update(cx, |r, cx| r.set_detached_active(second, true, cx));
        assert!(root.read_with(cx, |r, _| r.is_looked_at(pane)));
        root.update(cx, |r, cx| r.set_detached_active(second, false, cx));
        assert!(!root.read_with(cx, |r, _| r.is_looked_at(pane)));

        // Back: the window closes and the tab is selected again.
        root.update_in(cx, |r, window, cx| r.activate_tab(0, window, cx));
        dispatch_in(&root, second, BringTabBack, cx);
        assert_eq!(cx.update(|_, app| app.windows().len()), 1);
        root.read_with(cx, |r, _| {
            assert!(r.detached.is_empty());
            assert_eq!(r.active_tab().unwrap().id, second);
            assert!(r.focused_pane_id().is_some());
        });
    }

    #[gpui::test]
    fn a_dragged_tab_shows_a_miniature_of_its_panes(cx: &mut TestAppContext) {
        let (root, cx) = open(cx, quiet_config());
        root.update_in(cx, |r, window, cx| {
            r.split(SplitDirection::Vertical, None, window, cx);
        });
        cx.run_until_parked();
        let layout = root.read_with(cx, |r, _| preview_layout(r, r.active_tab().unwrap()));
        assert_eq!(layout.len(), 2);
        let (a, b) = (layout[0].0, layout[1].0);
        assert!(a.x.abs() < 1e-3 && (a.w + b.w - 1.).abs() < 1e-3, "side by side, filling the width");
        assert!((a.h - 1.).abs() < 1e-3 && (b.x - a.w).abs() < 1e-3);

        let preview = cx.update(|_, cx| {
            cx.new(|cx| TabDragPreview::new("zsh".into(), nox_agents::Icon::TERMINAL, &layout, 0.5, cx))
        });
        preview.read_with(cx, |p, _| {
            assert_eq!(p.panes.len(), 2, "each pane's screen is captured");
            assert!(p.panes.iter().all(|(_, m)| m.cols > 0 && m.rows > 0));
            assert!((p.height - PREVIEW_W * 0.5).abs() < 1e-3);
        });
    }

    #[gpui::test]
    fn closing_a_detached_tab_closes_its_window(cx: &mut TestAppContext) {
        let (root, cx) = open(cx, quiet_config());
        root.update_in(cx, Root::new_tab);
        cx.run_until_parked();
        let tab = root.read_with(cx, |r, _| r.active_tab().unwrap().id);
        root.update_in(cx, |r, window, cx| r.detach_tab(tab, None, window, cx));
        cx.run_until_parked();
        assert_eq!(cx.update(|_, app| app.windows().len()), 2);
        // Detaching again only raises the window.
        root.update_in(cx, |r, window, cx| r.detach_tab(tab, None, window, cx));
        cx.run_until_parked();
        assert_eq!(cx.update(|_, app| app.windows().len()), 2);

        dispatch_in(&root, tab, CloseTab, cx);
        assert_eq!(cx.update(|_, app| app.windows().len()), 1);
        root.read_with(cx, |r, _| {
            assert!(r.detached.is_empty());
            assert!(r.ws.find_tab(tab).is_none());
        });
    }

    #[gpui::test]
    fn dragging_a_tab_out_of_the_window_detaches_it(cx: &mut TestAppContext) {
        let (root, cx) = open(cx, quiet_config());
        root.update_in(cx, Root::new_tab);
        cx.run_until_parked();
        let tab = root.read_with(cx, |r, _| r.ws.active().tabs[0].id);
        let pill = cx.debug_bounds("tab-pill-0").expect("the pill is rendered");
        let vp = cx.update(|window, _| window.viewport_size());
        let outside = point(vp.width + px(80.), px(40.));
        cx.simulate_mouse_down(pill.center(), MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(pill.center() + point(px(8.), px(0.)), MouseButton::Left, Modifiers::none());
        // Inside the window GPUI draws the preview; past its edge it gets a window of its own …
        cx.simulate_mouse_move(pill.center() + point(px(40.), px(0.)), MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert!(FLOATER.with(Cell::get).is_none());
        cx.simulate_mouse_move(outside, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert!(FLOATER.with(Cell::get).is_some());
        assert_eq!(cx.update(|_, app| app.windows().len()), 2);
        // … which closes when the pointer comes back …
        cx.simulate_mouse_move(pill.center(), MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert!(FLOATER.with(Cell::get).is_none());
        assert_eq!(cx.update(|_, app| app.windows().len()), 1);
        // … or on release, when the tab's window opens.
        cx.simulate_mouse_move(outside, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(cx.update(|_, app| app.windows().len()), 2);
        cx.simulate_mouse_up(outside, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert!(FLOATER.with(Cell::get).is_none());
        root.read_with(cx, |r, _| {
            assert!(r.is_detached(tab));
            assert_eq!(r.ws.active().tabs.len(), 2, "it stays in its workspace");
        });
        assert_eq!(cx.update(|_, app| app.windows().len()), 2);

        // A drag that ends inside the window only reorders.
        let ids = root.read_with(cx, |r, _| r.ws.active().tabs.iter().map(|t| t.id).collect::<Vec<_>>());
        let (p0, p1) = (cx.debug_bounds("tab-pill-0").unwrap(), cx.debug_bounds("tab-pill-1").unwrap());
        cx.simulate_mouse_down(p1.center(), MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(p1.center() - point(px(8.), px(0.)), MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(p0.center(), MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(p0.center(), MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        root.read_with(cx, |r, _| {
            assert_eq!(r.detached.len(), 1);
            assert_eq!(r.ws.active().tabs.iter().map(|t| t.id).collect::<Vec<_>>(), vec![ids[1], ids[0]]);
        });
    }
}
