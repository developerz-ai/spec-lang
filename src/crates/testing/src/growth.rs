//! Values larger than those that `test` draws, for one who looks for what is false of large ones alone: a limit that
//! nobody wrote down lies somewhere behind the sizes that a check comes to.

use spec_lang_engine::Value;

/// No text gets longer, and no list. What is drawn may be: it stays as it is.
const CHARS: usize = 4_096;
const ITEMS: usize = 512;

/// No whole number gets further from 0: two that were drawn never leave what an `Int` holds when they are multiplied.
const FAR: i128 = 1 << 48;

/// `v` with each text and each list in it `1 << times` times as long, saying the same again, and each whole number as
/// many times as far from 0; as large as it gets where that is too much. A text is cut where that keeps it below. The
/// items of a list stay as they are: where a larger one is none of its type, the list could not grow either.
pub(crate) fn grown(v: &Value, times: u32) -> Value {
    // Nothing grows any further than that.
    let times = times.min(FAR.ilog2());
    let all = |of: &[Value]| of.iter().map(|x| grown(x, times)).collect();
    match v {
        Value::Int(n) => {
            Value::Int(n.checked_mul(1 << times).filter(|n| n.unsigned_abs() <= FAR.unsigned_abs()).unwrap_or(*n))
        }
        Value::Text(t) => {
            let has = t.chars().count();
            let many = (has << times).min(CHARS).max(has);
            Value::Text(t.chars().cycle().take(many).collect::<String>().into())
        }
        Value::List(xs) => {
            let many = (xs.len() << times).min(ITEMS).max(xs.len());
            Value::List(xs.iter().cycle().take(many).cloned().collect())
        }
        Value::Tuple(of) => Value::Tuple(all(of)),
        Value::Record(ty, of) => Value::Record(*ty, all(of)),
        Value::Variant(ty, tag, of) => Value::Variant(*ty, *tag, all(of)),
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]
    use super::*;
    use crate::plan::Check;
    use crate::report::Status;
    use crate::runner::Runner;
    use spec_lang_ir::LawId;
    use spec_lang_types::Checked;
    use spec_lang_world::Config;

    #[test]
    fn a_value_grows_in_all_its_parts() {
        let v = Value::Tuple([Value::Int(-3), Value::text("ab"), Value::list(vec![Value::Int(7)])].into());
        let want = [Value::Int(-12), Value::text("abababab"), Value::list(vec![Value::Int(7); 4])];
        assert_eq!(grown(&v, 2), Value::Tuple(want.into()));
        assert_eq!(grown(&v, 0), v);
        // A list goes on with its items as they are: a larger one may be none of its type, and then nothing would grow.
        let of = |times: usize| {
            Value::list([Value::Int(7), Value::text("ab")].into_iter().cycle().take(2 * times).collect())
        };
        assert_eq!(grown(&of(1), 1), of(2));
        assert_eq!(grown(&Value::text(""), 4), Value::text(""));
        assert_eq!(grown(&Value::Int(FAR), 1), Value::Int(FAR), "far enough");
        let Value::Text(long) = grown(&Value::text("abc"), 20) else { panic!("a text") };
        assert_eq!(long.chars().count(), CHARS);
        // However often: whoever asks for more gets as much as there is.
        for times in [48, 63, 64, 127, 128, u32::MAX] {
            let want = [Value::Int(-3), long_of("ab"), Value::list(vec![Value::Int(7); ITEMS])];
            assert_eq!(grown(&v, times), Value::Tuple(want.into()), "{times} times");
        }
    }

    fn long_of(t: &str) -> Value {
        Value::Text(t.chars().cycle().take(CHARS).collect::<String>().into())
    }

    const SRC: &str = "
        law short(t: Text) = t.size < 70;
        law few(xs: List[Int]) = xs.size < 100;
        law inside(t: Text where self.size <= 9, xs: List[0..=3]) = t.size <= 9 and xs.all(it <= 3);
    ";

    /// A claim holds of a value that has grown too, and the runs say how large they were.
    #[test]
    fn a_check_that_grows_finds_what_is_false_of_large_values_alone() {
        let texts = vec![("m".into(), "m.slg".into(), SRC.to_string())];
        let program = spec_lang_ir::load_sources(texts).unwrap_or_else(|f| panic!("{}", f.render()));
        let p = Checked::typed(program).unwrap();
        let of = |law: u32, growth: u32| {
            let config = Config { runs: 400, digests: false, verdict_only: true, ..Config::default() };
            Runner::watching(&p, config).growing(growth).check(Check::Law(LawId(law)))
        };
        assert_eq!((of(1, 0).check.status, of(1, 4).check.status), (Status::Pass, Status::Fail));
        assert_eq!(of(0, 4).check.status, Status::Fail);
        let inside = of(2, 4);
        assert_eq!(inside.check.status, Status::Pass);
        assert!(inside.came.largest.items > of(2, 0).came.largest.items, "{:?}", inside.came.largest);
        assert!(inside.came.largest.text <= 9);
    }
}
