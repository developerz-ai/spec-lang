//! The log of a printed app, a JSON object a line. What a value looks like is in [`super::stored`].
//!
//! | Key | Holds |
//! |---|---|
//! | `rule` | the whole name of the rule that was called, `todo.board.add` |
//! | `args` | its arguments by the names of the parameters; one that has a default may be left out |
//! | `ok`, or `fails` | what it replied, `null` for nothing; or the name of the error it failed with |
//! | `at` | when: the `now()` of the call, in nanoseconds; absent where the program reads no clock |
//! | `from` | the hash of the store that the call read: FNV-1a, 64 bits, as 16 digits; of no bytes where there was no file |
//! | `hidden` | the parameters whose arguments are not shown, for they are `@pii` or `@secret`, and `reply` for the reply |
//! | `world` | in place of `rule`: the store before the next call. `null` where a state in it is hidden |

use spec_lang_wire::{Json, Object};

/// A line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Line {
    World(Option<Object>),
    Call(Call),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Call {
    pub(super) rule: String,
    pub(super) args: Object,
    pub(super) gave: Gave,
    pub(super) at: Option<i128>,
    pub(super) from: Option<String>,
    pub(super) hidden: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Gave {
    Ok(Json),
    Fails(String),
    Hidden,
}

/// Every line with its number, from 1. A last one without an end is left out: the app was stopped while it wrote it, or
/// writes it still.
pub(super) fn read(text: &str) -> Result<(Vec<(usize, Line)>, bool), String> {
    let whole = text.rfind('\n').map_or(0, |end| end + 1);
    let lines = text[..whole].lines().enumerate().filter(|(_, line)| !line.trim().is_empty());
    let read = lines.map(|(i, line)| match one(line) {
        Ok(line) => Ok((i + 1, line)),
        Err(why) => Err(format!("line {}: {why}", i + 1)),
    });
    Ok((read.collect::<Result<_, _>>()?, text.len() > whole))
}

fn one(line: &str) -> Result<Line, String> {
    let json = Json::parse(line).map_err(|e| format!("no JSON: {e}"))?;
    let given = json.as_obj().ok_or("no object")?;
    if let Some(world) = given.get("world") {
        return match world {
            Json::Null => Ok(Line::World(None)),
            Json::Obj(world) => Ok(Line::World(Some(world.clone()))),
            _ => Err("`world` is the store, an object, or null".into()),
        };
    }
    let text = |key: &str| match given.get(key) {
        None => Ok(None),
        Some(Json::Str(text)) => Ok(Some(text.clone())),
        Some(_) => Err(format!("`{key}` is a text")),
    };
    let names = |j: &Json| j.as_arr().and_then(|all| all.iter().map(|x| x.as_str().map(str::to_string)).collect());
    let hidden: Vec<String> =
        given.get("hidden").map_or(Some(Vec::new()), names).ok_or("`hidden` is a list of names")?;
    let gave = match (given.get("ok"), text("fails")?) {
        (Some(ok), None) => Gave::Ok(ok.clone()),
        (None, Some(fails)) => Gave::Fails(fails),
        (None, None) if hidden.iter().any(|name| name == "reply") => Gave::Hidden,
        _ => return Err("a call has `ok` or `fails`, one of the two".into()),
    };
    let at = text("at")?.map(|at| at.parse().map_err(|_| "`at` is a time, nanoseconds in digits")).transpose()?;
    let args = given.get("args").and_then(Json::as_obj).ok_or("`args` is an object")?.clone();
    Ok(Line::Call(Call {
        rule: text("rule")?.ok_or("neither a `rule` nor a `world`")?,
        args,
        gave,
        at,
        from: text("from")?,
        hidden,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_a_call_or_a_world() {
        let of = |text: &str| read(text).map(|(lines, cut)| (lines.len(), cut));
        assert_eq!(of("{\"world\":{\"version\":1}}\n\n{\"rule\":\"m.up\",\"args\":{},\"ok\":null}\n"), Ok((2, false)));
        assert_eq!(of("{\"rule\":\"m.up\",\"args\":{},\"ok\":null}\n{\"rule\":\"m"), Ok((1, true)));
        assert_eq!(
            of("{\"world\":null}\n{\"rule\":\"m.up\"}\n"),
            Err("line 2: a call has `ok` or `fails`, one of the two".into())
        );
        assert_eq!(of("[]\n"), Err("line 1: no object".into()));
        assert_eq!(of("{\"rule\":\"m.up\",\"args\":{},\"hidden\":[\"reply\"]}\n"), Ok((1, false)));
    }
}
