//! The colours of a report on a terminal. What a line is, is read off how it starts; the words are the same with and
//! without.

use std::io::IsTerminal;

const RED: &str = "1;31";
const GREEN: &str = "32";
const YELLOW: &str = "1;33";
const BLUE: &str = "1;34";
const BOLD: &str = "1";
const DIM: &str = "2";

/// `text` in colours when whoever reads `stream` sees them.
pub fn on(stream: &impl IsTerminal, text: &str) -> String {
    if is_seen(stream) { paint(text) } else { text.to_string() }
}

/// `text` in the colour of how something ended, when whoever reads `stream` sees it.
pub fn verdict(stream: &impl IsTerminal, text: &str, ok: bool) -> String {
    if is_seen(stream) { in_(if ok { GREEN } else { RED }, text) } else { text.to_string() }
}

fn is_seen(stream: &impl IsTerminal) -> bool {
    let set = |name: &str| std::env::var(name).unwrap_or_default();
    stream.is_terminal() && wanted(&set("NO_COLOR"), &set("TERM"))
}

/// <https://no-color.org>: any value but an empty one asks for none.
fn wanted(no_color: &str, term: &str) -> bool {
    no_color.is_empty() && term != "dumb"
}

fn paint(text: &str) -> String {
    text.split_inclusive('\n')
        .map(|whole| {
            let line = whole.strip_suffix('\n').unwrap_or(whole);
            line_of(line) + &whole[line.len()..]
        })
        .collect()
}

fn line_of(line: &str) -> String {
    let words = line.trim_start();
    let (lead, first) = (&line[..line.len() - words.len()], words.split(' ').next().unwrap_or(""));
    let rest = &words[first.len()..];
    let severity = first.split_once('[').map_or("", |(severity, _)| severity);
    match (first, severity) {
        (_, "error" | "failure") if first.ends_with("]:") => format!("{lead}{}{}", in_(RED, first), in_(BOLD, rest)),
        (_, "warning" | "blocked") if first.ends_with("]:") => {
            format!("{lead}{}{}", in_(YELLOW, first), in_(BOLD, rest))
        }
        ("-->", _) => format!("{lead}{}{rest}", in_(BLUE, first)),
        ("parse" | "check" | "lint" | "test", _) if lead.is_empty() => format!("{first}{}", status(rest)),
        ("pass" | "FAIL" | "blocked", _) => status(line),
        ("red:", _) if lead.is_empty() => in_(RED, line),
        ("=", _) => match rest.split_once(": ") {
            Some((name, said)) if name.trim().chars().all(|c| c.is_lowercase()) => {
                format!("{lead}{}:{}", in_(BLUE, &format!("={name}")), format_args!(" {said}"))
            }
            _ => format!("{lead}{}{rest}", in_(BLUE, first)),
        },
        ("|", _) if rest.trim().chars().all(|c| c == '^') => {
            format!("{lead}{}{}", in_(BLUE, first), in_(RED, rest))
        }
        _ => match line.split_once(" | ") {
            Some((number, source)) if is_number(number) => format!("{} {source}", in_(BLUE, &format!("{number} |"))),
            _ if line.ends_with("<- broke here") => line.replace("<- broke here", &in_(RED, "<- broke here")),
            _ => line.to_string(),
        },
    }
}

/// The first word of a line in the colour of what it says.
fn status(line: &str) -> String {
    let words = line.trim_start();
    let first = words.split(' ').next().unwrap_or("");
    let colour = match first {
        "ok" | "pass" => GREEN,
        "error" | "failure" | "FAIL" => RED,
        "warning" | "blocked" => YELLOW,
        _ => return line.to_string(),
    };
    let rest = &words[first.len()..];
    // What was a success needs no reading.
    let rest = if colour == GREEN { in_(DIM, rest) } else { rest.to_string() };
    format!("{}{}{rest}", &line[..line.len() - words.len()], in_(colour, first))
}

fn is_number(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
}

fn in_(colour: &str, text: &str) -> String {
    if text.is_empty() { String::new() } else { format!("\u{1b}[{colour}m{text}\u{1b}[0m") }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const REPORT: &str = "\
parse   ok       2 files
test    failure  seed 0
  level
    pass    test     stops        example
    FAIL    test     goes_on      example
        failure[F-TEST]: `up() -> 2` did not hold
          --> ./level.slg:8:3-8:13  in level.goes_on body.stmt[0]
          |
        8 |   up() -> 2;
          |   ^^^^^^^^^
           = expected 2, found 1
           = fix: `2` for `1`: replace ./level.slg:4:11-4:12 with \"2\"
               call 1   main.up();   <- broke here
2 checks: 1 passed, 1 failed, 0 blocked in 0.01s
fn failure(n: Int) -> Int = 1 | 2;
";

    fn plain(painted: &str) -> String {
        let mut parts = painted.split('\u{1b}');
        let first = parts.next().unwrap_or("").to_string();
        first + &parts.map(|p| p.split_once('m').map_or("", |(_, text)| text)).collect::<String>()
    }

    #[test]
    fn colours_change_no_word() {
        let painted = paint(REPORT);
        assert_eq!(plain(&painted), REPORT);
        let coloured: Vec<bool> = painted.lines().map(|l| l.contains('\u{1b}')).collect();
        let not: Vec<&str> = REPORT.lines().zip(&coloured).filter(|(_, c)| !**c).map(|(l, _)| l).collect();
        assert_eq!(
            not,
            ["  level", "2 checks: 1 passed, 1 failed, 0 blocked in 0.01s", "fn failure(n: Int) -> Int = 1 | 2;"]
        );
        assert!(painted.contains("\u{1b}[1;31mfailure[F-TEST]:\u{1b}[0m"), "{painted}");
        assert!(painted.contains("\u{1b}[1;34m= fix\u{1b}[0m: `2` for `1`"), "{painted}");
    }

    #[test]
    fn who_wants_none_gets_none() {
        assert!(wanted("", "xterm-256color") && wanted("", ""));
        assert!(!wanted("1", "xterm") && !wanted("", "dumb"));
        let file = std::fs::File::open(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
        assert_eq!(on(&file, "error[E-X]: y"), "error[E-X]: y", "a file is no terminal");
    }
}
