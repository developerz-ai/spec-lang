//! An app's project: the program, the manifest as Rust data with calls from plain data (`src/manifest.rs`), and
//! the runtimes of the libraries the app uses, copied from `libs/<name>/real/rust/` into `src/libs/<name>/`.
//! What an app is and which runtimes it needs is `spec_lang_emit`'s to say; here it is spelled as Rust.

use crate::code::{Fx, of_word, params, quoted};
use crate::cx::{Cx, doc};
use crate::dty::conform_fn;
use crate::expr::int_lit;
use crate::machine::{empty_of, seen};
use crate::names::{bare, ident};
use spec_lang_emit::model::{
    Answers, AppModel, Asked, Callable, CallableIndex, ErrorAnswer, ErrorShape, FieldShape, Hidden, Journal,
    ParamShape, Sentence, Shape, StateShape, TypeIndex, TypeShape, Waits,
};
use spec_lang_emit::names::snake;
use spec_lang_emit::{Runtime, Runtimes, Wanted};
use spec_lang_ir::{HandlerId, TypeId, dim_text};
use spec_lang_lir::manifest::{Named, Note, NoteArg, NoteValue};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::{Extern, LTy, Lir, TypeDef};
use std::collections::{BTreeMap, BTreeSet};

/// A call into a library's adapter: the statement that binds its reply, and the reply as an `R` of the result's type.
pub struct Given {
    pub call: String,
    pub value: String,
}

/// A foreign body in an app: its arguments and its result cross as plain data.
pub fn extern_call(fx: &mut Fx<'_, '_>, x: &Extern, result: &LTy, params: &[String]) -> Given {
    let args: Vec<String> = params.iter().map(|p| format!("rt::data::AsData::to_data(&{p})")).collect();
    let ty = fx.ty(result);
    let other = format!("`{}#{}` gave a value of another type", x.library, x.symbol);
    Given {
        call: format!("let reply = crate::libs::{}::call({:?}, &[{}])?;", ident(&x.library), x.symbol, args.join(", ")),
        value: format!(
            "<{ty} as rt::data::AsData>::from_data(&reply).ok_or_else(|| rt::stop(\"E-TYPE-MISMATCH\", {other:?}))"
        ),
    }
}

const MODULE: &str = "mod.rs";

/// `src/libs/mod.rs`: the runtimes, and under the name of a role one requires the one that fills it.
pub fn libs_file(lir: &Lir, libs: &Runtimes, app: &AppModel) -> String {
    let mut out: Vec<String> = libs.all().map(|l| format!("pub mod {};", ident(&l.library))).collect();
    for l in libs.all().filter(|_| app.waits.is_some()) {
        let library = ident(&l.library);
        let file = l.of_waits(MODULE).filter(|file| file != MODULE);
        out.extend(file.map(|file| {
            format!(
                "\n/// What of `{}` only an app has in which something waits.\n#[path = \"{}/{file}\"]\npub mod {};",
                l.library,
                bare(&library),
                waiting(&library)
            )
        }));
    }
    for by in libs.apart(lir, app) {
        let library = ident(&by.library);
        out.push(format!(
            "\n/// What of `{}` only an app has that asks somebody outside.\n#[path = \"{}/{}\"]\npub mod {};",
            by.library,
            bare(&library),
            by.of_calls(MODULE),
            calling(&library)
        ));
    }
    let mut roles: BTreeMap<&str, &Runtime> = BTreeMap::new();
    for role in libs.all().flat_map(|l| l.all("requires")) {
        roles.extend(libs.provider(role).filter(|p| p.library != role).map(|p| (role, p)));
    }
    for (role, by) in roles {
        let (name, by_module) = (&by.library, ident(&by.library));
        out.push(format!(
            "\n/// The `{role}` the app's runtimes require: `{name}` provides it.\npub use {by_module} as {};",
            ident(role)
        ));
    }
    format!(
        "//! The runtimes of the libraries the app uses, copied from `libs/<name>/real/rust/`.\n\n{}\n",
        out.join("\n")
    )
}

/// The module of what only an app has of a runtime that asks somebody outside: `http_calls`.
fn calling(library: &str) -> String {
    format!("{}_calls", bare(library))
}

/// The module of what only an app has of a runtime in which something waits: `cli_waits`.
fn waiting(library: &str) -> String {
    format!("{}_waits", bare(library))
}

/// The call that runs the app: `program::libs::cli::main(&program::manifest::APP)`.
pub fn run(runner: &Runtime, waits: bool) -> String {
    let library = ident(&runner.library);
    if waits {
        // All of a runtime for apps that stay is in its own module.
        let module = if runner.of_waits(MODULE).is_some_and(|f| f != MODULE) { waiting(&library) } else { library };
        return format!("program::libs::{module}::main(&program::manifest::APP, &program::manifest::WAITS)");
    }
    format!("program::libs::{library}::main(&program::manifest::APP)")
}

// ---- the manifest as Rust ----

/// The static that describes a type.
fn ty_name(app: &AppModel, t: TypeIndex) -> String {
    format!("TY_{}", app.types[t].word.to_uppercase())
}

fn ty_ref(app: &AppModel, t: TypeIndex) -> String {
    format!("&{}", ty_name(app, t))
}

/// `&[a, b]`
fn slice(items: impl IntoIterator<Item = String>) -> String {
    format!("&[{}]", items.into_iter().collect::<Vec<_>>().join(", "))
}

fn fields_text(app: &AppModel, fields: &[FieldShape]) -> String {
    slice(fields.iter().map(|f| format!("({:?}, {})", f.name, ty_ref(app, f.ty))))
}

fn shape_text(app: &AppModel, shape: &Shape) -> String {
    let of = |t: &TypeIndex| ty_ref(app, *t);
    match shape {
        Shape::Unit => "Shape::Unit".into(),
        Shape::Bool => "Shape::Bool".into(),
        Shape::Int => "Shape::Int".into(),
        // One of the texts: `admits` knows which.
        Shape::Text | Shape::Word => "Shape::Text".into(),
        Shape::Time => "Shape::Time(|word| Time::read(word).map(|t| t.to_data()))".into(),
        Shape::Journal => "Shape::Journal(&JOURNAL)".into(),
        Shape::Option(x) => format!("Shape::Option({})", of(x)),
        Shape::List(x) => format!("Shape::List({})", of(x)),
        Shape::Set(x) => format!("Shape::Set({})", of(x)),
        Shape::Map(k, v) => format!("Shape::Map({}, {})", of(k), of(v)),
        Shape::Tuple(xs) => format!("Shape::Tuple({})", slice(xs.iter().map(of))),
        Shape::Record { fields, .. } => format!("Shape::Record({})", fields_text(app, fields)),
        Shape::Sum { variants, .. } => {
            let variants = variants.iter().map(|v| format!("({:?}, {})", v.name, fields_text(app, &v.fields)));
            format!("Shape::Sum({})", slice(variants))
        }
    }
}

fn ty_items(cx: &mut Cx<'_>, app: &AppModel) -> Vec<String> {
    let mut out = Vec::new();
    for (i, t) in app.types.iter().enumerate() {
        let rust = cx.ty(&cx.lty(&t.declared), None);
        let check = if cx.trivial(&t.declared) {
            "|_| true".to_string()
        } else {
            let f = conform_fn(cx, &t.declared);
            if cx.dty_m(&t.declared) {
                format!("|v| Machine::start().and_then(|mut m| crate::conform::{f}(&mut m, v)).unwrap_or(false)")
            } else {
                format!("|v| crate::conform::{f}(v).unwrap_or(false)")
            }
        };
        let range = match t.bounds {
            Some((lo, hi)) => format!("Some(({}, {}))", int_lit(lo).text, int_lit(hi).text),
            None => "None".into(),
        };
        out.push(format!(
            "{}pub static {}: Ty = Ty {{ name: {:?}, wanted: {:?}, shape: {}, range: {range}, admits: |d| rt::data::admits::<{rust}>(d, {check}) }};",
            doc(&format!("`{}`.", t.shown)),
            ty_name(app, i),
            t.shown,
            t.wanted,
            shape_text(app, &t.shape)
        ));
    }
    out
}

/// A value to data and back, each field by its name.
fn as_data(path: &str, to: &str, from: &str) -> String {
    format!(
        "impl AsData for {path} {{ fn to_data(&self) -> Data {{ {to} }}\n\nfn from_data(d: &Data) -> Option<Self> {{ {from} }} }}"
    )
}

/// The fields of a value read from data, each checked against its declared type: nothing after it asks again.
/// `of`: the record that they are of, if it is one.
fn read_fields(cx: &mut Cx<'_>, app: &AppModel, of: Option<TypeId>, fields: &[FieldShape]) -> String {
    let mut out = Vec::new();
    for (at, f) in fields.iter().enumerate() {
        let d = &app.types[f.ty].declared;
        let checked = if cx.trivial(d) || cx.dty_m(d) {
            String::new()
        } else {
            let ty = cx.ty(&cx.lty(d), None);
            format!(".filter(|v: &{ty}| crate::conform::{}(v).unwrap_or(false))", conform_fn(cx, d))
        };
        let word =
            if of.is_some_and(|ty| cx.is_word(ty, at as u32)) { ".and_then(|v| i64::try_from(v).ok())" } else { "" };
        out.push(format!("{}: AsData::from_data(d.field_at({at}, {:?})?){checked}{word}?", ident(&f.name), f.name));
    }
    out.join(", ")
}

/// `AsData` for every record and sum a library can meet.
fn as_data_items(cx: &mut Cx<'_>, app: &AppModel) -> BTreeMap<TypeId, String> {
    let mut out = BTreeMap::new();
    for t in &app.types {
        match &t.shape {
            Shape::Record { ty, fields } => {
                let path = cx.type_path(*ty, None);
                let to = (0..).zip(fields).map(|(i, f)| {
                    let field = format!("self.{}", ident(&f.name));
                    format!("({:?}, {}.to_data())", f.name, if cx.is_word(*ty, i) { of_word(&field) } else { field })
                });
                let to = format!("Data::Record(vec![{}])", to.collect::<Vec<_>>().join(", "));
                let from = format!(
                    "if !matches!(d, Data::Record(_)) {{ return None; }} Some({path} {{ {} }})",
                    read_fields(cx, app, Some(*ty), fields)
                );
                out.insert(*ty, as_data(&path, &to, &from));
            }
            // Nobody makes one: the queue of a program without events.
            Shape::Sum { ty, variants } if variants.is_empty() => {
                let path = cx.type_path(*ty, None);
                let none = "fn from_data(_: &Data) -> Option<Self> { None }";
                out.insert(
                    *ty,
                    format!("impl AsData for {path} {{ fn to_data(&self) -> Data {{ match *self {{}} }}\n\n{none} }}"),
                );
            }
            Shape::Sum { ty, variants } => {
                let path = cx.type_path(*ty, None);
                let (mut to, mut from) = (Vec::new(), Vec::new());
                for (tag, v) in (0..).zip(variants) {
                    let head = format!("{path}::{}", cx.names.variant(*ty, tag));
                    if v.fields.is_empty() {
                        to.push(format!("{head} => Data::Variant({:?}, Vec::new()),", v.name));
                        from.push(format!("{:?} => Some({head}),", v.name));
                        continue;
                    }
                    let names: Vec<String> = v.fields.iter().map(|f| ident(&f.name)).collect();
                    let pairs = v.fields.iter().zip(&names).map(|(f, n)| format!("({:?}, {n}.to_data())", f.name));
                    let pairs = pairs.collect::<Vec<_>>().join(", ");
                    let names = names.join(", ");
                    to.push(format!("{head} {{ {names} }} => Data::Variant({:?}, vec![{pairs}]),", v.name));
                    from.push(format!("{:?} => Some({head} {{ {} }}),", v.name, read_fields(cx, app, None, &v.fields)));
                }
                let to = format!("match self {{ {} }}", to.join(" "));
                let from = format!(
                    "let Data::Variant(name, _) = d else {{ return None }}; match *name {{ {} _ => None }}",
                    from.join(" ")
                );
                out.insert(*ty, as_data(&path, &to, &from));
            }
            Shape::Unit
            | Shape::Bool
            | Shape::Int
            | Shape::Text
            | Shape::Time
            | Shape::Word
            | Shape::Option(_)
            | Shape::List(_)
            | Shape::Set(_)
            | Shape::Map(..)
            | Shape::Tuple(_)
            | Shape::Journal => {}
        }
    }
    out
}

/// What the app stores of a world as data, and a world with it back.
fn world_items(cx: &Cx<'_>, app: &AppModel) -> [String; 2] {
    let fields: Vec<(&str, &str)> = app.states.iter().map(|s| (cx.names.state(s.id), s.key.as_str())).collect();
    let to: Vec<String> = fields.iter().map(|(f, key)| format!("({key:?}, w.{f}.to_data())")).collect();
    let mut from: Vec<String> =
        fields.iter().map(|(f, key)| format!("{f}: AsData::from_data(d.field({key:?})?)?")).collect();
    if fields.len() < seen(cx).len() {
        from.push("..w".into());
    }
    let to = format!("Data::Record(vec![{}])", to.join(", "));
    let from = format!("Some(World {{ {} }})", from.join(", "));
    let given = |list: &[&str], body: &str| params(&list.iter().map(|p| p.to_string()).collect::<Vec<_>>(), body);
    [
        format!(
            "/// What the app stores of a world: each state by its key.\nfn world_data({}) -> Data {{ {to} }}",
            given(&["w: &World"], &to)
        ),
        format!(
            "/// `w` with what the app stores from data, when every state is of its Rust type (claims are checked apart).\nfn data_world({}) -> Option<World> {{ {from} }}",
            given(&["w: World", "d: &Data"], &from)
        ),
    ]
}

fn note_text(n: &Note) -> String {
    let args = slice(n.args.iter().map(arg_text));
    format!("Note {{ library: {:?}, name: {:?}, args: {args} }}", n.library, n.name)
}

fn arg_text(a: &NoteArg) -> String {
    let v = match &a.value {
        NoteValue::Int(i) => format!("NoteValue::Int({})", int_lit(*i).text),
        NoteValue::Text(t) => format!("NoteValue::Text({})", quoted(t)),
        NoteValue::Quantity { value, unit } => format!("NoteValue::Quantity({}, {unit:?})", int_lit(*value).text),
        NoteValue::Variant { name, args } => {
            format!("NoteValue::Variant({name:?}, {})", slice(args.iter().map(arg_text)))
        }
        NoteValue::Bool(_) | NoteValue::Name(_) | NoteValue::List(_) | NoteValue::Expr(_) => UNPRINTED.into(),
    };
    format!("NoteArg {{ param: {:?}, value: {v} }}", a.param)
}

fn hidden_text(hidden: &Hidden) -> String {
    let names = |of: &[String]| slice(of.iter().map(|name| format!("{name:?}")));
    let calls = hidden.calls.iter().map(|(rule, of)| format!("({rule:?}, {})", names(of)));
    format!("Hidden {{ world: {}, calls: {} }}", hidden.world, slice(calls))
}

fn wanted_text(wanted: &Wanted) -> String {
    let words = |of: &[(String, String)]| slice(of.iter().map(|(name, wanted)| format!("({name:?}, {wanted:?})")));
    slice(wanted.iter().map(|(rule, of)| format!("({rule:?}, {})", words(of))))
}

fn params_text(app: &AppModel, ps: &[ParamShape]) -> String {
    slice(
        ps.iter().map(|p| {
            format!("Param {{ name: {:?}, ty: {}, has_default: {} }}", p.name, ty_ref(app, p.ty), p.has_default)
        }),
    )
}

/// The function `name` that calls the declaration from plain data.
fn call_item(cx: &Cx<'_>, app: &AppModel, c: &Callable, name: &str) -> String {
    let mut lines = Vec::new();
    let machine = match c.decl {
        Named::Rule(_) => true,
        Named::Fn(f) => cx.fn_m(f),
        // `AppModel::fns` and `rules` hold no other.
        Named::Type(_) | Named::Const(_) | Named::State(_) | Named::Event(_) | Named::Flow(_) => false,
    };
    let mut call = Vec::from_iter(machine.then(|| "m".to_string()));
    let lent = match c.decl {
        Named::Rule(r) => cx.lent_by(&cx.lir.rule(r).params, &cx.lir.rule(r).body),
        Named::Fn(f) => cx.lent_by(&cx.lir.func(f).params, &cx.lir.func(f).body),
        _ => Vec::new(),
    };
    for (i, p) in c.params.iter().enumerate() {
        let t = cx.ty(&cx.lty(&app.types[p.ty].declared), None);
        let getter = if p.has_default { "arg_or_default" } else { "arg" };
        lines.push(format!("let a{i} = rt::app::{getter}::<{t}>(args, {i}, {:?})?;", p.name));
        call.push(if lent.get(i) == Some(&true) { format!("&a{i}") } else { format!("a{i}") });
    }
    let own = match c.decl {
        Named::Fn(f) => cx.names.func(f).to_string(),
        _ => ident(&c.info.name),
    };
    let path = cx.names.path(None, c.info.module, &own);
    lines.push(format!("Ok({path}({})?.to_data())", call.join(", ")));
    let text = lines.join(" ");
    let list = ["m: &mut Machine", "args: &[Option<&Data>]"].map(str::to_string);
    format!("fn {name}({}) -> R<Data> {{ {text} }}", params(&list, &text))
}

/// Whether a library can be given a value of the type: a base type, a collection, or a type of the model.
fn has_data(t: &LTy, known: &BTreeMap<TypeId, String>) -> bool {
    match t {
        LTy::Unit | LTy::Bool | LTy::Int | LTy::Text | LTy::Time | LTy::Date | LTy::Url => true,
        LTy::Id(_) | LTy::Word(_) | LTy::Token | LTy::Decimal { .. } => true,
        LTy::Named(id) => known.contains_key(id),
        LTy::Option(x) | LTy::List(x) | LTy::Set(x) => has_data(x, known),
        LTy::Map(k, v) => has_data(k, known) && has_data(v, known),
        LTy::Tuple(xs) => xs.iter().all(|x| has_data(x, known)),
        _ => false,
    }
}

/// The handlers' operations that take nothing and are read as values: `out.text`.
fn reads(cx: &Cx<'_>, known: &BTreeMap<TypeId, String>) -> Vec<String> {
    let mut out = Vec::new();
    for (h, handler) in (0..).zip(&cx.lir.handlers) {
        for (i, op) in (0..).zip(&handler.ops) {
            if op.params.is_none() && has_data(&op.result, known) {
                let f = cx.names.op(HandlerId(h), i);
                out.push(format!(
                    "Read {{ library: {:?}, handler: {:?}, op: {:?}, read: |m| Ok(crate::machine::{f}(m)?.to_data()) }}",
                    handler.library, handler.name, op.name
                ));
            }
        }
    }
    out
}

/// `&[State { .. }]`
fn states_text(app: &AppModel, states: &[StateShape]) -> String {
    let one = |s: &StateShape| {
        format!("State {{ key: {:?}, qualified: {:?}, ty: {} }}", s.key, s.qualified, ty_ref(app, s.ty))
    };
    slice(states.iter().map(one))
}

/// What waits, and what the store keeps of it: the table, and what it calls.
fn waits_items(cx: &mut Cx<'_>, app: &AppModel, w: &Waits) -> Vec<String> {
    let mut items = if app.types.iter().any(|t| matches!(t.shape, Shape::Journal)) {
        journal_items(cx, app, &w.journal)
    } else {
        Vec::new()
    };
    let cx = &*cx;
    let states: Vec<(&str, &str)> = w.states.iter().map(|s| (cx.names.state(s.id), s.key.as_str())).collect();
    let to: Vec<String> = states.iter().map(|(f, key)| format!("({key:?}, m.kernel.{f}.to_data())")).collect();
    let mut from: Vec<String> =
        states.iter().map(|(f, key)| format!("{f}: AsData::from_data(d.field({key:?})?)?")).collect();
    let index = cx.lir.kernel.as_ref().and_then(|k| k.index.as_ref());
    from.extend(index.iter().flat_map(|i| &i.states).map(|s| {
        let empty = empty_of(&cx.lir.state(*s).ty).unwrap_or_else(|| UNPRINTED.into());
        format!("{}: {empty}", cx.names.state(*s))
    }));
    // What follows from the queue and the runs is in no store.
    let again = index.map_or("Some(())".into(), |i| format!("{}.ok()", crate::kernel::call_rule(cx, i.again, &[])));
    let key_of = |id| w.states.iter().find(|s| s.id == id).map_or("", |s| s.key.as_str());
    let tasks = w.tasks.iter().map(|t| {
        let task = &cx.lir.rule(t.task).info.qualified;
        format!("rt::live::Task {{ qualified: {task:?}, body: {:?}, runs: {:?} }}", t.body, key_of(t.runs))
    });
    // An app that stays though nothing waits in it has no states of the kernel, and then nobody moves them.
    let live = match (w.states.is_empty(), w.asks.is_empty()) {
        (true, _) => "None",
        (false, true) => "Some(rt::live::Live::of())",
        (false, false) => "Some(rt::live::Live::asking())",
    };
    let asks = w.asks.iter().map(|a| {
        let library = ident(&cx.lir.handler(a.handler).library);
        format!(
            "rt::live::Ask {{ name: {:?}, params: {}, result: {}, make: crate::libs::{}::call }}",
            a.name,
            params_text(app, &a.params),
            ty_ref(app, a.result),
            if a.apart { calling(&library) } else { library }
        )
    });
    let outside = if w.asks.is_empty() { "None" } else { "Some(rt::live::Outside::of())" };
    let kernel = if w.states.is_empty() {
        "kernel_data: |_| Data::Record(Vec::new()), data_kernel: |_, _| Some(())"
    } else {
        "kernel_data, data_kernel"
    };
    let as_data = [
        format!(
            "/// What the store keeps for what waits: each state of the module `kernel` by its name.\nfn kernel_data(m: &Machine) -> Data {{ Data::Record(vec![{}]) }}",
            to.join(", ")
        ),
        format!(
            "/// `m` with those states from data, when every one is of its Rust type (claims are checked apart).\nfn data_kernel(m: &mut Machine, d: &Data) -> Option<()> {{ m.kernel = crate::machine::Kernel {{ {} }}; {again} }}",
            from.join(", ")
        ),
    ];
    items.extend(as_data.into_iter().filter(|_| !w.states.is_empty()));
    items.push(format!(
        "/// What waits and what falls due, and what the store keeps of it.\npub static WAITS: rt::live::Waits<Machine> = rt::live::Waits {{ live: {live}, falls: {}, tasks: {}, states: {}, {kernel}, kept: {}, asks: {}, calls: {outside} }};",
            w.falls,
            slice(tasks),
            states_text(app, &w.states),
            slice(crate::pretend::kept(cx)),
            slice(asks)
    ));
    items
}

/// What the entries of a journal are read by, and an entry as data and back.
fn journal_items(cx: &mut Cx<'_>, app: &AppModel, journal: &Journal) -> Vec<String> {
    let Some(entry) = cx.lir.kernel.as_ref().map(|k| k.entry) else { return Vec::new() };
    let path = cx.type_path(entry, None);
    let variant = |tag: usize| format!("{path}::{}", cx.names.variant(entry, u32::try_from(tag).unwrap_or(0)));
    let last = last_variant(cx, entry);
    let since = variant(last);
    let (mut to, mut from, mut sites) = (Vec::new(), Vec::new(), Vec::new());
    let every = journal.sites.iter().enumerate().filter_map(|(i, s)| Some((i, s.as_ref()?)));
    for (tag, site) in every {
        let (head, name) = (variant(tag), &site.name);
        to.push(format!("{head} {{ gave }} => rt::task::gave_data({name:?}, gave, failure_data),"));
        from.push(format!(
            "({name:?}, _) => rt::task::data_gave(kind, value, data_failure).map(|gave| {head} {{ gave }}),"
        ));
        sites.push(format!("({name:?}, {})", ty_ref(app, site.gives)));
    }
    // One that no run in the store has: its attempt ends in the turn it began in.
    let rest = if to.len() < last { " _ => Data::Opaque," } else { "" };
    let to = format!(
        "match self {{ {} {since} {{ at }} => Data::Variant(\"\", vec![(\"began\", at.to_data())]),{rest} }}",
        to.join(" ")
    );
    let from = format!(
        "let Data::Variant(site, of) = d else {{ return None }}; let [(kind, value)] = of.as_slice() else {{ return None }}; match (*site, *kind) {{ (\"\", \"began\") => AsData::from_data(value).map(|at| {since} {{ at }}), {} _ => None }}",
        from.join(" ")
    );
    let mut out = vec![as_data(&path, &to, &from)];
    if !sites.is_empty() {
        out.extend(failure_items(cx, app, &journal.errors));
    }
    let errors = journal.errors.iter().map(|e| {
        let ErrorShape { name, is_named, fields } = e;
        format!("rt::data::ErrorData {{ name: {name:?}, is_named: {is_named}, fields: {} }}", fields_text(app, fields))
    });
    out.push(format!(
        "/// The steps that a store can have, each by its place in the program.\nstatic JOURNAL: rt::data::Journal = rt::data::Journal {{ sites: {}, errors: {} }};",
        slice(sites),
        slice(errors)
    ));
    out
}

/// The variant of an entry that says when a block began.
fn last_variant(cx: &Cx<'_>, entry: TypeId) -> usize {
    if let TypeDef::Sum { variants } = &cx.lir.ty(entry).def { variants.len().saturating_sub(1) } else { 0 }
}

/// A failure as data, and back: its name, and the values of an error that has some.
fn failure_items(cx: &Cx<'_>, app: &AppModel, errors: &[ErrorShape]) -> [String; 2] {
    let (mut to, mut from) = (Vec::new(), Vec::new());
    for ErrorShape { name, fields, .. } in errors {
        let ty = |f: &FieldShape| cx.ty(&cx.lty(&app.types[f.ty].declared), None);
        let one = |(i, f): (usize, &FieldShape)| {
            format!("({:?}, f.datum::<{}>({i}).map_or(Data::Opaque, AsData::to_data))", f.name, ty(f))
        };
        let data: Vec<String> = fields.iter().enumerate().map(one).collect();
        to.push(format!("{name:?} => Data::Variant({name:?}, vec![{}]),", data.join(", ")));
        let one = |f: &FieldShape| format!("rt::datum(<{} as AsData>::from_data(d.field({:?})?)?)", ty(f), f.name);
        let data: Vec<String> = fields.iter().map(one).collect();
        from.push(format!("{name:?} => Failure::with({name:?}, vec![{}]),", data.join(", ")));
    }
    // Without an error that has values there is nothing to tell apart.
    let of = |name: &str, arms: &[String], alone: &str, rest: &str| match arms {
        [] => alone.to_string(),
        _ => format!("match {name} {{ {} name => {rest} }}", arms.join(" ")),
    };
    [
        format!(
            "/// What a step failed with, as data.\nfn failure_data(f: &Failure) -> Data {{ {} }}",
            of("f.name", &to, "Data::Variant(f.name, Vec::new())", "Data::Variant(name, Vec::new())")
        ),
        format!(
            "/// The same back.\nfn data_failure(d: &Data) -> Option<Failure> {{ let Data::Variant(name, _) = d else {{ return None }}; Some({}) }}",
            of("*name", &from, "Failure::new(name, Vec::new())", "Failure::new(name, Vec::new())")
        ),
    ]
}

/// The function that gives the sentence of a failure. A program that stops while it makes one has none to say.
fn sentence_item(cx: &Cx<'_>, app: &AppModel) -> String {
    let arm = |(name, s): (&String, &Sentence)| {
        let f = cx.lir.func(s.told);
        let lent = cx.lent_by(&f.params, &f.body);
        let datum = |(i, ty): (usize, &LTy)| {
            let value = format!("f.datum::<{}>({i})?", cx.ty(ty, None));
            match f.params.get(i).is_some_and(|p| p.default.is_some()) {
                true => format!("Some({value}.clone())"),
                false if lent.get(i) == Some(&true) => value,
                false => format!("{value}.clone()"),
            }
        };
        let data = s.data.iter().enumerate().map(datum).collect::<Vec<_>>().join(", ");
        format!("{name:?} => {}({data}),", cx.names.path(None, f.info.module, cx.names.func(s.told)))
    };
    let arms: String = app.sentences.iter().map(arm).collect();
    format!(
        "/// What the program has for whoever is refused so.\nfn sentence(f: &Failure) -> Option<String> {{ let said = match f.name {{ {arms} _ => return None }}; said.ok().filter(|said| !said.is_empty()) }}"
    )
}

/// What somebody outside can be told of the app.
fn answers_item(cx: &Cx<'_>, app: &AppModel, answers: &Answers) -> String {
    let texts = |all: &mut dyn Iterator<Item = &String>| slice(all.map(|t| format!("{t:?}")));
    let error = |e: &ErrorAnswer| {
        let datum = |(i, f): (usize, &FieldShape)| {
            let ty = cx.ty(&cx.lty(&app.types[f.ty].declared), None);
            format!("f.datum::<{ty}>({i})?.to_data()")
        };
        let data = e.data.iter().enumerate().map(datum).collect::<Vec<_>>().join(", ");
        let failure = if data.is_empty() { "_" } else { "f" };
        format!(
            "ErrorInfo {{ name: {:?}, status: {:?}, fields: {}, schema: {:?}, says: {}, data: |{failure}| Some(vec![{data}]) }}",
            e.name,
            e.status,
            fields_text(app, &e.data),
            e.schema,
            e.says
        )
    };
    let call = |(name, c): (&String, &Asked)| {
        let (fails, params) = (texts(&mut c.fails.iter()), texts(&mut c.params.iter()));
        format!("Asked {{ qualified: {name:?}, fails: {fails}, params: {params}, result: {:?} }}", c.result)
    };
    format!(
        "/// What somebody outside can be told of the app.\npub static ANSWERS: Answers = Answers {{ errors: {}, calls: {}, schemas: {:?} }};",
        slice(answers.errors.iter().map(error)),
        slice(answers.calls.iter().map(call)),
        answers.schemas
    )
}

/// An amount in the one currency of its type, written as in a literal: `19.99USD`.
fn money_items(cx: &Cx<'_>, app: &AppModel) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let one = |t: &TypeShape| {
        let LTy::Qty(of, unit) = cx.lty(&t.declared) else { return None };
        let LTy::Decimal { scale } = *of else { return None };
        let (path, code) = (cx.ty(&cx.lty(&t.declared), None), dim_text(&unit));
        let to = format!("Data::Text(format!(\"{{}}{code}\", rt::decimal::text(self.0, {scale})))");
        let from = format!(
            "if let Data::Text(t) = d {{ rt::decimal::read(t.strip_suffix({code:?})?, {scale}).map(Self) }} else {{ None }}"
        );
        seen.insert(path.clone()).then(|| as_data(&path, &to, &from))
    };
    app.types.iter().filter_map(one).collect()
}

/// `src/manifest.rs`.
pub fn manifest_file(cx: &mut Cx<'_>, app: &AppModel, libs: &Runtimes) -> String {
    let mut items = Vec::new();
    let mut calls = |cx: &Cx<'_>, list: &[Callable], prefix: &str| -> Vec<String> {
        let names =
            list.iter().enumerate().map(|(i, c)| format!("{prefix}_{}_{i}", bare(&ident(&snake(&c.info.name)))));
        let names: Vec<String> = names.collect();
        items.extend(list.iter().zip(&names).map(|(c, name)| call_item(cx, app, c, name)));
        names
    };
    let (rule_calls, fn_calls) = (calls(cx, &app.rules, "call"), calls(cx, &app.fns, "fn"));
    let rules = app.rules.iter().zip(rule_calls).map(|(r, call)| {
        format!(
            "Rule {{ name: {:?}, qualified: {:?}, why: {:?}, params: {}, result: {}, triggers: {}, uses: {}, writes: {}, call: {call} }}",
            r.info.name,
            r.info.qualified,
            r.info.why,
            params_text(app, &r.params),
            ty_ref(app, r.result),
            slice(r.triggers.iter().map(note_text)),
            slice(r.uses.iter().map(|u| format!("{u:?}"))),
            !r.writes.is_empty()
        )
    });
    let fns = app.fns.iter().zip(fn_calls).map(|(f, call)| {
        format!(
            "Func {{ name: {:?}, qualified: {:?}, why: {:?}, params: {}, result: {}, triggers: {}, call: {call} }}",
            f.info.name,
            f.info.qualified,
            f.info.why,
            params_text(app, &f.params),
            ty_ref(app, f.result),
            slice(f.triggers.iter().map(note_text))
        )
    });
    let externs = app.externs.iter().map(|x| {
        let (library, symbol) = (&x.body.library, &x.body.symbol);
        format!("Extern {{ library: {library:?}, symbol: {symbol:?}, params: {} }}", params_text(app, &x.params))
    });
    let app_params = app.params.iter().map(|p| {
        let decls = p.decls.iter().map(|d| match d {
            CallableIndex::Rule(i) => format!("Decl::Rule({i})"),
            CallableIndex::Fn(i) => format!("Decl::Fn({i})"),
        });
        format!("AppParam {{ name: {:?}, decls: {} }}", p.name, slice(decls))
    });
    let as_data = as_data_items(cx, app);
    let written = |t: &Option<String>| t.as_ref().map_or("None".into(), |t| format!("Some({t:?})"));
    let table = format!(
        "/// The app `{}`: what its libraries' runtimes read.\npub static APP: App<Machine> = App {{ name: {:?}, executable: {:?}, variables: {:?}, qualified: {:?}, module: {:?}, target: {}, shape: {}, notes: {}, params: {}, rules: {}, fns: {}, externs: {}, states: {}, hidden: {}, wanted: {}, reads: {}, sentence: {}, answers: {}, world_data, data_world }};",
        app.qualified,
        app.name,
        libs.executable,
        libs.variables(),
        app.qualified,
        app.module,
        written(&app.target),
        written(&app.shape),
        slice(app.notes.iter().map(note_text)),
        slice(app_params),
        slice(rules),
        slice(fns),
        slice(externs),
        states_text(app, &app.states),
        hidden_text(&app.hidden),
        wanted_text(&app.wanted),
        slice(reads(cx, &as_data)),
        if app.sentences.is_empty() { "|_| None" } else { "sentence" },
        if app.answers.is_some() { "Some(&ANSWERS)" } else { "None" }
    );
    items.extend(as_data.into_values());
    items.extend(money_items(cx, app));
    items.extend(world_items(cx, app));
    items.push(table);
    if !app.sentences.is_empty() {
        items.push(sentence_item(cx, app));
    }
    if let Some(w) = &app.waits {
        items.extend(waits_items(cx, app, w));
    }
    if let Some(answers) = &app.answers {
        items.push(answers_item(cx, app, answers));
    }
    items.extend(ty_items(cx, app));
    items.join("\n\n")
}
