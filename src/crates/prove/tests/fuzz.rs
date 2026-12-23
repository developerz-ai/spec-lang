//! Random small programs. Whatever is proven of one is run on drawn inputs that the prover never saw, and none may break
//! it: a hole in the encoder, the kernel or the audit shows here as a run.
//!
//! `FUZZ=5000 cargo test --release -p spec-lang-prove --test fuzz` tries more programs than the gate does, and
//! `FUZZ_FROM=5000` others.
#![allow(clippy::unwrap_used, clippy::panic, clippy::print_stdout)]

use spec_lang_diag::Diag;
use spec_lang_lir::Lir;
use spec_lang_lir::eval::Machine;
use spec_lang_prove::claim::Kind;
use spec_lang_prove::draw::{self, Ended};
use spec_lang_prove::run::{Level, Options, Report, declarations, prove, written};
use spec_lang_types::Checked;
use spec_lang_world::Rng;
use spec_lang_world::stack::with_stack;

/// Runs of each declaration beside those of the prover.
const RUNS: u32 = 1_000;

fn from_env(name: &str, otherwise: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(otherwise)
}

/// Writes one program. Every number is an `Int`, so whatever is written has its types; whether it keeps its promises is
/// chance.
struct Writer {
    rng: Rng,
}

impl Writer {
    fn below(&mut self, n: u64) -> u64 {
        self.rng.below(n)
    }

    fn one<'a>(&mut self, of: &[&'a str]) -> &'a str {
        of[usize::try_from(self.below(of.len() as u64)).unwrap()]
    }

    fn number(&mut self) -> String {
        self.one(&["-2", "-1", "0", "0", "1", "1", "2", "3", "5"]).to_string()
    }

    /// A number made of `names`. `calls`: it may call `g`.
    fn sum(&mut self, names: &[&str], deep: u32, calls: bool) -> String {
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

    fn truth(&mut self, names: &[&str], deep: u32) -> String {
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

    /// `@pre(..)`, more often than not without one.
    fn pre(&mut self, names: &[&str]) -> String {
        if self.below(5) < 3 { String::new() } else { format!("@pre({})\n", self.truth(names, 1)) }
    }

    fn post(&mut self, names: &[&str]) -> String {
        let one = |s: &mut Self| match s.below(3) {
            0 => format!("result {} {}", s.one(&["<=", ">=", "!="]), s.sum(names, 1, false)),
            _ => s.truth(names, 2),
        };
        let all: Vec<String> = (0..=self.below(2)).map(|_| one(self)).collect();
        format!("@post({})\n", all.join(", "))
    }

    fn statements(&mut self, deep: u32) -> String {
        let names = ["a", "b", "n", "x", "m.size", "(m[a] else 0)", "m.values.sum()"];
        let count = 1 + self.below(3);
        let one = |s: &mut Self| match s.below(if deep > 0 { 9 } else { 6 }) {
            0 | 1 => format!("n = {};", s.sum(&names, 2, true)),
            2 => format!("m[{} mod 4] = {};", s.sum(&names, 1, false), s.sum(&names, 1, true)),
            3 => format!("m.remove({} mod 4);", s.sum(&names, 1, false)),
            4 => format!("x = {};", s.sum(&names, 2, true)),
            5 => format!("bump({}) else ();", s.sum(&names, 1, false)),
            6 | 7 => {
                let when = s.truth(&names, 1);
                format!("if {when} {{ {} }} else {{ {} }}", s.statements(deep - 1), s.statements(deep - 1))
            }
            _ => format!("for k in m.keys {{ {} }}", s.statements(0).replace("(m[a] else 0)", "m[k]")),
        };
        (0..count).map(|_| one(self)).collect::<Vec<_>>().join(" ")
    }

    fn program(&mut self) -> String {
        let g = format!(
            "{}{}fn g(a: Int) -> Int = {};\n",
            self.pre(&["a"]),
            self.post(&["a", "result"]),
            self.sum(&["a"], 2, false)
        );
        // One that calls itself, on the way to 0.
        let back = format!(
            "@pre(a >= 0)\n{}pub fn down(a: -2..=9) -> Int = if a == 0 then {} else down(a - 1) + {};\n",
            self.post(&["a", "result"]),
            self.number(),
            self.sum(&["a"], 1, false),
        );
        let f = format!(
            "{}{}pub fn f(a: Int, b: 0..=5) -> Int = {};\n",
            self.pre(&["a", "b"]),
            self.post(&["a", "b", "result"]),
            self.sum(&["a", "b"], 3, true)
        );
        let of_world = ["a", "n", "old(n)", "m.size", "old(m.size)", "m.values.sum()", "old(m.values.sum())"];
        let bump = format!(
            "@why(\"w\")\n@uses(n.write)\n@guard({} else No)\n{}rule bump(a: Int) = {{ n = {}; }}\n",
            self.truth(&["a", "n"], 1),
            self.post(&of_world).replace("result", "n"),
            self.sum(&["a", "n"], 2, false)
        );
        let mut of_all = of_world.to_vec();
        of_all.extend(["b", "result"]);
        let r = format!(
            "@why(\"w\")\n@uses(n.write, m.write)\n{}{}pub rule r(a: 0..=3, b: Int) -> Int = {{ var x = b; {} return {}; }}\n",
            self.pre(&["a", "b", "n"]),
            self.post(&of_all),
            self.statements(1),
            self.sum(&["a", "b", "n", "x"], 1, false),
        );
        format!("state n: Int = 0;\nstate m: Map[0..=3, Int];\n{g}{back}{f}{bump}{r}")
    }
}

/// The claims with a proof that some run of these breaks.
fn broken(lir: &Lir, r: &Report, mentions: &spec_lang_ir::Mentions, seed: u64) -> Vec<String> {
    let at = Machine::new(lir).unwrap();
    let mut out = Vec::new();
    for n in 0..RUNS {
        let (Some(start), _) = draw::start(&at, r.decl, mentions, seed, n) else { continue };
        let Ended::Stops(d) = draw::run(&at, r.decl, &start).ended else { continue };
        let blames = |kind: Kind, span| d.code == kind.code() && d.span == Some(span);
        for c in r.claims.iter().filter(|c| matches!(c.level, Level::Proven { .. })) {
            // Of the others the place where a run stops is not theirs alone.
            if c.kind == Kind::Post && blames(c.kind, c.span) {
                out.push(format!(
                    "{} is proven, and {} breaks it: {}",
                    c.key,
                    draw::call(lir, r.decl, &start),
                    said(&d)
                ));
            }
        }
        // With every promise proven, nothing stops a run but what it was called with.
        let all = r.not_seen.is_empty()
            && r.claims.iter().filter(|c| c.kind.promised()).all(|c| matches!(c.level, Level::Proven { .. }));
        let called_wrongly = r.decl.pre(lir).iter().any(|c| blames(Kind::Pre, c.span));
        // A callee answers for its own promise.
        let own = d.decl.as_ref().is_none_or(|of| *of == r.name);
        if all && own && !called_wrongly && d.code.starts_with("E-CLAIM") {
            out.push(format!("{} is proven, and {} stops: {}", r.name, draw::call(lir, r.decl, &start), said(&d)));
        }
    }
    out
}

fn said(d: &Diag) -> String {
    format!("{} {}", d.code, d.message)
}

#[test]
fn what_is_proven_holds_on_inputs_nobody_saw() {
    let (from, count) = (from_env("FUZZ_FROM", 0), from_env("FUZZ", 40));
    with_stack(|| {
        let (mut proven, mut refuted, mut unknown) = (0, 0, 0);
        for n in from..from + count {
            let began = std::time::Instant::now();
            let text = Writer { rng: Rng::new(n) }.program();
            let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), text.clone())]);
            let checked = Checked::typed(loaded.unwrap_or_else(|f| panic!("{n}: {text}\n{}", f.render())))
                .unwrap_or_else(|f| panic!("{n}: {text}\n{f:?}"));
            let lir = spec_lang_lir::lower(&checked).unwrap_or_else(|e| panic!("{n}: {text}\n{e:?}"));
            let options = Options { steps: 100, ..Options::default() };
            for r in prove(&checked.prog, &lir, &declarations(&checked.prog, &lir), options).unwrap() {
                assert_eq!(r.audit.wrong, Vec::<String>::new(), "{n}: {text}");
                assert_eq!(r.unsound, Vec::<String>::new(), "{n}: {text}");
                assert_eq!(r.refused, Vec::<String>::new(), "{n}: {text}");
                let promised =
                    |level| r.claims.iter().filter(|c| c.kind.promised() && c.level.as_str() == level).count();
                proven += promised("proven");
                refuted += promised("refuted");
                unknown += promised("unknown");
                let mentions = spec_lang_ir::mentions(&checked.prog, written(&checked.prog, &lir, r.decl).unwrap());
                assert_eq!(broken(&lir, &r, &mentions, n + 1), Vec::<String>::new(), "{n}: {text}");
            }
            // Seen when the test takes too long.
            println!("{:>7.1?}  program {n}", began.elapsed());
        }
        println!("{count} programs: {proven} promises proven, {refuted} refuted, {unknown} unknown");
        // A writer whose promises are all false or all open would try nothing.
        assert!(proven as u64 > count, "{proven} proven in {count} programs");
    });
}
