//! What is known of a value, and what the primitives make of it.

use crate::Prim;

/// Every whole number from `lo` to `hi`, both included; never empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval {
    pub lo: i128,
    pub hi: i128,
}

/// What a size can be: no host holds more.
const SIZE: Interval = Interval { lo: 0, hi: i64::MAX as i128 };

impl Interval {
    pub const ALL: Interval = Interval { lo: i128::MIN, hi: i128::MAX };

    pub fn one(n: i128) -> Interval {
        Interval { lo: n, hi: n }
    }

    pub fn of(lo: i128, hi: i128) -> Option<Interval> {
        (lo <= hi).then_some(Interval { lo, hi })
    }

    /// From the least to the most of some numbers, and whether each is there: `None` is one outside 128 bits, and then
    /// a value that is there at all can be any.
    fn hull(of: &[Option<i128>]) -> (Interval, bool) {
        let there: Option<Vec<i128>> = of.iter().copied().collect();
        let hull = there.and_then(|ns| Some(Interval { lo: *ns.iter().min()?, hi: *ns.iter().max()? }));
        (hull.unwrap_or(Interval::ALL), hull.is_some())
    }

    pub(super) fn or(self, o: Interval) -> Interval {
        Interval { lo: self.lo.min(o.lo), hi: self.hi.max(o.hi) }
    }

    /// What is in both. Where nothing is, no value gets here, and either is right.
    fn and(self, o: Interval) -> Interval {
        Interval::of(self.lo.max(o.lo), self.hi.min(o.hi)).unwrap_or(self)
    }
}

/// What holds of a value, whatever the run.
#[derive(Clone, Debug, PartialEq)]
pub enum Known {
    /// Nothing.
    Any,
    /// There is no such value: the expression fails, or the collection is empty.
    Never,
    /// An `Int` inside it.
    Int(Interval),
    Option(Box<Known>),
    /// Each item of a `List` or a `Set`, each number of a range.
    Items(Box<Known>),
    Map(Box<Known>, Box<Known>),
    Tuple(Vec<Known>),
}

impl Known {
    pub fn option(of: Known) -> Known {
        if of == Known::Any { Known::Any } else { Known::Option(Box::new(of)) }
    }

    pub fn items(of: Known) -> Known {
        if of == Known::Any { Known::Any } else { Known::Items(Box::new(of)) }
    }

    pub fn map(k: Known, v: Known) -> Known {
        if k == Known::Any && v == Known::Any { Known::Any } else { Known::Map(Box::new(k), Box::new(v)) }
    }

    pub fn tuple(of: Vec<Known>) -> Known {
        if of.iter().all(|k| *k == Known::Any) { Known::Any } else { Known::Tuple(of) }
    }

    pub fn interval(&self) -> Interval {
        if let Known::Int(i) = self { *i } else { Interval::ALL }
    }

    pub fn item(&self) -> Known {
        if let Known::Items(x) = self { (**x).clone() } else { Known::Any }
    }

    /// What is in a `Some`.
    pub fn some(self) -> Known {
        if let Known::Option(x) = self { *x } else { Known::Any }
    }

    /// One of the two values: what holds of both.
    pub fn or(self, o: Known) -> Known {
        match (self, o) {
            (Known::Never, k) | (k, Known::Never) => k,
            (Known::Int(a), Known::Int(b)) => Known::Int(a.or(b)),
            (Known::Option(a), Known::Option(b)) => Known::option(a.or(*b)),
            (Known::Items(a), Known::Items(b)) => Known::items(a.or(*b)),
            (Known::Map(a, x), Known::Map(b, y)) => Known::map(a.or(*b), x.or(*y)),
            (Known::Tuple(a), Known::Tuple(b)) if a.len() == b.len() => {
                Known::tuple(a.into_iter().zip(b).map(|(a, b)| a.or(b)).collect())
            }
            _ => Known::Any,
        }
    }

    /// Both hold of the one value.
    pub fn and(self, o: Known) -> Known {
        match (self, o) {
            (Known::Int(a), Known::Int(b)) => Known::Int(a.and(b)),
            (Known::Any, k) => k,
            (k, _) => k,
        }
    }
}

/// The result of an operation whose result is an `Int`, and whether it is always inside 128 bits: `None` for any other
/// operation.
pub fn int_op(op: Prim, args: &[Known]) -> Option<(Interval, bool)> {
    let at = |i: usize| args.get(i).map_or(Interval::ALL, Known::interval);
    let (a, b) = (at(0), at(1));
    let corners = |f: fn(i128, i128) -> Option<i128>| {
        Interval::hull(&[f(a.lo, b.lo), f(a.lo, b.hi), f(a.hi, b.lo), f(a.hi, b.hi)])
    };
    // A result that is no number at all when an argument is negative.
    let natural = |hi: Option<i128>| {
        let there = a.lo >= 0 && b.lo >= 0;
        (Interval { lo: 0, hi: hi.unwrap_or(i128::MAX) }, there && hi.is_some())
    };
    Some(match op {
        Prim::IntAdd => corners(i128::checked_add),
        Prim::IntSub => corners(i128::checked_sub),
        Prim::IntMul => corners(i128::checked_mul),
        Prim::IntNeg => Interval::hull(&[a.lo.checked_neg(), a.hi.checked_neg()]),
        Prim::IntAbs => {
            let most = Interval::hull(&[a.lo.checked_abs(), a.hi.checked_abs()]);
            let across = a.lo <= 0 && a.hi >= 0;
            (Interval { lo: if across { 0 } else { most.0.lo.max(0) }, hi: most.0.hi }, most.1)
        }
        Prim::IntMin => (Interval { lo: a.lo.min(b.lo), hi: a.hi.min(b.hi) }, true),
        Prim::IntMax => (Interval { lo: a.lo.max(b.lo), hi: a.hi.max(b.hi) }, true),
        Prim::IntClamp => {
            let c = at(2);
            // The value pulled up to the least, then down to the most.
            let up = Interval { lo: a.lo.max(b.lo), hi: a.hi.max(b.hi) };
            (Interval { lo: up.lo.min(c.lo), hi: up.hi.min(c.hi) }, true)
        }
        // The sign of the divisor, and closer to 0 than it.
        Prim::IntMod => {
            let (lo, hi) = (b.lo.min(-1).saturating_add(1), b.hi.max(1).saturating_sub(1));
            let small = a.lo >= 0 && b.lo > a.hi;
            // Every host divides to take a remainder, and the least number by -1 has no quotient.
            let divides = a.lo > i128::MIN || b.lo > -1 || b.hi < -1;
            (if small { a } else { Interval { lo, hi } }, divides)
        }
        Prim::IntPow => {
            let power = |x: i128| u32::try_from(b.hi).ok().and_then(|n| x.checked_pow(n));
            let hi = a.lo.checked_abs().zip(a.hi.checked_abs()).map(|(x, y)| x.max(y).max(1)).and_then(power);
            let (i, there) = natural(hi);
            // With a negative base the result may have either sign.
            if a.lo >= 0 {
                (i, there)
            } else {
                (hi.map_or(Interval::ALL, |h| Interval { lo: -h, hi: h }), hi.is_some() && b.lo >= 0)
            }
        }
        Prim::IntBand => natural(Some(a.hi.min(b.hi).max(0))),
        Prim::IntBor | Prim::IntBxor => {
            // Every bit up to the highest that either has.
            let bits = 128 - a.hi.max(b.hi).max(0).leading_zeros();
            natural(Some(if bits >= 127 { i128::MAX } else { (1 << bits) - 1 }))
        }
        Prim::IntShl => {
            let factor = u32::try_from(b.hi).ok().filter(|n| *n < 127).map(|n| 1i128 << n);
            natural(factor.and_then(|f| a.hi.max(0).checked_mul(f)))
        }
        Prim::IntShr => natural(Some(a.hi.max(0))),
        Prim::ListSize | Prim::SetSize | Prim::MapSize | Prim::TextSize => (SIZE, true),
        _ => return None,
    })
}

/// What another operation on collections makes of its arguments.
pub fn of_items(op: Prim, args: Vec<Known>) -> Known {
    let mut args = args.into_iter();
    let (first, second) = (args.next().unwrap_or(Known::Any), args.next().unwrap_or(Known::Any));
    match op {
        Prim::ListFirst
        | Prim::ListLast
        | Prim::ListIndex
        | Prim::ArrayIndex
        | Prim::ListMin
        | Prim::ListMax
        | Prim::ListMinBy
        | Prim::ListMaxBy => first.item(),
        Prim::ListGet | Prim::ListFind => Known::option(first.item()),
        Prim::ListPosition => Known::option(Known::Int(SIZE)),
        Prim::ListFilter
        | Prim::ListDistinct
        | Prim::ListSort
        | Prim::ListSortBy
        | Prim::ListReversed
        | Prim::ListTake
        | Prim::ListDrop
        | Prim::ListRemove
        | Prim::SetList
        | Prim::SetOfList
        | Prim::SetDifference
        | Prim::SetRemove
        | Prim::MapRemove
        // A range is known by what is in it, and so is its list.
        | Prim::RangeList
        | Prim::ArrayList
        | Prim::AtomicNew
        | Prim::AtomicValue
        | Prim::AtomicLoad => first,
        Prim::ListConcat | Prim::SetUnion => first.or(second),
        Prim::ListPush | Prim::SetInsert => Known::items(first.item().or(second)),
        Prim::ListMap => Known::items(second),
        Prim::ArrayFill => Known::items(first),
        Prim::ListFlatMap => Known::items(second.item()),
        Prim::ListZip => Known::items(Known::tuple(vec![first.item(), second.item()])),
        Prim::MapKeys => match first {
            Known::Map(k, _) => Known::items(*k),
            _ => Known::Any,
        },
        Prim::MapValues => match first {
            Known::Map(_, v) => Known::items(*v),
            _ => Known::Any,
        },
        Prim::MapGet => match first {
            Known::Map(_, v) => Known::option(*v),
            _ => Known::Any,
        },
        Prim::MapIndex => match first {
            Known::Map(_, v) => *v,
            _ => Known::Any,
        },
        _ => Known::Any,
    }
}

/// What two numbers can be when `x op y` is `holds`; for a containment `y` is where `x` is looked for. `None`: it says
/// nothing.
pub fn compared(op: Prim, holds: bool, x: &Known, y: &Known) -> Option<(Interval, Interval)> {
    let (a, b) = (x.interval(), y.interval());
    let op = match (op, holds) {
        (_, true) => op,
        (Prim::IntLt, false) => Prim::IntGe,
        (Prim::IntLe, false) => Prim::IntGt,
        (Prim::IntGt, false) => Prim::IntLe,
        (Prim::IntGe, false) => Prim::IntLt,
        (Prim::Ne, false) => Prim::Eq,
        _ => return None,
    };
    let below = |a: Interval, b: Interval, by: i128| {
        let less = Interval { lo: i128::MIN, hi: b.hi.saturating_sub(by) };
        let more = Interval { lo: a.lo.saturating_add(by), hi: i128::MAX };
        (a.and(less), b.and(more))
    };
    let turned = |(b, a): (Interval, Interval)| (a, b);
    Some(match op {
        Prim::IntLt => below(a, b, 1),
        Prim::IntLe => below(a, b, 0),
        Prim::IntGt => turned(below(b, a, 1)),
        Prim::IntGe => turned(below(b, a, 0)),
        Prim::Eq => (a.and(b), b.and(a)),
        Prim::RangeHas | Prim::ListContains | Prim::SetContains => (a.and(y.item().interval()), Interval::ALL),
        _ => return None,
    })
}
