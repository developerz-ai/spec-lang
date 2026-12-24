//! A text from its parts: where a term reads in every example as the text goes on there, the term may stand, and where
//! all of them go on with one character, that character may. The lightest way through all the texts at once is taken.

use crate::bank::TermNo;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

/// A character that somebody would have to write weighs more than a term that reads so.
const CHARACTER: u32 = 3;

/// So many places in the texts are looked at.
const PLACES: usize = 3_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Piece {
    Text(String),
    Term(TermNo),
}

/// A term, what it weighs, and how it reads in each of the texts' examples.
pub(crate) struct Reads {
    pub(crate) term: TermNo,
    pub(crate) weight: u16,
    pub(crate) texts: Vec<String>,
}

/// How far each text is read, and whether the last piece was written out.
type Place = (Vec<usize>, bool);

/// The way to a place: the one before it, and what was read from there.
type Step = (usize, Option<usize>, char);

/// The pieces that read as `texts`, a term among them, with their weight; and how many places were looked at.
pub(crate) fn weave(texts: &[&str], terms: &[Reads]) -> (Option<(u16, Vec<Piece>)>, usize) {
    let mut places: Vec<(Place, Option<Step>)> = vec![((vec![0; texts.len()], false), None)];
    let mut known: BTreeMap<Place, u32> = BTreeMap::from([(places[0].0.clone(), 0)]);
    let mut open = BinaryHeap::from([Reverse((0u32, 0usize))]);
    let mut looked = 0;
    while let Some(Reverse((cost, at))) = open.pop() {
        let (here, is_written) = places[at].0.clone();
        if known.get(&places[at].0).is_some_and(|best| *best < cost) {
            continue;
        }
        if here.iter().zip(texts).all(|(n, text)| *n == text.len()) {
            return (pieces(&places, at, terms), looked);
        }
        looked += 1;
        if looked > PLACES {
            break;
        }
        let rest: Vec<&str> = here.iter().zip(texts).map(|(n, text)| &text[*n..]).collect();
        let mut go = |place: Place, more: u32, step: Step| {
            let cost = cost + more;
            if known.get(&place).is_none_or(|best| cost < *best) {
                known.insert(place.clone(), cost);
                places.push((place, Some(step)));
                open.push(Reverse((cost, places.len() - 1)));
            }
        };
        for (i, t) in terms.iter().enumerate() {
            let goes_on = rest.iter().zip(&t.texts).all(|(rest, text)| rest.starts_with(text.as_str()));
            if goes_on && t.texts.iter().any(|text| !text.is_empty()) {
                let there = here.iter().zip(&t.texts).map(|(n, text)| n + text.len()).collect();
                go((there, false), u32::from(t.weight) + 1, (at, Some(i), ' '));
            }
        }
        if let Some(c) = rest.first().and_then(|rest| rest.chars().next())
            && rest.iter().all(|rest| rest.starts_with(c))
        {
            let there = here.iter().map(|n| n + c.len_utf8()).collect();
            go((there, true), CHARACTER + u32::from(!is_written), (at, None, c));
        }
    }
    (None, looked)
}

fn pieces(places: &[(Place, Option<Step>)], end: usize, terms: &[Reads]) -> Option<(u16, Vec<Piece>)> {
    let mut steps = Vec::new();
    let mut at = end;
    while let Some((before, term, c)) = places[at].1 {
        steps.push((term, c));
        at = before;
    }
    let (mut weight, mut out) = (1, Vec::new());
    for (term, c) in steps.into_iter().rev() {
        match (term, out.last_mut()) {
            (Some(i), _) => {
                weight += terms[i].weight;
                out.push(Piece::Term(terms[i].term));
            }
            (None, Some(Piece::Text(text))) => text.push(c),
            (None, _) => {
                weight += 1;
                out.push(Piece::Text(c.to_string()));
            }
        }
    }
    out.iter().any(|piece| matches!(piece, Piece::Term(_))).then_some((weight, out))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn reads(term: TermNo, texts: &[&str]) -> Reads {
        Reads { term, weight: 1, texts: texts.iter().map(|t| t.to_string()).collect() }
    }

    #[test]
    fn terms_stand_where_every_text_has_them() {
        let terms = [reads(0, &["Ana", "Bob"]), reads(1, &["3", "12"])];
        let (found, _) = weave(&["Ana has 3 cups", "Bob has 12 cups"], &terms);
        let text = |t: &str| Piece::Text(t.into());
        assert_eq!(found.unwrap(), (5, vec![Piece::Term(0), text(" has "), Piece::Term(1), text(" cups")]));
        assert_eq!(weave(&["Ana", "Bo"], &terms).0, None);
        assert_eq!(weave(&["one", "one"], &terms).0, None, "a text without a value in it is a literal");
    }

    #[test]
    fn one_example_is_enough_for_three_numbers() {
        let terms = [reads(0, &["1"]), reads(1, &["-2"]), reads(2, &["3"])];
        let (found, _) = weave(&["1,-2,3"], &terms);
        let comma = || Piece::Text(",".into());
        assert_eq!(found.unwrap().1, [Piece::Term(0), comma(), Piece::Term(1), comma(), Piece::Term(2)]);
    }
}
