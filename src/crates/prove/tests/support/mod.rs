//! What the tests with random programs share.

use spec_lang_lir::Lir;
use spec_lang_types::Checked;
use spec_lang_world::Rng;

pub fn from_env(name: &str, otherwise: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(otherwise)
}

/// A program that was written here has to load.
pub fn loaded(n: u64, text: &str) -> (Checked, Lir) {
    let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), text.to_string())]);
    let checked = Checked::typed(loaded.unwrap_or_else(|f| panic!("{n}: {text}\n{}", f.render())))
        .unwrap_or_else(|f| panic!("{n}: {text}\n{f:?}"));
    let lir = spec_lang_lir::lower(&checked).unwrap_or_else(|e| panic!("{n}: {text}\n{e:?}"));
    (checked, lir)
}

/// Writes one program. Every number is an `Int`, so whatever is written has its types; whether it keeps its promises is
/// chance.
pub struct Writer {
    pub rng: Rng,
}

impl Writer {
    pub fn below(&mut self, n: u64) -> u64 {
        self.rng.below(n)
    }

    pub fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[usize::try_from(self.below(of.len() as u64)).unwrap()]
    }

    pub fn one<'a>(&mut self, of: &[&'a str]) -> &'a str {
        self.pick(of)
    }

    pub fn number(&mut self) -> String {
        self.one(&["-2", "-1", "0", "0", "1", "1", "2", "3", "5"]).to_string()
    }

    /// A number made of `names`. `calls`: it may call `g`.
    pub fn sum(&mut self, names: &[&str], deep: u32, calls: bool) -> String {
        if deep == 0 || self.below(4) == 0 {
            return if self.below(3) == 0 { self.number() } else { self.one(names).to_string() };
        }
        let part = |s: &mut Self| s.sum(names, deep - 1, calls);
        match self.below(if calls { 12 } else { 11 }) {
            0..=2 => format!("({} + {})", part(self), part(self)),
            3 | 4 => format!("({} - {})", part(self), part(self)),
            5 => format!("({} * {})", part(self), self.number()),
            6 => format!("({}).min({})", part(self), part(self)),
            7 => format!("({}).max({})", part(self), part(self)),
            8 => format!("(({}) mod {})", part(self), self.one(&["2", "3", "4", "-3"])),
            9 => {
                let when = self.truth(names, deep - 1);
                format!("(if {when} then {} else {})", part(self), part(self))
            }
            10 => format!("({}).abs()", part(self)),
            _ => format!("g({})", part(self)),
        }
    }

    pub fn truth(&mut self, names: &[&str], deep: u32) -> String {
        let deep = deep.min(2);
        if deep > 0 && self.below(3) == 0 {
            let (a, b) = (self.truth(names, deep - 1), self.truth(names, deep - 1));
            return match self.below(4) {
                0 => format!("({a} and {b})"),
                1 => format!("({a} or {b})"),
                2 => format!("({a} implies {b})"),
                _ => format!("(not ({a}))"),
            };
        }
        let (a, b) = (self.sum(names, deep, false), self.sum(names, deep.saturating_sub(1), false));
        format!("{a} {} {b}", self.one(&["<", "<=", ">", ">=", "==", "!="]))
    }
}
