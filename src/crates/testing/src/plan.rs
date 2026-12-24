//! Which checks a program has and what each is called, known without running one. The LIR evaluator and every printed
//! program use the same names.

use crate::property::Subject;
use crate::report::Kind;
use spec_lang_engine::display::show_ty;
use spec_lang_ir::*;
use spec_lang_syntax::Span;

/// One check of a program. Like an id, it means something only in the program it is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Check {
    /// A row of a `@cases`, by its place in the table.
    Row(Table, usize),
    /// A test without parameters.
    Test(TestId),
    /// A test with parameters, which are drawn.
    Property(TestId),
    Law(LawId),
}

/// What a `@cases` stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Table {
    Fn(FnId),
    Test(TestId),
}

/// Every declaration that has checks, in the order a report lists them.
pub fn plan(prog: &Program) -> Vec<DeclRef> {
    let mut modules: Vec<&Module> = prog.modules.iter().skip(1).collect();
    modules.sort_by(|a, b| a.name.cmp(&b.name));
    let decls = modules.into_iter().flat_map(|m| m.decls.iter().copied());
    decls.filter(|d| !checks_of(prog, *d).is_empty()).collect()
}

/// Every check, in the order a report lists them.
pub fn checks(prog: &Program) -> Vec<Check> {
    plan(prog).into_iter().flat_map(|d| checks_of(prog, d)).collect()
}

/// The checks of `d`, in source order.
pub fn checks_of(prog: &Program, d: DeclRef) -> Vec<Check> {
    let rows = |table: Table| (0..table.rows(prog).len()).map(|i| Check::Row(table, i)).collect();
    match d {
        DeclRef::Fn(f) => rows(Table::Fn(f)),
        DeclRef::Test(t) if !prog.test(t).cases.is_empty() => rows(Table::Test(t)),
        DeclRef::Test(t) if prog.test(t).params.is_empty() => vec![Check::Test(t)],
        DeclRef::Test(t) => vec![Check::Property(t)],
        DeclRef::Law(l) => vec![Check::Law(l)],
        _ => Vec::new(),
    }
}

/// The rows of the `@cases` of `d`, as they stand in the source.
pub fn rows_of(prog: &Program, d: DeclRef) -> Vec<Span> {
    let table = match d {
        DeclRef::Fn(f) => Table::Fn(f),
        DeclRef::Test(t) => Table::Test(t),
        _ => return Vec::new(),
    };
    table.rows(prog).iter().map(|row| row.span).collect()
}

impl Table {
    pub(crate) fn rows(self, prog: &Program) -> &[Case] {
        match self {
            Table::Fn(f) => &prog.func(f).cases,
            Table::Test(t) => &prog.test(t).cases,
        }
    }
}

impl Check {
    /// The declaration it is of.
    pub fn decl(self) -> DeclRef {
        match self {
            Check::Row(Table::Fn(f), _) => DeclRef::Fn(f),
            Check::Row(Table::Test(t), _) | Check::Test(t) | Check::Property(t) => DeclRef::Test(t),
            Check::Law(l) => DeclRef::Law(l),
        }
    }

    /// What it runs with drawn values, when it does no more than that.
    pub(crate) fn of_values(self, prog: &Program) -> Option<Subject> {
        match self {
            Check::Property(t) => Some(Subject::Test(t)),
            Check::Law(l) if prog.law(l).trace().is_none() => Some(Subject::Law(l)),
            Check::Row(..) | Check::Test(_) | Check::Law(_) => None,
        }
    }

    /// Whether it is run many times over, and what it gives is put together from those runs.
    pub(crate) fn is_sampled(self) -> bool {
        matches!(self, Check::Property(_) | Check::Law(_))
    }

    pub fn kind(self) -> Kind {
        match self {
            Check::Row(..) => Kind::Case,
            Check::Test(_) => Kind::Test,
            Check::Property(_) => Kind::Property,
            Check::Law(_) => Kind::Law,
        }
    }

    /// Its declaration, `todo.laws.next_only_grows`; of a row the row too, `todo.board.add case[0]`.
    pub fn name(self, prog: &Program) -> String {
        let decl = prog.qualified(prog.info(self.decl()));
        match self {
            Check::Row(_, i) => format!("{decl} {}", at_row(i)),
            Check::Test(_) | Check::Property(_) | Check::Law(_) => decl,
        }
    }

    /// What is checked, in source terms: the row as it is written, `"milk" -> true`, or the parameters.
    pub fn label(self, prog: &Program) -> String {
        let text = match self {
            Check::Row(table, i) => prog.snippet(table.rows(prog)[i].span).to_string(),
            Check::Test(_) => String::new(),
            Check::Property(t) => params(prog, &prog.test(t).params),
            Check::Law(l) => params(prog, &prog.law(l).params),
        };
        text.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ")
    }
}

/// Where in its declaration a row is.
pub(crate) fn at_row(i: usize) -> String {
    format!("case[{i}]")
}

fn params(prog: &Program, params: &[Param]) -> String {
    let each: Vec<String> = params.iter().map(|p| format!("{}: {}", p.name, show_ty(prog, &p.ty))).collect();
    format!("({})", each.join(", "))
}
