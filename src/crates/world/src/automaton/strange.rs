//! What a pattern of another language has and this dialect does not. Each is refused by the name it has there, with what
//! says the same here, so that whoever wrote it does not have to guess which character was wrong.

use super::PatternError;
use std::ops::Range;

const AROUND: &str = "`matches` asks the whole text: for one that has it somewhere write `.*x.*`, for one that starts \
                      with it `x.*`, for one that ends with it `.*x`";
const NOT_AROUND: &str = "ask twice: `x.matches(a) and not x.matches(b)`";
const NOT_KEPT: &str =
    "a pattern keeps nothing of what it read: take the text apart with `split` and compare the parts";

/// `^` or `$` at the byte `at`. The edit takes out every one that stands where the text begins or ends anyway; one that
/// stands elsewhere never holds, so there is nothing to write instead.
pub(super) fn end_of_text(pattern: &str, at: usize, sign: char) -> PatternError {
    let what = format!("`{sign}`: a pattern is asked of the whole text, so its ends need no sign");
    let e = PatternError::new(at..at + 1, what).note(AROUND);
    let idle = idle_ends(pattern);
    if !idle.contains(&at) {
        return e;
    }
    let without = pattern.char_indices().filter(|(i, _)| !idle.contains(i)).map(|(_, c)| c).collect();
    PatternError { instead: Some((0..pattern.len(), without)), ..e }
}

/// The `^` right at the start of a choice that is in no group, and the `$` right at the end of one.
fn idle_ends(pattern: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let (mut deep, mut in_class, mut escaped) = (0usize, false, false);
    // Whether only `^` stand before this one in its choice, and the `$` that nothing stands behind so far.
    let (mut starts, mut last) = (true, Vec::new());
    for (i, c) in pattern.char_indices() {
        if !(escaped || in_class) && deep == 0 {
            match c {
                '^' if starts => {
                    out.push(i);
                    continue;
                }
                '$' => {
                    last.push(i);
                    continue;
                }
                '|' => {
                    out.append(&mut last);
                    starts = true;
                    continue;
                }
                _ => {}
            }
        }
        (starts, last) = (false, Vec::new());
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            ']' => in_class = false,
            _ if in_class => {}
            '[' => in_class = true,
            '(' => deep += 1,
            ')' => deep = deep.saturating_sub(1),
            _ => {}
        }
    }
    out.append(&mut last);
    out
}

/// The group that starts with `(?` at `from`; `rest` is what stands behind that.
pub(super) fn group(from: usize, rest: &str) -> PatternError {
    let at = |sign: &str| from..from + 2 + sign.len();
    let name = |sign: &str| {
        let name = rest.strip_prefix(sign)?.split_once('>')?.0;
        name.chars().all(|c| c.is_alphanumeric() || c == '_').then(|| at(sign).end + name.len() + 1)
    };
    let flags = rest.trim_start_matches(|c: char| c.is_ascii_alphabetic() || c == '-');
    let flags = Some(&rest[..rest.len() - flags.len()]).filter(|f| !f.is_empty() && flags.starts_with([')', ':']));
    if rest.starts_with(':') {
        return PatternError::new(at(":"), "`(?:`: no group is kept, so a plain `(` does the same").instead("(");
    }
    for (sign, what) in [("<=", "behind"), ("<!", "behind"), ("=", "ahead"), ("!", "ahead")] {
        if rest.starts_with(sign) {
            let what = format!("`(?{sign}`, a look {what}: a pattern does not look around");
            return PatternError::new(at(sign), what).note(NOT_AROUND);
        }
    }
    if let Some(end) = name("P<").or_else(|| name("<")) {
        return PatternError::new(from..end, "a group with a name: no group is kept, so a plain `(` does the same")
            .instead("(");
    }
    if let Some(flags) = flags {
        let what = format!("`(?{flags}`, a flag: a pattern has none");
        let note = "for a letter in either case write `[Aa]`, or ask `x.lower().matches(..)`";
        return PatternError::new(at(flags), what).note(note);
    }
    PatternError::new(at(""), "`(?`: a group is only `(..)`")
}

/// The second sign of repetition `c` at `at`, right behind the one that ends there.
pub(super) fn repeated_twice(at: usize, c: char) -> PatternError {
    let e = |what: &str| PatternError::new(at..at + 1, what);
    match c {
        '?' => e("a lazy repetition: the whole text is asked, so it takes the same texts without the `?`").instead(""),
        '+' => e("a possessive repetition: a pattern takes a text if there is any way to read it so")
            .note("to repeat what is repeated put a group around the first: `(a*)+`"),
        _ => e("two signs of repetition: put a group around the first"),
    }
}

/// The escape `\c` that no class and no character is; `rest` is what stands behind it, `in_class` whether in a `[..]`.
pub(super) fn escape(from: usize, c: char, rest: &str, in_class: bool) -> PatternError {
    let at = from..from + 1 + c.len_utf8();
    let e = |what: &str| PatternError::new(at.clone(), format!("`\\{c}`, {what}"));
    let number =
        |digits: &str| Some(format!("\\u{{{}}}", u32::from_str_radix(digits, 16).ok().map(|n| format!("{n:X}"))?));
    match c {
        'b' | 'B' => e("a boundary of words: a pattern says which characters stand there")
            .note("a word alone or between others: `(.*[^\\w])?word([^\\w].*)?`"),
        'A' | 'z' | 'Z' => {
            let e = e("an end of the text: a pattern is asked of the whole text").note(AROUND);
            let idle = if c == 'A' { from == 0 } else { rest.is_empty() };
            if idle { e.instead("") } else { e }
        }
        '0'..='9' if in_class => e("a character by its number: that is `\\u{0}`"),
        '0' => e("a character by its number").instead("\\u{0}"),
        '1'..='9' | 'k' | 'g' => e("a back-reference: a pattern keeps no group").note(NOT_KEPT),
        'D' | 'W' | 'S' => {
            let class = c.to_ascii_lowercase();
            let e = e("all but a class");
            if in_class {
                e.note("a class without some characters is `[^..]`, and a choice between two classes is `|`")
            } else {
                e.instead(format!("[^\\{class}]"))
            }
        }
        'p' | 'P' => {
            let end = rest.strip_prefix('{').and_then(|r| r.find('}')).map_or(at.end, |i| at.end + i + 2);
            let what = "a class of Unicode: which characters are in it is a table that is not here";
            let note = "name the ranges: `[a-zà-öø-ÿ]`";
            PatternError { at: from..end, unknown: true, ..e(what).note(note) }
        }
        'x' | 'u' if hex(rest) >= if c == 'x' { 2 } else { 4 } => {
            let digits = if c == 'x' { 2 } else { 4 };
            let whole: Range<usize> = from..at.end + digits;
            let e = PatternError { at: whole, ..e("a character by its number is `\\u{1F600}`") };
            match rest.get(..digits).and_then(number) {
                Some(it) => e.instead(it),
                None => e,
            }
        }
        'f' => e("a form feed").instead("\\u{C}"),
        'v' => e("a vertical tab").instead("\\u{B}"),
        'e' => e("the escape character").instead("\\u{1B}"),
        'a' => e("the bell").instead("\\u{7}"),
        _ => e("no escape of a pattern"),
    }
}

/// How many hexadecimal digits `t` starts with.
fn hex(t: &str) -> usize {
    t.bytes().take_while(u8::is_ascii_hexdigit).count()
}

#[cfg(test)]
mod tests {
    use super::super::Automaton;

    /// Each has its own words, and an edit where the dialect says the same.
    #[test]
    fn what_other_dialects_have_is_refused_by_its_name() {
        for (pattern, at, says, instead) in [
            ("^a+$", 0..1, "`^`", Some("a+")),
            ("a+$", 2..3, "`$`", Some("a+")),
            ("^a|b$|^[^$]$", 0..1, "`^`", Some("a|b|[^$]")),
            (r"^\^a\$$", 0..1, "`^`", Some(r"\^a\$")),
            ("a^b", 1..2, "`^`", None),
            ("(^a)b", 1..2, "`^`", None),
            ("a(?:b)", 1..4, "`(?:`", Some("a(b)")),
            ("(?P<year>a)", 0..9, "a group with a name", Some("(a)")),
            ("(?<year>a)", 0..8, "a group with a name", Some("(a)")),
            ("(?=a)", 0..3, "`(?=`, a look ahead", None),
            ("(?!a)", 0..3, "`(?!`, a look ahead", None),
            ("(?<=a)", 0..4, "`(?<=`, a look behind", None),
            ("(?<!a)", 0..4, "`(?<!`, a look behind", None),
            ("(?i)a", 0..3, "`(?i`, a flag", None),
            ("(?i-s:a)", 0..5, "`(?i-s`, a flag", None),
            ("(?>a)", 0..2, "`(?`", None),
            ("a*?", 2..3, "lazy", Some("a*")),
            ("a{2,3}?b", 6..7, "lazy", Some("a{2,3}b")),
            ("a++", 2..3, "possessive", None),
            (r"\bword", 0..2, r"`\b`, a boundary of words", None),
            (r"\Aa", 0..2, r"`\A`, an end of the text", Some("a")),
            (r"(a)\1", 3..5, r"`\1`, a back-reference", None),
            (r"\D+", 0..2, r"`\D`, all but a class", Some(r"[^\d]+")),
            (r"[\S]", 1..3, r"`\S`, all but a class", None),
            (r"\p{Lu}a", 0..6, r"`\p`, a class of Unicode", None),
            (r"\x41", 0..4, r"`\x`, a character by its number", Some(r"\u{41}")),
            (r"\u00e9", 0..6, r"`\u`, a character by its number", Some(r"\u{E9}")),
            (r"\f", 0..2, r"`\f`, a form feed", Some(r"\u{C}")),
            ("[[:alpha:]]", 1..3, "`[:`", None),
            ("a{,3}", 1..5, "`{,3}`", Some("a{0,3}")),
            ("a{name}", 1..7, "no value is put into a pattern", None),
        ] {
            let e = Automaton::compile(pattern).err().unwrap_or_else(|| panic!("{pattern} compiles"));
            let edited = e.instead.as_ref().map(|(at, by)| {
                let mut edited = pattern.to_string();
                edited.replace_range(at.clone(), by);
                edited
            });
            assert!(e.what.starts_with(says) || !says.starts_with('`') && e.what.contains(says), "{pattern}: {e:?}");
            assert_eq!((e.at.clone(), edited.as_deref()), (at, instead), "{pattern}: {e:?}");
            assert_eq!(e.unknown, pattern.contains(r"\p"), "{pattern}");
            if let Some(edited) = edited {
                assert!(Automaton::compile(&edited).is_ok(), "{pattern}, edited: {edited}");
            }
        }
    }
}
