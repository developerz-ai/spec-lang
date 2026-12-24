//! The store that the program has, as an app would write it, and its hash. An app says the hash with every call, so both
//! are kept from call to call, and only what a call has changed is written again: an entry of a list, a set or a map, and
//! of any other state its value. What follows it is hashed again, for the hash goes from the first byte to the last.

use super::stored::{self, Entries, encode};
use spec_lang_engine::Value;
use spec_lang_ir::{Program, StateId};
use spec_lang_world::Digest;
use std::rc::Rc;

pub(super) struct Kept {
    states: Vec<State>,
    /// `None` where a value has no place in a store.
    hash: Option<Digest>,
}

struct State {
    id: StateId,
    /// What stands before its value.
    key: String,
    value: Value,
    form: Form,
    texts: Vec<Text>,
}

/// How the value of a state is written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    /// As one text.
    Whole,
    /// As texts in brackets.
    Values,
    /// As those, each with its key.
    Entries,
}

/// An entry, or a whole value.
struct Text {
    at: Option<Value>,
    value: Value,
    /// `None` where it has no place in a store.
    text: Option<String>,
    /// The hash of the store before it and after it, when it was last taken.
    hashed: Option<(Digest, Digest)>,
}

impl Kept {
    /// The store with these states by their keys, in this order.
    pub fn new(p: &Program, keys: &[(StateId, &str)], values: &[Value]) -> Kept {
        let of = |(id, key): &(StateId, &str)| {
            let key = format!(",{}:", stored::quote(key));
            let mut state = State { id: *id, key, value: Value::Unit, form: Form::Whole, texts: Vec::new() };
            if let Some(value) = values.get(id.index()) {
                state.write(p, value);
            }
            state
        };
        let mut kept = Kept { states: keys.iter().map(of).collect(), hash: None };
        kept.hash = kept.again();
        kept
    }

    /// The hash with these values of the states of the program.
    pub fn hash(&mut self, p: &Program, values: &[Value]) -> Option<Digest> {
        let mut is_kept = true;
        for state in &mut self.states {
            let value = values.get(state.id.index())?;
            if !is_same(&state.value, value) {
                state.write(p, value);
                is_kept = false;
            }
        }
        if !is_kept {
            self.hash = self.again();
        }
        self.hash
    }

    fn again(&mut self) -> Option<Digest> {
        let mut hash = Digest::default();
        hash.part("{\"version\":1");
        for state in &mut self.states {
            hash.part(&state.key);
            let (open, close) = if state.form == Form::Whole { ("", "") } else { ("[", "]") };
            hash.part(open);
            for (n, text) in state.texts.iter_mut().enumerate() {
                hash.part(if n == 0 { "" } else { "," });
                hash = text.after(hash)?;
            }
            hash.part(close);
        }
        hash.part("}\n");
        Some(hash)
    }
}

impl State {
    /// Has `value` from now on.
    fn write(&mut self, p: &Program, value: &Value) {
        let ty = &p.state(self.id).ty;
        self.value = value.clone();
        let Some(entries) = Entries::of(p, ty, value) else {
            self.texts = vec![Text::new((None, value), encode(p, ty, value))];
            return;
        };
        let form = if entries.has_keys() { Form::Entries } else { Form::Values };
        if std::mem::replace(&mut self.form, form) != form {
            self.texts.clear();
        }
        // An item that is put before the others, or taken from there, moves them all.
        let ends = self.texts.iter().rev().zip(entries.all.iter().rev());
        let moved = ends.take_while(|(old, new)| old.is(**new)).count();
        let last = self.texts.split_off(self.texts.len() - moved);
        let mut old = std::mem::take(&mut self.texts).into_iter().peekable();
        for new in entries.all.iter().take(entries.all.len() - moved) {
            // Entries stand in the order of their keys: these are gone.
            while old.next_if(|old| old.at.as_ref() < new.0).is_some() {}
            let was = old.next_if(|old| old.at.as_ref() == new.0).filter(|old| old.is(*new));
            self.texts.push(was.unwrap_or_else(|| Text::new(*new, entries.write(p, *new))));
        }
        self.texts.extend(last);
    }
}

impl Text {
    fn new((at, value): stored::Entry, text: Option<String>) -> Text {
        Text { at: at.cloned(), value: value.clone(), text, hashed: None }
    }

    fn is(&self, (at, value): stored::Entry) -> bool {
        self.at.as_ref() == at && is_same(&self.value, value)
    }

    /// The hash after it, of the one before it.
    fn after(&mut self, before: Digest) -> Option<Digest> {
        if let Some((_, after)) = self.hashed.filter(|(was, _)| *was == before) {
            return Some(after);
        }
        let mut after = before;
        after.part(self.text.as_ref()?);
        self.hashed = Some((before, after));
        Some(after)
    }
}

/// Whether two values are equal. What no call has touched is still the one that it was, which is seen at once.
fn is_same(a: &Value, b: &Value) -> bool {
    let is_one = match (a, b) {
        (Value::Map(a), Value::Map(b)) => Rc::ptr_eq(a, b),
        (Value::Set(a), Value::Set(b)) => Rc::ptr_eq(a, b),
        (Value::List(a), Value::List(b)) => Rc::ptr_eq(a, b),
        (Value::Record(_, a), Value::Record(_, b)) => Rc::ptr_eq(a, b),
        _ => false,
    };
    is_one || a == b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::retrace::{Retraced, retrace};
    use crate::{Loaded, Overlay, Project};
    use spec_lang_testing::Config;
    use spec_lang_types::Checked;
    use spec_lang_wire::{Json, Scratch};

    fn loaded(program: &str) -> (Scratch, Project, Loaded<Checked>) {
        let dir = Scratch::new("kept").unwrap();
        std::fs::write(dir.join("m.slg"), program).unwrap();
        let project = Project::open(&dir).unwrap();
        let loaded = project.check(&Overlay::new()).unwrap();
        (dir, project, loaded)
    }

    /// What `f` gives, and how many values were written for it.
    fn counted<T>(f: impl FnOnce() -> T) -> (T, usize) {
        let before = stored::ENCODED.get();
        let gave = f();
        (gave, stored::ENCODED.get() - before)
    }

    fn hash_of(text: &str) -> Digest {
        let mut hash = Digest::default();
        hash.part(text);
        hash.part("\n");
        hash
    }

    /// Each row is what a state holds after the one before it, and how many values are written for that: a task is 3, and
    /// 4 with its key.
    #[test]
    fn only_what_changed_is_written_and_the_hash_is_that_of_the_whole_text() {
        let program = "type Task(no: Int, done: Bool);\nstate tasks: Map[Int, Task];\nstate by: Map[Text, Int];\n\
                       state tags: Set[Text];\nstate recent: List[Int];\nstate best: Option[Task] = none;\n";
        let (_dir, _, loaded) = loaded(program);
        let p = &loaded.program.prog;
        let (a, b, c) = (r#"{"no":1,"done":false}"#, r#"{"no":2,"done":false}"#, r#"{"no":3,"done":false}"#);
        let done = r#"{"no":2,"done":true}"#;
        let rows: Vec<(&str, String, usize)> = vec![
            ("tasks", format!("[{a},{c}]"), 6),
            ("tasks", format!("[{a},{b},{c}]"), 3),
            ("tasks", format!("[{a},{done},{c}]"), 3),
            ("tasks", format!("[{a},{done},{c}]"), 0),
            ("tasks", format!("[{done},{c}]"), 0),
            // One that is not under its own number: from here on every key is written.
            ("tasks", format!("[[2,{done}],[3,{c}],[4,{a}]]"), 12),
            ("tasks", format!("[[2,{done}],[4,{a}]]"), 0),
            ("tasks", format!("[{done}]"), 3),
            ("tasks", "[]".into(), 0),
            ("by", r#"[["a",1],["c",3]]"#.into(), 4),
            ("by", r#"[["a",1],["b",2],["c",4]]"#.into(), 4),
            ("tags", r#"["b","d"]"#.into(), 2),
            ("tags", r#"["a","b","c"]"#.into(), 2),
            ("recent", "[1,2,3]".into(), 3),
            ("recent", "[1,2,3,3]".into(), 1),
            ("recent", "[1,5,3,3]".into(), 1),
            ("recent", "[7,1,5,3,3]".into(), 1),
            ("recent", "[1,5,3,3]".into(), 0),
            ("best", done.into(), 4),
            ("best", "null".into(), 1),
        ];
        let keys = ["tasks", "by", "tags", "recent", "best"];
        let ids: Vec<(StateId, &str)> = (0..).map(StateId).zip(keys).collect();
        let mut texts = ["[]", "[]", "[]", "[]", "null"].map(String::from);
        let values = |texts: &[String]| -> Vec<Value> {
            let one = |((id, _), text): (&(StateId, &str), &String)| {
                stored::decode(p, &p.state(*id).ty, &Json::parse(text).unwrap()).unwrap()
            };
            ids.iter().zip(texts).map(one).collect()
        };
        let mut kept = Kept::new(p, &ids, &values(&texts));
        for (key, text, written) in rows {
            let at = keys.iter().position(|k| *k == key).unwrap();
            texts[at] = text;
            let all: String = keys.iter().zip(&texts).map(|(key, text)| format!(",\"{key}\":{text}")).collect();
            let whole = format!("{{\"version\":1{all}}}");
            let now = values(&texts);
            assert_eq!(counted(|| kept.hash(p, &now)), (Some(hash_of(&whole)), written), "{whole}");
        }
    }

    /// A number that no store holds, and one again that it does.
    #[test]
    fn a_value_without_a_place_has_no_hash() {
        let (_dir, _, loaded) = loaded("state all: List[Int];\n");
        let p = &loaded.program.prog;
        let of = |all: &[i128]| [Value::list(all.iter().copied().map(Value::Int).collect())];
        let mut kept = Kept::new(p, &[(StateId(0), "all")], &of(&[1]));
        assert_eq!(kept.hash(p, &of(&[1, 1 << 60])), None);
        assert_eq!(kept.hash(p, &of(&[1, 1 << 60])), None);
        assert_eq!(kept.hash(p, &of(&[1, 2])), Some(hash_of(r#"{"version":1,"all":[1,2]}"#)));
    }

    /// A log of `calls` over a store that grows with them: of four calls two add a task, one changes an old one, one
    /// changes nothing.
    fn growing(calls: usize) -> String {
        let mut done: Vec<bool> = Vec::new();
        let store = |done: &[bool]| {
            let task = |(n, done): (usize, &bool)| format!("{{\"no\":{},\"done\":{done}}}", n + 1);
            let tasks: Vec<String> = done.iter().enumerate().map(task).collect();
            format!("{{\"version\":1,\"tasks\":[{}]}}", tasks.join(","))
        };
        let mut log = format!("{{\"world\":{}}}\n", store(&done));
        for n in 0..calls {
            let from = hash_of(&store(&done));
            let (rule, args, gave) = match n % 4 {
                0 | 1 => {
                    done.push(false);
                    ("add", String::new(), done.len().to_string())
                }
                2 => {
                    let old = done.len() / 2;
                    done[old] = true;
                    ("finish", format!("\"no\":{}", old + 1), "null".into())
                }
                _ => ("count", String::new(), done.len().to_string()),
            };
            log += &format!("{{\"rule\":\"m.{rule}\",\"args\":{{{args}}},\"ok\":{gave},\"from\":\"{from}\"}}\n");
        }
        log
    }

    #[test]
    fn a_log_writes_as_many_values_as_its_calls_change() {
        let program = "type Task(no: Int, done: Bool);\nstate tasks: Map[Int, Task];\n\
                       rule add() -> Int = {\n  let no = tasks.size + 1;\n  tasks[no] = Task(no, done: false);\n  \
                       return no;\n}\n@guard(no in tasks else Unknown)\nrule finish(no: Int) = { tasks[no].done = true; }\n\
                       rule count() -> Int = tasks.size;\n";
        let (_dir, project, loaded) = loaded(program);
        let config = Config::default();
        for calls in [100, 400] {
            let (gave, written) = counted(|| retrace(&project, &loaded, &growing(calls), config).unwrap());
            let agrees = Retraced { calls, made: calls, ..Retraced::default() };
            assert_eq!(gave, agrees);
            // Three values for each task that is new or changed. The last call reads the store after the last change.
            assert_eq!(written, calls / 4 * 3 * 3, "{calls} calls");
        }
    }
}
