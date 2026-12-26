//! A world that is made smaller is one that can be: what the kernel has at hand of its queue and its runs is what follows
//! from them on each step of the way.
#![allow(clippy::unwrap_used, clippy::panic)]

use spec_lang_lir::Lir;
use spec_lang_lir::eval::Machine;
use spec_lang_lir::eval::value::Value;
use spec_lang_prove::draw::{self, Ended, Start};
use spec_lang_prove::run::declarations;
use spec_lang_types::Checked;
use spec_lang_world::stack::with_stack;

const TEXT: &str = "state n: Int = 0;\nevent rung(k: Int);\n@on(rung)\nrule hear(k: Int) = { n = n + k; }\n\
                    @on(rung)\nrule tick(k: Int) = { n = n - k; }\n\
                    @idempotent(k)\ntask later(k: 0..=9, how: Int) = { other(k); }\n@idempotent(k)\ntask other(k: 0..=9) = { hear(k); }\n\
                    @fails(KeyReused)\nrule go(k: 0..=9) = { rung.emit(k); later.start(k, how: 1); }\n";

/// It stops where the index is not what the queue and the runs say.
fn is_indexed<'l>(lir: &'l Lir, at: &Machine<'l>, world: &[Value<'l>]) {
    let again = at.indexed(world.to_vec()).unwrap();
    for s in &lir.kernel.as_ref().unwrap().index.as_ref().unwrap().states {
        assert_eq!(world[s.index()], again[s.index()], "{}", lir.state(*s).info.name);
    }
}

#[test]
fn a_world_made_smaller_has_the_index_of_its_queue_and_its_runs() {
    let loaded = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), TEXT.into())]);
    let checked = Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap();
    let lir = spec_lang_lir::lower(&checked).unwrap();
    with_stack(|| {
        let at = Machine::new(&lir).unwrap();
        let go = declarations(&checked.prog, &lir).into_iter().find(|d| d.info(&lir).name == "go").unwrap();
        // Three calls in one commit: their deliveries and their runs wait, as in a world that a test of the program meets.
        let mut world = at.world.clone();
        for k in [3, 5, 7] {
            let ran = draw::run(&at, go, &Start { world, args: vec![Value::Int(k)] });
            assert!(matches!(ran.ended, Ended::Gives(_)), "{:?}", ran.ended);
            world = ran.world;
        }
        is_indexed(&lir, &at, &world);
        let kernel = lir.kernel.as_ref().unwrap();
        let waiting = |world: &[Value<'_>]| match &world[kernel.queue.index()] {
            Value::List(items) => items.len(),
            other => panic!("a queue: {other:?}"),
        };
        assert!(waiting(&world) >= 6, "{}", waiting(&world));
        let mut steps = 0;
        let small = draw::shrink(&at, go, Start { world, args: vec![Value::Int(3)] }, |s| {
            is_indexed(&lir, &at, &s.world);
            steps += 1;
            waiting(&s.world) >= 2
        });
        is_indexed(&lir, &at, &small.world);
        assert!(waiting(&small.world) == 2 && steps > 3, "{} wait after {steps} steps", waiting(&small.world));
    });
}
