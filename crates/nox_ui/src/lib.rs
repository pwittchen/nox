//! `nox_ui` — GPUI views and elements (SPEC §13).

// `cargo lint` runs clippy::pedantic. These lints are allowed on purpose: numeric casts are
// bounded grid / pixel / color math, `# Errors` / `# Panics` sections would only restate the
// signature, hex color literals read better without separators, and long UI builders and
// flag-heavy config structs are clearer kept whole; `assert!(x.is_empty())` reads fine in tests
// and `(n..).find(..)` searches are meant to be unbounded.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::unreadable_literal,
    clippy::too_many_lines,
    clippy::struct_excessive_bools,
    clippy::similar_names,
    clippy::many_single_char_names,
    clippy::assert_is_empty,
    clippy::maybe_infinite_iter
)]

pub mod about;
pub mod actions;
pub mod assets;
pub mod attention;
pub mod chrome;
pub mod config_io;
pub mod coop;
pub mod detached;
pub mod dialog;
pub mod features;
pub mod fonts;
pub mod icons;
pub mod links;
pub mod menus;
pub mod palette;
pub mod pane;
pub mod persist;
pub mod root;
pub mod root_actions;
pub mod scroll;
pub mod settings;
pub mod settings_state;
pub mod sweep;
pub mod terminal_element;
pub mod text_input;
pub mod theme;
pub mod toast;
pub mod updater;
pub mod util;
pub mod util_keys;
pub mod window_bg;

#[cfg(test)]
pub(crate) mod test_support;

/// Percent-decode a `file://` URL path.
#[must_use]
pub fn links_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
