//! An app's project: the program and its checks, the runtimes of the app's libraries copied from
//! `libs/<name>/real/ts/` to `src/lib/<name>/`, and generic glue: `src/app.ts`, the manifest as data, and
//! `src/main.ts`, which hands both to the library that runs the app. What a library needs of the project, its
//! `runtime.conf` says.

use crate::code::variant_name;
use crate::file::Printed;
use crate::names::{camel, string_literal};
use crate::out::{DO_NOT_EDIT, Out};
use crate::plan::Plan;
use crate::program::note;
use crate::project;
use spec_lang_diag::{Diag, Severity};
use spec_lang_emit::model::{
    Answers, AppModel, Ask, Asked, CallableIndex, ErrorShape, Hidden, Journal, Site, StateShape, TaskShape, TypeIndex,
    Waits,
};
use spec_lang_emit::names::kebab;
use spec_lang_emit::{Project, Runtimes, Wanted, gate};
use spec_lang_lir::manifest::Named;
use spec_lang_lir::pending::UNPRINTED;
use spec_lang_lir::{LTy, OutFile};

pub fn project(plan: &Plan<'_>, name: &str, mut printed: Vec<Printed>) -> Result<Vec<OutFile>, Vec<Diag>> {
    let lir = plan.lir;
    let Some(app) = lir.apps.iter().find(|a| a.name == name) else {
        return Err(vec![Diag::new(Severity::Error, "E-UNSUPPORTED", format!("no app named {name}"))]);
    };
    let runtimes = Runtimes::of(lir, &plan.facts, app, "ts")?;
    let model = runtimes.model(lir, &plan.facts, app)?;
    printed.push(manifest_file(plan, &model, &runtimes)?);
    printed.push(main_file(plan, &model, &runtimes)?);

    let mut files = Project::new();
    project::common(&mut files, &kebab(&app.name), &format!("app {}", app.qualified));
    for runtime in runtimes.all() {
        let into = format!("src/lib/{}", runtime.library);
        let copied = runtimes.files(lir, runtime, &into, &model);
        files.extend(copied.map_err(|d| vec![d])?);
    }
    scripts(&mut files, &model, &runtimes);
    project::sources(&mut files, printed, &plan.lir.checks)?;
    project::finish(files)
}

/// `src/app.ts`: the manifest as data.
fn manifest_file(plan: &Plan<'_>, app: &AppModel, runtimes: &Runtimes) -> Result<Printed, Vec<Diag>> {
    let mut out = Out::new(plan, "src/app.ts", &format!(" from app {}: its manifest.", app.qualified), None);
    let info = |n: Named| match n {
        Named::Rule(r) => plan.rule_info(r),
        Named::Fn(f) => plan.fn_info(f),
        // `AppModel::fns` and `rules` hold no other.
        Named::Type(_) | Named::Const(_) | Named::State(_) | Named::Event(_) | Named::Flow(_) => UNPRINTED,
    };
    let rules: Vec<&str> = app.rules.iter().map(|r| info(r.decl)).collect();
    let mut params = Vec::new();
    for p in &app.params {
        let mut decls = Vec::new();
        for d in &p.decls {
            let (kind, callable) = match d {
                CallableIndex::Rule(i) => ("rule", app.rules.get(*i)),
                CallableIndex::Fn(i) => ("fn", app.fns.get(*i)),
            };
            if let Some(c) = callable {
                out.file.value("src/program.ts", info(c.decl));
                decls.push(format!("{{ kind: \"{kind}\", {kind}: {} }}", info(c.decl)));
            }
        }
        params.push(format!("{{ name: {}, decls: [{}] }}", string_literal(&p.name), decls.join(", ")));
    }
    rules.iter().for_each(|r| out.file.value("src/program.ts", r));

    let (class, world) = (out.rt_type("App"), out.machine_type("World"));
    let written = |s: &Option<String>| s.as_ref().map_or_else(|| "undefined".to_string(), |s| string_literal(s));
    let mut properties = vec![
        format!("name: {}", string_literal(&app.name)),
        format!("executable: {}", string_literal(&runtimes.executable)),
        format!("variables: {}", string_literal(&runtimes.variables())),
        format!("qualified: {}", string_literal(&app.qualified)),
        format!("target: {}", written(&app.target)),
        format!("shape: {}", written(&app.shape)),
        format!("notes: [{}]", app.notes.iter().map(note).collect::<Vec<_>>().join(", ")),
        format!("params: [{}]", params.join(", ")),
        format!("rules: [{}]", rules.join(", ")),
        format!("stored: [{}]", app.states.iter().map(stored).collect::<Vec<_>>().join(", ")),
    ];
    properties.extend(wanted(&app.wanted));
    properties.extend((!app.hidden.is_empty()).then(|| hidden(&app.hidden)));
    if !app.sentences.is_empty() {
        properties.push(out.sentences(app));
    }
    if let Some(answers) = &app.answers {
        properties.push(out.answers(app, answers));
    }
    out.file.line(format!("export const app: {class}<{world}> = {{ {} }};", properties.join(", ")));
    app.waits.iter().for_each(|w| out.waits(app, w));
    out.finish()
}

impl Out<'_, '_> {
    /// `sentences: { Declined: (d) => shop.declinedCause(d[0] as bigint) }`
    fn sentences(&mut self, app: &AppModel) -> String {
        let mut all = Vec::new();
        for (name, s) in &app.sentences {
            let told = self.decl(&self.plan.lir.func(s.told).info);
            let data: Vec<String> =
                s.data.iter().enumerate().map(|(i, ty)| format!("d[{i}] as {}", self.type_text(ty))).collect();
            let given = if data.is_empty() { "()" } else { "(d)" };
            all.push(format!("{name}: {given} => {told}({})", data.join(", ")));
        }
        format!("sentences: {{ {} }}", all.join(", "))
    }

    /// `answers: { errors: { Taken: { status: 409, .. } }, calls: { "shop.pay": { fails: ["Declined"], .. } }, .. }`
    fn answers(&mut self, app: &AppModel, answers: &Answers) -> String {
        let list =
            |all: &mut dyn Iterator<Item = &String>| all.map(|t| string_literal(t)).collect::<Vec<_>>().join(", ");
        let mut errors = Vec::new();
        for e in &answers.errors {
            let mut data = Vec::new();
            for f in &e.data {
                let ty = self.declared_value(&app.types[f.ty].declared);
                data.push(format!("{{ name: {}, type: {ty} }}", string_literal(&f.name)));
            }
            let (data, schema) = (data.join(", "), string_literal(&e.schema));
            let status = e.status.map_or_else(String::new, |n| format!("status: {n}, "));
            let says = if e.says { ", says: true" } else { "" };
            errors.push(format!("{}: {{ {status}data: [{data}], schema: {schema}{says} }}", e.name));
        }
        let call = |(name, c): (&String, &Asked)| {
            let (fails, params) = (list(&mut c.fails.iter()), list(&mut c.params.iter()));
            let result = string_literal(&c.result);
            format!("{}: {{ fails: [{fails}], params: [{params}], result: {result} }}", string_literal(name))
        };
        let calls: Vec<String> = answers.calls.iter().map(call).collect();
        format!(
            "answers: {{ errors: {{ {} }}, calls: {{ {} }}, schemas: {} }}",
            errors.join(", "),
            calls.join(", "),
            string_literal(&answers.schemas)
        )
    }

    /// `export const waits: rt.Waits<World> = { ... };`: what the store keeps for the kernel.
    fn waits(&mut self, app: &AppModel, w: &Waits) {
        let (class, world) = (self.rt_type("Waits"), self.machine_type("World"));
        // An app that stays though nothing waits in it has no states of the kernel, and then nobody moves them.
        let kernel = if !w.states.is_empty() {
            self.file.value("src/program.ts", "kernelTable");
            "kernelTable"
        } else {
            "undefined"
        };
        let states: Vec<String> = w.states.iter().map(|s| self.kernel_state(s)).collect();
        let tasks: Vec<String> = w.tasks.iter().map(|t| self.task_body(t)).collect();
        let ask = |out: &mut Self, a: &Ask| {
            let params: Vec<String> = a.params.iter().map(|p| out.named(app, &p.name, p.ty)).collect();
            let result = out.declared_value(&app.types[a.result].declared);
            format!("{{ name: {}, params: [{}], result: {result} }}", string_literal(&a.name), params.join(", "))
        };
        let asks: Vec<String> = w.asks.iter().map(|a| ask(self, a)).collect();
        let journal = self.journal(app, &w.journal);
        self.file.blank();
        self.file.line("/** What waits and what falls due, and what the store keeps of it. */");
        self.file.line(format!(
            "export const waits: {class}<{world}> = {{ kernel: {kernel}, falls: {}, tasks: [{}], states: [{}], asks: [{}], journal: {journal} }};",
            w.falls,
            tasks.join(", "),
            states.join(", "),
            asks.join(", ")
        ));
    }

    /// `{ name: "why", type: rt.text }`.
    fn named(&mut self, app: &AppModel, name: &str, ty: TypeIndex) -> String {
        format!("{{ name: {}, type: {} }}", string_literal(name), self.declared_value(&app.types[ty].declared))
    }

    /// What the entries of a journal are read by.
    fn journal(&mut self, app: &AppModel, journal: &Journal) -> String {
        let entry = self.plan.lir.kernel.as_ref().map(|k| k.entry);
        let kind = |site: u32| entry.map_or("", |entry| variant_name(self.plan.lir, entry, site));
        let sites = (0..).zip(&journal.sites).filter_map(|(i, s)| Some((kind(i), s.as_ref()?)));
        let sites: Vec<(&str, &Site)> = sites.collect();
        let sites: Vec<String> = sites
            .into_iter()
            .map(|(kind, s)| {
                let gives = self.declared_value(&app.types[s.gives].declared);
                format!("{kind}: {{ name: {}, gives: {gives} }}", string_literal(&s.name))
            })
            .collect();
        let error = |out: &mut Self, e: &ErrorShape| {
            let fields: Vec<String> = e.fields.iter().map(|f| out.named(app, &f.name, f.ty)).collect();
            format!("{}: {{ named: {}, fields: [{}] }}", e.name, e.is_named, fields.join(", "))
        };
        let errors: Vec<String> = journal.errors.iter().map(|e| error(self, e)).collect();
        format!("{{ sites: {{ {} }}, errors: {{ {} }} }}", sites.join(", "), errors.join(", "))
    }

    /// A task as its app's store sees it.
    fn task_body(&self, t: &TaskShape) -> String {
        let lir = self.plan.lir;
        let (id, body) = (string_literal(&lir.rule(t.task).info.qualified), string_literal(&t.body));
        let runs = self.plan.state(t.runs);
        // The names that `expand` gives the fields of a run.
        let [end, number] = ["end", "number"].map(|name| match &lir.state(t.runs).ty {
            LTy::Map(_, run) => self.plan.field_named(run, name),
            _ => UNPRINTED,
        });
        format!(
            "{{ task: {id}, body: {body}, living: (w) => w.{runs}.values().filter((r) => r.{end}.kind === \"Live\").map((r) => r.{number}) }}"
        )
    }

    /// A state of the kernel, which the program as data does not name.
    fn kernel_state(&mut self, s: &StateShape) -> String {
        let state = self.plan.lir.state(s.id);
        let (property, ty) = (self.plan.state(s.id), self.type_text(&state.ty));
        format!(
            "{{ name: {}, prop: {}, type: {}, set: (w, v) => {{ w.{property} = v as {ty}; }} }}",
            string_literal(&s.key),
            string_literal(property),
            self.type_value(&state.ty),
        )
    }
}

/// `wanted: { "m.fill": { price: "Price, such as 2.50EUR" } }`, where somebody calls by words.
fn wanted(of: &Wanted) -> Option<String> {
    let words = |of: &[(String, String)]| {
        let one = |(name, w): &(String, String)| format!("{name}: {}", string_literal(w));
        of.iter().map(one).collect::<Vec<_>>().join(", ")
    };
    let calls: Vec<String> =
        of.iter().map(|(rule, of)| format!("{}: {{ {} }}", string_literal(rule), words(of))).collect();
    (!calls.is_empty()).then(|| format!("wanted: {{ {} }}", calls.join(", ")))
}

fn hidden(h: &Hidden) -> String {
    let names = |names: &[String]| names.iter().map(|n| string_literal(n)).collect::<Vec<_>>().join(", ");
    let calls: Vec<String> =
        h.calls.iter().map(|(rule, of)| format!("{}: [{}]", string_literal(rule), names(of))).collect();
    format!("hidden: {{ world: {}, calls: {{ {} }} }}", h.world, calls.join(", "))
}

fn stored(s: &StateShape) -> String {
    format!("{{ state: {}, key: {} }}", string_literal(&s.qualified), string_literal(&s.key))
}

/// `src/main.ts`: the app, the program and the libraries, handed to the first, which runs the app.
fn main_file(plan: &Plan<'_>, app: &AppModel, runtimes: &Runtimes) -> Result<Printed, Vec<Diag>> {
    let mut out = Out::new(plan, "src/main.ts", &format!(" from app {}: the entry point.", app.qualified), None);
    out.file.value("src/app.ts", "app");
    out.file.value("src/program.ts", "program");
    let mut names = Vec::new();
    for runtime in runtimes.all() {
        let name = camel(&runtime.library);
        // The runtime of an app in which something waits is a function of what does.
        match runtime.of_waits("index.ts").filter(|_| app.waits.is_some()) {
            Some(index) => {
                out.file.value(&format!("src/lib/{}/{index}", runtime.library), &name);
                out.file.value("src/app.ts", "waits");
                names.push(format!("{name}(waits)"));
            }
            None => {
                out.file.value(&format!("src/lib/{}/index.ts", runtime.library), &name);
                names.push(name);
            }
        }
    }
    for runtime in runtimes.apart(plan.lir, app) {
        let name = format!("{}Calls", camel(&runtime.library));
        out.file.value(&format!("src/lib/{}/{}", runtime.library, runtime.of_calls("index.ts")), &name);
        names.push(name);
    }
    let start = out.rt("start");
    out.file.line(format!("{start}(app, program, [{}]);", names.join(", ")));
    out.finish()
}

fn scripts(files: &mut Project, app: &AppModel, runtimes: &Runtimes) {
    let bin = &runtimes.executable;
    let from = format!("# Generated by spec-lang build from app {}. {DO_NOT_EDIT}", app.qualified);
    let mut build = format!(
        "#!/usr/bin/env bash\n{from}\n# Builds the standalone executable dist/{bin}.\nset -euo pipefail\ncd \"$(dirname \"$0\")/..\"\n"
    );
    for runtime in runtimes.all() {
        let file = |file| gate::word(&format!("src/lib/{}/{file}", runtime.library)) + "\n";
        build.extend(runtime.get("build").map(file));
    }
    build.push_str(&format!(
        "bun build --compile --minify --bytecode --no-compile-autoload-dotenv --no-compile-autoload-bunfig src/main.ts --outfile dist/{bin}\n"
    ));
    files.script("bin/build", build);
    // `bin/test` has asked what test/checks.test.ts asks.
    let is_runtimes = |path: &&str| path.ends_with(".test.ts") && *path != "test/checks.test.ts";
    let tests: Vec<String> = files.files().map(|f| f.path.as_str()).filter(is_runtimes).map(gate::word).collect();
    let of_runtimes = if tests.is_empty() {
        String::new()
    } else {
        format!(
            "\n# The runtimes' own tests, each by itself: `bun test` says nothing of a file that is not there. The limit judges no\n# speed.\nfor tests in {}; do bun test --timeout 60000 \"./$tests\"; done\n",
            tests.join(" ")
        )
    };
    files.script(
        "bin/check",
        format!(
            "#!/usr/bin/env bash\n{from}\n# The whole gate: lint and format, types, build, the program's checks, the runtimes' tests.\nset -euo pipefail\ncd \"$(dirname \"$0\")/..\"\nbun install --frozen-lockfile\nbunx biome check --error-on-warnings .\nbunx tsc --noEmit -p .\nbin/build\n{}\n{}{of_runtimes}",
            gate::starts(runtimes, &format!("dist/{bin}")),
            gate::CHECKS
        ),
    );
}
