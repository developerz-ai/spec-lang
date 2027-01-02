//! What every part of the printer shares: the program, its Ruby names, and the scope of the declaration
//! being printed (which module the text stands in, which locals exist and what Ruby calls them).

use crate::names::{self, Names};
use spec_lang_diag::Diag;
use spec_lang_emit::Scopes;
use spec_lang_emit::project::location;
use spec_lang_ir::{ModuleId, TypeId};
use spec_lang_lir::facts::{Facts, Grown};
use spec_lang_lir::names::free;
use spec_lang_lir::node::PlaceRoot;
use spec_lang_lir::{Info, Lir};
use spec_lang_syntax::Span;

/// The module of core's own types.
pub(crate) const CORE: ModuleId = ModuleId(0);

pub(crate) type R<T> = Result<T, Diag>;

#[derive(Debug)]
pub(crate) struct Gen<'a> {
    pub(crate) lir: &'a Lir,
    pub(crate) facts: Facts,
    pub(crate) grown: Grown,
    pub(crate) names: Names,
}

impl<'a> Gen<'a> {
    pub(crate) fn new(lir: &'a Lir) -> Self {
        Gen { lir, facts: Facts::of(lir), grown: Grown::of(lir), names: Names::new(lir) }
    }

    /// `todo/board.slg:13`.
    pub(crate) fn at(&self, span: Span) -> String {
        location(self.lir, span)
    }

    /// `todo/board.slg`, the file a declaration of the module is in.
    pub(crate) fn source(&self, declared: &Info) -> String {
        let at = self.at(declared.span);
        at.rsplit_once(':').map_or(at.clone(), |(path, _)| path.to_string())
    }

    pub(crate) fn type_path(&self, t: TypeId) -> Vec<String> {
        let mut path = self.names.module(self.lir.ty(t).info.module).to_vec();
        path.push(self.names.type_const(t).to_string());
        path
    }

    pub(crate) fn unsupported(&self, span: Span, what: impl std::fmt::Display) -> Diag {
        Diag::unsupported(span, format!("{what} (the Ruby printer)"))
    }
}

/// What is known of a local beside its name.
#[derive(Debug, Default)]
struct Bound {
    /// It can hold another value later (a `var`, or a `let` in a `while` body): a lambda that captures one must copy it.
    changes: bool,
    /// Nobody else has the collection it holds, so a statement changes it where it is ([`Grown`]).
    owns: bool,
}

/// The scope of one printed declaration.
#[derive(Debug)]
pub(crate) struct Fx<'a> {
    pub(crate) g: &'a Gen<'a>,
    /// The module whose `module ... end` the text stands in.
    pub(crate) module: Option<ModuleId>,
    /// The text is a method of that module, so its other methods are called without a receiver.
    pub(crate) bare: bool,
    /// Constant paths start at `::` (inside a sum's module, where a variant may share a type's name).
    pub(crate) rooted: bool,
    /// What every `return` value is checked against.
    pub(crate) result_check: Option<String>,
    scopes: Scopes<Bound>,
    /// The names of the `let`s whose values are being written. Ruby has each in sight in its own value already, so a block
    /// there that assigned one would change it.
    unfinished: Vec<String>,
    pub(crate) whiles: u32,
    /// A call of a rule is one from outside every rule, which the machine performs: in a test and in the body of a task,
    /// when the program has a kernel.
    pub(crate) outside_rules: bool,
    /// The body of a task.
    pub(crate) in_task: bool,
    /// Parameters the prologue already checked, with the type they met.
    pub(crate) proved: Vec<(String, spec_lang_lir::DTy)>,
}

impl<'a> Fx<'a> {
    /// Text inside `module`, as one of its methods.
    pub(crate) fn method(g: &'a Gen<'a>, module: ModuleId) -> Self {
        Fx {
            g,
            module: Some(module),
            bare: true,
            rooted: false,
            result_check: None,
            scopes: Scopes::new(""),
            unfinished: Vec::new(),
            whiles: 0,
            outside_rules: false,
            in_task: false,
            proved: Vec::new(),
        }
    }

    /// Text inside `module` but not a method of it (a record's body).
    pub(crate) fn inside(g: &'a Gen<'a>, module: ModuleId) -> Self {
        Fx { bare: false, ..Fx::method(g, module) }
    }

    /// Text outside every module of the program (the registry, the checks).
    pub(crate) fn outside(g: &'a Gen<'a>) -> Self {
        Fx { module: None, bare: false, ..Fx::method(g, ModuleId(0)) }
    }

    pub(crate) fn const_path(&self, path: &[String]) -> String {
        let scope = self.module.map(|m| self.g.names.module(m));
        if let Some(scope) = scope
            && !self.rooted
            && path.len() > scope.len()
            && path.starts_with(scope)
        {
            return path[scope.len()..].join("::");
        }
        self.g.names.path_from(scope, path, self.rooted)
    }

    pub(crate) fn module_ref(&self, m: ModuleId) -> String {
        let scope = self.module.map(|m| self.g.names.module(m));
        self.g.names.path_from(scope, self.g.names.module(m), self.rooted)
    }

    pub(crate) fn type_ref(&self, t: TypeId) -> String {
        let info = &self.g.lir.ty(t).info;
        // Core's own types are the runtime's, by name; an instance of a generic one is printed.
        if info.module == CORE && info.args.is_empty() {
            format!("Spec::{}", info.name)
        } else {
            self.const_path(&self.g.type_path(t))
        }
    }

    pub(crate) fn variant_ref(&self, t: TypeId, tag: u32) -> String {
        let lir = self.g.lir;
        if t == lir.option_type {
            return if tag == spec_lang_ir::SOME_TAG { "Spec::Some".into() } else { "Spec::NONE".into() };
        }
        if t == lir.result_type {
            return if tag == spec_lang_ir::OK_TAG { "Spec::Ok".into() } else { "Spec::Err".into() };
        }
        format!("{}::{}", self.type_ref(t), self.g.names.variant_const(t, tag))
    }

    /// The method of a declaration, as this text calls it. `args` says whether parentheses follow.
    pub(crate) fn callee(&self, info: &Info, args: bool) -> String {
        let method = self.g.names.method(info);
        if self.bare && self.module == Some(info.module) {
            return if !args && self.scopes.is_taken(method) { format!("self.{method}") } else { method.to_string() };
        }
        format!("{}.{method}", self.module_ref(info.module))
    }

    /// Runs `f` in a scope Ruby has too: the body of a block or a lambda.
    pub(crate) fn in_block<T>(&mut self, f: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        self.scopes.push();
        let out = f(self);
        self.scopes.pop();
        out
    }

    /// Runs `f` in a scope only the source has, a branch: what it declares is a local of the Ruby text after it too.
    pub(crate) fn scoped<T>(&mut self, f: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        self.scopes.push();
        let out = f(self);
        self.scopes.merge();
        out
    }

    /// A new local made by an assignment: a `let`, a pattern's binding. One that nothing reads starts with `_`, which
    /// tells Ruby that this is meant.
    pub(crate) fn bind(&mut self, spec: &str, mutable: bool, read: bool) -> String {
        let name = self.assigned(spec, read);
        let changes = mutable || self.whiles > 0;
        self.scopes.bind(spec, &name, Bound { changes, ..Bound::default() })
    }

    /// The same for a `let`, which has its name before its value is written.
    pub(crate) fn bind_to<T>(
        &mut self,
        (spec, mutable, read): (&str, bool, bool),
        value: impl FnOnce(&mut Self) -> R<T>,
    ) -> R<(String, T)> {
        let name = self.assigned(spec, read);
        self.unfinished.push(name.clone());
        let value = value(self);
        self.unfinished.pop();
        let changes = mutable || self.whiles > 0;
        self.scopes.bind_as(spec, &name, Bound { changes, ..Bound::default() });
        Ok((name, value?))
    }

    fn assigned(&self, spec: &str, read: bool) -> String {
        let name = names::local(spec);
        self.assignable(&if read { name } else { format!("_{name}") })
    }

    /// `name`, numbered when an assignment to it would change another local.
    fn assignable(&self, name: &str) -> String {
        free(name, "", |n| self.scopes.is_taken(n) || self.unfinished.iter().any(|u| u == n))
    }

    /// A parameter of a block or a lambda. Nothing reads a `_`, so Ruby takes any number of them; `_2` is its own.
    pub(crate) fn bind_param(&mut self, spec: &str) -> String {
        if spec == "_" {
            return spec.to_string();
        }
        self.scopes.bind(spec, &names::local(spec), Bound::default())
    }

    /// A parameter of the declaration, by the name its signature and its calls have ([`names::params`]).
    pub(crate) fn bind_named(&mut self, spec: &str, ruby: &str) {
        self.scopes.bind_as(spec, ruby, Bound::default());
    }

    /// A name for a value the printer holds, unlike every local, and unlike a method of the module: `value = value.size`
    /// would read the local that it is about to make.
    pub(crate) fn fresh(&mut self, base: &str) -> String {
        let mut name = base.to_string();
        while self.module.is_some_and(|m| self.g.names.is_method(m, &name)) {
            name.insert_str(0, "the_");
        }
        let name = self.assignable(&name);
        self.scopes.fresh(&name)
    }

    pub(crate) fn lookup(&self, spec: &str, at: Span) -> R<String> {
        let local = self.scopes.lookup(spec);
        local
            .map(|l| l.text.clone())
            .ok_or_else(|| self.g.unsupported(at, format!("the local `{spec}` out of its scope")))
    }

    pub(crate) fn changes(&self, spec: &str) -> bool {
        self.scopes.lookup(spec).is_some_and(|l| l.data.changes)
    }

    /// The local `spec` has its collection for itself from here on.
    pub(crate) fn owns_from_here(&mut self, spec: &str) {
        self.scopes.lookup_mut(spec).into_iter().for_each(|l| l.data.owns = true);
    }

    pub(crate) fn owns(&self, root: &PlaceRoot) -> bool {
        matches!(root, PlaceRoot::Local(n) if self.scopes.lookup(n).is_some_and(|l| l.data.owns))
    }
}
