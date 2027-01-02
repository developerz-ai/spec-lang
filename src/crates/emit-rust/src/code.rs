//! A printed expression and what the printer must know to place it: statements that run before it, whether it
//! is a place (read with `.clone()`), whether it touches the machine, whether it can fail. Argument lists keep
//! the LIR's left-to-right order: an argument whose evaluation must come before a later one's is bound first.

use crate::cx::Cx;
use crate::kernel::Caller;
use crate::undo::Root;
use spec_lang_ir::ModuleId;
use spec_lang_lir::LTy;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default)]
pub struct Code {
    /// Statements to run first, in order.
    pub pre: Vec<String>,
    pub text: String,
    /// A place: a local, a field of one, a state. Its owned value needs `.clone()` unless `Copy`. One that is behind a
    /// reference, a parameter that is lent or an item of a list, is written `*x`.
    pub place: bool,
    /// Usable as an operand without parentheses.
    pub atomic: bool,
    /// Mentions the machine `m`.
    pub m: bool,
    /// Can halt (contains `?` or `return Err`).
    pub fail: bool,
    /// A literal or a local: evaluating it has no effect and cannot fail.
    pub simple: bool,
    /// A place of a `Copy` type: read without `.clone()`.
    pub copy: bool,
    /// A local of one's own, or a part of it, that nothing reads after this: who keeps the value takes it.
    pub last: bool,
    /// Of a question, the text that asks the opposite, where Rust has an operator for it.
    pub not: Option<String>,
    /// The locals that it writes to, by their Rust names: `{ let given = clear(&xs)?; xs = given.1; given.0 }` does.
    pub writes: Vec<String>,
}

impl Code {
    pub fn lit(text: impl Into<String>) -> Self {
        Code { text: text.into(), atomic: true, simple: true, ..Code::default() }
    }

    /// A value computed by `text`.
    pub fn val(text: impl Into<String>) -> Self {
        Code { text: text.into(), atomic: true, ..Code::default() }
    }

    pub fn op(text: impl Into<String>) -> Self {
        Code { text: text.into(), atomic: false, ..Code::default() }
    }

    pub fn with(mut self, from: &[&Code]) -> Self {
        for c in from {
            self.m |= c.m;
            self.fail |= c.fail;
        }
        self
    }

    pub fn m(mut self, m: bool) -> Self {
        self.m |= m;
        self
    }

    pub fn failing(mut self) -> Self {
        self.fail = true;
        self
    }

    /// The reference it is behind: `x` of `*x`.
    fn behind(&self) -> Option<&str> {
        let reference = self.text.strip_prefix('*')?;
        let is_one = |e: &syn::Expr| matches!(e, syn::Expr::Unary(u) if matches!(u.op, syn::UnOp::Deref(_)));
        syn::parse_str(&self.text).is_ok_and(|e| is_one(&e)).then_some(reference)
    }

    /// The text as an operand: parenthesised unless nothing binds tighter.
    pub fn operand(&self) -> String {
        if self.atomic || self.behind().is_some() { self.text.clone() } else { format!("({})", self.text) }
    }

    /// The text beside a `==`: what is compared is not copied for it.
    pub fn compared(&self) -> String {
        match self.text.strip_suffix(".to_owned()") {
            Some(lent) if self.atomic => format!("*{lent}"),
            _ => self.operand(),
        }
    }

    /// The text before a `.`, through which Rust looks at what is behind a reference.
    pub fn receiver(&self) -> String {
        self.behind().map_or_else(|| self.operand(), str::to_string)
    }

    /// A shared reference to the value.
    pub fn reference(&self) -> String {
        self.behind().map_or_else(|| format!("&{}", self.operand()), str::to_string)
    }

    /// The value for one who keeps it: a copy of what is at a place.
    pub fn taken(&self) -> String {
        match self.behind() {
            _ if !self.place || self.copy => self.text.clone(),
            None if self.last => self.text.clone(),
            Some(reference) => format!("{reference}.to_owned()"),
            None => format!("{}.clone()", self.operand()),
        }
    }

    /// The text at the end of a block or in an arm. What only begins with a block, as `match x { .. } == y` does, would
    /// end with that block there.
    pub fn at_end(&self) -> String {
        let begins = || ["match ", "if ", "{"].iter().any(|w| self.text.starts_with(w));
        if !self.atomic && begins() && syn::parse_str(&self.text).is_ok_and(|e| ends_early(&e)) {
            return format!("({})", self.text);
        }
        self.text.clone()
    }

    /// The statements and the value as one Rust expression.
    pub fn seal(&self) -> String {
        if self.pre.is_empty() { self.text.clone() } else { format!("{{ {} {} }}", self.pre.join(" "), self.at_end()) }
    }

    pub fn sealed(&self) -> Code {
        Code { pre: Vec::new(), text: self.seal(), atomic: self.atomic || !self.pre.is_empty(), ..self.clone() }
    }
}

/// How a local that is lent holds its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum As {
    /// `&str`, `&[T]`: a parameter that is a text or a list.
    Slice,
    /// `&T`: any other, and an item of a collection.
    Whole,
}

impl As {
    /// A parameter of type `t`.
    pub fn of(t: &LTy) -> As {
        if matches!(t, LTy::Text | LTy::List(_)) { As::Slice } else { As::Whole }
    }
}

/// Where a `return` goes.
#[derive(Clone, Debug)]
pub enum Target {
    /// Out of the Rust function or closure: `return Ok(v)`.
    Fn,
    /// Out of a labelled block: `break 'l v`.
    Label(String),
}

/// The printer of one declaration's body.
#[derive(Debug)]
pub struct Fx<'c, 'a> {
    pub cx: &'c mut Cx<'a>,
    /// The module whose file this is (`None`: a crate-root file).
    pub module: Option<ModuleId>,
    /// Whether `m` is in scope.
    pub has_m: bool,
    /// Every local name of the body: a call of a same-module item by such a name is written `self::name`.
    pub locals: BTreeSet<String>,
    pub targets: Vec<Target>,
    /// The locals that are lent, by their Rust names.
    pub lent: BTreeMap<String, As>,
    /// The locals that hold references to the items of a list (`picks.rs`), by their Rust names.
    pub picks: BTreeSet<String>,
    /// Whether what the function gives is what its value holds: a `Time` as its `Int` (`value.rs`).
    pub gives_stored: bool,
    /// The statement being printed is the last of a function: what it gives is the value, without `return`.
    pub ends: bool,
    /// Whether an `Int` literal says its type, for nothing around it does: `(2_i128, true).show()`.
    pub spells_ints: bool,
    /// Whether the place of what is printed says of what type that is: a parameter, a field, a `let`. Where it does not,
    /// a `none` says it, `Opt::<bool>::None`, as `Vec::<bool>::new()` always does.
    pub is_told: bool,
    /// The same of what the statements at hand give back.
    pub gives_told: bool,
    pub caller: Caller,
    /// The locals that the statements printed so far write to, as often as they do, by their Rust names.
    pub written: Vec<String>,
    /// The local that stands for a part of a pretend's state and is not copied: what is written to it is written there.
    pub kept: Option<(String, Root)>,
    tmp: usize,
    label: usize,
}

impl<'c, 'a> Fx<'c, 'a> {
    pub fn new(cx: &'c mut Cx<'a>, module: Option<ModuleId>, has_m: bool) -> Self {
        let targets = vec![Target::Fn];
        Fx {
            cx,
            module,
            has_m,
            locals: BTreeSet::new(),
            lent: BTreeMap::new(),
            picks: BTreeSet::new(),
            targets,
            gives_stored: false,
            ends: false,
            spells_ints: false,
            is_told: true,
            gives_told: true,
            caller: Caller::default(),
            written: Vec::new(),
            kept: None,
            tmp: 0,
            label: 0,
        }
    }

    pub fn tmp(&mut self) -> String {
        self.tmp += 1;
        format!("tmp{}", self.tmp)
    }

    pub fn label(&mut self) -> String {
        self.label += 1;
        format!("'b{}", self.label)
    }

    pub fn ty(&self, t: &LTy) -> String {
        self.cx.ty(t, self.module)
    }

    /// The owned value: places are cloned unless `Copy`.
    pub fn owned(&self, c: Code, t: &LTy) -> Code {
        if c.place && !self.cx.copy(t) {
            Code { text: c.taken(), place: false, atomic: true, simple: false, ..c }
        } else {
            Code { place: false, ..c }
        }
    }

    /// Prepares arguments evaluated left to right for one call. Statements of later arguments move ahead of
    /// earlier ones, so an earlier argument that is not simple is bound to a temporary first; with `callee_m`
    /// (the callee takes `m` first), every argument that touches `m` is bound too. Returns the statements and the
    /// arguments, now free of statements.
    pub fn args(&mut self, items: Vec<Code>, callee_m: bool) -> (Vec<String>, Vec<Code>) {
        // A part of the world that is only looked at is in nobody's way, unless the callee may write to it.
        let looks = |c: &Code| c.place && c.pre.is_empty() && !c.fail && !c.text.contains('(') && !callee_m;
        let gone: Vec<bool> = (0..items.len())
            .map(|i| given_away(&items[i], &items[i + 1..]) || written_to(&items[i], &items[i + 1..]))
            .collect();
        let last = items.iter().rposition(|c| !c.pre.is_empty() || c.m && !looks(c));
        // What is bound is read ahead of the call, so what stands before it has to be too.
        let last = last.max(gone.iter().rposition(|gone| *gone));
        let mut pre = Vec::new();
        let mut out = Vec::with_capacity(items.len());
        for (i, mut c) in items.into_iter().enumerate() {
            let before_last = last.is_some_and(|l| i < l);
            let hoist = (before_last && !(c.simple && c.pre.is_empty() && !c.m))
                || (last == Some(i) && callee_m && c.m)
                || gone[i];
            pre.append(&mut c.pre);
            if hoist {
                let t = self.tmp();
                pre.push(format!("let {t} = {};", c.taken()));
                out.push(Code { text: t, simple: true, atomic: true, ..Code::default() });
            } else {
                out.push(c);
            }
        }
        (pre, out)
    }

    /// A call `path(m?, args)?`; `args` are owned already.
    pub fn call(&mut self, path: String, callee_m: bool, args: Vec<Code>) -> Code {
        self.call_lending(path, callee_m, args, &[])
    }

    /// The same, where argument `i` is only lent when `lent[i]`: such a one may still be a place.
    pub fn call_lending(&mut self, path: String, callee_m: bool, args: Vec<Code>, lent: &[bool]) -> Code {
        let any_m = args.iter().any(|a| a.m);
        let (pre, args) = self.args(args, callee_m);
        let is_lent = |i: usize| lent.get(i).is_some_and(|l| *l);
        let given = |(i, a): (usize, &Code)| if is_lent(i) { self.lend(a) } else { a.text.clone() };
        let mut list: Vec<String> = args.iter().enumerate().map(given).collect();
        if callee_m {
            list.insert(0, "m".into());
        }
        Code {
            pre,
            text: format!("{path}({})?", list.join(", ")),
            atomic: true,
            m: callee_m || any_m,
            fail: true,
            ..Code::default()
        }
    }
}

/// The text before an operator, or before a `[`. After a `match`, an `if` or a block Rust ends the statement that begins
/// with one, so there it stands in parentheses.
pub fn before(text: String) -> String {
    let is_block = text.ends_with('}') && ["match ", "if ", "{"].iter().any(|start| text.starts_with(start));
    if is_block { format!("({text})") } else { text }
}

/// An `Int` as a field of 64 bits keeps it (`Cx::is_word`): what the type of the field lets in fits.
pub fn word(value: &str) -> String {
    format!("rt::word::fit::<i64>({value})?")
}

/// The `Int` that such a field holds.
pub fn of_word(field: &str) -> String {
    format!("Int::from({field})")
}

/// The two sides of a comparison as words, where one is the `Int` of such a field and the other is one too, or a literal.
pub fn as_words(a: &str, b: &str) -> Option<(String, String)> {
    let field = |text: &str| {
        let field = text.strip_prefix("Int::from(")?.strip_suffix(')')?;
        let is_place = field.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '#'));
        is_place.then(|| field.to_string())
    };
    // A literal past 32 bits says that it is an `Int`.
    let literal = |text: &str| {
        let digits = text.strip_prefix('-').unwrap_or(text);
        (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())).then(|| text.to_string())
    };
    match (field(a), field(b)) {
        (Some(a), Some(b)) => Some((a, b)),
        (Some(a), None) => Some((a, literal(b)?)),
        (None, Some(b)) => Some((literal(a)?, b)),
        (None, None) => None,
    }
}

/// Whether `c` stands for a part of a local, as `x.no` does, that the statements of a later argument read: they run first
/// and may give all of it away.
fn given_away(c: &Code, later: &[Code]) -> bool {
    let Some((local, _)) = c.text.trim_start_matches(['&', '*', '(']).split_once('.') else {
        return false;
    };
    let is_name = local.starts_with(|c: char| c.is_alphabetic() || c == '_');
    c.simple && is_name && later.iter().flat_map(|c| &c.pre).any(|s| uses(s, local))
}

/// Whether `c` is a local, or a part of one, that a later argument writes to: it is what was there before.
fn written_to(c: &Code, later: &[Code]) -> bool {
    (c.place || c.simple) && later.iter().flat_map(|c| &c.writes).any(|local| uses(&c.text, local))
}

/// A condition without the parentheses around all of it: behind `if` nothing is on either side.
pub fn without_parens(text: &str) -> &str {
    let inner = text.strip_prefix('(').and_then(|t| t.strip_suffix(')'));
    inner.filter(|_| matches!(syn::parse_str(text), Ok(syn::Expr::Paren(_)))).unwrap_or(text)
}

/// Whether an operator follows a block that the expression begins with. A `.` or a `?` behind it goes on with it.
fn ends_early(e: &syn::Expr) -> bool {
    use syn::Expr::{Binary, Block, Cast, If, Match};
    let (Binary(syn::ExprBinary { left: first, .. }) | Cast(syn::ExprCast { expr: first, .. })) = e else {
        return false;
    };
    matches!(**first, Block(_) | If(_) | Match(_)) || ends_early(first)
}

/// Whether an operator beside this value takes all of it and no part: a name, a literal, a call.
pub fn stands(text: &str) -> bool {
    use syn::Expr::{Call, Lit, Macro, MethodCall, Path};
    matches!(syn::parse_str(text), Ok(Call(_) | Lit(_) | Macro(_) | MethodCall(_) | Path(_)))
}

/// A text as Rust writes it. Before a digit a zero is `\x00`: `\01` reads like one number.
pub fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for (i, part) in text.split('\0').enumerate() {
        if i > 0 {
            out += if part.starts_with(|c: char| c.is_ascii_digit()) { "\\x00" } else { "\\0" };
        }
        let written = format!("{part:?}");
        out += &written[1..written.len() - 1];
    }
    out + "\""
}

/// `Ok(text)`, or what is asked when `text` is `x?` or a block that ends with it: `Ok(f(x)?)` is `f(x)`. Of a failure or
/// a hole, what it returns.
pub fn ok(text: &str) -> String {
    let text = alone(text).unwrap_or(text);
    if let Some(outcome) = text.strip_prefix("return ") {
        return outcome.to_string();
    }
    if matches!(syn::parse_str(text), Ok(syn::Expr::ForLoop(_) | syn::Expr::While(_))) {
        return format!("{{ {text} Ok(()) }}");
    }
    if let Some(statements) = text.trim_end().strip_suffix('}')
        && matches!(syn::parse_str(text), Ok(syn::Expr::Block(b)) if b.label.is_none() && gives_nothing(&b.block))
    {
        return format!("{statements} Ok(()) }}");
    }
    if let Some(asked) = text.trim_end().strip_suffix('}').and_then(|t| t.trim_end().strip_suffix('?'))
        && matches!(syn::parse_str(text), Ok(syn::Expr::Block(b)) if b.label.is_none() && ends_asked(&b.block))
    {
        return format!("{asked} }}");
    }
    match text.strip_suffix('?') {
        Some(asked) if matches!(syn::parse_str(text), Ok(syn::Expr::Try(_))) => asked.to_string(),
        _ => format!("Ok({text})"),
    }
}

/// What a block holds that has no statement, `x.a` of `{ x.a }`.
fn alone(text: &str) -> Option<&str> {
    let inner = text.trim().strip_prefix('{')?.strip_suffix('}')?;
    let is_alone = |b: &syn::ExprBlock| b.label.is_none() && matches!(b.block.stmts[..], [syn::Stmt::Expr(_, None)]);
    matches!(syn::parse_str(text), Ok(syn::Expr::Block(b)) if is_alone(&b)).then(|| inner.trim())
}

/// Whether the block gives what is asked: `{ let a = f(); g(&a)? }`.
fn ends_asked(b: &syn::Block) -> bool {
    matches!(b.stmts.last(), Some(syn::Stmt::Expr(syn::Expr::Try(_), None)))
}

/// What a function ends with that gives `text`, of this type. An `if` or a `match` that gives nothing is a statement.
pub fn given(text: &str, ty: &LTy) -> String {
    let asks = text.starts_with("match ") || text.starts_with("if ");
    if *ty == LTy::Unit && asks { format!("{text}; Ok(())") } else { ok(text) }
}

/// Whether the block is of statements alone.
fn gives_nothing(b: &syn::Block) -> bool {
    match b.stmts.last() {
        Some(syn::Stmt::Expr(e, end)) => {
            let ended = matches!(e, syn::Expr::ForLoop(_) | syn::Expr::While(_))
                || matches!(e, syn::Expr::If(i) if i.else_branch.is_none());
            end.is_some() || ended
        }
        Some(syn::Stmt::Local(_)) => true,
        _ => false,
    }
}

/// The outcome of an expression as an `R`, whatever ends it: the call itself, or a closure that catches each `?`.
pub fn caught(c: &Code) -> String {
    let text = ok(&c.seal());
    let ends = ["?", "return", "break"].iter().any(|w| text.contains(w));
    if ends { format!("rt::catch(|| {text})") } else { text }
}

/// Whether `text` reads the name: the word itself, not in a string literal, nor a field (`x.name`) or a path segment
/// (`a::name`). A `_` is no name.
pub fn uses(text: &str, name: &str) -> bool {
    if name == "_" {
        return false;
    }
    let (mut quoted, mut escaped, mut from) = (false, false, 0);
    for (i, c) in text.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' if quoted => (quoted, from) = (false, i + 1),
            '"' => {
                if names(&text[from..i], name) {
                    return true;
                }
                quoted = true;
            }
            _ => {}
        }
    }
    !quoted && names(&text[from..], name)
}

fn names(text: &str, name: &str) -> bool {
    let b = text.as_bytes();
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'#' || c >= 0x80;
    let mut from = 0;
    while let Some(i) = text[from..].find(name) {
        let at = from + i;
        let end = at + name.len();
        let before = at.checked_sub(1).map(|j| b[j]);
        let field = before == Some(b'.') && at.checked_sub(2).is_none_or(|j| b[j] != b'.');
        // `name: value` labels a field or declares a local; it reads neither.
        let label = b.get(end) == Some(&b':') && b.get(end + 1) != Some(&b':');
        if !field && !label && !before.is_some_and(|c| word(c) || c == b':') && !b.get(end).copied().is_some_and(word) {
            return true;
        }
        from = end;
    }
    false
}

/// A `match` as a statement, of these patterns, each with what it does: an expression, or statements. `rest`: for any
/// other value there is nothing to do. One pattern alone is an `if let` in Rust, or a `let` when every value has it.
pub fn match_stmt(on: &str, arms: &[(String, String)], rest: bool) -> String {
    let ended = |does: &str| if does.ends_with([';', '}']) { does.to_string() } else { format!("{does};") };
    match arms {
        [] => String::new(),
        [(pat, does)] if rest => format!("if let {pat} = {on} {{ {} }}", ended(does)),
        [(pat, does)] => format!("let {pat} = {on}; {}", ended(does)),
        _ => {
            let arm = |(pat, does): &(String, String)| {
                if does.ends_with([';', '}']) { format!("{pat} => {{ {does} }}") } else { format!("{pat} => {does},") }
            };
            let arms: Vec<String> = arms.iter().map(arm).collect();
            format!("match {on} {{ {} {} }}", arms.join(" "), if rest { "_ => {}" } else { "" })
        }
    }
}

/// A parameter or local as it is declared: `_x` when the code after it never reads it, unless it says so itself.
pub fn declared(name: &str, text: &str) -> String {
    if name.starts_with('_') || uses(text, name) {
        name.to_string()
    } else {
        format!("_{}", name.trim_start_matches("r#"))
    }
}

/// A parameter list with the names `body` never reads marked as such.
pub fn params(list: &[String], body: &str) -> String {
    let one = |p: &String| match p.split_once(": ") {
        Some((n, t)) => format!("{}: {t}", declared(n, body)),
        None => p.clone(),
    };
    list.iter().map(one).collect::<Vec<_>>().join(", ")
}
