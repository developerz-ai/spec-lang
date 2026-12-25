//! The runtime every program printed by spec-lang's Rust printer shares: exact `Int`, text by code point, the
//! value order, `show`, failures and halts, the generator, and the check runner. It names no program: what it asks of
//! one is `program::Program`. A project of one program has it as a module, a project of several as a crate.
//! Meaning, primitive by primitive: `src/crates/lir/README.md` of spec-lang.

pub mod app;
pub mod budget;
pub mod close;
pub mod data;
pub mod digest;
pub mod draw;
mod expect;
pub mod fun;
pub mod int;
pub mod law;
pub mod list;
pub mod program;
pub mod report;
pub mod rng;
pub mod runner;
pub mod show;
pub mod text;
pub mod trace;
pub mod undo;

// A program has those of these that it uses.
pub mod ahead;
pub mod array;
pub mod asks;
pub mod atomic;
pub mod bytes;
pub mod chance;
pub mod choice;
pub mod contract;
pub mod date;
pub mod decimal;
pub mod draw_amount;
pub mod draw_bytes;
pub mod draw_date;
pub mod draw_float;
pub mod draw_text;
pub mod draw_time;
pub mod draw_url;
pub mod exact;
pub mod faults;
pub mod float;
pub mod follows;
pub mod id;
pub mod interval;
pub mod live;
pub mod memo;
pub mod owned;
pub mod pair;
pub mod pattern;
pub mod rate;
pub mod rounding;
pub mod task;
pub mod time;
pub mod token;
pub mod url;
pub mod wide;
pub mod word;
pub mod world;

use std::any::Any;
use std::cmp::Ordering;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

pub use expect::{assert, expect_fail, expect_value, row_fail, row_value};
pub use fun::Fun;
pub use show::Show;

/// The language's `Int`: exact. `i128` with every operation checked; a result outside it stops with `E-RUNTIME`
/// instead of wrapping (the engine's range; the language's is unbounded).
pub type Int = i128;

/// A refusal: an error name and its data, each value as `show` prints it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Failure {
    pub name: &'static str,
    pub data: Vec<String>,
    values: Values,
}

impl Failure {
    pub fn new(name: &'static str, data: Vec<String>) -> Self {
        Failure { name, data, values: Values(Vec::new()) }
    }

    /// With the values themselves, of an error whose data somebody reads.
    pub fn with(name: &'static str, data: Vec<Datum>) -> Self {
        let (shown, values) = data.into_iter().map(|d| (d.shown, d.value)).unzip();
        Failure { values: Values(values), ..Failure::new(name, shown) }
    }

    /// The value at this place of the data, of an error whose data somebody reads; `None` where it is no `T`.
    pub fn datum<T: 'static>(&self, at: usize) -> Option<&T> {
        self.values.0.get(at)?.downcast_ref()
    }
}

/// What a pattern reads of a failure. It says nothing that the data does not show, so it makes no difference.
#[derive(Clone, Debug)]
struct Values(Vec<Rc<dyn Any>>);

impl PartialEq for Values {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Values {}

impl PartialOrd for Values {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Values {
    fn cmp(&self, _: &Self) -> Ordering {
        Ordering::Equal
    }
}

impl Hash for Values {
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

/// `x` pulled into `lo..=hi`.
pub fn clamp<T: Ord>(x: T, lo: T, hi: T) -> R<T> {
    if lo > hi { Err(stop("E-CLAIM", "`clamp` with lo > hi")) } else { Ok(x.clamp(lo, hi)) }
}

/// Why evaluation gave no value. A pointer: every function of the program gives an `R`, and passes on far more values
/// than halts.
#[derive(Clone, Debug)]
pub struct Halt(Box<Why>);

#[derive(Clone, Debug)]
pub enum Why {
    /// A language failure: `else` handles it, a rule reports it as its refusal.
    Fail(Failure),
    /// Evaluation stopped; never handled.
    Stop { code: &'static str, message: String },
    /// A test step or `assert` did not hold (`F-TEST`).
    Check(String),
    /// A `?hole` (`F-BLOCKED`) or a foreign body (`B-FOREIGN`).
    Blocked { code: &'static str, message: String },
}

impl Halt {
    #[cold]
    fn new(why: Why) -> Self {
        Halt(Box::new(why))
    }

    pub fn why(&self) -> &Why {
        &self.0
    }

    /// The diagnostic code a check reports for this halt.
    pub fn code(&self) -> &'static str {
        match self.why() {
            Why::Fail(_) | Why::Check(_) => "F-TEST",
            Why::Stop { code, .. } | Why::Blocked { code, .. } => code,
        }
    }

    /// What ended it, for whoever runs the program: an error by its name only, for what it carries may be nobody's to read.
    pub fn message(&self) -> String {
        match self.why() {
            Why::Fail(f) => format!("failed with {}", f.name),
            Why::Check(m) | Why::Stop { message: m, .. } | Why::Blocked { message: m, .. } => m.clone(),
        }
    }
}

pub type R<T> = Result<T, Halt>;

/// `fail Name(data)`.
pub fn fail(name: &'static str, data: Vec<String>) -> Halt {
    Halt::new(Why::Fail(Failure::new(name, data)))
}

/// A value that a failure carries, and how it shows.
#[derive(Clone, Debug)]
pub struct Datum {
    shown: String,
    value: Rc<dyn Any>,
}

pub fn datum<T: Show + 'static>(value: T) -> Datum {
    Datum { shown: value.show(), value: Rc::new(value) }
}

/// `fail Name(data)` of an error whose data somebody reads: with the values themselves.
pub fn fail_with(name: &'static str, data: Vec<Datum>) -> Halt {
    Halt::new(Why::Fail(Failure::with(name, data)))
}

/// An absent key or index, an empty `first` or `min`.
pub fn missing() -> Halt {
    fail("Missing", Vec::new())
}

pub fn stop(code: &'static str, message: impl Into<String>) -> Halt {
    Halt::new(Why::Stop { code, message: message.into() })
}

/// A value outside the 128-bit range.
pub fn overflow() -> Halt {
    stop("E-RUNTIME", "an Int beyond the 128-bit range (the language's Int is unbounded; this runtime's is not)")
}

/// `?name`: the check is blocked.
pub fn hole(name: &str) -> Halt {
    Halt::new(Why::Blocked { code: "F-BLOCKED", message: format!("reached ?{name}") })
}

/// A `foreign` body: only a backend's app runs it; a check that reaches it is blocked.
pub fn foreign(decl: &str, written: &str) -> Halt {
    let message = format!("reached {decl}, which is {written}: only a backend runs it");
    Halt::new(Why::Blocked { code: "B-FOREIGN", message })
}

/// Runs `f`: a `try` block, so `?` inside stops at it.
pub fn catch<T>(f: impl FnOnce() -> R<T>) -> R<T> {
    f()
}

/// `Some(v)` for a value, `None` for a language failure; any other halt goes on.
pub fn handled<T>(r: R<T>) -> R<Option<T>> {
    settle(r).map(Result::ok)
}

/// A value or a refusal; any other halt goes on.
pub fn settle<T>(r: R<T>) -> R<Result<T, Failure>> {
    match r {
        Ok(v) => Ok(Ok(v)),
        Err(h) => match *h.0 {
            Why::Fail(f) => Ok(Err(f)),
            why => Err(Halt::new(why)),
        },
    }
}

/// A rule's guard: false, or a failure while evaluating it, refuses with `error`.
pub fn guard(held: R<bool>, error: &'static str) -> R<()> {
    if holds(held)? { Ok(()) } else { Err(fail(error, Vec::new())) }
}

/// A value checked against its declared type (`conform`): false stops with `E-CLAIM`.
pub fn claim(holds: bool, what: &str) -> R<()> {
    if holds { Ok(()) } else { Err(broken(what)) }
}

#[cold]
fn broken(what: &str) -> Halt {
    stop("E-CLAIM", format!("{what} breaks its declared type"))
}

/// A claim of a `where` type: true holds; false or a failure does not.
pub fn holds(r: R<bool>) -> R<bool> {
    Ok(handled(r)?.unwrap_or(false))
}

/// `Option[T]`: `Some(value) | none`, in that declared order, so `Some(x) < none` in the value order.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Opt<T> {
    Some(T),
    #[default]
    None,
}

impl<T> From<Option<T>> for Opt<T> {
    fn from(o: Option<T>) -> Self {
        match o {
            Some(v) => Opt::Some(v),
            None => Opt::None,
        }
    }
}

impl<T> From<Opt<T>> for Option<T> {
    fn from(o: Opt<T>) -> Self {
        match o {
            Opt::Some(v) => Some(v),
            Opt::None => None,
        }
    }
}

impl From<Failure> for Halt {
    fn from(f: Failure) -> Self {
        Halt::new(Why::Fail(f))
    }
}

/// `lo..=hi` or `lo..<hi` as a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Range {
    pub lo: Int,
    pub hi: Int,
    pub inclusive: bool,
}

impl Range {
    /// `range.has`: `x in lo..=hi`.
    pub fn has(self, x: Int) -> bool {
        x >= self.lo && if self.inclusive { x <= self.hi } else { x < self.hi }
    }

    /// `range.size`: how many numbers there are in it.
    pub fn size(self) -> R<Int> {
        if self.hi < self.lo {
            return Ok(0);
        }
        self.hi.checked_sub(self.lo).and_then(|n| n.checked_add(self.inclusive.into())).ok_or_else(overflow)
    }

    /// `range.list`: the numbers ascending; more than ten million stops.
    pub fn list(self) -> R<Vec<Int>> {
        if self.hi.saturating_sub(self.lo) > 10_000_000 + Int::from(!self.inclusive) {
            return Err(stop("E-RUNTIME", "a range of more than ten million numbers"));
        }
        Ok(if self.inclusive { (self.lo..=self.hi).collect() } else { (self.lo..self.hi).collect() })
    }
}

/// The type of an expression that never gives a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Never {}

/// A map built from entries left to right: a later equal key replaces an earlier one.
pub fn map_of<K: Ord, V>(entries: Vec<(K, V)>) -> std::collections::BTreeMap<K, V> {
    let mut m = std::collections::BTreeMap::new();
    for (k, v) in entries {
        m.insert(k, v);
    }
    m
}

/// The value at a key of a place being written into: absent fails `Missing`.
pub fn slot<'a, K: Ord, V>(m: &'a mut std::collections::BTreeMap<K, V>, k: &K) -> R<&'a mut V> {
    m.get_mut(k).ok_or_else(missing)
}

/// The item at an index of a place being written into: outside fails `Missing`.
pub fn item<T>(xs: &mut [T], i: Int) -> R<&mut T> {
    usize::try_from(i).ok().and_then(|i| xs.get_mut(i)).ok_or_else(missing)
}
