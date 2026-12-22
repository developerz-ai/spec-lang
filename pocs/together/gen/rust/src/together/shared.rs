//! Module `together.shared`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range, Show};
use std::collections::{BTreeMap, BTreeSet};

/// a place in a text, or how much of it
///
/// Type `together.shared.Count`, `together/shared.slg:12`.
/// Checked against `Int where self >= 0` wherever a value of it is given.
pub type Count = Int;

/// every character ever typed, in the order of the text; which edits are taken back; how many changes of each site are in; and those that came too early
///
/// Record `together.shared.Shared`, `together/shared.slg:15`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Shared {
    pub line: Vec<crate::together::model::Cell>,
    pub taken_back: BTreeSet<crate::together::model::Name>,
    pub heard: BTreeMap<Int, Int>,
    pub waiting: BTreeSet<crate::together::model::Change>,
}

impl Show for Shared {
    fn show(&self) -> String {
        rt::show::record(
            "Shared",
            &[
                ("line", self.line.show()),
                ("taken_back", self.taken_back.show()),
                ("heard", self.heard.show()),
                ("waiting", self.waiting.show()),
            ],
        )
    }
}

impl Shared {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        line: Option<Vec<crate::together::model::Cell>>,
        taken_back: Option<BTreeSet<crate::together::model::Name>>,
        heard: Option<BTreeMap<Int, Int>>,
        waiting: Option<BTreeSet<crate::together::model::Change>>,
    ) -> R<Self> {
        let line = line.unwrap_or_default();
        let taken_back = taken_back.unwrap_or_default();
        let heard = heard.unwrap_or_default();
        rt::claim(crate::conform::map_site_no(&heard)?, "field `heard`")?;
        let waiting = waiting.unwrap_or_default();
        Ok(Shared {
            line,
            taken_back,
            heard,
            waiting,
        })
    }
}

/// The claim `self >= 0`.
pub fn count_holds(self_: Int) -> R<bool> {
    Ok(self_ >= 0)
}

/// the changes of a site are taken in one after the other, so their count says which are in
///
/// Fn `together.shared.count`, `together/shared.slg:23`.
pub fn count(heard: &BTreeMap<Int, Int>, by: Int) -> R<Int> {
    rt::claim(
        crate::conform::map_site_no(heard)?,
        "argument `heard` of together.shared.count",
    )?;
    rt::claim(crate::conform::site(&by)?, "argument `by` of together.shared.count")?;
    let tmp1 = rt::list::map_get(heard, &by);
    Ok(
        match &tmp1 {
            Opt::Some(tmp2) => *tmp2,
            Opt::None => 0,
        },
    )
}

/// Fn `together.shared.has`, `together/shared.slg:29`.
pub fn has(heard: &BTreeMap<Int, Int>, name: &crate::together::model::Name) -> R<bool> {
    rt::claim(
        crate::conform::map_site_no(heard)?,
        "argument `heard` of together.shared.has",
    )?;
    Ok(name.no <= count(heard, name.by)?)
}

/// none or one
///
/// Fn `together.shared.listed`, `together/shared.slg:31`.
pub fn listed(
    key: &Opt<crate::together::model::Key>,
) -> R<Vec<crate::together::model::Key>> {
    Ok(
        match key {
            Opt::Some(tmp1) => {
                let k = (*tmp1).clone();
                vec![k.clone()]
            }
            Opt::None => Vec::<crate::together::model::Key>::new(),
        },
    )
}

/// the characters a change speaks of
///
/// Fn `together.shared.names`, `together/shared.slg:37`.
pub fn names(a: &crate::together::model::Act) -> R<Vec<crate::together::model::Key>> {
    Ok(
        match a {
            crate::together::model::Act::Edit {
                erased: tmp1,
                after: tmp2,
                before: tmp3,
                ..
            } => {
                let erased = (*tmp1).clone();
                let after = (*tmp2).clone();
                let before = (*tmp3).clone();
                rt::list::concat(
                    &rt::list::concat(&erased, &listed(&after)?),
                    &listed(&before)?,
                )
            }
            crate::together::model::Act::Undo { .. } => {
                Vec::<crate::together::model::Key>::new()
            }
            crate::together::model::Act::Redo { .. } => {
                Vec::<crate::together::model::Key>::new()
            }
        },
    )
}

/// a change can be taken in when what it speaks of is there, and the change before it by the same hand
///
/// Fn `together.shared.is_next`, `together/shared.slg:44`.
pub fn is_next(
    heard: &BTreeMap<Int, Int>,
    c: &crate::together::model::Change,
) -> R<bool> {
    rt::claim(
        crate::conform::map_site_no(heard)?,
        "argument `heard` of together.shared.is_next",
    )?;
    Ok(
        (c.name.no == rt::int::add(count(heard, c.name.by)?, 1)?)
            && rt::list::all(
                &names(&c.act)?,
                |it: &crate::together::model::Key| -> R<bool> { has(heard, &it.of) },
            )?,
    )
}

/// in the text: typed by an edit that holds, and erased by none that does
///
/// Fn `together.shared.is_shown`, `together/shared.slg:48`.
pub fn is_shown(
    taken_back: &BTreeSet<crate::together::model::Name>,
    c: &crate::together::model::Cell,
) -> R<bool> {
    Ok(
        (!taken_back.contains(&c.key.of))
            && rt::list::all(
                &c.erased_by.iter().cloned().collect::<Vec<_>>(),
                |it: &crate::together::model::Name| -> R<bool> {
                    Ok(taken_back.contains(it))
                },
            )?,
    )
}

/// what a person reads
///
/// Fn `together.shared.shown`, `together/shared.slg:52`.
pub fn shown(s: &Shared) -> R<Vec<crate::together::model::Cell>> {
    let taken_back: BTreeSet<crate::together::model::Name> = s.taken_back.clone();
    rt::list::filter(
        &s.line,
        |it: &crate::together::model::Cell| -> R<bool> { is_shown(&taken_back, it) },
    )
}

/// what a person reads, as one text
///
/// Fn `together.shared.text`, `together/shared.slg:58`.
pub fn text(s: &Shared) -> R<String> {
    Ok(
        rt::list::map(
                &shown(s)?,
                |it: &crate::together::model::Cell| -> R<String> { Ok(it.char.clone()) },
            )?
            .join(""),
    )
}

/// the characters of a text, one by one
///
/// Fn `together.shared.chars`, `together/shared.slg:61`.
pub fn chars(t: &str) -> R<Vec<String>> {
    rt::list::map(
        &(Range {
            lo: 0,
            hi: rt::text::size(t),
            inclusive: false,
        })
            .list()?,
        |&it: &Int| -> R<String> { Ok(rt::text::take(&rt::text::drop(t, it), 1)) },
    )
}

/// a run is typed in one go: each character after the one before it, and all of them before the same one
///
/// Fn `together.shared.cells`, `together/shared.slg:64`.
pub fn cells(
    name: &crate::together::model::Name,
    typed: &str,
    after: &Opt<crate::together::model::Key>,
    before: &Opt<crate::together::model::Key>,
) -> R<Vec<crate::together::model::Cell>> {
    let letters: Vec<String> = chars(typed)?;
    rt::list::map(
        &(Range {
            lo: 0,
            hi: rt::int::count(letters.len()),
            inclusive: false,
        })
            .list()?,
        |&i: &Int| -> R<crate::together::model::Cell> {
            crate::together::model::Cell::new(
                crate::together::model::Key::new(name.to_owned(), i)?,
                rt::list::at(&letters, i)?.to_owned(),
                if i == 0 {
                    after.to_owned()
                } else {
                    Opt::Some(
                        crate::together::model::Key::new(
                            name.to_owned(),
                            rt::int::sub(i, 1)?,
                        )?,
                    )
                },
                before.to_owned(),
                None,
            )
        },
    )
}

/// nobody can have typed inside a run before it came, so it goes in as one piece
///
/// Fn `together.shared.insert`, `together/shared.slg:75`.
pub fn insert(
    line: &[crate::together::model::Cell],
    run: &[crate::together::model::Cell],
) -> R<Vec<crate::together::model::Cell>> {
    if rt::int::count(run.len()) == 0 {
        return Ok(line.to_owned());
    }
    let at: Int = crate::together::place::place(line, rt::list::first(run)?)?;
    Ok(
        rt::list::concat(
            &rt::list::concat(&rt::list::take(line, at)?, run),
            &rt::list::drop(line, at)?,
        ),
    )
}

/// Fn `together.shared.erase`, `together/shared.slg:82`.
pub fn erase(
    line: &[crate::together::model::Cell],
    keys: &[crate::together::model::Key],
    by: &crate::together::model::Name,
) -> R<Vec<crate::together::model::Cell>> {
    Ok(
        if rt::int::count(keys.len()) == 0 {
            line.to_owned()
        } else {
            rt::list::map(
                line,
                |c: &crate::together::model::Cell| -> R<crate::together::model::Cell> {
                    Ok(
                        if keys.contains(&c.key) {
                            {
                                let mut tmp1 = c.to_owned();
                                let tmp2 = rt::list::union(
                                    &c.erased_by,
                                    &BTreeSet::from([by.to_owned()]),
                                );
                                tmp1.erased_by = tmp2;
                                tmp1
                            }
                        } else {
                            c.to_owned()
                        },
                    )
                },
            )?
        },
    )
}

/// Fn `together.shared.take_in`, `together/shared.slg:86`.
pub fn take_in(s: &Shared, c: &crate::together::model::Change) -> R<Shared> {
    let mut heard: BTreeMap<Int, Int> = s.heard.clone();
    heard.insert(c.name.by, c.name.no);
    let mut tmp1 = s.to_owned();
    let tmp2 = heard.clone();
    rt::claim(crate::conform::map_site_no(&tmp2)?, "field `heard`")?;
    tmp1.heard = tmp2;
    let next: Shared = tmp1;
    Ok(
        match &c.act {
            crate::together::model::Act::Edit {
                erased: tmp3,
                typed: tmp4,
                after: tmp5,
                before: tmp6,
                ..
            } => {
                let erased = (*tmp3).clone();
                let typed = (*tmp4).clone();
                let after = (*tmp5).clone();
                let before = (*tmp6).clone();
                let mut tmp7 = next.clone();
                let tmp8 = insert(
                    &erase(&s.line, &erased, &c.name)?,
                    &cells(&c.name, &typed, &after, &before)?,
                )?;
                tmp7.line = tmp8;
                tmp7
            }
            crate::together::model::Act::Undo { no: tmp9, .. } => {
                let no = *tmp9;
                let mut tmp10 = next.clone();
                let tmp11 = rt::list::union(
                    &s.taken_back,
                    &BTreeSet::from([crate::together::model::Name::new(c.name.by, no)?]),
                );
                tmp10.taken_back = tmp11;
                tmp10
            }
            crate::together::model::Act::Redo { no: tmp12, .. } => {
                let no = *tmp12;
                let mut tmp13 = next.clone();
                let tmp14 = rt::list::difference(
                    &s.taken_back,
                    &BTreeSet::from([crate::together::model::Name::new(c.name.by, no)?]),
                );
                tmp13.taken_back = tmp14;
                tmp13
            }
        },
    )
}

/// a change may come twice, and before what it needs: then it waits, and every change that comes may let others in
///
/// Fn `together.shared.hear`, `together/shared.slg:100`.
pub fn hear(s: &Shared, c: &crate::together::model::Change) -> R<Shared> {
    if has(&s.heard, &c.name)? {
        return Ok(s.to_owned());
    }
    let mut tmp1 = s.to_owned();
    let tmp2 = rt::list::union(&s.waiting, &BTreeSet::from([c.to_owned()]));
    tmp1.waiting = tmp2;
    let mut now: Shared = tmp1;
    while rt::list::any(
        &now.waiting.iter().cloned().collect::<Vec<_>>(),
        |it: &crate::together::model::Change| -> R<bool> { is_next(&now.heard, it) },
    )? {
        rt::budget::turn()?;
        for w in now.waiting.iter().cloned().collect::<Vec<_>>() {
            if is_next(&now.heard, &w)? {
                let mut tmp3 = take_in(&now, &w)?;
                let tmp4 = rt::list::difference(
                    &now.waiting,
                    &BTreeSet::from([w.clone()]),
                );
                tmp3.waiting = tmp4;
                now = tmp3;
            }
        }
    }
    Ok(now.clone())
}
