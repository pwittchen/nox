//! Native `NSWindow` glue for the main window: the background follows the theme's `bg`, so areas
//! exposed during live resize never flash white (SPEC §7.4, §9), or is the blurred desktop when
//! `ui.transparency` is on (SPEC §9), and window moves are driven by the app's own title-bar drag
//! regions instead of `AppKit`'s (SPEC §5.2).

use std::ffi::c_void;

use gpui::{Hsla, Window, WindowBackgroundAppearance};
use nox_config::BACKGROUND_OPACITY;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::settings_state::Settings;
use crate::theme::Theme;

/// The window's content `NSView`; `None` in tests (GPUI's test windows have no native handle and
/// asking for one panics).
fn ns_view(window: &Window) -> Option<*mut c_void> {
    if cfg!(test) {
        return None;
    }
    let handle = HasWindowHandle::window_handle(window).ok()?;
    match handle.as_raw() {
        RawWindowHandle::AppKit(h) => Some(h.ns_view.as_ptr()),
        _ => None,
    }
}

/// Whether the chrome is see-through: `ui.transparency`, unless macOS Reduce Transparency is on.
#[must_use]
pub fn transparent(settings: &Settings) -> bool {
    settings.config.ui.transparency && !settings.a11y.reduce_transparency
}

/// The background of the window's chrome: title bar, tab bar, sidebar and the frame around the
/// pane card. Only the window's root paints it, once under all of the chrome: stacking a
/// see-through color would make the title bar and sidebar more opaque than the frame around the
/// card.
#[must_use]
pub fn chrome_bg(theme: &Theme, settings: &Settings) -> Hsla {
    if transparent(settings) { theme.bg_sidebar.opacity(BACKGROUND_OPACITY) } else { theme.bg_sidebar }
}

/// How far secondary text (`text-muted`: inactive tabs and sidebar rows, section labels, icons)
/// moves toward `text` on the see-through chrome. The theme's muted color is tuned for its own
/// opaque background; over the material, whose brightness depends on the desktop behind the
/// window, it lost too much contrast.
const MUTED_LIFT: f32 = 0.5;

fn lifted(theme: &Theme) -> Theme {
    let mut t = theme.clone();
    t.text_muted = theme.text_muted.blend(theme.text.opacity(MUTED_LIFT));
    t
}

/// The theme for drawing the chrome (title bar, tabs, sidebar): `text-muted` is stronger while the
/// chrome is see-through.
#[must_use]
pub fn chrome_theme(cx: &gpui::App) -> Theme {
    let theme = Theme::global(cx);
    if transparent(Settings::global(cx)) { lifted(theme) } else { theme.clone() }
}

/// The text color of inactive tabs, sidebar rows and agent rows: dimmed (`text-muted`) on an
/// opaque chrome, the full `text` color on the see-through one, where dimmed labels read poorly.
#[must_use]
pub fn inactive_text(theme: &Theme, settings: &Settings) -> Hsla {
    if transparent(settings) { theme.text } else { theme.text_muted }
}

/// How strong tab pill outlines are on the see-through chrome (`text` at this opacity): a soft
/// hairline around inactive tabs, a crisper one around the current tab.
const TAB_OUTLINE: f32 = 0.16;
const ACTIVE_TAB_OUTLINE: f32 = 0.28;

/// The outline of a tab pill. On an opaque chrome only the current tab has one (`border`); on the
/// see-through one every tab does, the current one more visible.
#[must_use]
pub fn tab_border(theme: &Theme, settings: &Settings, active: bool) -> Option<Hsla> {
    match (transparent(settings), active) {
        (false, false) => None,
        (false, true) => Some(theme.border),
        (true, false) => Some(theme.text.opacity(TAB_OUTLINE)),
        (true, true) => Some(theme.text.opacity(ACTIVE_TAB_OUTLINE)),
    }
}

/// Makes the native window match the theme and `ui.transparency`: an opaque `bg`-colored window,
/// or a clear one over the macOS sidebar material, which the chrome color tints (the pane card
/// stays opaque).
/// Call when the window opens and whenever the theme or the settings change.
pub fn apply(window: &Window, theme: &Theme, settings: &Settings) {
    let see_through = transparent(settings);
    // A clear window, not GPUI's `Blurred`: GPUI's blur view strips the material's tint and
    // saturation, so a dark theme turned grey over a light desktop. The native sidebar material
    // in the theme's appearance keeps it dark (or light) over any background.
    // GPUI's test windows have no native window; their background appearance is a no-op anyway.
    window.set_background_appearance(if see_through {
        WindowBackgroundAppearance::Transparent
    } else {
        WindowBackgroundAppearance::Opaque
    });
    let Some(view) = ns_view(window) else { return };
    unsafe { nox_mac::set_window_vibrancy(view, see_through, theme.dark) };
    if see_through {
        return;
    }
    let c: gpui::Rgba = theme.bg.into();
    unsafe {
        nox_mac::set_window_background(view, f64::from(c.r), f64::from(c.g), f64::from(c.b), 1.0);
    }
}

/// `AppKit` would move the window for any drag that starts in the transparent title bar, tab
/// pills included, so tabs could never be dragged. Turn that off for this window; the title bar's
/// empty space moves the window through [`start_move`] instead.
pub fn take_over_window_drag(window: &Window) {
    let Some(view) = ns_view(window) else { return };
    unsafe { nox_mac::disable_native_window_drag(view) };
}

/// Hides or shows the window's traffic lights (they go with a hidden title bar, `ui.title_bar`).
pub fn set_traffic_lights_hidden(window: &Window, hidden: bool) {
    let Some(view) = ns_view(window) else { return };
    unsafe { nox_mac::set_traffic_lights_hidden(view, hidden) };
}

/// Moves the window with the pointer, for the left mouse-down being handled. On macOS GPUI's
/// `start_window_move` does nothing, so this goes through `AppKit` directly.
pub fn start_move(window: &Window) {
    #[cfg(test)]
    {
        let _ = window;
        tests::MOVES.with(|m| m.set(m.get() + 1));
    }
    #[cfg(not(test))]
    match ns_view(window) {
        Some(view) => unsafe { nox_mac::start_window_drag(view) },
        None => window.start_window_move(),
    }
}

/// The window's content `NSView`, kept to change the window outside GPUI updates: `AppKit`
/// reports a move or resize back to GPUI synchronously, and GPUI can't take it while the window
/// is being updated. Valid until the window closes.
#[derive(Clone, Copy)]
pub struct NativeView(*mut c_void);

impl NativeView {
    #[must_use]
    pub fn of(window: &Window) -> Option<Self> {
        ns_view(window).map(Self)
    }

    /// Makes the window a borderless, click-through overlay (see
    /// [`nox_mac::make_overlay_window`]).
    pub fn make_overlay(self) {
        unsafe { nox_mac::make_overlay_window(self.0) };
    }

    /// Moves the window's top-left corner to `to` (GPUI global coordinates). GPUI 0.2.2 can't
    /// move a window after opening it.
    pub fn move_to(self, to: gpui::Point<gpui::Pixels>) {
        unsafe {
            nox_mac::move_window_top_left(self.0, f64::from(f32::from(to.x)), f64::from(f32::from(to.y)));
        }
    }
}

#[cfg(test)]
pub mod tests {
    use std::cell::Cell;

    thread_local! {
        /// Window moves started (GPUI's test windows can't move).
        pub static MOVES: Cell<usize> = const { Cell::new(0) };
    }

    #[must_use]
    pub fn moves() -> usize {
        MOVES.with(Cell::get)
    }

    use nox_config::{BACKGROUND_OPACITY, Config};

    use super::{chrome_bg, transparent};
    use crate::settings_state::Settings;
    use crate::theme::Theme;

    fn settings(on: bool, reduce_transparency: bool) -> Settings {
        let mut c = Config::default();
        c.ui.transparency = on;
        Settings::new(c, nox_mac::Accessibility { reduce_transparency, ..Default::default() })
    }

    fn theme() -> Theme {
        let (file, _) = nox_theme::load_theme("nox", std::path::Path::new("/nonexistent"));
        Theme::from_variant("nox", file.variant(true), true, false)
    }

    #[test]
    fn off_paints_the_chrome_opaque() {
        let (t, s) = (theme(), settings(false, false));
        assert_eq!(chrome_bg(&t, &s), t.bg_sidebar);
    }

    #[test]
    fn on_clears_the_chrome() {
        let (t, s) = (theme(), settings(true, false));
        assert!((chrome_bg(&t, &s).a - BACKGROUND_OPACITY).abs() < 1e-6);
        assert_eq!(chrome_bg(&t, &s).l, t.bg_sidebar.l);
    }

    #[test]
    fn muted_text_is_stronger_on_see_through_surfaces() {
        let t = theme();
        let l = super::lifted(&t).text_muted.l;
        // Dark theme: muted is darker than text; lifted lies between the two.
        assert!(t.text_muted.l < l && l < t.text.l, "{} {l} {}", t.text_muted.l, t.text.l);
    }

    #[test]
    fn inactive_items_are_dimmed_only_on_an_opaque_chrome() {
        let t = theme();
        assert_eq!(super::inactive_text(&t, &settings(false, false)), t.text_muted);
        assert_eq!(super::inactive_text(&t, &settings(true, false)), t.text);
    }

    #[test]
    fn every_tab_is_outlined_on_a_see_through_chrome() {
        let t = theme();
        let (opaque, clear) = (settings(false, false), settings(true, false));
        assert_eq!(super::tab_border(&t, &opaque, false), None);
        assert_eq!(super::tab_border(&t, &opaque, true), Some(t.border));
        let (inactive, active) =
            (super::tab_border(&t, &clear, false).unwrap(), super::tab_border(&t, &clear, true).unwrap());
        assert!(active.a > inactive.a, "the current tab's outline is the more visible one");
    }

    #[test]
    fn reduce_transparency_wins() {
        let (t, s) = (theme(), settings(true, true));
        assert!(!transparent(&s));
        assert_eq!(chrome_bg(&t, &s), t.bg_sidebar);
    }
}
