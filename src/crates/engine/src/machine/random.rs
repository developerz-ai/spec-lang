//! Fresh identities, tokens and numbers: each a function of the seed and of how many came before, so a run repeats. What
//! was drawn is a part of the world: a rule that fails takes it back.

use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_diag::Diag;
use spec_lang_ir::EngineOp;
use spec_lang_syntax::Span;
use spec_lang_world::Rng;
use std::rc::Rc;

impl Interp<'_> {
    /// The world draws from `seed` from here on. The identities it has made stay counted.
    pub fn seed(&mut self, seed: u64) {
        let drawn = &mut Rc::make_mut(&mut self.world.flight).drawn;
        (drawn.seed, drawn.entropy) = (seed, seed);
    }

    /// The identities it makes come from `seed` from here on; the row of its numbers goes on as it is.
    pub fn seed_ids(&mut self, seed: u64) {
        Rc::make_mut(&mut self.world.flight).drawn.seed = seed;
    }

    /// `Id.fresh()`, `random.int(r)`, `random.token()`, `random.seed(n)`.
    pub(crate) fn random(&mut self, op: EngineOp, args: Vec<Value>, span: Span) -> Halted<Value> {
        match (op, args.as_slice()) {
            (EngineOp::IdFresh, []) => {
                let drawn = &mut Rc::make_mut(&mut self.world.flight).drawn;
                if drawn.ids >= 1 << 32 {
                    return Err(Diag::error("E-RUNTIME", span, "2^32 fresh ids were taken").into());
                }
                // Above every id that a test writes by hand, and in no order.
                let mixed = (drawn.ids ^ (drawn.seed & 0xFFFF_FFFF)).wrapping_mul(0x9E37_79B1) & 0xFFFF_FFFF;
                drawn.ids += 1;
                Ok(Value::Id(i128::from((1_u64 << 32) + mixed)))
            }
            (EngineOp::RandomInt, [Value::Range(r)]) => match (&r.lo, &r.hi) {
                (Value::Int(lo), Value::Int(hi)) if r.holds(&r.lo) => {
                    let hi = if r.inclusive { *hi } else { *hi - 1 };
                    // Two words whatever the range is, so that what comes next does not hang on it.
                    Ok(Value::Int(self.entropy(|rng| {
                        if *lo == hi {
                            rng.next_u64();
                            rng.next_u64();
                        }
                        rng.between(*lo, hi)
                    })))
                }
                _ => Err(Diag::error("E-CLAIM", span, "`random.int` of an empty range: no number is in it").into()),
            },
            (EngineOp::RandomToken, []) => {
                let (high, low) = self.entropy(|rng| (rng.next_u64(), rng.next_u64()));
                Ok(Value::Token(format!("{high:016x}{low:016x}").into()))
            }
            (EngineOp::RandomSeed, [Value::Int(n)]) => {
                // The lowest 64 bits of it, also of a negative one.
                Rc::make_mut(&mut self.world.flight).drawn.entropy = *n as u64;
                Ok(Value::Unit)
            }
            _ => Err(Halt::unsupported(span, format!("`{}`", op.symbol()))),
        }
    }

    fn entropy<T>(&mut self, draw: impl FnOnce(&mut Rng) -> T) -> T {
        let drawn = &mut Rc::make_mut(&mut self.world.flight).drawn;
        let mut rng = Rng::new(drawn.entropy);
        let value = draw(&mut rng);
        drawn.entropy = rng.state();
        value
    }
}
