//! Finds where text that was just pasted shows up on the screen (`terminal.paste_animation`,
//! SPEC §7.6). The program echoes a paste in its own way (wrapped, indented, in a box, or not at
//! all), so the screen is compared with the text, ignoring whitespace and box borders.

use alacritty_terminal::Term;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Flags;

/// The cells `first..=last` of a line that the text covers. `line` counts from the start of the
/// scrollback, so it stays valid while new output scrolls the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextRow {
    pub line: usize,
    pub first: usize,
    pub last: usize,
}

/// The characters of `text` that [`locate`] compares.
#[must_use]
pub fn needle(text: &str) -> Vec<char> {
    text.chars().filter(|c| !c.is_whitespace() && !c.is_control()).collect()
}

/// Where `needle` is on the screen, top to bottom: right before the cursor, or, when the program
/// hides the cursor, its last occurrence. The start of a long text can be
/// missing (scrolled away, or cut off by the shell): more than a full line of its end is enough.
#[must_use]
pub fn locate<T>(term: &Term<T>, needle: &[char]) -> Option<Vec<TextRow>> {
    let last = *needle.last()?;
    let cols = term.columns();
    let cursor = term.grid().cursor.point;
    let cursor_index = usize::try_from(cursor.line.0).ok()? * cols
        + cursor.column.0
        + usize::from(term.grid().cursor.input_needs_wrap);
    if term.mode().contains(TermMode::SHOW_CURSOR) {
        return match_ending_at(term, needle, cursor_index);
    }
    (1..=term.screen_lines() * cols)
        .rev()
        .filter(|end| {
            let cell = &term.grid()[Line(((end - 1) / cols) as i32)][Column((end - 1) % cols)];
            cell.c == last || cell.zerowidth().is_some_and(|z| z.last() == Some(&last))
        })
        .find_map(|end| match_ending_at(term, needle, end))
}

/// Compares backwards from the screen cell before `end` (row * columns + column).
fn match_ending_at<T>(term: &Term<T>, needle: &[char], end: usize) -> Option<Vec<TextRow>> {
    let cols = term.columns();
    let history = term.grid().history_size();
    let mut left = needle;
    let mut rows: Vec<TextRow> = Vec::new();
    for i in (0..end).rev() {
        if left.is_empty() {
            break;
        }
        let (row, col) = (i / cols, i % cols);
        let cell = &term.grid()[Line(row as i32)][Column(col)];
        let blank = cell.c.is_whitespace() || cell.c == '\0';
        if blank && cell.zerowidth().is_none() {
            continue;
        }
        let rest = cell
            .zerowidth()
            .unwrap_or(&[])
            .iter()
            .rev()
            .chain((!blank).then_some(&cell.c))
            .try_fold(left, |left, c| left.strip_suffix(std::slice::from_ref(c)));
        let Some(rest) = rest else {
            if matches!(cell.c, '│' | '┃') {
                continue;
            }
            break;
        };
        left = rest;
        let line = history + row;
        match rows.last_mut() {
            Some(r) if r.line == line => r.first = col,
            _ => {
                let last = col + usize::from(cell.flags.contains(Flags::WIDE_CHAR));
                rows.push(TextRow { line, first: col, last });
            }
        }
    }
    if !left.is_empty() && needle.len() - left.len() <= cols {
        return None;
    }
    rows.reverse();
    Some(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::term::Config;
    use alacritty_terminal::term::test::TermSize;
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

    fn term(bytes: &str) -> Term<VoidListener> {
        let mut term = Term::new(Config::default(), &TermSize::new(10, 5), VoidListener);
        Processor::<StdSyncHandler>::new().advance(&mut term, bytes.as_bytes());
        term
    }

    fn find(screen: &str, text: &str) -> Option<Vec<(usize, usize, usize)>> {
        locate(&term(screen), &needle(text))
            .map(|rows| rows.iter().map(|r| (r.line, r.first, r.last)).collect())
    }

    #[test]
    fn finds_the_text_before_the_cursor() {
        assert_eq!(find("$ ls -la", "ls -la"), Some(vec![(0, 2, 7)]));
        assert_eq!(find("ls\r\n$ ls", "ls"), Some(vec![(1, 2, 3)]), "not the earlier one");
        assert_eq!(find("ls\r\n$ ", "ls"), None, "something else is before the cursor");
        assert_eq!(find("$ ls -l", "ls -la"), None, "only partly echoed");
        assert_eq!(find("$ ", ""), None);
        assert_eq!(find("$ ", " \n"), None);
    }

    #[test]
    fn follows_wrapped_and_multi_line_text() {
        assert_eq!(find("$ abcdefghijkl", "abcdefghijkl"), Some(vec![(0, 2, 9), (1, 0, 3)]));
        assert_eq!(find("$ abcdefgh", "abcdefgh"), Some(vec![(0, 2, 9)]), "cursor waiting to wrap");
        assert_eq!(find("$ a b\r\n\r\n  cd\r\n", "a b\n\ncd\n"), Some(vec![(0, 2, 4), (2, 2, 3)]));
        assert_eq!(find("│ ab   │\r\n│ cd", "ab\ncd"), Some(vec![(0, 2, 3), (1, 2, 3)]), "in a box");
    }

    #[test]
    fn lines_count_from_the_scrollback() {
        assert_eq!(find("1\r\n2\r\n3\r\n4\r\n5\r\n6\r\nls", "ls"), Some(vec![(6, 0, 1)]));
    }

    #[test]
    fn text_taller_than_the_screen_matches_up_to_the_top() {
        let text = "abcdefghij".repeat(7);
        assert_eq!(find(&text, &text).map(|r| r.len()), Some(5));
    }

    #[test]
    fn a_long_text_can_be_cut_off() {
        assert_eq!(find(">...\r\nefghijklmnop", "abcdefghijklmnop"), Some(vec![(1, 0, 9), (2, 0, 1)]));
        assert_eq!(find(">...\r\nefgh", "abcdefgh"), None, "too short to be sure");
    }

    #[test]
    fn wide_characters_cover_two_cells() {
        assert_eq!(find("$ a日本", "a日本"), Some(vec![(0, 2, 6)]));
    }

    #[test]
    fn a_hidden_cursor_falls_back_to_the_last_occurrence() {
        assert_eq!(find("\x1b[?25lls\r\n> ls\r\nstatus", "ls"), Some(vec![(1, 2, 3)]));
        assert_eq!(find("\x1b[?25l[Pasted]", "ls"), None);
    }
}
