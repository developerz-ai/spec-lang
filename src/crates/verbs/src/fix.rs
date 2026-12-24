//! The edits that a diagnostic offers, as a request: whoever takes one names it, and writes no text again.

use crate::edit::{Request, Rewrite};
use crate::{Overlay, Project};
use spec_lang_wire::Json;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// One edit: from where to where in a text, and what stands there then.
type Splice<'a> = (usize, usize, &'a str);

/// `edits`, as a diagnostic of `project` with `seen` has them in JSON, made together: a request to `project` with
/// `unwritten`, that brings what else `seen` has with it. Two edits that say the same are one, and of two that write in
/// one place the first is made. `None` where there is nothing to make.
pub fn request<'a>(
    project: &Project,
    (seen, unwritten): (&Overlay, &Overlay),
    edits: impl IntoIterator<Item = &'a Json>,
) -> Option<Request> {
    let texts = project.texts(seen);
    let mut of: BTreeMap<PathBuf, Vec<Splice<'a>>> = BTreeMap::new();
    for edit in edits {
        let at = edit.get("at")?;
        let path = project.path_of(at.get("file")?.as_str()?)?;
        let text = texts.get(&path)?;
        let place = |end: &str| offset(text, at.get(end)?);
        let splice = (place("start")?, place("end")?, edit.get("text")?.as_str()?);
        let all = of.entry(path).or_default();
        let meets = |(lo, hi, _): &Splice<'_>| splice.0 < *hi && *lo < splice.1;
        if !all.contains(&splice) && !all.iter().any(meets) {
            all.push(splice);
        }
    }
    if of.is_empty() {
        return None;
    }
    let mut to = seen.clone();
    for (path, mut splices) in of {
        let mut text = texts.get(&path)?.clone();
        splices.sort_by_key(|(lo, hi, _)| (*lo, *hi));
        for (lo, hi, new) in splices.into_iter().rev() {
            text.replace_range(lo..hi, new);
        }
        to.insert(path, Some(text));
    }
    let rewrite = |(path, to): (PathBuf, Option<String>)| {
        let from = project.as_it_is(unwritten, &path);
        (path, Rewrite { from, to })
    };
    Some(Request { rewrites: to.into_iter().map(rewrite).collect(), ..Request::default() })
}

/// `edit` in words: `size` for `length`, or what it puts in or takes out.
pub fn says(project: &Project, unwritten: &Overlay, edit: &Json) -> Option<String> {
    let (at, new) = (edit.get("at")?, edit.get("text")?.as_str()?.trim());
    let texts = project.texts(unwritten);
    let text = texts.get(&project.path_of(at.get("file")?.as_str()?)?)?;
    let old = text.get(offset(text, at.get("start")?)?..offset(text, at.get("end")?)?)?.trim();
    Some(match (old, new) {
        ("", new) => format!("insert `{new}`"),
        (old, "") => format!("leave out `{old}`"),
        (old, new) => format!("`{new}` for `{old}`"),
    })
}

/// Where `{"line": 3, "col": 7}` is in `text`; both count from 1, and a column counts characters.
fn offset(text: &str, place: &Json) -> Option<usize> {
    let number = |key: &str| usize::try_from(place.get(key)?.as_int()?).ok()?.checked_sub(1);
    let (line, col) = (number("line")?, number("col")?);
    let start = text.split_inclusive('\n').take(line).map(str::len).sum::<usize>();
    let rest = text.get(start..)?;
    Some(start + rest.char_indices().nth(col).map_or(rest.len(), |(i, _)| i))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_place_is_a_line_and_a_character() {
        let place =
            |line: usize, col: usize| Json::from(spec_lang_wire::Object::new().set("line", line).set("col", col));
        let text = "fn a();\n// ö b\n";
        assert_eq!(offset(text, &place(1, 4)), Some(3));
        assert_eq!(offset(text, &place(2, 6)), text.find('b'));
        assert_eq!(offset(text, &place(3, 1)), Some(text.len()));
        assert_eq!(offset(text, &place(0, 1)), None);
    }
}
