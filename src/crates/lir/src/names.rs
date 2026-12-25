//! Names: spec-lang's to a language's case, words a language reserves, names that must differ in one place, and those of
//! the instances, which no source has. Which words are reserved is each printer's to know.

use crate::{DTy, GenericArg, Info, LTy, Lir};
use spec_lang_ir::{Brand, ModuleId, TypeId};
use std::collections::{BTreeMap, BTreeSet};

/// The words of a name, in lower case: `next_no`, `nextNo`, `next-no` and `next.no` all give `next`, `no`;
/// `HTTPServer2` gives `http`, `server2`. What is no letter and no digit ends a word: `shop.Pair[Int, Text]` gives
/// `shop`, `pair`, `int`, `text`.
pub fn words(name: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in name.split(|c: char| !c.is_alphanumeric()) {
        let cs: Vec<char> = part.chars().collect();
        let mut word = String::new();
        for (i, c) in cs.iter().enumerate() {
            let after = i.checked_sub(1).map(|k| cs[k]);
            let starts = c.is_uppercase()
                && after.is_some_and(|b| !b.is_uppercase() || cs.get(i + 1).is_some_and(|n| n.is_lowercase()));
            if starts && !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
            word.extend(c.to_lowercase());
        }
        if !word.is_empty() {
            out.push(word);
        }
    }
    out
}

fn capital(w: &str) -> String {
    let mut cs = w.chars();
    cs.next().map_or_else(String::new, |c| c.to_uppercase().chain(cs).collect())
}

/// `_1` and `__` are names in spec-lang, and without their underscores in no language.
fn started(name: String) -> String {
    if name.starts_with(char::is_alphabetic) { name } else { format!("X{name}") }
}

/// `next_no` as `nextNo`.
pub fn camel(name: &str) -> String {
    let ws = words(name);
    ws.iter().enumerate().map(|(i, w)| if i == 0 { w.clone() } else { capital(w) }).collect()
}

/// `next_no` as `NextNo`. A single word that starts with a capital stays as it is: `HTTPServer`.
pub fn pascal(name: &str) -> String {
    if name.starts_with(char::is_uppercase) && name.chars().all(char::is_alphanumeric) {
        return name.to_string();
    }
    started(words(name).iter().map(|w| capital(w)).collect())
}

/// `TaskNo` as `task_no`.
pub fn snake(name: &str) -> String {
    words(name).join("_")
}

/// `todo.TaskNo` as `todo-task-no`.
pub fn kebab(name: &str) -> String {
    words(name).join("-")
}

/// `max_seats` as `MAX_SEATS`.
pub fn screaming(name: &str) -> String {
    started(snake(name).to_uppercase())
}

/// The name, with `_` after it when it is one of the reserved words. What it gives is a name like any other: where a
/// declared `new_` can stand beside `new`, take it through [`Unique`] or [`distinct`].
pub fn unreserved(name: String, reserved: &[&str]) -> String {
    if reserved.contains(&name.as_str()) { name + "_" } else { name }
}

/// `wanted`, or `wanted`, `join` and the first number from 2 that `taken` leaves free.
pub fn free(wanted: &str, join: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut name = wanted.to_string();
    let mut n = 2;
    while taken(&name) {
        name = format!("{wanted}{join}{n}");
        n += 1;
    }
    name
}

/// Names that differ from each other in one place: a file, a module, a struct. A second `base` is `base2`, or
/// `base_2` when `join` is `_`.
#[derive(Clone, Debug)]
pub struct Unique {
    join: &'static str,
    taken: BTreeSet<String>,
}

impl Unique {
    pub fn new(join: &'static str) -> Unique {
        Unique { join, taken: BTreeSet::new() }
    }

    /// A name [`Unique::take`] will not give.
    pub fn reserve(&mut self, name: impl Into<String>) {
        self.taken.insert(name.into());
    }

    pub fn is_taken(&self, name: &str) -> bool {
        self.taken.contains(name)
    }

    /// `wanted`, numbered when it is taken; taken from here on.
    pub fn take(&mut self, wanted: &str) -> String {
        let name = free(wanted, self.join, |n| self.taken.contains(n));
        self.taken.insert(name.clone());
        name
    }
}

/// A name for each declaration, in their order, all different as `spell` writes them: its own name; its qualified name
/// where two are spelled alike; a number where even those are. `spell` is given `add` and `todo.board.add`.
///
/// Declaring one more thing renames only what it shares its name with.
pub fn distinct<'a>(
    infos: impl IntoIterator<Item = &'a Info>,
    join: &'static str,
    spell: impl Fn(&str) -> String,
) -> Vec<String> {
    let infos: Vec<&Info> = infos.into_iter().collect();
    let own: Vec<String> = infos.iter().map(|i| spell(&i.name)).collect();
    let alone = |n: &String| own.iter().filter(|o| *o == n).count() == 1;
    let mut taken = Unique::new(join);
    own.iter().filter(|n| alone(n)).for_each(|n| taken.reserve(n));
    own.iter().zip(&infos).map(|(n, i)| if alone(n) { n.clone() } else { taken.take(&spell(&i.qualified)) }).collect()
}

/// The name of every state, by `StateId`: a member of the world, or its key in a store.
pub fn state_names(lir: &Lir, join: &'static str, spell: impl Fn(&str) -> String) -> Vec<String> {
    distinct(lir.states.iter().map(|s| &s.info), join, spell)
}

/// A declared type as words for a name: `List[Task]` is `list_task`, `1..=5` is `range_1_5`. Two types can share it
/// (`a.Task` and `b.Task`), so take it through [`Unique`].
pub fn type_word(lir: &Lir, d: &DTy) -> String {
    let word = |d: &DTy| type_word(lir, d);
    match d {
        DTy::Unit => "unit".into(),
        DTy::Bool => "bool".into(),
        DTy::Int => "int".into(),
        DTy::Text => "text".into(),
        DTy::Time => "time".into(),
        DTy::Decimal { scale } => format!("decimal_{scale}"),
        DTy::Exact => "decimal".into(),
        DTy::Word(w) => w.name().into(),
        DTy::Id(of) => brand_word(lir, of),
        DTy::Date => "date".into(),
        DTy::Url => "url".into(),
        DTy::Token => "token".into(),
        DTy::Regex => "regex".into(),
        DTy::Float => "float".into(),
        DTy::Bytes => "bytes".into(),
        DTy::Data => "data".into(),
        DTy::Qty(x, _) => format!("{}_with_unit", word(x)),
        DTy::Between { of, lo, hi, inclusive } => {
            format!("{}_{}_{}{}", word(of), number(*lo), number(*hi), if *inclusive { "" } else { "_open" })
        }
        DTy::FloatRange { of, .. } => format!("{}_range", word(of)),
        DTy::Len { of, lo, hi } => format!("{}_of_{lo}_to_{hi}", word(of)),
        DTy::Func(..) => "fn".into(),
        DTy::Named(t) => snake(&lir.ty(*t).info.name),
        DTy::Option(x) => format!("option_{}", word(x)),
        DTy::List(x) => format!("list_{}", word(x)),
        DTy::Array(x, n) => format!("array_{n}_{}", word(x)),
        DTy::Atomic(x) => format!("atomic_{}", word(x)),
        DTy::Set(x) => format!("set_{}", word(x)),
        DTy::Map(k, v) => format!("map_{}_{}", word(k), word(v)),
        DTy::Tuple(xs) => joined("tuple", xs.iter().map(word)),
        DTy::Range { lo, hi, inclusive } => {
            format!("range_{}_{}{}", number(*lo), number(*hi), if *inclusive { "" } else { "_open" })
        }
        DTy::Where(base, claim) => format!("{}_where{}", word(base), claim.index()),
        DTy::Trace(_) => "trace".into(),
        DTy::Unchecked(_) => "unchecked".into(),
    }
}

fn brand_word(lir: &Lir, of: &Brand) -> String {
    match of {
        Brand::Type(t) => format!("id_{}", snake(&lir.ty(*t).info.name)),
        Brand::Name(name) => format!("id_{}", snake(name)),
        Brand::Param(i) => format!("id_{i}"),
    }
}

/// The same for the type an expression has: `Option[Int]` is `option_int`.
pub fn value_word(lir: &Lir, t: &LTy) -> String {
    let word = |t: &LTy| value_word(lir, t);
    match t {
        LTy::Unit => "unit".into(),
        LTy::Bool => "bool".into(),
        LTy::Int => "int".into(),
        LTy::Text => "text".into(),
        LTy::Time => "time".into(),
        LTy::Decimal { scale } => format!("decimal_{scale}"),
        LTy::Exact => "exact".into(),
        LTy::Word(w) => w.name().into(),
        LTy::Id(of) => brand_word(lir, of),
        LTy::Date => "date".into(),
        LTy::Url => "url".into(),
        LTy::Token => "token".into(),
        LTy::Regex => "regex".into(),
        LTy::Float => "float".into(),
        LTy::Bytes => "bytes".into(),
        LTy::Data => "data".into(),
        LTy::Qty(x, _) => format!("{}_with_unit", word(x)),
        LTy::Outcome(x) => format!("outcome_{}", word(x)),
        LTy::Named(id) => snake(&lir.ty(*id).info.name),
        LTy::Option(x) => format!("option_{}", word(x)),
        LTy::List(x) => format!("list_{}", word(x)),
        LTy::Array(x, n) => format!("array_{n}_{}", word(x)),
        LTy::Atomic(x) => format!("atomic_{}", word(x)),
        LTy::Set(x) => format!("set_{}", word(x)),
        LTy::Map(k, v) => format!("map_{}_{}", word(k), word(v)),
        LTy::Tuple(xs) => joined("tuple", xs.iter().map(word)),
        LTy::Range(x) if **x == LTy::Int => "range".into(),
        LTy::Range(x) => format!("range_{}", word(x)),
        LTy::Func(ps, r) => format!("{}_to_{}", joined("fn", ps.iter().map(word)), word(r)),
        LTy::Event(_) => "event".into(),
        LTy::Reply(_) => "reply".into(),
        LTy::Failure => "failure".into(),
        LTy::Step(_) => "step".into(),
        LTy::World => "world".into(),
        LTy::Trace(_) => "trace".into(),
        LTy::Never => "never".into(),
    }
}

fn arg_word(lir: &Lir, a: &GenericArg) -> String {
    match a {
        GenericArg::Ty(t) => value_word(lir, t),
        GenericArg::Size(n) => number(*n),
    }
}

fn joined(head: &str, rest: impl Iterator<Item = String>) -> String {
    std::iter::once(head.to_string()).chain(rest).collect::<Vec<_>>().join("_")
}

fn number(n: i128) -> String {
    if n < 0 { format!("minus{}", n.unsigned_abs()) } else { n.to_string() }
}

// ---- instances ----

/// Gives each instance of a generic declaration a name of its own: `Pair[Int, Text]` is `PairIntText`, `swap[Int, Text]`
/// is `swap_int_text`, `Bitmap[70]` is `Bitmap70`, with a number where the module has that name.
pub(crate) fn instances(lir: &mut Lir) {
    let mut types = Instances { taken: BTreeMap::new(), named: BTreeSet::new() };
    for t in lir.types.iter().filter(|t| t.info.args.is_empty()) {
        types.of(t.info.module, "").reserve(pascal(&t.info.name));
    }
    for t in 0..lir.types.len() {
        types.name(lir, t);
    }
    let mut taken: BTreeMap<ModuleId, Unique> = BTreeMap::new();
    let others = lir.consts.iter().map(|c| &c.info);
    let others = others.chain(lir.states.iter().map(|s| &s.info)).chain(lir.tests.iter().map(|t| &t.info));
    let own = lir.fns.iter().map(|f| &f.info).chain(lir.rules.iter().map(|r| &r.info)).filter(|i| i.args.is_empty());
    for i in own.chain(others).chain(lir.laws.iter().map(|l| &l.info)) {
        taken.entry(i.module).or_insert_with(|| Unique::new("_")).reserve(snake(&i.name));
    }
    let mut name = |lir: &Lir, info: &Info| {
        let name = joined(&snake(&info.name), info.args.iter().map(|a| arg_word(lir, a)));
        (!info.args.is_empty()).then(|| taken.entry(info.module).or_insert_with(|| Unique::new("_")).take(&name))
    };
    for f in 0..lir.fns.len() {
        if let Some(name) = name(lir, &lir.fns[f].info) {
            lir.fns[f].info.name = name;
        }
    }
    for r in 0..lir.rules.len() {
        if let Some(name) = name(lir, &lir.rules[r].info) {
            lir.rules[r].info.name = name;
        }
    }
}

struct Instances {
    taken: BTreeMap<ModuleId, Unique>,
    named: BTreeSet<usize>,
}

impl Instances {
    fn of(&mut self, module: ModuleId, join: &'static str) -> &mut Unique {
        self.taken.entry(module).or_insert_with(|| Unique::new(join))
    }

    /// The name of an instance has those of its arguments in it, so they come first.
    fn name(&mut self, lir: &mut Lir, t: usize) {
        let args = lir.types[t].info.args.clone();
        if args.is_empty() || !self.named.insert(t) {
            return;
        }
        let mut inside: Vec<&LTy> = args.iter().filter_map(GenericArg::ty).collect();
        while let Some(x) = inside.pop() {
            if let LTy::Named(TypeId(i)) = x {
                self.name(lir, *i as usize);
            }
            inside.extend(x.inside());
        }
        let info = &lir.types[t].info;
        let name = pascal(&joined(&snake(&info.name), args.iter().map(|a| arg_word(lir, a))));
        lir.types[t].info.name = self.of(info.module, "").take(&name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_words_in_every_case() {
        for (name, all) in [
            ("next_no", "nextNo NextNo next_no next-no NEXT_NO"),
            ("TaskNo", "taskNo TaskNo task_no task-no TASK_NO"),
            ("todo.board", "todoBoard TodoBoard todo_board todo-board TODO_BOARD"),
            ("HTTPServer2", "httpServer2 HTTPServer2 http_server2 http-server2 HTTP_SERVER2"),
            ("x", "x X x x X"),
            ("p2P", "p2P P2P p2_p p2-p P2_P"),
            ("_1", "1 X1 1 1 X1"),
        ] {
            let got = [camel(name), pascal(name), snake(name), kebab(name), screaming(name)];
            assert_eq!(got.join(" "), all, "{name}");
        }
    }

    fn info(qualified: &str) -> Info {
        Info { qualified: qualified.into(), ..crate::build::info(qualified.rsplit('.').next().unwrap_or("")) }
    }

    #[test]
    fn two_declarations_spelled_alike_take_their_qualified_names() {
        let infos = [info("a.task_no"), info("a.seats"), info("b.taskNo"), info("c.a_task_no")];
        assert_eq!(distinct(&infos, "", camel), ["aTaskNo2", "seats", "bTaskNo", "aTaskNo"]);
        assert_eq!(distinct(&infos, "", str::to_string), ["task_no", "seats", "taskNo", "a_task_no"]);
    }

    #[test]
    fn an_escaped_name_meets_a_declared_one() {
        let spell = |n: &str| unreserved(snake(n), &["new"]);
        assert_eq!(distinct(&[info("a.new"), info("a.new_")], "_", spell), ["a_new", "a_new_2"]);
        let mut names = Unique::new("_");
        names.reserve("rt");
        let taken: Vec<String> = ["rt", "new_", "new_", "new_"].iter().map(|n| names.take(n)).collect();
        assert_eq!(taken, ["rt_2", "new_", "new__2", "new__3"]);
    }
}
