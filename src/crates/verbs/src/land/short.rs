//! Lines that a person reads at a glance: what differs stays, and what is left out leaves a `..`. The JSON has all of it.

use crate::diff::Witness;

/// The most letters of a line; of a call in it that has to be shortened; and of each of two texts that are held against
/// one another there.
const WIDE: usize = 180;
const CALL: usize = 60;
const SIDE: usize = 50;

/// The line without its end, where it is too long.
pub(super) fn cut(line: &str) -> String {
    cut_to(line, WIDE)
}

fn cut_to(line: &str, most: usize) -> String {
    match line.char_indices().nth(most) {
        Some((at, _)) => format!("{} ..", &line[..at]),
        None => line.into(),
    }
}

/// `place(Id(7), lines: [Line("r" .. note: ?pii): Order(.. until: 15min, .. -> Order(.. until: 30min, ..`.
pub(super) fn line(w: &Witness) -> String {
    let line = w.line();
    if line.chars().count() <= WIDE {
        return line;
    }
    let [old, new] = around([&w.old, &w.new], 1).map(|side| cut_to(&side, SIDE));
    Witness { asks: middle(&w.asks), old, new, ..w.clone() }.line()
}

/// Two texts as they are, where a line has room for both; else [`apart`].
pub(super) fn both(texts: [&str; 2]) -> [String; 2] {
    if texts.iter().map(|text| text.chars().count()).sum::<usize>() + CALL / 2 <= WIDE {
        return texts.map(str::to_string);
    }
    apart(texts)
}

/// Two texts with their first word, without the words that both have before and behind what is another, but a few.
pub(super) fn apart(texts: [&str; 2]) -> [String; 2] {
    around(texts, 3)
}

/// The same, with `left` of those words.
fn around(texts: [&str; 2], left: usize) -> [String; 2] {
    let [old, new] = texts.map(|text| text.split(' ').collect::<Vec<_>>());
    let same = |a: &mut dyn Iterator<Item = (&&str, &&str)>| a.take_while(|(x, y)| x == y).count();
    let before = same(&mut old.iter().zip(&new));
    let rest = old.len().min(new.len()) - before;
    let behind = same(&mut old.iter().rev().zip(new.iter().rev())).min(rest);
    [old, new].map(|words| {
        let (from, to) = (before.saturating_sub(left), (words.len() - behind + left).min(words.len()));
        let from = if from <= left { 0 } else { from };
        let start = if from == 0 { String::new() } else { format!("{} .. ", words[0]) };
        let end = if to == words.len() { "" } else { " .." };
        format!("{start}{}{end}", words[from..to].join(" "))
    })
}

/// A call without its middle, where it is too long.
fn middle(call: &str) -> String {
    let all: Vec<char> = call.chars().collect();
    if all.len() <= CALL {
        return call.into();
    }
    let part = |part: &[char]| part.iter().collect::<String>();
    format!("{} .. {}", part(&all[..CALL * 2 / 3]), part(&all[all.len() - CALL / 3..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_differs_stays() {
        let order = |until: u32| {
            format!(
                "Order(Id(4294967296), owner: Id(7), lines: [Line(\"r\", count: 1)], total: 0.01EUR, until: {until}min, status: Open, note: ?pii, sent: none, paid: none)"
            )
        };
        let asks = format!("place(Id(7), lines: [{}], note: ?pii)", "Line(\"r\", count: 1), ".repeat(9));
        let w = Witness { asks, old: order(15), new: order(30), ..Witness::default() };
        let short = line(&w);
        assert!(short.contains("until: 15min") && short.contains("until: 30min"), "{short}");
        assert!(short.starts_with("place(Id(7), lines: [") && short.contains("note: ?pii): Order("), "{short}");
        assert_eq!(cut(&short), short, "it is one line");
        let small = Witness { asks: "f(1)".into(), old: "1".into(), new: "2".into(), ..Witness::default() };
        assert_eq!(line(&small), "f(1): 1 -> 2");
    }

    #[test]
    fn two_texts_without_what_both_have() {
        let test = |n: u32| {
            format!("two = {{ add(5); add(6); let all = sum(); assert all == {n}; done(all); close(); end(); }}")
        };
        let [was, now] = apart([&test(11), &test(12)]);
        assert_eq!(was, "two .. assert all == 11; done(all); close(); end(); ..");
        assert_eq!(now, "two .. assert all == 12; done(all); close(); end(); ..");
        assert_eq!(apart(["a b", "a b c"]), ["a b".to_string(), "a b c".to_string()]);
    }
}
