//! One app as a project: the program's code, its types as `rt::Data`, the manifest its libraries' runtimes read, and
//! those runtimes, each as its `runtime.conf` says.

use crate::decls::{ModuleDecls, Unit, banner, includes, origin};
use crate::emit::{Fx, Gen, Ret, no_span};
use crate::family::{Family, closed};
use crate::names::{comment, ident, path, string_literal};
use crate::project::{self, file, script};
use crate::reach::Reach;
use spec_lang_diag::Diag;
use spec_lang_emit::library::{Runtime, Runtimes};
use spec_lang_emit::model::{
    Answers, AppModel, Ask, Asked, Callable, ErrorAnswer, ErrorShape, FieldShape, Hidden, Journal, ParamShape,
    Sentence, Shape, Site, StateShape, TypeIndex, TypeShape, Waits, shown,
};
use spec_lang_emit::names::snake;
use spec_lang_emit::project::Project;
use spec_lang_emit::{Wanted, gate};
use spec_lang_ir::{TypeId, dim_text};
use spec_lang_lir::manifest::{Named, Note, NoteArg, NoteValue};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::print::text::note as written;
use spec_lang_lir::{DTy, Info, Keeps, LTy, Lir, Manifest, OutFile, Param, TypeDef};
use std::collections::BTreeSet;
use std::fmt::Write;

/// `include/program/data.hpp` and its source: every record and sum a library can meet as `rt::Data` and back.
fn data(g: &Gen<'_>, model: &AppModel) -> Vec<Unit> {
    let lir = g.lir;
    let of = |t: &TypeShape| match t.shape {
        Shape::Record { ty, .. } | Shape::Sum { ty, .. } => Some(ty),
        _ => None,
    };
    let mut met: BTreeSet<TypeId> = model.types.iter().filter_map(of).collect();
    let journal = model.waits.as_ref().map(|w| &w.journal).filter(|_| keeps_journal(model));
    let entry = lir.kernel.as_ref().map(|k| k.entry).filter(|_| journal.is_some());
    met.extend(entry);
    let about = banner("the program's types")
        + "// The records and sums of the app's rules, states and foreign declarations as rt::Data and back: how a library's\n// runtime reads and makes the program's values.\n";
    let mut h = String::from("#include \"rt/data.hpp\"\n#include \"rt/prelude.hpp\"\n");
    h.push_str(&of_runtime(g, model));
    let mut c = banner("the program's types");
    c.push_str("#include \"program/data.hpp\"\n\n");
    if let Some(journal) = journal {
        h.push_str("#include \"rt/journal.hpp\"\n");
        c.push_str(&failures(g, model, journal));
    }
    for m in &lir.modules {
        let decls = ModuleDecls::of(g, m.id);
        let types: Vec<TypeId> = decls.types.iter().copied().filter(|t| met.contains(t)).collect();
        if types.is_empty() {
            continue;
        }
        let _ = writeln!(h, "#include \"{}.hpp\"", path(&m.name));
        let ns = g.module_ns(m.id);
        let mut decl = format!("\nnamespace {ns} {{\n");
        let _ = writeln!(c, "namespace {ns} {{\n");
        for t in types {
            let d = lir.ty(t);
            let name = &g.names.types[t.index()];
            let by = if g.is_enum(t) { name.clone() } else { format!("const {name}&") };
            if entry == Some(t) {
                let _ = writeln!(
                    decl,
                    "rt::Data to_data(const {name}& value);\n{name} entry_of(const rt::Data& data, std::type_identity<{name}>);"
                );
                let _ = writeln!(
                    c,
                    "rt::Data to_data(const {name}& value) {{\nreturn rt::journal::written(value, failure_data);\n}}\n\n{name} entry_of(const rt::Data& data, std::type_identity<{name}>) {{\nreturn rt::journal::read<{name}>(data, data_failure);\n}}\n"
                );
                continue;
            }
            let _ =
                writeln!(decl, "rt::Data to_data({by} value);\nvoid from_data(const rt::Data& data, {name}& value);");
            let of = |tag: usize| g.names.fields[t.index()].get(tag).map_or(&[][..], Vec::as_slice);
            let fields_to = |tag: usize, from: &str| {
                of(tag).iter().map(|f| format!("to_data({from}{f})")).collect::<Vec<_>>().join(", ")
            };
            let fields_from = |tag: usize, to: &str| {
                let read = |(i, f)| format!("from_data(data.values().at({i}), {to}{f});\n");
                of(tag).iter().enumerate().map(read).collect::<String>()
            };
            match &d.def {
                TypeDef::Record { .. } => {
                    // What a task without a parameter was given is a record without a field.
                    let unused = if of(0).is_empty() { "[[maybe_unused]] " } else { "" };
                    let _ = writeln!(
                        c,
                        "rt::Data to_data({unused}const {name}& value) {{\nusing rt::to_data;\nreturn rt::Data::fields(0, {{{}}});\n}}\n",
                        fields_to(0, "value.")
                    );
                    let _ = writeln!(
                        c,
                        "void from_data({unused}const rt::Data& data, {unused}{name}& value) {{\nusing rt::from_data;\n{}}}\n",
                        fields_from(0, "value.")
                    );
                }
                TypeDef::Sum { .. } if g.is_enum(t) => {
                    let _ = writeln!(
                        c,
                        "rt::Data to_data({name} value) {{\nreturn rt::Data::fields(static_cast<std::size_t>(value), {{}});\n}}\n"
                    );
                    let _ = writeln!(
                        c,
                        "void from_data(const rt::Data& data, {name}& value) {{\nvalue = static_cast<{name}>(data.variant());\n}}\n"
                    );
                }
                TypeDef::Sum { variants } => {
                    let _ = writeln!(c, "rt::Data to_data(const {name}& value) {{\nusing rt::to_data;");
                    for ((i, v), vn) in variants.iter().enumerate().zip(&g.names.variants[t.index()]) {
                        let unused = if v.fields.is_empty() { "[[maybe_unused]] " } else { "" };
                        let _ = writeln!(
                            c,
                            "if ({unused}const auto* v = std::get_if<{name}::{vn}>(&value.alt)) {{\nreturn rt::Data::fields({i}, {{{}}});\n}}",
                            fields_to(i, "v->")
                        );
                    }
                    c.push_str("rt::stop(\"E-RUNTIME\", \"a sum without a variant\");\n}\n\n");
                    let _ = writeln!(
                        c,
                        "void from_data(const rt::Data& data, {name}& value) {{\nusing rt::from_data;\nswitch (data.variant()) {{"
                    );
                    for (i, vn) in g.names.variants[t.index()].iter().enumerate() {
                        let label = if i + 1 == variants.len() { "default".to_string() } else { format!("case {i}") };
                        let _ = writeln!(
                            c,
                            "{label}: {{\n{name}::{vn} v;\n{}value.alt = std::move(v);\nbreak;\n}}",
                            fields_from(i, "v.")
                        );
                    }
                    c.push_str("}\n}\n\n");
                }
                _ => {}
            }
        }
        let _ = writeln!(h, "{decl}}}  // namespace {ns}");
        let _ = writeln!(c, "}}  // namespace {ns}\n");
    }
    vec![Unit::header("program/data.hpp", &about, &h), Unit { path: "src/program/data.cpp".into(), text: c }]
}

/// A type of the runtime that a library meets as another, as `rt::Data` and back: its C++ type and header, what the data
/// is made of, and what reads the word that it is.
struct Worded {
    ty: String,
    headers: &'static [&'static str],
    data: String,
    back: String,
    /// `std::optional` of the value of `text`. None: every data of the kind is one.
    read: Option<String>,
}

/// The statements that read a word which no value of the type may be.
fn read_or(read: &str, value: &str, wanted: &str) -> String {
    format!("const auto read = {read};\nif (!read) mismatch(\"{wanted}\");\nvalue = {value};")
}

fn worded(g: &Gen<'_>, d: &DTy) -> Option<Worded> {
    let d = base(g.lir, d);
    let ty = g.dty(d);
    let (headers, data, back, read): (&'static [_], _, _, _) = match d {
        DTy::Time => {
            (&["time"], "value.n".into(), "value = Time{data.integer()};".into(), Some("read_time(text)".to_string()))
        }
        DTy::Date => (
            &["date"],
            "written(value)".into(),
            read_or("read_date(data.text())", "*read", "a Date"),
            Some("read_date(text)".into()),
        ),
        DTy::Url => (&["url"], "value.text".into(), "value = Url{data.text()};".into(), Some("read_url(text)".into())),
        DTy::Id(_) => (&["id"], "value.n".into(), "value = Id{data.integer()};".into(), None),
        DTy::Token => (&["token"], "value.text".into(), "value = Token{data.text()};".into(), None),
        DTy::Word(_) => (&["word"], "Int{value}".into(), "value = to_word<W>(data.integer());".into(), None),
        DTy::Decimal { scale } => {
            let read = |text: &str| format!("read_decimal<{scale}>({text})");
            let back = read_or(&read("data.text()"), "*read", "a Decimal");
            (&["decimal"], "show(value)".into(), back, Some(read("text")))
        }
        // Money: no other quantity is plain data.
        DTy::Qty(of, unit) => {
            let DTy::Decimal { scale } = &**of else { return None };
            let unit = string_literal(&dim_text(unit));
            let read = |text: &str| format!("read_amount<{scale}>({text}, {unit})");
            let back = read_or(&read("data.text()"), &format!("{ty}{{*read}}"), "money");
            (&["decimal", "quantity"], "show(value)".into(), back, Some(read("text")))
        }
        _ => return None,
    };
    Some(Worded { ty, headers, data, back, read })
}

fn of_runtime(g: &Gen<'_>, model: &AppModel) -> String {
    let (mut included, mut bodies) = (BTreeSet::new(), BTreeSet::new());
    for t in &model.types {
        let Some(Worded { ty, headers, data, back, .. }) = worded(g, &t.declared) else { continue };
        included.extend(headers.iter().map(|header| format!("#include \"rt/{header}.hpp\"\n")));
        // rt/data.hpp has declared the two for every word.
        let is_word = matches!(base(g.lir, &t.declared), DTy::Word(_));
        let (head, by, ty) =
            if is_word { ("template <Word W>", "W", "W") } else { ("inline", &*format!("const {ty}&"), &*ty) };
        bodies.insert(format!(
            "{head} Data to_data({by} value) {{\nreturn Data{{{data}}};\n}}\n{head} void from_data(const Data& data, {ty}& value) {{\n{back}\n}}\n"
        ));
    }
    let (headers, bodies): (String, String) = (included.into_iter().collect(), bodies.into_iter().collect());
    if bodies.is_empty() { headers } else { format!("{headers}\nnamespace rt {{\n{bodies}}}  // namespace rt\n\n") }
}

/// Whether the store has the journal of a run.
fn keeps_journal(model: &AppModel) -> bool {
    model.types.iter().any(|t| matches!(t.shape, Shape::Journal))
}

/// A failure as data and back: its name, and the values of an error that has some.
fn failures(g: &Gen<'_>, model: &AppModel, journal: &Journal) -> String {
    let (mut to, mut from) = (String::new(), String::new());
    for ErrorShape { name, fields, .. } in &journal.errors {
        let ty = |f: &FieldShape| g.dty(&model.types[f.ty].declared);
        let each = |one: &dyn Fn((usize, &FieldShape)) -> String| {
            fields.iter().enumerate().map(one).collect::<Vec<_>>().join(", ")
        };
        let (known, told, read) = (
            string_literal(name),
            each(&|(i, f)| format!("to_data(failure.data.at({i}).as<{}>())", ty(f))),
            each(&|(i, f)| format!("rt::Dyn{{rt::from<{}>(of.at({i}))}}", ty(f))),
        );
        let _ = writeln!(to, "if (failure.name == {known}) return rt::Data::items({{rt::Text{{{known}}}, {told}}});");
        let _ = writeln!(
            from,
            "if (name == {known}) {{\nconst std::vector<rt::Data> of(data.items().begin() + 1, data.items().end());\nreturn rt::Failure{{{known}, {{{read}}}}};\n}}"
        );
    }
    format!(
        "namespace {{\n\nrt::Data failure_data(const rt::Failure& failure) {{\nusing rt::to_data;\n{to}return rt::Data::items({{rt::Text{{failure.name}}}});\n}}\n\nrt::Failure data_failure(const rt::Data& data) {{\nconst rt::Text& name = data.items().at(0).text();\n{from}return rt::Failure{{name}};\n}}\n\n}}  // namespace\n\n"
    )
}

fn type_ref(model: &AppModel, t: TypeIndex) -> String {
    format!("type_{}", model.types[t].word)
}

/// A name beyond ASCII in lower case, as a literal: the runtime of an app lowers ASCII alone, for the table of all letters
/// is in no app but one whose program lowers text.
fn low(name: &str) -> Option<String> {
    (!name.is_ascii()).then(|| string_literal(&name.to_lowercase()))
}

/// The descriptions of the types the manifest names.
fn types(g: &Gen<'_>, model: &AppModel) -> String {
    let refs = |ts: &[TypeIndex]| ts.iter().map(|t| format!("&{}", type_ref(model, *t))).collect::<Vec<_>>().join(", ");
    let fields = |fs: &[FieldShape]| {
        let one = |f: &FieldShape| format!("{{{}, &{}}}", string_literal(&f.name), type_ref(model, f.ty));
        fs.iter().map(one).collect::<Vec<_>>().join(", ")
    };
    let mut out = String::from("// The declared types the app's rules and states name.\n");
    let mut bodies = String::new();
    if let Some(of) = model.waits.as_ref().map(|w| &w.journal).filter(|_| keeps_journal(model)) {
        let site = |s: &Option<Site>| match s {
            Some(s) => format!("{{{}, &{}}}", string_literal(&s.name), type_ref(model, s.gives)),
            None => "{}".into(),
        };
        let sites: Vec<String> = of.sites.iter().map(site).collect();
        let error =
            |e: &ErrorShape| format!("{{{}, {}, {{{}}}}}", string_literal(&e.name), e.is_named, fields(&e.fields));
        let errors: Vec<String> = of.errors.iter().map(error).collect();
        let _ = writeln!(out, "const rt::meta::Journal& journal();  // what the steps of a run gave");
        let _ = writeln!(
            bodies,
            "const rt::meta::Journal& journal() {{\nstatic const rt::meta::Journal journal{{.sites = {{{}}}, .errors = {{{}}}}};\nreturn journal;\n}}\n",
            sites.join(", "),
            errors.join(", ")
        );
    }
    for (i, t) in model.types.iter().enumerate() {
        let (kind, parts) = match &t.shape {
            Shape::Unit => ("Unit", None),
            Shape::Bool => ("Bool", None),
            Shape::Int => ("Int", None),
            Shape::Text => ("Text", None),
            Shape::Time => ("Time", None),
            Shape::Word => ("Text", None),
            Shape::Journal => ("Journal", Some(".journal = &journal".into())),
            Shape::Option(x) => ("Option", Some(format!(".args = {{{}}}", refs(&[*x])))),
            Shape::List(x) => ("List", Some(format!(".args = {{{}}}", refs(&[*x])))),
            Shape::Set(x) => ("Set", Some(format!(".args = {{{}}}", refs(&[*x])))),
            Shape::Map(k, v) => ("Map", Some(format!(".args = {{{}}}", refs(&[*k, *v])))),
            Shape::Tuple(xs) => ("Tuple", Some(format!(".args = {{{}}}", refs(xs)))),
            Shape::Record { fields: fs, .. } => ("Record", Some(format!(".fields = {{{}}}", fields(fs)))),
            Shape::Sum { variants, .. } => {
                let one = |v: &spec_lang_emit::model::VariantShape| {
                    let low = low(&v.name).map_or_else(String::new, |low| format!(", {low}"));
                    format!("{{{}, {{{}}}{low}}}", string_literal(&v.name), fields(&v.fields))
                };
                let all: Vec<String> = variants.iter().map(one).collect();
                ("Sum", Some(format!(".variants = {{{}}}", all.join(", "))))
            }
        };
        let mut all = vec![format!(".kind = rt::meta::Kind::{kind}")];
        let word = worded(g, &t.declared);
        let name = name_of(g, &t.declared);
        all.extend(name.iter().map(|n| format!(".name = {}", string_literal(n))));
        all.extend(name.and_then(|n| low(&n)).map(|low| format!(".low = {low}")));
        all.push(format!(".wanted = {}", string_literal(&t.wanted)));
        all.extend(parts);
        all.extend(word.and_then(|w| Some((w.ty, w.read?))).map(|(ty, read)| {
            format!(".read = [](std::string_view text) -> std::optional<rt::Data> {{\nconst auto value = rt::{read};\nreturn value ? std::optional{{rt::to_data({ty}{{*value}})}} : std::nullopt;\n}}")
        }));
        // A number that is none of a machine word has no value to ask the claim about.
        let fits = if let DTy::Word(w) = *base(g.lir, &t.declared) {
            let (lo, hi) = (crate::emit::int_literal(w.min()).s, crate::emit::int_literal(w.max()).s);
            Some(format!("data.integer() >= {lo} && data.integer() <= {hi}"))
        } else {
            None
        };
        let claim = g.conform(&t.declared, "value", no_span());
        let claim = claim.map(|c| format!("const auto value = rt::from<{}>(data);\nreturn {c};\n", g.dty(&t.declared)));
        let conforms = match (fits, claim) {
            (Some(fits), Some(claim)) => Some(format!("if (!({fits})) return false;\n{claim}")),
            (Some(fits), None) => Some(format!("return {fits};\n")),
            (None, claim) => claim,
        };
        all.extend(conforms.map(|body| format!(".conforms = [](const rt::Data& data) {{\n{body}}}")));
        let name = type_ref(model, i);
        let _ = writeln!(out, "const rt::meta::Type& {name}();  // {}", g.dty(&t.declared));
        let _ = writeln!(
            bodies,
            "const rt::meta::Type& {name}() {{\nstatic const rt::meta::Type type{{{}}};\nreturn type;\n}}\n",
            all.join(", ")
        );
    }
    out + "\n" + &bodies
}

/// The type under its names, sizes and claims.
fn base<'a>(lir: &'a Lir, d: &'a DTy) -> &'a DTy {
    match d {
        DTy::Where(of, _) | DTy::Len { of, .. } => base(lir, of),
        DTy::Named(t) => match &lir.ty(*t).def {
            TypeDef::Alias { of } => base(lir, of),
            _ => d,
        },
        _ => d,
    }
}

/// The name a message uses: the outermost declared one, or what is written of a type that is one word. The kind of any
/// other says it.
fn name_of(g: &Gen<'_>, d: &DTy) -> Option<String> {
    match d {
        DTy::Named(t) => Some(g.lir.ty(*t).info.name.clone()),
        DTy::Where(base, _) => name_of(g, base),
        DTy::Len { .. } => Some(shown(g.lir, d)),
        _ => worded(g, d).map(|_| shown(g.lir, d)),
    }
}

fn note_value(v: &NoteValue) -> String {
    match v {
        NoteValue::Int(n) => format!("NoteValue::of_int({})", crate::emit::int_literal(*n).s),
        NoteValue::Text(t) => format!("NoteValue::of_text({})", string_literal(t)),
        NoteValue::Quantity { value, unit } => {
            format!("NoteValue::of_quantity({}, {})", crate::emit::int_literal(*value).s, string_literal(unit))
        }
        NoteValue::Variant { name, args } => {
            format!("NoteValue::of_variant({}, {{{}}})", string_literal(name), note_args(args))
        }
        NoteValue::Bool(_) | NoteValue::Name(_) | NoteValue::List(_) | NoteValue::Expr(_) => UNPRINTED.into(),
    }
}

fn note_args(args: &[NoteArg]) -> String {
    let one = |a: &NoteArg| format!("{{{}, {}}}", string_literal(&a.param), note_value(&a.value));
    args.iter().map(one).collect::<Vec<_>>().join(", ")
}

fn note(n: &Note) -> String {
    format!("{{{}, {}, {{{}}}}}", string_literal(&n.library), string_literal(&n.name), note_args(&n.args))
}

/// The values of a call's arguments, and what stands before the call: where one has a default, which may read those
/// before it, each has a name.
fn arguments(g: &Gen<'_>, info: &Info, params: &[Param]) -> (String, Vec<String>) {
    let given = |i: usize, p: &Param| format!("rt::from<{}>(args.at({i}).value())", g.ty(&p.ty));
    if params.iter().all(|p| p.default.is_none()) {
        return (String::new(), params.iter().enumerate().map(|(i, p)| given(i, p)).collect());
    }
    let mut fx = Fx::new(g, Some("ctx"), info.span);
    fx.reserve("ctx");
    fx.reserve("args");
    let (mut before, mut names) = (String::new(), Vec::new());
    for (i, p) in params.iter().enumerate() {
        let ty = g.ty(&p.ty);
        let value = match &p.default {
            Some(d) => format!("args.at({i}) ? {} : [&]() -> {ty} {{ return {}; }}()", given(i, p), fx.expr_typed(d)),
            None => given(i, p),
        };
        let name = fx.fresh(&ident(&p.name));
        fx.bind(&p.name, &name);
        let _ = writeln!(before, "const {ty} {name} = {value};");
        names.push(name);
    }
    (fx.resolve(&before), names)
}

/// What the manifest says of one rule or `fn`.
fn callable(g: &Gen<'_>, model: &AppModel, c: &Callable) -> String {
    let (kind, name, params, result) = match c.decl {
        Named::Rule(r) => ("rule", g.rule_name(r), &g.lir.rule(r).params, &g.lir.rule(r).result),
        Named::Fn(f) => ("fn", g.fn_name(f), &g.lir.func(f).params, &g.lir.func(f).result),
        // `AppModel::fns` and `rules` hold no other.
        Named::Type(_) | Named::Const(_) | Named::State(_) | Named::Event(_) | Named::Flow(_) => {
            return UNPRINTED.into();
        }
    };
    let ctx = match c.decl {
        Named::Fn(f) => g.fn_ctx(f),
        Named::Rule(_) | Named::Type(_) | Named::Const(_) | Named::State(_) | Named::Event(_) | Named::Flow(_) => true,
    };
    let described: Vec<String> = c
        .params
        .iter()
        .map(|p| format!("{{{}, &{}, {}}}", string_literal(&p.name), type_ref(model, p.ty), p.has_default))
        .collect();
    let machine = ctx.then(|| "ctx".to_string());
    let (before, given) = arguments(g, &c.info, params);
    let call = format!("{name}({})", machine.into_iter().chain(given).collect::<Vec<_>>().join(", "));
    let body = if *result == LTy::Unit {
        format!("{before}{call};\nreturn rt::Data{{rt::unit}};")
    } else {
        format!("{before}return to_data({call});")
    };
    let triggers: Vec<String> = c.triggers.iter().map(note).collect();
    let (library, symbol) = c.foreign.as_ref().map_or(("", ""), |x| (&x.library, &x.symbol));
    let text = format!(
        "// {kind} {} ({})\n{{.qualified = {}, .name = {}, .why = {}, .foreign_library = {}, .foreign_symbol = {}, .rule = {}, .writes = {}, .triggers = {{{}}}, .params = {{{}}}, .result = &{}, .call = []({}program::Machine& ctx, {}const rt::meta::Args& args) -> rt::Data {{\n{body}\n}}}},\n",
        c.info.qualified,
        g.location(&c.info),
        string_literal(&c.info.qualified),
        string_literal(&c.info.name),
        string_literal(c.info.why.as_deref().unwrap_or("")),
        string_literal(library),
        string_literal(symbol),
        matches!(c.decl, Named::Rule(_)),
        !c.writes.is_empty(),
        triggers.join(", "),
        described.join(", "),
        type_ref(model, c.result),
        if ctx { "" } else { "[[maybe_unused]] " },
        if params.is_empty() { "[[maybe_unused]] " } else { "" },
    );
    g.marked(kind, &c.info, &text)
}

/// `.sentence = [](const rt::Failure& failure) -> rt::Text { .. },`, where an error has one.
fn sentences(g: &Gen<'_>, model: &AppModel) -> String {
    let one = |(name, s): (&String, &Sentence)| {
        let datum = |(i, ty): (usize, &LTy)| format!("failure.data.at({i}).as<{}>()", g.ty(ty));
        let ctx = g.fn_ctx(s.told).then(|| UNPRINTED.to_string());
        let data = ctx.into_iter().chain(s.data.iter().enumerate().map(datum)).collect::<Vec<_>>().join(", ");
        format!("if (failure.name == {}) return {}({data});\n", string_literal(name), g.fn_name(s.told))
    };
    if model.sentences.is_empty() {
        return String::new();
    }
    let all: String = model.sentences.iter().map(one).collect();
    format!(".sentence = [](const rt::Failure& failure) -> rt::Text {{\n{all}return {{}};\n}},\n")
}

/// `.hidden = {true, {{"bank.open", {"who"}}}},`, where something has a label.
fn hidden(h: &Hidden) -> String {
    let names = |of: &[String]| of.iter().map(|name| string_literal(name)).collect::<Vec<_>>().join(", ");
    let calls: Vec<String> =
        h.calls.iter().map(|(rule, of)| format!("{{{}, {{{}}}}}", string_literal(rule), names(of))).collect();
    if h.is_empty() { String::new() } else { format!(".hidden = {{{}, {{{}}}}},\n", h.world, calls.join(", ")) }
}

/// `.wanted = {{"m.fill", {{"price", "Price, such as 2.50EUR"}}}},`, where somebody calls by words.
fn wanted(of: &Wanted) -> String {
    let words = |of: &[(String, String)]| {
        of.iter().map(|(name, w)| format!("{{{}, {}}}", string_literal(name), string_literal(w))).collect::<Vec<_>>()
    };
    let calls: Vec<String> =
        of.iter().map(|(rule, of)| format!("{{{}, {{{}}}}}", string_literal(rule), words(of).join(", "))).collect();
    if calls.is_empty() { String::new() } else { format!(".wanted = {{{}}},\n", calls.join(", ")) }
}

/// The laws that a stored world must meet.
fn laws(g: &Gen<'_>) -> String {
    let mut out = String::new();
    for l in g.lir.laws.iter().filter(|l| l.binds_stored) {
        let mut fx = Fx::new(g, Some("ctx"), l.info.span);
        let trace = fx.declare(&l.params[0].name).name;
        let mut body = String::new();
        fx.tail(&l.body, &mut body, Ret::Value);
        let text = format!(
            "{}[]([[maybe_unused]] Machine& ctx, [[maybe_unused]] const rt::Trace<World>& {trace}) -> bool {{\n{body}}},\n",
            origin(g, "law", &l.info)
        );
        out.push_str(&g.marked("law", &l.info, &fx.resolve(&text)));
    }
    out
}

/// Some states as the manifest has them: their descriptions, and all of them as one record and back.
struct Kept {
    states: String,
    get: String,
    set: String,
}

impl Kept {
    /// `then`: what is done when they are set.
    fn of(g: &Gen<'_>, model: &AppModel, of: &[StateShape], then: &str) -> Self {
        let states = of.iter().map(|s| {
            let (qualified, key) = (string_literal(&s.qualified), string_literal(&s.key));
            format!("{{{qualified}, {key}, &{}}}", type_ref(model, s.ty))
        });
        let get = of.iter().map(|s| format!("to_data(ctx.{})", g.member(s.id)));
        let set =
            of.iter().enumerate().map(|(i, s)| format!("from_data(data.values().at({i}), ctx.{});\n", g.member(s.id)));
        Kept {
            states: format!("{{{}}}", states.collect::<Vec<_>>().join(", ")),
            get: format!(
                "[]([[maybe_unused]] const Machine& ctx) {{ return rt::Data::fields(0, {{{}}}); }}",
                get.collect::<Vec<_>>().join(", ")
            ),
            set: format!(
                "[]([[maybe_unused]] Machine& ctx, [[maybe_unused]] const rt::Data& data) {{\n{}{then}}}",
                set.collect::<String>()
            ),
        }
    }
}

/// What the manifest says of an operation that a library makes.
fn ask(g: &Gen<'_>, model: &AppModel, libs: &Runtimes, a: &Ask) -> String {
    // [`app`] has refused a library that makes it and does not say where.
    let made_by = libs.maker(g.lir, a).and_then(|r| r.get("module")).unwrap_or(UNPRINTED);
    let ty = |t: TypeIndex| g.dty(&model.types[t].declared);
    let each = |one: &dyn Fn((usize, &ParamShape)) -> String| {
        a.params.iter().enumerate().map(one).collect::<Vec<_>>().join(", ")
    };
    let unused = |name: &str| if a.params.is_empty() { String::new() } else { name.to_string() };
    format!(
        "{{.name = {}, .params = {{{}}}, .result = &{}, .data_of = [](const std::vector<rt::Dyn>& {}) {{\nreturn std::vector<rt::Data>{{{}}};\n}}, .args_of = [](const std::vector<rt::Data>& {}) {{\nreturn std::vector<rt::Dyn>{{{}}};\n}}, .reply_of = [](const rt::Data& data) {{\nreturn rt::Dyn{{rt::from<{}>(data)}};\n}}, .make = &{made_by}::call}}",
        string_literal(&a.name),
        each(&|(_, p)| format!("{{{}, &{}, {}}}", string_literal(&p.name), type_ref(model, p.ty), p.has_default)),
        type_ref(model, a.result),
        unused("args"),
        each(&|(i, p)| format!("to_data(args.at({i}).as<{}>())", ty(p.ty))),
        unused("data"),
        each(&|(i, p)| format!("rt::Dyn{{rt::from<{}>(data.at({i}))}}", ty(p.ty))),
        ty(a.result)
    )
}

/// `program::waits()`: what waits and what falls due, and what the store keeps of it.
fn waits(g: &Gen<'_>, model: &AppModel, libs: &Runtimes, w: &Waits) -> String {
    // What follows from the queue and the runs is in no store.
    let index = g.lir.kernel.iter().find_map(|k| k.index.as_ref());
    let again = index.map_or(String::new(), |i| format!("{}(ctx);\n", g.rule_name(i.again)));
    let kept = Kept::of(g, model, &w.states, &again);
    let key_of = |id| w.states.iter().find(|s| s.id == id).map_or("", |s| s.key.as_str());
    let tasks = w.tasks.iter().map(|t| {
        let task = string_literal(&g.lir.rule(t.task).info.qualified);
        let (body, runs) = (string_literal(&t.body), string_literal(key_of(t.runs)));
        format!("{{{task}, {body}, {runs}, {}}}", g.rule_const(t.task))
    });
    // An app that stays though nothing waits in it has no states of the kernel, and then nobody moves them.
    let live = if !w.states.is_empty() {
        ".live = [](Machine& ctx) -> rt::Waiting& { return ctx; },\n.settle = [](Machine& ctx) { ctx.stand(ctx.world); },\n"
    } else {
        ""
    };
    let asks = if w.asks.is_empty() {
        String::new()
    } else {
        let asks: Vec<String> = w.asks.iter().map(|a| ask(g, model, libs, a)).collect();
        format!(".asks = {{{}}},\n.asking = [](Machine& ctx) -> rt::Tasks& {{ return ctx; }},\n", asks.join(", "))
    };
    format!(
        "\nconst rt::meta::Waits& waits() {{\nstatic const rt::meta::Waits waits{{\n{live}.falls = {},\n.tasks = {{{}}},\n.states = {},\n.kernel = {},\n.set_kernel = {},\n{asks}}};\nreturn waits;\n}}\n\n",
        w.falls,
        tasks.collect::<Vec<_>>().join(", "),
        kept.states,
        kept.get,
        kept.set
    )
}

/// What the code in the manifest names: the defaults of the calls' parameters, and the laws that bind a stored world.
fn named(g: &Gen<'_>, model: &AppModel) -> Reach {
    let lir = g.lir;
    let mut reach = Reach::default();
    let params = model.rules.iter().chain(&model.fns).flat_map(|c| match c.decl {
        Named::Rule(r) => &lir.rule(r).params[..],
        Named::Fn(f) => &lir.func(f).params[..],
        _ => &[],
    });
    params.filter_map(|p| p.default.as_ref()).for_each(|d| reach.expr(g, d));
    lir.laws.iter().filter(|l| l.binds_stored).for_each(|l| reach.expr(g, &l.body));
    reach
}

/// What whoever asks the app from outside is told.
fn answers(g: &Gen<'_>, model: &AppModel, answers: &Answers) -> String {
    let texts = |all: &mut dyn Iterator<Item = &String>| all.map(|t| string_literal(t)).collect::<Vec<_>>().join(", ");
    let error = |e: &ErrorAnswer| {
        let field = |f: &FieldShape| format!("{{{}, &{}}}", string_literal(&f.name), type_ref(model, f.ty));
        let datum = |(i, f): (usize, &FieldShape)| {
            format!("to_data(failure.data.at({i}).as<{}>())", g.dty(&model.types[f.ty].declared))
        };
        format!(
            "{{{}, {}, {{{}}}, {}, {}, []([[maybe_unused]] const rt::Failure& failure) -> std::vector<rt::Data> {{ return {{{}}}; }}}}",
            string_literal(&e.name),
            e.status.and_then(|n| u16::try_from(n).ok()).map_or("std::nullopt".to_string(), |n| n.to_string()),
            e.data.iter().map(field).collect::<Vec<_>>().join(", "),
            string_literal(&e.schema),
            e.says,
            e.data.iter().enumerate().map(datum).collect::<Vec<_>>().join(", ")
        )
    };
    let call = |(name, c): (&String, &Asked)| {
        let (fails, params) = (texts(&mut c.fails.iter()), texts(&mut c.params.iter()));
        format!("{{{}, {{{fails}}}, {{{params}}}, {}}}", string_literal(name), string_literal(&c.result))
    };
    format!(
        "rt::meta::Answers{{\n.errors = {{{}}},\n.calls = {{{}}},\n.schemas = {}}}",
        answers.errors.iter().map(error).collect::<Vec<_>>().join(", "),
        answers.calls.iter().map(call).collect::<Vec<_>>().join(", "),
        string_literal(&answers.schemas)
    )
}

/// `include/program/manifest.hpp` and its source.
fn manifest(g: &Gen<'_>, model: &AppModel, libs: &Runtimes, what: &str) -> Vec<Unit> {
    let lir = g.lir;
    let waiting = if model.waits.is_some() {
        "// What waits and what falls due, and what the store keeps of it.\nconst rt::meta::Waits& waits();\n"
    } else {
        ""
    };
    let h = format!(
        "#include \"rt/meta.hpp\"\n\nnamespace program {{\n\n// The app as its libraries' runtimes read it: notes, rules with their parameters and triggers, states.\nconst rt::meta::App& app();\n{waiting}\n}}  // namespace program\n"
    );

    let rules: String = model.rules.iter().map(|c| callable(g, model, c)).collect();
    let fns: String = model.fns.iter().map(|c| callable(g, model, c)).collect();
    let kept = Kept::of(g, model, &model.states, "");
    let mut params = Vec::new();
    for p in &model.params {
        let named = |d: &spec_lang_emit::model::CallableIndex| match d {
            spec_lang_emit::model::CallableIndex::Rule(i) => string_literal(&model.rules[*i].info.qualified),
            spec_lang_emit::model::CallableIndex::Fn(i) => string_literal(&model.fns[*i].info.qualified),
        };
        let decls: Vec<String> = p.decls.iter().map(named).collect();
        params.push(format!("{{{}, {{{}}}}}", string_literal(&p.name), decls.join(", ")));
    }
    let notes: Vec<String> = model.notes.iter().map(note).collect();

    let mut c = banner(what);
    c.push_str(
        "#include \"program/manifest.hpp\"\n\n#include \"program/data.hpp\"\n#include \"program/machine.hpp\"\n",
    );
    c.push_str(&includes(g, lir.modules.iter().map(|m| &m.id)));
    c.push_str(&g.family_includes(&named(g, model), None));
    let asks = model.waits.iter().flat_map(|w| &w.asks).filter_map(|a| libs.maker(lir, a));
    let makers: BTreeSet<String> =
        asks.filter_map(|r| Some(format!("lib/{}/{}", r.library, r.of_calls(r.get("entry")?)))).collect();
    makers.iter().for_each(|header| {
        let _ = writeln!(c, "#include \"{header}\"");
    });
    let _ = writeln!(
        c,
        "\nnamespace program {{\n\nnamespace {{\n\nusing rt::from_data;\nusing rt::to_data;\nusing rt::meta::NoteValue;\n\n{}",
        types(g, model)
    );
    let _ = writeln!(
        c,
        "// The laws that bind a stored world: each must hold on a world a library hands back to the program.\nconst std::vector<bool (*)(Machine&, const rt::Trace<World>&)> laws = {{\n{}}};\n\n}}  // namespace\n",
        laws(g)
    );
    for n in &model.notes {
        c.push_str(&comment(&format!("@{}", written(n))));
    }
    let _ = writeln!(
        c,
        "const rt::meta::App& app() {{\nstatic const rt::meta::App app{{\n.name = {},\n.executable = {},\n.variables = {},\n.qualified = {},\n.module = {},\n.target = {},\n.shape = {},\n.notes = {{{}}},\n.params = {{{}}},\n.rules = {{\n{rules}}},\n.fns = {{\n{fns}}},\n.states = {},\n{}{}{}.world = {},\n.set_world = {},\n.lawful = [](const Machine& ctx) {{\nconst rt::Trace<World> still{{{{}}, {{ctx.world}}}};\ntry {{\nfor (const auto law : laws) {{\nMachine fresh;\nif (!law(fresh, still)) {{\nreturn false;\n}}\n}}\n}} catch (const rt::Failure&) {{\nreturn false;\n}} catch (const rt::Stop&) {{\nreturn false;\n}}\nreturn true;\n}},\n{}}};\nreturn app;\n}}\n",
        string_literal(&model.name),
        string_literal(&libs.executable),
        string_literal(&libs.variables()),
        string_literal(&model.qualified),
        string_literal(&model.module),
        string_literal(model.target.as_deref().unwrap_or("")),
        string_literal(model.shape.as_deref().unwrap_or("")),
        notes.join(", "),
        params.join(", "),
        kept.states,
        hidden(&model.hidden),
        wanted(&model.wanted),
        sentences(g, model),
        kept.get,
        kept.set,
        model.answers.iter().map(|a| format!(".answers = {},\n", answers(g, model, a))).collect::<String>(),
    );
    model.waits.iter().for_each(|w| c.push_str(&waits(g, model, libs, w)));
    c.push_str("}  // namespace program\n");
    vec![
        Unit::header("program/manifest.hpp", &banner(what), &h),
        Unit { path: "src/program/manifest.cpp".into(), text: c },
    ]
}

const BUILD_SCRIPT: &str = "#!/usr/bin/env bash
# @BANNER@
# Builds the app's executable and its tests into build/.
set -euo pipefail
cd \"$(dirname \"$0\")/..\"
# When this script alone is ended, the build goes on and keeps its lock: so not by `exec`, and also when nobody reads
# what it says any more.
trap '' PIPE
cmake \"-DBUILT=build/built.$$\" -P bin/build.cmake
# Without the file it failed, and has said why.
rm \"build/built.$$\" 2>/dev/null
";

const CHECK_SCRIPT: &str = "#!/usr/bin/env bash
# @BANNER@
# The gate: format, build with every warning an error, every test.
set -euo pipefail
cd \"$(dirname \"$0\")/..\"
find include src tests lib \\( -name '*.hpp' -o -name '*.cpp' \\) -print0 | xargs -0 clang-format --dry-run --Werror
bin/build
@STARTS@
@CHECKS@
# The runtimes' own tests. One that opens a window needs a display: a virtual one is started when there is none.
xvfb=()
# -noreset: without it the server starts anew when its last client leaves, and a window opened just then finds none.
if [ -z \"${DISPLAY:-}\" ] && command -v xvfb-run >/dev/null; then xvfb=(xvfb-run -a -s \"-screen 0 1280x1024x24 -noreset\"); fi
${xvfb[@]+\"${xvfb[@]}\"} ctest --test-dir build --exclude-regex '^checks$' --output-on-failure
";

/// A key that the `runtime.conf` of a library must have for what the app asks of it.
fn needed<'r>(app: &Manifest, runtime: &'r Runtime, key: &str) -> Result<&'r str, Vec<Diag>> {
    runtime.get(key).ok_or_else(|| {
        let what = format!("app {}: `{key}` is missing in the runtime.conf of `{}` for cpp", app.name, runtime.library);
        vec![Diag::unsupported(app.span, what).with_decl(app.qualified.clone())]
    })
}

/// `src/main.cpp`: the runner's `main` with the manifest.
fn main(g: &Gen<'_>, runner: &Runtime, entry: &str, module: &str, waits: bool, what: &str) -> Unit {
    let library = &runner.library;
    let mut text = banner(what);
    let deep = g.recurses();
    let _ = writeln!(
        text,
        "// The `{library}` library runs the app: it reads the manifest and does the rest.\n#include \"lib/{library}/{entry}\"\n#include \"program/manifest.hpp\"\n{}\nint main(int argc, char** argv) {{",
        if deep { "#include \"rt/budget.hpp\"\n" } else { "" }
    );
    let run = if waits {
        format!("{module}::main(program::app(), program::waits(), argc, argv)")
    } else {
        format!("{module}::main(program::app(), argc, argv)")
    };
    if deep {
        // Calls that nest as deep as a recursion may go need more than an ordinary stack.
        let _ = writeln!(text, "int code = 1;\nrt::budget::with_stack([&] {{ code = {run}; }});\nreturn code;\n}}");
    } else {
        let _ = writeln!(text, "return {run};\n}}");
    }
    Unit { path: "src/main.cpp".into(), text }
}

/// Everything but the program itself: optimizing it takes longer than it ever runs.
const CMAKE_ONCE: &str =
    "# What follows runs once, or hands values on: built for a short build, not for speed. `manifest` is the app as its
# libraries' runtimes read it; they and the checks take its precompiled header.
add_compile_options($<$<CONFIG:Release>:-O1>)
add_library(manifest STATIC src/program/data.cpp src/program/manifest.cpp)
target_link_libraries(manifest PUBLIC program)
target_precompile_headers(manifest PRIVATE include/rt/prelude.hpp)

";

fn cmake(g: &Gen<'_>, app: &Manifest, libs: &Runtimes, printed: &Project, what: &str) -> String {
    let line = comment_line(what);
    let apart = ["src/main.cpp", "src/program/data.cpp", "src/program/manifest.cpp"];
    let program: String = project::sources(printed, "src/")
        .lines()
        .filter(|l| !apart.contains(&l.trim_start()) && !l.contains("src/program/foreign_"))
        .map(|l| format!("{l}\n"))
        .collect();
    let mut cmake = format!("# {line}\n{}", project::cmake_head(&snake(&app.name), project::has_floats(printed)));
    let _ = writeln!(
        cmake,
        "\n# The program: its modules, the machine, the runtime. No library, no I/O.\nadd_library(program STATIC\n{program})\ntarget_include_directories(program PUBLIC include ${{CMAKE_CURRENT_SOURCE_DIR}})\ntarget_precompile_headers(program PRIVATE include/rt/prelude.hpp)\n"
    );
    cmake.push_str(CMAKE_ONCE);
    cmake.push_str("# The program with its foreign declarations: bound to the libraries' runtimes for the app, and blocked\n# for tests, where a check that reaches a foreign body is blocked, never run.\nadd_library(program_real INTERFACE)\ntarget_link_libraries(program_real INTERFACE manifest)\nadd_library(program_blocked INTERFACE)\ntarget_link_libraries(program_blocked INTERFACE manifest)\n");
    if crate::machine::has_foreign(g) {
        cmake.push_str("target_sources(program_real INTERFACE src/program/foreign_real.cpp)\ntarget_sources(program_blocked INTERFACE src/program/foreign_blocked.cpp)\n");
    }
    let _ = writeln!(
        cmake,
        "\n# The app: `main` hands the manifest to the library that runs it.\nadd_executable(app src/main.cpp)\ntarget_link_libraries(app PRIVATE program_real)\ntarget_precompile_headers(app REUSE_FROM manifest)\nset_target_properties(app PROPERTIES OUTPUT_NAME \"{}\")\n",
        libs.executable
    );
    let _ = writeln!(
        cmake,
        "# The program's own checks, as `spec-lang test` runs them.\nenable_testing()\nadd_executable(checks\n{})\ntarget_include_directories(checks PRIVATE tests)\ntarget_link_libraries(checks PRIVATE program_blocked)\ntarget_precompile_headers(checks REUSE_FROM manifest)\nadd_test(NAME checks COMMAND checks)\n",
        project::sources(printed, "tests/")
    );
    cmake.push_str("# The libraries' runtimes, each as its own build file says.\n");
    for r in libs.all() {
        for build in r.all("build") {
            let _ = writeln!(cmake, "include(lib/{}/{build})", r.library);
        }
    }
    cmake
}

/// The banner without its `//`: the same line in a script or a CMake file.
fn comment_line(what: &str) -> String {
    banner(what).trim_start_matches("// ").trim_end().to_string()
}

/// What stands in `build/` or has a rule there: the project's own libraries and checks, and what CMake makes for Ninja and for
/// `make` (`ninja -t targets all` and `make help` of a printed project, CMake 3.28).
const TAKEN: [&str; 21] = [
    "all",
    "checks",
    "clean",
    "depend",
    "edit_cache",
    "help",
    "manifest",
    "program",
    "rebuild_cache",
    "test",
    "lib_*",
    "liblib_*",
    "libmanifest.a",
    "libprogram.a",
    "build.ninja",
    "cmake_install.cmake",
    "compile_commands.json",
    "CMakeCache.txt",
    "CMakeFiles",
    "CTestTestfile.cmake",
    "Makefile",
];

pub fn app(lir: &Lir, name: &str, keeps: Option<&dyn Keeps>) -> Result<Vec<OutFile>, Vec<Diag>> {
    let Some(app) = lir.apps.iter().find(|a| a.name == name) else {
        return Err(vec![Diag::load(format!("no app {name}"))]);
    };
    let g = Gen::new(lir);
    let libs = Runtimes::of(lir, &g.facts, app, "cpp")?;
    libs.is_free(app, &TAKEN, "the build has something else in `build/`,")?;
    let model = libs.model(lir, &g.facts, app)?;
    let mut entry = needed(app, &libs.runner, "entry")?.to_string();
    let mut module = needed(app, &libs.runner, "module")?.to_string();
    let waits = model.waits.is_some();
    if waits {
        // Beside what every app has, the directory of what waits has an entry of the same name, and a namespace. A runner
        // whose every app stays has one of each.
        let dir = needed(app, &libs.runner, "waits")?;
        if dir != "." {
            entry = format!("{dir}/{entry}");
            module += "::waits";
        }
    }
    for maker in model.waits.iter().flat_map(|w| &w.asks).filter_map(|a| libs.maker(lir, a)) {
        needed(app, maker, "entry")?;
        needed(app, maker, "module")?;
    }
    let mut copied = Vec::new();
    for r in libs.all() {
        let into = format!("lib/{}", r.library);
        copied.extend(libs.files(lir, r, &into, &model).map_err(|d| vec![d])?);
    }

    let what = format!("app {} ({}.slg)", app.qualified, app.module.replace('.', "/"));
    let mut printed = crate::program(&g, true);
    printed.units.extend(data(&g, &model));
    printed.units.extend(manifest(&g, &model, &libs, &what));
    printed.units.push(main(&g, &libs.runner, &entry, &module, waits, &what));
    printed.plain.extend(project::runtime_files(project::APP_RUNTIME));
    if waits {
        printed.plain.extend(project::runtime_files(project::LIVE_RUNTIME));
        // A program that only keeps replies has no clock and no task, but the library that runs it knows of both.
        let has = g.families();
        let more = closed([Family::Task]).into_iter().filter(|f| !has.contains(f));
        printed.plain.extend(more.flat_map(|f| project::runtime_files(f.files())));
    }
    crate::finish(&g, printed, keeps, |project| {
        let line = comment_line(&what);
        let cmake = cmake(&g, app, &libs, project, &what);
        project.add(file("CMakeLists.txt", &cmake));
        project.add(script("bin/build", &BUILD_SCRIPT.replace("@BANNER@", &line)));
        project.add(project::test_script());
        let starts = gate::starts(&libs, &format!("build/{}", libs.executable));
        let check = CHECK_SCRIPT.replace("@BANNER@", &line).replace("@STARTS@\n", &starts);
        project.add(script("bin/check", &check.replace("@CHECKS@\n", gate::CHECKS)));
        project.extend(copied);
    })
}
