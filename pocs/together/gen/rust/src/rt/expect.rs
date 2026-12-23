//! What a check asks of a value: an `assert`, a `->` step, the end of a `@cases` row.

use super::{Failure, Halt, R, Show, Why, digest, stop};

/// `assert`.
pub fn assert(held: bool) -> R<()> {
    if held { Ok(()) } else { Err(Halt::new(Why::Check("an assert is false".into()))) }
}

/// Why `got` is not the value asked for.
fn not_value<T: PartialEq + Show>(got: &Result<T, Failure>, want: &T) -> Option<String> {
    (got.as_ref() != Ok(want)).then(|| format!("gave {}, expected {}", text(got), want.show()))
}

/// Why `got` is not the refusal asked for: its name, and its data when some is written.
fn not_fail<T: Show>(got: &Result<T, Failure>, name: &'static str, data: Vec<String>) -> Option<String> {
    match got {
        Err(f) if f.name == name && (data.is_empty() || f.data == data) => None,
        _ => Some(format!("gave {}, expected {}", text(got), Failure::new(name, data).show())),
    }
}

fn text<T: Show>(got: &Result<T, Failure>) -> String {
    got.as_ref().map_or_else(Show::show, Show::show)
}

fn step(why: Option<String>) -> R<()> {
    why.map_or(Ok(()), |why| Err(Halt::new(Why::Check(format!("the step {why}")))))
}

fn row(why: Option<String>) -> R<()> {
    why.map_or(Ok(()), |why| Err(stop("F-CASE", format!("the case {why}"))))
}

/// `subject -> value;`
pub fn expect_value<T: PartialEq + Show>(got: Result<T, Failure>, want: T) -> R<()> {
    digest::reply(&got);
    step(not_value(&got, &want))
}

/// `subject -> fail Name(data);`
pub fn expect_fail<T: Show>(got: Result<T, Failure>, name: &'static str, data: Vec<String>) -> R<()> {
    digest::reply(&got);
    step(not_fail(&got, name, data))
}

/// `args -> value`: what the row's `fn` or test gave.
pub fn row_value<T: PartialEq + Show>(got: Result<T, Failure>, want: T) -> R<()> {
    row(not_value(&got, &want))
}

/// `args -> fail Name(data)`
pub fn row_fail<T: Show>(got: Result<T, Failure>, name: &'static str, data: Vec<String>) -> R<()> {
    row(not_fail(&got, name, data))
}
