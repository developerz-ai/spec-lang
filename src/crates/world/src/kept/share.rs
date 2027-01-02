//! Two worlds of a trace hold what is equal in them once, however it came there: what a step makes anew and nobody counts
//! would be memory without a limit.

use super::{Entries, Form, Holds, is_there};
use std::collections::BTreeSet;
use std::rc::Rc;

/// Puts what `before` has in the place of what is equal to it in `now`. Whether all of it is.
pub fn share<V: Holds>(before: &V, now: &mut V) -> bool {
    if is_there(before, now) {
        return true;
    }
    let is_equal = match now.form() {
        Form::Small => false,
        Form::Bytes(_) => before == now,
        Form::Parts(..) | Form::List(_) | Form::Set(_) | Form::Map(_) => now.share(before),
    };
    if is_equal {
        now.clone_from(before);
    }
    is_equal
}

/// The same of several values, each beside the one in its place: the fields of a record, and the items of a list, of which
/// the last ones are beside the last ones too where one list is longer.
pub fn share_each<V: Holds>(before: &[V], now: &mut [V]) -> bool {
    let mut first_other = None;
    for (i, (was, now)) in before.iter().zip(&mut *now).enumerate() {
        if !share(was, now) {
            first_other.get_or_insert(i);
        }
    }
    if before.len() == now.len() {
        return first_other.is_none();
    }
    let least = before.len().min(now.len());
    let behind = before.iter().rev().zip(now.iter_mut().rev()).take(least - first_other.unwrap_or(least));
    behind.map(|(was, now)| share(was, now)).take_while(|is| *is).count();
    false
}

/// The same of the items of a set.
pub fn share_set<V: Holds>(before: &BTreeSet<V>, now: &mut Rc<BTreeSet<V>>) -> bool {
    let is_equal = before == &**now;
    *now = Rc::new(now.iter().map(|x| before.get(x).unwrap_or(x).clone()).collect());
    is_equal
}

/// The same of the keys and the values of a map.
pub fn share_map<V: Holds, M: Entries<V> + FromIterator<(V, V)>>(before: &M, now: &mut M) -> bool {
    let mut is_equal = before.count() == now.count();
    let mut old = before.each().peekable();
    let entry = |(k, v): (&V, &V)| {
        while old.next_if(|(j, _)| *j < k).is_some() {}
        let (mut k, mut v) = (k.clone(), v.clone());
        if let Some((j, was)) = old.next_if(|(j, _)| **j == k) {
            k.clone_from(j);
            is_equal &= share(was, &mut v);
        } else {
            is_equal = false;
        }
        (k, v)
    };
    *now = now.each().map(entry).collect();
    is_equal
}

#[cfg(test)]
mod tests {
    use super::{share, share_each, share_map, share_set};
    use crate::kept::{Form, Holds, Kept, MOST, Made, STEP, size};
    use crate::list::List;
    use crate::table::Table;
    use std::collections::{BTreeMap, BTreeSet};
    use std::rc::Rc;

    /// As the engine has them, and the evaluator, whose maps are tables.
    #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
    enum Val {
        Int(i64),
        Text(Rc<str>),
        Record(Rc<[Val]>),
        List(List<Val>),
        Set(Rc<BTreeSet<Val>>),
        Map(Rc<BTreeMap<Val, Val>>),
        Table(Table<Val, Val>),
    }
    use Val::{Int, Map, Record, Set, Text};

    impl Holds for Val {
        fn form(&self) -> Form<'_, Self> {
            match self {
                Int(_) => Form::Small,
                Text(t) => Form::Bytes(t.as_bytes()),
                Record(of) => Form::Parts(0, of),
                Val::List(xs) => Form::List(xs),
                Set(xs) => Form::Set(xs),
                Map(m) => Form::Map(&**m),
                Val::Table(m) => Form::Map(m),
            }
        }

        fn share(&mut self, before: &Self) -> bool {
            match (self, before) {
                (Record(now), Record(was)) => share_each(was, Rc::make_mut(now)),
                (Val::List(now), Val::List(was)) => now.share(was, share),
                (Set(now), Set(was)) => share_set(was, now),
                (Map(now), Map(was)) => share_map(&**was, Rc::make_mut(now)),
                (Val::Table(now), Val::Table(was)) => share_map(was, now),
                _ => false,
            }
        }
    }

    #[derive(Clone, Debug)]
    struct Nothing;

    impl Made<Val> for Nothing {
        type By = ();

        fn by(&self) {}

        fn args(&self) -> &[Val] {
            &[]
        }
    }

    /// Where each text and each part of a list is in memory, in the order in which they stand.
    fn places(v: &Val, out: &mut Vec<usize>) {
        match v {
            Int(_) => {}
            Text(t) => out.push(Rc::as_ptr(t).addr()),
            Record(of) => of.iter().for_each(|x| places(x, out)),
            Val::List(xs) => {
                out.extend(xs.iter().step_by(128).map(|x| std::ptr::from_ref(x).addr()));
                xs.iter().for_each(|x| places(x, out));
            }
            Set(xs) => xs.iter().for_each(|x| places(x, out)),
            Map(m) => m.iter().for_each(|(k, v)| [k, v].iter().for_each(|x| places(x, out))),
            Val::Table(m) => m.iter().for_each(|(k, v)| [k, v].iter().for_each(|x| places(x, out))),
        }
    }

    /// How much of `now` lies elsewhere than in `before` after a step that left it, and the bytes of that step.
    fn elsewhere(before: &Val, now: &Val) -> (usize, u64) {
        let mut kept: Kept<Val, Nothing, ()> = Kept::from(vec![before.clone()], MOST);
        let mut is = now.clone();
        kept.step(&Nothing, &Int(0), false, [&mut is].into_iter());
        assert_eq!(&is, now, "it is the same world");
        let (mut old, mut new) = (Vec::new(), Vec::new());
        places(before, &mut old);
        places(&is, &mut new);
        (new.iter().filter(|at| !old.contains(at)).count(), kept.all - STEP)
    }

    fn text(n: i64) -> Val {
        Text(format!("{n:03}").into())
    }

    fn texts(of: impl Iterator<Item = i64>) -> Vec<Val> {
        of.map(text).collect()
    }

    #[test]
    fn what_is_equal_is_held_once() {
        let list = |of: Vec<Val>| Val::List(List::from(of));
        let map = |n: i64| (0..n).map(|k| (text(k), text(k + 500))).collect::<BTreeMap<_, _>>();
        let record = |n: i64, of: Val| Record([Int(n), of].into());
        let with = |n: i64| {
            let mut all = texts(0..300);
            all[200] = text(n);
            list(all)
        };
        // What is there, what a step makes of it from nothing, and how many of its places are new.
        let all: Vec<(&str, Val, Val, usize)> = vec![
            ("a field", record(1, text(7)), record(2, text(7)), 0),
            ("a record in a record", record(1, record(3, text(7))), record(2, record(3, text(7))), 0),
            ("a part of a list beside the one that is written to", with(900), with(901), 2),
            ("numbers", record(1, list((0..300).map(Int).collect())), record(2, list((0..300).map(Int).collect())), 0),
            ("one item more", list(texts(0..300)), list(texts(0..301)), 2),
            ("one item less, in front", list(texts(0..300)), list(texts(1..300)), 3),
            ("a list of one thing over and over", list(vec![Int(0); 300]), list(vec![Int(0); 301]), 1),
            ("an entry of a map", Map(map(9).into()), Map(map(10).into()), 2),
            ("an entry of a table", Val::Table(map(9).into()), Val::Table(map(10).into()), 2),
            (
                "an item of a set",
                Set(Rc::new(texts(0..9).into_iter().collect())),
                Set(Rc::new(texts(1..10).into_iter().collect())),
                1,
            ),
        ];
        for (what, before, now, new) in &all {
            assert_eq!(elsewhere(before, now).0, *new, "{what}");
        }
    }

    /// One that points at one part twice, and that one at another twice, takes little and has more parts than anybody counts.
    #[test]
    fn nobody_counts_more_than_a_trace_may_hold() {
        let doubled = |n: u32| (0..n).fold(Int(1), |v, _| Record([v.clone(), v].into()));
        assert_eq!(size(&doubled(10)), 1023 * size(&doubled(1)));
        assert!(size(&doubled(60)) > MOST);
        assert!(size(&Val::List(List::from(vec![doubled(60); 1_000]))) > MOST);
    }

    /// An item that is the very one of before costs what an equal one does.
    #[test]
    fn the_bytes_do_not_hang_on_what_is_shared() {
        let mut shared = List::from(texts(0..300));
        let before = Val::List(shared.clone());
        shared.push(text(300));
        let anew = Val::List(List::from(texts(0..301)));
        assert_eq!(elsewhere(&before, &Val::List(shared)).1, elsewhere(&before, &anew).1);
        assert!(size(&anew) > elsewhere(&before, &anew).1);
    }
}
