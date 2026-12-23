//! `spec-lang.lock`: what the source cannot say of itself.

use spec_lang_wire::Json;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// ```json
/// {
///   "format": 1,
///   "moves": {
///     "todo.board.finish": "todo.board.done"
///   }
/// }
/// ```
///
/// Two branches merge it as text: each entry has a line of its own, in the
/// order of the names. What a merge can still get wrong is refused: a name
/// twice, one identity for two declarations.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lock {
    /// The first name of each declaration that has another today, by its name today.
    pub moves: BTreeMap<String, String>,
}

/// The only version of the file there is.
const FORMAT: i128 = 1;

impl Lock {
    /// The file, in the directory that is the project.
    pub const FILE: &str = "spec-lang.lock";

    /// Read the file's text. The error says what is wrong with it, and where when it is no JSON.
    pub fn read(text: &str) -> Result<Lock, String> {
        let json = Json::parse(text).map_err(|e| e.to_string())?;
        let sections = json.as_obj().ok_or("not an object")?;
        match sections.get("format").and_then(Json::as_int) {
            Some(FORMAT) => {}
            Some(other) => return Err(format!("format {other}: this toolchain reads format {FORMAT}")),
            None => return Err("no `format`".into()),
        }
        if let Some((unknown, _)) = sections.iter().find(|(name, _)| !["format", "moves"].contains(name)) {
            return Err(format!("a section `{unknown}`, which this toolchain does not know"));
        }
        let moves = sections.get("moves").map_or(Ok(BTreeMap::new()), texts)?;
        let mut taken = BTreeSet::new();
        if let Some((name, id)) = moves.iter().find(|(_, id)| !taken.insert(id.as_str())) {
            return Err(format!("`{name}` and another declaration both come from `{id}`"));
        }
        Ok(Lock { moves })
    }
}

/// An object that holds texts only.
fn texts(section: &Json) -> Result<BTreeMap<String, String>, String> {
    let members = section.as_obj().ok_or("`moves` is not an object")?;
    let text = |(name, id): (&str, &Json)| match id.as_str() {
        Some(id) => Ok((name.to_string(), id.to_string())),
        None => Err(format!("`moves`: `{name}` is not moved from a name")),
    };
    members.iter().map(text).collect()
}

/// The file's text.
impl fmt::Display for Lock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let entry = |(name, id)| format!("\n    {}: {}", Json::from(name), Json::from(id));
        let entries = self.moves.iter().map(entry).collect::<Vec<_>>().join(",");
        let end = if entries.is_empty() { "" } else { "\n  " };
        write!(f, "{{\n  \"format\": {FORMAT},\n  \"moves\": {{{entries}{end}}}\n}}\n")
    }
}
