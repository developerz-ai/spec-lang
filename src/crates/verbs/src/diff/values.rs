//! What two types take: a value that is one of the old type and none of the new one, or the other way round.

use super::ask::Duo;
use super::pair::Which;
use super::smaller::smallest_value;
use spec_lang_engine::Value;
use spec_lang_ir::Ty;
use spec_lang_syntax::Span;
use spec_lang_testing::{Config, Place};
use spec_lang_world::{Rng, seed_for};

/// A value that only the type of `side` takes.
#[derive(Debug)]
pub(super) struct Only {
    pub(super) side: Which,
    pub(super) v: Value,
    /// Why the other has no such value at all, where it has none.
    pub(super) why: Option<String>,
}

/// What came of drawing values of two types.
#[derive(Debug, Default)]
pub(super) struct Taken {
    /// One of each side at most.
    pub(super) only: Vec<Only>,
    pub(super) runs: u32,
    /// Why no value was drawn, when none was.
    pub(super) why: Option<String>,
}

/// Draws values of the two types called `name`, the old one first.
pub(super) fn taken(duo: &Duo<'_>, types: [&Ty; 2], name: &str, at: Span, cfg: Config) -> Taken {
    let mut out = Taken::default();
    let tells = |side: Which, v: &Value| {
        let there = duo.shapes.carry(side, v);
        let other = side.other();
        duo.samplers[side.i()].conforms(v, types[side.i()])
            && !there.is_ok_and(|v| duo.samplers[other.i()].conforms(&v, types[other.i()]))
    };
    for i in 0..2 * cfg.runs {
        let side = if i.is_multiple_of(2) { Which::New } else { Which::Old };
        if out.only.iter().any(|x| x.side == side) {
            continue;
        }
        let mut rng = Rng::new(seed_for(cfg.seed, &format!("diff {name}"), u64::from(i)));
        let drawn = duo.interp(side).map_err(|why| why.0).and_then(|mut it| {
            let ty = types[side.i()];
            let place = Place { ty, labels: duo.pairs.program(side).labels_of(&[], ty) };
            let drawn = duo.samplers[side.i()].values(&mut it, &mut rng, at, &[place]);
            drawn.map_err(|d| d.message)
        });
        let v = match drawn.map(|mut all| all.pop()) {
            Ok(Some(v)) => v,
            Ok(None) => continue,
            Err(why) => {
                out.why.get_or_insert(why);
                continue;
            }
        };
        out.runs += 1;
        if tells(side, &v) {
            let v = smallest_value(&duo.samplers[side.i()], v, |v| tells(side, v));
            let why = duo.shapes.carry(side, &v).err().map(|why| why.0);
            out.only.push(Only { side, v, why });
        }
    }
    out
}
