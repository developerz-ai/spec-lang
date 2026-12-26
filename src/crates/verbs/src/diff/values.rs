//! What two types take: a value that is one of the old type and none of the new one, or the other way round.

use super::ask::Duo;
use super::limits::Probe;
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
    /// Of each side one at most that the other has a place for and refuses, and one that it has no place for.
    pub(super) only: Vec<Only>,
    pub(super) runs: u32,
    /// Why no value was drawn, when none was.
    pub(super) why: Option<String>,
}

/// Draws values of the two types called `name`, the old one first, and tries `probes` on them.
pub(super) fn taken(duo: &Duo<'_>, types: [&Ty; 2], probes: &[Probe], name: &str, at: Span, cfg: Config) -> Taken {
    let mut out = Taken::default();
    let tells = |side: Which, v: &Value| {
        let there = duo.shapes.carry(side, v);
        let other = side.other();
        duo.samplers[side.i()].conforms(v, types[side.i()])
            && !there.is_ok_and(|v| duo.samplers[other.i()].conforms(&v, types[other.i()]))
    };
    let more = u32::try_from(2 * probes.len()).unwrap_or(0);
    for i in 0..2 * cfg.runs + more {
        let side = if i.is_multiple_of(2) { Which::New } else { Which::Old };
        let probe = i.checked_sub(2 * cfg.runs).and_then(|i| probes.get(i as usize / 2));
        let is_found = |placed: bool| out.only.iter().any(|x| x.side == side && x.why.is_none() == placed);
        if is_found(true) {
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
        let has_place = |v: &Value| duo.shapes.carry(side, v).is_ok();
        for v in probe.map_or_else(|| vec![v.clone()], |probe| probe.put(&v)) {
            out.runs += 1;
            let placed = has_place(&v);
            if tells(side, &v) && !out.only.iter().any(|x| x.side == side && x.why.is_none() == placed) {
                let v = smallest_value(&duo.samplers[side.i()], v, |v| has_place(v) == placed && tells(side, v));
                let why = duo.shapes.carry(side, &v).err().map(|why| why.0);
                out.only.push(Only { side, v, why });
            }
        }
    }
    // What is refused comes before what is only new.
    out.only.sort_by_key(|x| x.why.is_some());
    out
}
