//! What a seed draws, against `src/corpus/draws-of-a-seed/`: the lines a program that shares no code with the engine
//! worked out for the first runs of every check there. `tests/seeds.rs` holds the engine to the digests of all runs.

use crate::law::first_records;
use crate::property::{Subject, args_of};
use crate::scenario::Ctx;
use spec_lang_engine::display::exact;
use spec_lang_ir::*;
use spec_lang_types::Checked;
use spec_lang_world::{Config, Record};

const PROGRAM: &str = include_str!("../../../corpus/draws-of-a-seed/draws.slg");
const LINES: &str = include_str!("../../../corpus/draws-of-a-seed/lines.txt");

/// `# <check>, run <n>` or `# <check>, trace <n>`, then its lines.
fn wanted() -> Vec<(String, u32, Record)> {
    let mut out: Vec<(String, u32, Record)> = Vec::new();
    for line in LINES.lines() {
        match line.strip_prefix("# ").and_then(|l| l.split_once(", ")) {
            Some((check, run)) => {
                let n = run.rsplit(' ').next().unwrap().parse().unwrap();
                out.push((check.into(), n, Record::default()));
            }
            None => out.last_mut().unwrap().2.line(line),
        }
    }
    out
}

#[test]
fn a_seed_draws_what_another_program_says() {
    let loaded = load_sources(vec![("draws".into(), "draws.slg".into(), PROGRAM.into())]);
    let program = Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap();
    let prog = &program.prog;
    let cfg = Config { steps: 4, prefix: 3, digests: true, ..Config::default() };
    let wanted = wanted();
    assert_eq!(wanted.len(), 56);
    for (check, run, lines) in wanted {
        let got = match prog.find_decl(&check).unwrap() {
            DeclRef::Test(t) => {
                let ctx = Ctx::new(&program, cfg).studied(&mentions(prog, DeclRef::Test(t)));
                let args = args_of(&ctx, Subject::Test(t), &check, run).unwrap();
                let mut got = Record::default();
                prog.test(t).params.iter().zip(&args).for_each(|(p, v)| got.value(&p.name, &exact(prog, v)));
                got
            }
            DeclRef::Law(l) => first_records(&program, cfg, l, run),
            other => panic!("{check} is {other:?}"),
        };
        assert_eq!(got, lines, "{check}, {run}");
    }
}
