//! The terminal of `test --watch`. The report of a run stands in the place of the one before it, from the top of the
//! screen on, and that one stays until there is something to say: whoever looks at a mistake sees it stand still while
//! it is there. What does not fit is counted, so nothing scrolls away.

use crate::colour;
use crate::render::write;
use std::io::IsTerminal;
use std::sync::{Mutex, MutexGuard, PoisonError};
use terminal_size::{Height, Width, terminal_size};
use unicode_width::UnicodeWidthStr;

static SCREEN: Mutex<Option<Screen>> = Mutex::new(None);

#[derive(Debug, Default)]
struct Screen {
    title: String,
    body: String,
    /// The body is of the run before.
    old: bool,
}

fn screen() -> MutexGuard<'static, Option<Screen>> {
    SCREEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether reports can take each other's place where standard output goes.
pub fn is_one() -> bool {
    std::io::stdout().is_terminal() && std::env::var("TERM").is_ok_and(|term| term != "dumb")
}

/// A run begins: only the title says so for now.
pub fn begin(title: &str) {
    let mut screen = screen();
    if screen.is_none() {
        // What the terminal shows now is somebody's: it goes up to where they can scroll to.
        write(&"\n".repeat(size().1));
    }
    let screen = screen.get_or_insert_default();
    (screen.title, screen.old) = (format!("{title} .."), true);
    screen.draw();
}

/// The next piece of a report. False where there is no screen.
pub fn add(text: &str) -> bool {
    let mut screen = screen();
    let Some(screen) = screen.as_mut() else { return false };
    if std::mem::take(&mut screen.old) {
        screen.body.clear();
    }
    screen.body += text;
    screen.draw();
    true
}

/// The run has ended: how, and all that is said of it.
pub fn end(title: &str, ok: bool, body: &str) {
    let mut screen = screen();
    let screen = screen.get_or_insert_default();
    let body = colour::on(&std::io::stdout(), body);
    *screen = Screen { title: colour::verdict(&std::io::stdout(), title, ok), body, old: false };
    screen.draw();
}

impl Screen {
    fn draw(&self) {
        let (columns, rows) = size();
        // Terminals that know the first and the last show all of it at once.
        write(&format!("\x1b[?2026h\x1b[H\x1b[J{}\x1b[?2026l", fit(&self.title, &self.body, columns, rows)));
    }
}

/// Columns and rows; of a terminal that does not say, what every one has.
fn size() -> (usize, usize) {
    let (Width(columns), Height(rows)) = terminal_size().unwrap_or((Width(80), Height(24)));
    (usize::from(columns).max(1), usize::from(rows).max(3))
}

/// The title and as many whole lines of the body as fit below it, each row but the last ended.
fn fit(title: &str, body: &str, columns: usize, rows: usize) -> String {
    let height = |line: &str| plain(line).width().div_ceil(columns).max(1);
    let mut out = title.to_string();
    let mut left = rows.saturating_sub(height(title));
    let lines: Vec<&str> = body.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let is_last = i + 1 == lines.len();
        // One row stays for the count of the others.
        if height(line) + usize::from(!is_last) > left {
            return out + &format!("\r\n.. {} more lines, which `spec-lang test` shows", lines.len() - i);
        }
        left -= height(line);
        out += &format!("\r\n{line}");
    }
    out
}

/// A line without what colours it.
fn plain(line: &str) -> String {
    let mut parts = line.split("\x1b[");
    let first = parts.next().unwrap_or("").to_string();
    first + &parts.map(|part| part.split_once('m').map_or("", |(_, text)| text)).collect::<String>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_does_not_fit_is_counted() {
        let body = "one\ntwo\nthree\nfour\n";
        assert_eq!(fit("run 1", body, 80, 5), "run 1\r\none\r\ntwo\r\nthree\r\nfour");
        assert_eq!(fit("run 1", body, 80, 4), "run 1\r\none\r\ntwo\r\n.. 2 more lines, which `spec-lang test` shows");
        assert_eq!(fit("run 1", "", 80, 4), "run 1");
    }

    #[test]
    fn a_line_that_is_wider_takes_more_rows() {
        let body = "12345678901\nx\ny\n";
        assert_eq!(fit("t", body, 10, 5), "t\r\n12345678901\r\nx\r\ny");
        assert_eq!(fit("t", body, 10, 4), "t\r\n12345678901\r\n.. 2 more lines, which `spec-lang test` shows");
        let coloured = "\x1b[1;31m1234567890\x1b[0m\n";
        assert_eq!(fit("t", coloured, 10, 2), format!("t\r\n{}", coloured.trim_end()), "colours take no place");
    }
}
