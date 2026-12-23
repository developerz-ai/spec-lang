//! One app as a project: the program's code, its types as `rt::Data`, the manifest its libraries' runtimes read, and
//! those runtimes, each as its `runtime.conf` says.

use crate::decls::{ModuleDecls, Unit, banner, origin};
use crate::emit::{Fx, Gen, Ret, closed, no_span};
use crate::names::{comment, path, string_literal};
use crate::project::{self, file, script};
use spec_lang_diag::Diag;
use spec_lang_emit::library::{Runtime, Runtimes};
use spec_lang_emit::model::{AppModel, Callable, FieldShape, Shape, TypeIndex, TypeShape};
use spec_lang_emit::names::snake;
use spec_lang_emit::project::Project;
use spec_lang_ir::TypeId;
use spec_lang_lir::manifest::{Named, Note, NoteArg, NoteValue};
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::print::text::note as written;
use spec_lang_lir::{DTy, Keeps, LTy, Lir, Manifest, OutFile, TypeDef};
use std::collections::BTreeSet;
use std::fmt::Write;

/// `include/program/data.hpp` and its source: every record and sum a library can meet as `rt::Data` and back.
fn data(g: &Gen<'_>, model: &AppModel) -> Vec<Unit> {
    let lir = g.lir;
    let of = |t: &TypeShape| match t.shape {
        Shape::Record { ty, .. } | Shape::Sum { ty, .. } => Some(ty),
        _ => None,
    };
    let met: BTreeSet<TypeId> = model.types.iter().filter_map(of).collect();
    let mut h = banner("the program's types");
    h.push_str("// The records and sums of the app's rules, states and foreign declarations as rt::Data and back: how a library's\n// runtime reads and makes the program's values.\n#pragma once\n\n#include \"rt/data.hpp\"\n#include \"rt/prelude.hpp\"\n");
    let mut c = banner("the program's types");
    c.push_str("#include \"program/data.hpp\"\n\n");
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
                    let _ = writeln!(
                        c,
                        "rt::Data to_data(const {name}& value) {{\nusing rt::to_data;\nreturn rt::Data::fields(0, {{{}}});\n}}\n",
                        fields_to(0, "value.")
                    );
                    let _ = writeln!(
                        c,
                        "void from_data(const rt::Data& data, {name}& value) {{\nusing rt::from_data;\n{}}}\n",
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
    vec![
        Unit { path: "include/program/data.hpp".into(), text: h },
        Unit { path: "src/program/data.cpp".into(), text: c },
    ]
}

fn type_ref(model: &AppModel, t: TypeIndex) -> String {
    format!("type_{}", model.types[t].word)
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
    for (i, t) in model.types.iter().enumerate() {
        let (kind, parts) = match &t.shape {
            Shape::Unit => ("Unit", None),
            Shape::Bool => ("Bool", None),
            Shape::Int => ("Int", None),
            Shape::Text => ("Text", None),
            // `AppModel::of` refuses them.
            Shape::Time | Shape::Outcome => (UNPRINTED, None),
            Shape::Option(x) => ("Option", Some(format!(".args = {{{}}}", refs(&[*x])))),
            Shape::List(x) => ("List", Some(format!(".args = {{{}}}", refs(&[*x])))),
            Shape::Set(x) => ("Set", Some(format!(".args = {{{}}}", refs(&[*x])))),
            Shape::Map(k, v) => ("Map", Some(format!(".args = {{{}}}", refs(&[*k, *v])))),
            Shape::Tuple(xs) => ("Tuple", Some(format!(".args = {{{}}}", refs(xs)))),
            Shape::Record { fields: fs, .. } => ("Record", Some(format!(".fields = {{{}}}", fields(fs)))),
            Shape::Sum { variants, .. } => {
                let one = |v: &spec_lang_emit::model::VariantShape| {
                    format!("{{{}, {{{}}}}}", string_literal(&v.name), fields(&v.fields))
                };
                let all: Vec<String> = variants.iter().map(one).collect();
                ("Sum", Some(format!(".variants = {{{}}}", all.join(", "))))
            }
        };
        let mut all = vec![format!(".kind = rt::meta::Kind::{kind}")];
        all.extend(declared_name(g.lir, &t.declared).map(|n| format!(".name = {}", string_literal(n))));
        all.extend(parts);
        if let Some(c) = g.conform(&t.declared, "value", no_span()) {
            all.push(format!(
                ".conforms = [](const rt::Data& data) {{\nconst auto value = rt::from<{}>(data);\nreturn {c};\n}}",
                g.dty(&t.declared)
            ));
        }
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

/// The name a message uses: the outermost declared one.
fn declared_name<'a>(lir: &'a Lir, d: &DTy) -> Option<&'a str> {
    match d {
        DTy::Named(t) => Some(&lir.ty(*t).info.name),
        DTy::Where(base, _) => declared_name(lir, base),
        _ => None,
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
    let mut described = Vec::new();
    for (p, shape) in params.iter().zip(&c.params) {
        let mut one = format!("{{{}, &{}, {}", string_literal(&p.name), type_ref(model, shape.ty), shape.has_default);
        if let Some(d) = p.default.as_ref().filter(|d| closed(d)) {
            let mut fx = Fx::new(g, None, d.span);
            let value = fx.expr(d).at(2);
            let _ = write!(one, ", to_data({})", fx.resolve(&value));
        }
        described.push(one + "}");
    }
    let machine = ctx.then(|| "ctx".to_string());
    let given = params.iter().enumerate().map(|(i, p)| format!("rt::from<{}>(args.at({i}))", g.ty(&p.ty)));
    let call = format!("{name}({})", machine.into_iter().chain(given).collect::<Vec<_>>().join(", "));
    let body = if *result == LTy::Unit {
        format!("{call};\nreturn rt::Data{{rt::unit}};")
    } else {
        format!("return to_data({call});")
    };
    let triggers: Vec<String> = c.triggers.iter().map(note).collect();
    let (library, symbol) = c.foreign.as_ref().map_or(("", ""), |x| (&x.library, &x.symbol));
    let text = format!(
        "// {kind} {} ({})\n{{.qualified = {}, .name = {}, .why = {}, .foreign_library = {}, .foreign_symbol = {}, .rule = {}, .writes = {}, .triggers = {{{}}}, .params = {{{}}}, .result = &{}, .call = []({}program::Machine& ctx, {}const std::vector<rt::Data>& args) -> rt::Data {{\n{body}\n}}}},\n",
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

/// `include/program/manifest.hpp` and its source.
fn manifest(g: &Gen<'_>, model: &AppModel, what: &str) -> Vec<Unit> {
    let lir = g.lir;
    let mut h = banner(what);
    h.push_str("#pragma once\n\n#include \"rt/meta.hpp\"\n\nnamespace program {\n\n// The app as its libraries' runtimes read it: notes, rules with their parameters and triggers, states.\nconst rt::meta::App& app();\n\n}  // namespace program\n");

    let rules: String = model.rules.iter().map(|c| callable(g, model, c)).collect();
    let fns: String = model.fns.iter().map(|c| callable(g, model, c)).collect();
    let mut states = Vec::new();
    let mut get = Vec::new();
    let mut set = String::new();
    for (i, s) in model.states.iter().enumerate() {
        let field = g.state_field(s.id);
        states.push(format!(
            "{{{}, {}, &{}}}",
            string_literal(&s.qualified),
            string_literal(&s.key),
            type_ref(model, s.ty)
        ));
        get.push(format!("to_data(ctx.world.{field})"));
        let _ = writeln!(set, "from_data(data.values().at({i}), ctx.world.{field});");
    }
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
    for m in &lir.modules {
        if !ModuleDecls::of(g, m.id).is_empty() {
            let _ = writeln!(c, "#include \"{}.hpp\"", path(&m.name));
        }
    }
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
        "const rt::meta::App& app() {{\nstatic const rt::meta::App app{{\n.name = {},\n.qualified = {},\n.module = {},\n.target = {},\n.shape = {},\n.notes = {{{}}},\n.params = {{{}}},\n.rules = {{\n{rules}}},\n.fns = {{\n{fns}}},\n.states = {{{}}},\n.world = []([[maybe_unused]] const Machine& ctx) {{ return rt::Data::fields(0, {{{}}}); }},\n.set_world = []([[maybe_unused]] Machine& ctx, [[maybe_unused]] const rt::Data& data) {{\n{set}}},\n.lawful = [](const Machine& ctx) {{\nconst rt::Trace<World> still{{{{}}, {{ctx.world}}}};\ntry {{\nfor (const auto law : laws) {{\nMachine fresh;\nif (!law(fresh, still)) {{\nreturn false;\n}}\n}}\n}} catch (const rt::Failure&) {{\nreturn false;\n}} catch (const rt::Stop&) {{\nreturn false;\n}}\nreturn true;\n}},\n}};\nreturn app;\n}}\n\n}}  // namespace program",
        string_literal(&model.name),
        string_literal(&model.qualified),
        string_literal(&model.module),
        string_literal(model.target.as_deref().unwrap_or("")),
        string_literal(model.shape.as_deref().unwrap_or("")),
        notes.join(", "),
        params.join(", "),
        states.join(", "),
        get.join(", "),
    );
    vec![
        Unit { path: "include/program/manifest.hpp".into(), text: h },
        Unit { path: "src/program/manifest.cpp".into(), text: c },
    ]
}

const BUILD_SCRIPT: &str = "#!/usr/bin/env bash
# @BANNER@
# Builds the app's executable and its tests into build/.
set -euo pipefail
cd \"$(dirname \"$0\")/..\"
generator=()
command -v ninja >/dev/null && generator=(-G Ninja)
cmake -S . -B build \"${generator[@]}\" -DCMAKE_BUILD_TYPE=Release
cmake --build build --parallel
";

const CHECK_SCRIPT: &str = "#!/usr/bin/env bash
# @BANNER@
# The gate: format, build with every warning an error, every test.
set -euo pipefail
cd \"$(dirname \"$0\")/..\"
mapfile -t sources < <(find include src tests lib -name '*.hpp' -o -name '*.cpp' | sort)
clang-format --dry-run --Werror \"${sources[@]}\"
bin/build
# A test that opens a window needs a display: a virtual one is started when there is none.
if [ -z \"${DISPLAY:-}\" ] && command -v xvfb-run >/dev/null; then
  # -noreset: without it the server starts anew when its last client leaves, and a window opened just then finds none.
  xvfb-run -a -s \"-screen 0 1280x1024x24 -noreset\" ctest --test-dir build --output-on-failure
else
  ctest --test-dir build --output-on-failure
fi
";

/// A key the runner's `runtime.conf` must have.
fn needed<'r>(app: &Manifest, runner: &'r Runtime, key: &str) -> Result<&'r str, Vec<Diag>> {
    runner.get(key).ok_or_else(|| {
        let what = format!("app {}: `{key}` is missing in the runtime.conf of `{}` for cpp", app.name, runner.library);
        vec![Diag::unsupported(app.span, what).with_decl(app.qualified.clone())]
    })
}

/// `src/main.cpp`: the runner's `main` with the manifest.
fn main(g: &Gen<'_>, runner: &Runtime, entry: &str, module: &str, what: &str) -> Unit {
    let library = &runner.library;
    let mut text = banner(what);
    let deep = g.recurses();
    let _ = writeln!(
        text,
        "// The `{library}` library runs the app: it reads the manifest and does the rest.\n#include \"lib/{library}/{entry}\"\n#include \"program/manifest.hpp\"\n{}\nint main(int argc, char** argv) {{",
        if deep { "#include \"rt/budget.hpp\"\n" } else { "" }
    );
    let run = format!("{module}::main(program::app(), argc, argv)");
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

pub fn app(lir: &Lir, name: &str, keeps: Option<&dyn Keeps>) -> Result<Vec<OutFile>, Vec<Diag>> {
    let Some(app) = lir.apps.iter().find(|a| a.name == name) else {
        return Err(vec![Diag::load(format!("no app {name}"))]);
    };
    let g = Gen::new(lir);
    let libs = Runtimes::of(lir, &g.facts, app, "cpp")?;
    let model = AppModel::of(lir, &g.facts, app)?;
    let entry = needed(app, &libs.runner, "entry")?;
    let module = needed(app, &libs.runner, "module")?;
    let mut copied = Vec::new();
    for r in libs.all() {
        copied.extend(r.files(&format!("lib/{}", r.library)).map_err(|d| vec![d])?);
    }

    let what = format!("app {} ({}.slg)", app.qualified, app.module.replace('.', "/"));
    let mut printed = crate::program(&g, true);
    printed.units.extend(data(&g, &model));
    printed.units.extend(manifest(&g, &model, &what));
    printed.units.push(main(&g, &libs.runner, entry, module, &what));
    printed.plain.extend(project::runtime_files(project::APP_RUNTIME));
    crate::finish(&g, printed, keeps, |project| {
        let line = comment_line(&what);
        let cmake = cmake(&g, app, &libs, project, &what);
        project.add(file("CMakeLists.txt", &cmake));
        project.add(script("bin/build", &BUILD_SCRIPT.replace("@BANNER@", &line)));
        project.add(script("bin/check", &CHECK_SCRIPT.replace("@BANNER@", &line)));
        project.extend(copied);
    })
}
