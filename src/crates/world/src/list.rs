//! A list whose copies share what they hold: a copy costs nothing, and a write to one of them copies one part and the
//! list of parts, never every item. A short one is a single part.

use std::cmp::Ordering;
use std::fmt;
use std::rc::Rc;

/// The most items of a part.
pub(crate) const PART: usize = 128;

type Part<T> = Rc<Vec<T>>;

/// Every part is full but the last, which has an item.
pub struct List<T>(Held<T>);

enum Held<T> {
    Short(Part<T>),
    Long(Rc<Vec<Part<T>>>),
}

impl<T> List<T> {
    fn parts(&self) -> &[Part<T>] {
        match &self.0 {
            Held::Short(part) => std::slice::from_ref(part),
            Held::Long(parts) => parts,
        }
    }

    /// The items of the `n`-th part.
    pub(crate) fn part(&self, n: usize) -> &[T] {
        self.parts().get(n).map_or(&[], |part| part.as_slice())
    }

    pub fn len(&self) -> usize {
        match self.parts() {
            [before @ .., last] => before.len() * PART + last.len(),
            [] => 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get(&self, i: usize) -> Option<&T> {
        match &self.0 {
            Held::Short(part) => part.get(i),
            Held::Long(parts) => parts.get(i / PART)?.get(i % PART),
        }
    }

    pub fn first(&self) -> Option<&T> {
        self.get(0)
    }

    pub fn last(&self) -> Option<&T> {
        self.parts().last()?.last()
    }

    pub fn iter(&self) -> Iter<'_, T> {
        // A short one is walked as the slice it is: said in this form it costs what a `Vec` does.
        let (first, parts) = match &self.0 {
            Held::Short(part) => (part.as_slice(), &[][..]),
            Held::Long(parts) => (&[][..], parts.as_slice()),
        };
        Iter { first: first.iter(), parts: parts.iter(), last: [].iter() }
    }

    /// The items from `from` on, before `to`. It goes past no others.
    pub fn between(&self, from: usize, to: usize) -> impl Iterator<Item = &T> {
        let parts = self.parts().get(from / PART..).unwrap_or_default();
        let all = Iter { first: [].iter(), parts: parts.iter(), last: [].iter() };
        all.skip(from % PART).take(to.saturating_sub(from))
    }

    /// How many items stand before the first of which `is_before` is not true: those of which it is stand in front.
    pub fn partition_point(&self, mut is_before: impl FnMut(&T) -> bool) -> usize {
        let parts = self.parts();
        let full = parts.partition_point(|part| part.last().is_some_and(&mut is_before));
        parts.get(full).map_or(self.len(), |part| full * PART + part.partition_point(is_before))
    }

    /// Where it is in memory. While one is there no other is at that place, and one that is written to while somebody else
    /// has it too moves away.
    pub fn address(&self) -> usize {
        match &self.0 {
            Held::Short(part) => Rc::as_ptr(part).addr(),
            Held::Long(parts) => Rc::as_ptr(parts).addr(),
        }
    }

    /// Whether both are one list in memory, or both empty: `false` says nothing.
    pub fn is_same(&self, other: &Self) -> bool {
        self.address() == other.address() || self.is_empty() && other.is_empty()
    }
}

impl<T: PartialEq> List<T> {
    pub fn contains(&self, x: &T) -> bool {
        self.parts().iter().any(|part| part.contains(x))
    }
}

impl<T: Clone> List<T> {
    pub fn get_mut(&mut self, i: usize) -> Option<&mut T> {
        match &mut self.0 {
            Held::Short(part) if i < part.len() => Rc::make_mut(part).get_mut(i),
            Held::Long(parts) if i / PART < parts.len() => {
                Rc::make_mut(Rc::make_mut(parts).get_mut(i / PART)?).get_mut(i % PART)
            }
            _ => None,
        }
    }

    pub fn push(&mut self, x: T) {
        match &mut self.0 {
            Held::Short(part) if part.len() < PART => with_room(part, 1).push(x),
            Held::Short(part) => self.0 = Held::Long(Rc::new(vec![part.clone(), Rc::new(vec![x])])),
            Held::Long(parts) => {
                let parts = Rc::make_mut(parts);
                match parts.last_mut().filter(|last| last.len() < PART) {
                    Some(last) => with_room(last, 1).push(x),
                    None => parts.push(Rc::new(vec![x])),
                }
            }
        }
    }

    /// `x` is the item that has `i` others before it, and each of those behind it moves on by one. Past the end it does
    /// nothing.
    pub fn insert(&mut self, i: usize, x: T) {
        if i >= self.len() {
            if i == self.len() {
                self.push(x);
            }
            return;
        }
        let Some(last) = self.last().cloned() else { return };
        // The last one makes a place at the end, and each part gives its last item to the next.
        self.push(last);
        let mut carried = Some(x);
        let mut at = i % PART;
        for n in i / PART..self.parts().len() {
            let Some(part) = self.part_mut(n) else { return };
            let last = part.pop();
            if let Some(x) = std::mem::replace(&mut carried, last) {
                part.insert(at, x);
            }
            at = 0;
        }
    }

    /// The item that has `i` others before it, which is gone.
    pub fn remove(&mut self, i: usize) -> Option<T> {
        self.get(i)?;
        // From behind: each part gives its first item to the one before.
        let mut carried = None;
        for n in (i / PART..self.parts().len()).rev() {
            let part = self.part_mut(n)?;
            let gone = part.remove(if n == i / PART { i % PART } else { 0 });
            part.extend(carried.replace(gone));
        }
        self.shorten();
        carried
    }

    /// `share` puts an item of `before` in the place of one that is equal to it, and says whether it is. Each is asked beside
    /// the one in its place, and where one list is longer the last ones beside the last ones too. A part whose items are all
    /// equal is the one of `before` from here on. Whether the whole list is.
    pub fn share(&mut self, before: &Self, mut share: impl FnMut(&T, &mut T) -> bool) -> bool {
        let (was, now) = (before.len(), self.len());
        let mut first_other = None;
        for (n, part) in before.parts().iter().enumerate().take(self.parts().len()) {
            if Rc::ptr_eq(part, &self.parts()[n]) {
                continue;
            }
            let Some(own) = self.slot(n) else { break };
            let mut is_equal = own.len() == part.len();
            for (i, (was, now)) in part.iter().zip(Rc::make_mut(own)).enumerate() {
                if !share(was, now) {
                    is_equal = false;
                    first_other.get_or_insert(n * PART + i);
                }
            }
            if is_equal {
                own.clone_from(part);
            }
        }
        if was == now {
            return first_other.is_none();
        }
        let least = was.min(now);
        for n in 1..=least - first_other.unwrap_or(least) {
            let (Some(was), Some(now)) = (before.get(was - n), self.get_mut(now - n)) else { break };
            if !share(was, now) {
                break;
            }
        }
        false
    }

    fn slot(&mut self, n: usize) -> Option<&mut Part<T>> {
        match &mut self.0 {
            Held::Short(part) => (n == 0).then_some(part),
            Held::Long(parts) => Rc::make_mut(parts).get_mut(n),
        }
    }

    fn part_mut(&mut self, n: usize) -> Option<&mut Vec<T>> {
        self.slot(n).map(Rc::make_mut)
    }

    /// The last part has an item again, and a single one is a short list.
    fn shorten(&mut self) {
        let Held::Long(parts) = &mut self.0 else { return };
        if parts.last().is_some_and(|last| last.is_empty()) {
            Rc::make_mut(parts).pop();
        }
        if let [one] = &***parts {
            self.0 = Held::Short(one.clone());
        }
    }
}

/// The part, to be written to. One that somebody else has too is copied with room for so many items more and no others: a
/// list that grows by one item for each world that is kept leaves such a copy in each of them.
pub(crate) fn with_room<T: Clone>(part: &mut Rc<Vec<T>>, more: usize) -> &mut Vec<T> {
    if Rc::get_mut(part).is_none() {
        let mut items = Vec::with_capacity(part.len() + more);
        items.extend_from_slice(part);
        *part = Rc::new(items);
    }
    Rc::make_mut(part)
}

/// The items of a list, one after another, from both ends.
#[derive(Clone, Debug)]
pub struct Iter<'a, T> {
    first: std::slice::Iter<'a, T>,
    /// Those that neither end has come to.
    parts: std::slice::Iter<'a, Part<T>>,
    last: std::slice::Iter<'a, T>,
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<&'a T> {
        if let Some(x) = self.first.next() {
            return Some(x);
        }
        match self.parts.next() {
            Some(part) => {
                self.first = part.iter();
                self.first.next()
            }
            None => self.last.next(),
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let between = match self.parts.as_slice() {
            [before @ .., last] => before.len() * PART + last.len(),
            [] => 0,
        };
        let left = self.first.len() + between + self.last.len();
        (left, Some(left))
    }

    fn fold<A, F: FnMut(A, &'a T) -> A>(self, start: A, mut f: F) -> A {
        let so_far = self.first.fold(start, &mut f);
        let so_far = self.parts.fold(so_far, |so_far, part| part.iter().fold(so_far, &mut f));
        self.last.fold(so_far, f)
    }
}

impl<T> DoubleEndedIterator for Iter<'_, T> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if let Some(x) = self.last.next_back() {
            return Some(x);
        }
        match self.parts.next_back() {
            Some(part) => {
                self.last = part.iter();
                self.last.next_back()
            }
            None => self.first.next_back(),
        }
    }
}

impl<T> ExactSizeIterator for Iter<'_, T> {}

impl<'a, T> IntoIterator for &'a List<T> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Iter<'a, T> {
        self.iter()
    }
}

/// The items themselves. Those of a part that somebody else has too are copied when it is their turn.
#[derive(Debug)]
pub struct IntoIter<T> {
    items: std::vec::IntoIter<T>,
    parts: std::vec::IntoIter<Part<T>>,
}

impl<T: Clone> Iterator for IntoIter<T> {
    type Item = T;

    #[inline]
    fn next(&mut self) -> Option<T> {
        if let Some(x) = self.items.next() {
            return Some(x);
        }
        self.items = Rc::unwrap_or_clone(self.parts.next()?).into_iter();
        self.items.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.items.len() + self.parts.as_slice().iter().map(|part| part.len()).sum::<usize>();
        (left, Some(left))
    }
}

impl<T: Clone> ExactSizeIterator for IntoIter<T> {}

impl<T: Clone> IntoIterator for List<T> {
    type Item = T;
    type IntoIter = IntoIter<T>;

    fn into_iter(self) -> IntoIter<T> {
        let (items, parts) = match self.0 {
            Held::Short(part) => (Rc::unwrap_or_clone(part), Vec::new()),
            Held::Long(parts) => (Vec::new(), Rc::unwrap_or_clone(parts)),
        };
        IntoIter { items: items.into_iter(), parts: parts.into_iter() }
    }
}

impl<T> From<Vec<T>> for List<T> {
    fn from(mut items: Vec<T>) -> Self {
        if items.len() <= PART {
            return List(Held::Short(Rc::new(items)));
        }
        // From behind, so that each part is moved once and as a whole.
        let mut parts = Vec::with_capacity(items.len().div_ceil(PART));
        while items.len() > PART {
            parts.push(Rc::new(items.split_off((items.len() - 1) / PART * PART)));
            // The room of what has moved is given back on the way: a list of millions is never there twice.
            if items.capacity() - items.len() > items.capacity() / 8 {
                items.shrink_to_fit();
            }
        }
        items.shrink_to_fit();
        parts.push(Rc::new(items));
        parts.reverse();
        List(Held::Long(Rc::new(parts)))
    }
}

/// A long one is made part by part, for the same reason.
impl<T> FromIterator<T> for List<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        let mut items = items.into_iter().fuse();
        let (least, _) = items.size_hint();
        if least <= PART {
            return List::from(items.collect::<Vec<T>>());
        }
        let mut parts = Vec::with_capacity(least.div_ceil(PART));
        loop {
            let part: Vec<T> = items.by_ref().take(PART).collect();
            if part.is_empty() {
                return List(Held::Long(Rc::new(parts)));
            }
            parts.push(Rc::new(part));
        }
    }
}

impl<T: Clone> Extend<T> for List<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, items: I) {
        let mut items = items.into_iter().fuse();
        if let Held::Short(part) = &mut self.0 {
            let room = PART - part.len();
            with_room(part, items.size_hint().0.min(room)).extend(items.by_ref().take(room));
        }
        items.for_each(|x| self.push(x));
    }
}

impl<T> Clone for List<T> {
    fn clone(&self) -> Self {
        List(match &self.0 {
            Held::Short(part) => Held::Short(part.clone()),
            Held::Long(parts) => Held::Long(parts.clone()),
        })
    }
}

impl<T> Default for List<T> {
    fn default() -> Self {
        List(Held::Short(Rc::default()))
    }
}

impl<T: fmt::Debug> fmt::Debug for List<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<T: Ord> PartialEq for List<T> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl<T: Ord> Eq for List<T> {}

impl<T: Ord> PartialOrd for List<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Item by item. Every item is equal to itself, so nobody looks into a part that both have.
impl<T: Ord> Ord for List<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        let (a, b) = (self.parts(), other.parts());
        // Every part but the last is full, so what is in one place in both lists is in one place in their parts.
        let differ = a.iter().zip(b).filter(|(a, b)| !Rc::ptr_eq(a, b)).map(|(a, b)| a.cmp(b)).find(|o| o.is_ne());
        differ.unwrap_or_else(|| a.len().cmp(&b.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    fn same(list: &List<u64>, items: &[u64]) {
        assert_eq!(list.len(), items.len());
        assert!(list.iter().eq(items) && list.iter().rev().eq(items.iter().rev()));
        let parts = list.parts();
        assert!(
            matches!(list.0, Held::Short(_)) == (items.len() <= PART),
            "{} items, {} parts",
            items.len(),
            parts.len()
        );
        assert!(parts.iter().rev().skip(1).all(|p| p.len() == PART));
        assert!(items.is_empty() || parts.last().is_some_and(|p| (1..=PART).contains(&p.len())));
    }

    #[test]
    fn a_place_in_an_ascending_list_is_found() {
        for n in [0, 1, PART as u64 - 1, PART as u64, PART as u64 + 1, 3 * PART as u64] {
            // Each twice.
            let list: List<u64> = (0..n).map(|x| x / 2).collect();
            for x in 0..=n / 2 + 1 {
                assert_eq!(list.partition_point(|y| *y < x) as u64, (2 * x).min(n), "{x} of {n}");
                assert_eq!(list.partition_point(|y| *y <= x) as u64, (2 * x + 2).min(n), "{x} of {n}");
            }
        }
    }

    #[test]
    fn it_is_a_list() {
        let mut rng = Rng::new(7);
        let (mut list, mut items) = (List::default(), Vec::new());
        // As it was some time ago: it shares the parts that are as they were.
        let (mut whole, mut all) = (list.clone(), items.clone());
        // It grows, then it shrinks, across the size at which it is no single part any more.
        for (steps, of_ten) in [(900, 8), (1_200, 2), (900, 8), (1_500, 1)] {
            for _ in 0..steps {
                let at = (rng.next_u64() % (items.len() as u64 + 1)) as usize;
                match rng.next_u64() % 10 {
                    n if n >= of_ten => {
                        let gone = (at < items.len()).then(|| items.remove(at));
                        assert_eq!(list.remove(at), gone);
                    }
                    n if n % 2 == 0 => {
                        list.push(n);
                        items.push(n);
                    }
                    n => {
                        list.insert(at, n);
                        items.insert(at, n);
                    }
                }
                assert_eq!((list.get(at), list.last()), (items.get(at), items.last()));
                assert_eq!(list.contains(&(at as u64)), items.contains(&(at as u64)));
                if let Some(x) = items.get_mut(at) {
                    *x += 1;
                    *list.get_mut(at).unwrap() += 1;
                }
                same(&list, &items);
                let to = (at + 200).min(items.len());
                assert!(list.between(at, to).eq(&items[at..to]));
                assert!((0..list.parts().len()).flat_map(|n| list.part(n)).eq(&items));
                assert_eq!(list.cmp(&whole), items.cmp(&all), "{} items and {}", items.len(), all.len());
                if rng.next_u64().is_multiple_of(50) {
                    (whole, all) = (list.clone(), items.clone());
                }
            }
        }
        for n in [0, 1, PART - 1, PART, PART + 1, 2 * PART, 1_000] {
            let items: Vec<u64> = (0..n as u64).collect();
            let list = List::from(items.clone());
            same(&list, &items);
            for more in [0, 1, PART, 300] {
                let (mut longer, more) = (list.clone(), 0..more as u64);
                longer.extend(more.clone());
                same(&longer, &items.iter().copied().chain(more).collect::<Vec<_>>());
            }
            same(&list, &items);
            let (mut there, mut left) = (list.iter(), items.iter());
            while let Some(x) = left.next() {
                assert_eq!((there.len(), there.next()), (left.len() + 1, Some(x)));
                assert_eq!(there.next_back(), left.next_back());
            }
            assert_eq!((there.len(), there.next(), there.next_back()), (0, None, None));
            let mut taken = list.clone().into_iter();
            assert_eq!(taken.len(), n);
            assert!(taken.by_ref().eq(items.iter().copied()) && taken.next().is_none());
            assert!(list.into_iter().eq(items));
        }
    }

    /// An iterator may say `None` and go on after it. A list has what came before.
    #[test]
    fn what_comes_after_the_end_is_no_item() {
        for size in [PART - 1, PART, PART + 1, 3 * PART] {
            let items: Vec<u64> = (0..size as u64).collect();
            let goes_on = |before: usize| {
                let mut left = items[before..].iter().copied().map(Some).chain([None, Some(7), None]);
                // It says how many there are at least, as the iterator of an array does.
                Resumes { least: size - before, next: move || left.next().flatten() }
            };
            same(&goes_on(0).collect(), &items);
            let mut list: List<u64> = items[..5].iter().copied().collect();
            list.extend(goes_on(5));
            same(&list, &items);
        }
    }

    struct Resumes<F> {
        least: usize,
        next: F,
    }

    impl<F: FnMut() -> Option<u64>> Iterator for Resumes<F> {
        type Item = u64;

        fn next(&mut self) -> Option<u64> {
            self.least = self.least.saturating_sub(1);
            (self.next)()
        }

        fn size_hint(&self) -> (usize, Option<usize>) {
            (self.least, None)
        }
    }

    #[test]
    fn a_copy_keeps_what_it_had() {
        let mut list: List<u64> = (0..1_000).collect();
        let before = list.clone();
        list.push(1_000);
        *list.get_mut(500).unwrap() = 0;
        assert!(before.iter().copied().eq(0..1_000));
        let shared = |i: usize| Rc::ptr_eq(&list.parts()[i], &before.parts()[i]);
        assert_eq!((0..before.parts().len()).filter(|i| !shared(*i)).count(), 2, "only what was written is copied");
        assert!(before.is_same(&before.clone()) && !before.is_same(&list));
    }

    /// Who writes to a list that somebody else keeps leaves no room behind that nobody uses.
    #[test]
    fn a_copy_of_a_part_has_no_room_to_spare() {
        for size in [5, 100, 300] {
            let kept: List<u64> = (0..size).collect();
            let writes: [fn(&mut List<u64>); 3] =
                [|l| l.push(1), |l| l.insert(0, 1), |l| assert!(l.remove(0).is_some())];
            for write in writes {
                let mut list = kept.clone();
                write(&mut list);
                let spare: usize = list.parts().iter().map(|part| part.capacity() - part.len()).sum();
                assert!(spare <= 1, "{spare} of {size}");
            }
        }
    }
}
