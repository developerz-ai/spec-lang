//! Module `together.desk`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};
use std::collections::{BTreeMap, BTreeSet};

/// undone and done again belong to the person who typed, so only they keep them
///
/// Record `together.desk.Desk`, `together/desk.slg:14`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Desk {
    pub site: Int,
    pub done: Vec<Int>,
    pub undone: Vec<Int>,
    pub text: crate::together::shared::Shared,
}

impl Show for Desk {
    fn show(&self) -> String {
        rt::show::record(
            "Desk",
            &[
                ("site", self.site.show()),
                ("done", self.done.show()),
                ("undone", self.undone.show()),
                ("text", self.text.show()),
            ],
        )
    }
}

impl Desk {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        site: Int,
        done: Option<Vec<Int>>,
        undone: Option<Vec<Int>>,
        text: Option<crate::together::shared::Shared>,
    ) -> R<Self> {
        rt::claim(crate::conform::site(&site)?, "field `site`")?;
        let done = done.unwrap_or_default();
        rt::claim(crate::conform::list_no(&done)?, "field `done`")?;
        let undone = undone.unwrap_or_default();
        rt::claim(crate::conform::list_no(&undone)?, "field `undone`")?;
        let text = match text {
            Some(v) => v,
            None => crate::together::shared::Shared::new(None, None, None, None)?,
        };
        Ok(Desk { site, done, undone, text })
    }
}

/// what a person did, and what to tell the others
///
/// Record `together.desk.Did`, `together/desk.slg:17`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Did {
    pub desk: Desk,
    pub change: crate::together::model::Change,
}

impl Show for Did {
    fn show(&self) -> String {
        rt::show::record(
            "Did",
            &[("desk", self.desk.show()), ("change", self.change.show())],
        )
    }
}

/// Fn `together.desk.next_no`, `together/desk.slg:20`.
pub fn next_no(d: &Desk) -> R<Int> {
    let result: Int = rt::int::add(
        crate::together::shared::count(&d.text.heard, d.site)?,
        1,
    )?;
    rt::claim(crate::conform::no(&result)?, "the result of together.desk.next_no")?;
    Ok(result)
}

/// what a person does is one more change, taken in like anybody's
///
/// Fn `together.desk.act`, `together/desk.slg:22`.
pub fn act(d: &Desk, a: &crate::together::model::Act) -> R<Did> {
    let change: crate::together::model::Change = crate::together::model::Change {
        name: crate::together::model::Name::new(d.site, next_no(d)?)?,
        act: a.to_owned(),
    };
    let mut tmp1 = d.to_owned();
    let tmp2 = crate::together::shared::hear(&d.text, &change)?;
    tmp1.text = tmp2;
    Ok(Did {
        desk: tmp1,
        change: change.clone(),
    })
}

/// the character a new one is typed after: the one a person sees there, not an erased one behind it
///
/// Fn `together.desk.seen_before`, `together/desk.slg:28`.
pub fn seen_before(d: &Desk, at: Int) -> R<Opt<crate::together::model::Key>> {
    Ok(
        if at == 0 {
            Opt::None
        } else {
            Opt::Some(
                rt::list::at(
                        &crate::together::shared::shown(&d.text)?,
                        rt::int::sub(at, 1)?,
                    )?
                    .to_owned()
                    .key,
            )
        },
    )
}

/// the character a new one is typed before: the next in the line, erased or not
///
/// Fn `together.desk.next_in_line`, `together/desk.slg:32`.
pub fn next_in_line(
    d: &Desk,
    after: &Opt<crate::together::model::Key>,
) -> R<Opt<crate::together::model::Key>> {
    let at: Int = match after {
        Opt::Some(tmp1) => {
            let k = (*tmp1).clone();
            crate::together::place::index(&d.text.line, &k)?
        }
        Opt::None => -1,
    };
    Ok(
        if rt::int::add(at, 1)? < rt::int::count(d.text.line.len()) {
            Opt::Some(rt::list::at(&d.text.line, rt::int::add(at, 1)?)?.key.clone())
        } else {
            Opt::None
        },
    )
}

/// the one thing an editor says: at this place so many characters go, and these come
///
/// Fn `together.desk.edit`, `together/desk.slg:41`.
pub fn edit(d: &Desk, at: Int, cut: Int, add: &str) -> R<Did> {
    if (cut == 0) && add.is_empty() {
        return Err(rt::fail("NothingToDo", vec![]));
    }
    if rt::int::add(at, cut)?
        > rt::int::count(crate::together::shared::shown(&d.text)?.len())
    {
        return Err(rt::fail("PastTheEnd", vec![]));
    }
    let after: Opt<crate::together::model::Key> = seen_before(d, at)?;
    let before: Opt<crate::together::model::Key> = if add.is_empty() {
        Opt::None
    } else {
        next_in_line(d, &after)?
    };
    let erased: Vec<crate::together::model::Key> = rt::list::map(
        &rt::list::take(
            &rt::list::drop(&crate::together::shared::shown(&d.text)?, at)?,
            cut,
        )?,
        |it: &crate::together::model::Cell| -> R<crate::together::model::Key> {
            Ok(it.key.clone())
        },
    )?;
    let did: Did = act(
        d,
        &(crate::together::model::Act::Edit {
            erased: erased.clone(),
            typed: add.to_owned(),
            after: if add.is_empty() { Opt::None } else { after.clone() },
            before: before.clone(),
        }),
    )?;
    let tmp4 = did.clone();
    let mut tmp1 = did.desk.clone();
    let tmp2 = rt::list::concat(&d.done, &[did.change.name.no]);
    rt::claim(crate::conform::list_no(&tmp2)?, "field `done`")?;
    tmp1.done = tmp2;
    let tmp3 = Vec::<Int>::new();
    rt::claim(crate::conform::list_no(&tmp3)?, "field `undone`")?;
    tmp1.undone = tmp3;
    let mut tmp5 = tmp4;
    let tmp6 = tmp1;
    tmp5.desk = tmp6;
    Ok(tmp5)
}

/// takes back the last thing this person did that still holds, whatever others did since
///
/// Fn `together.desk.undo`, `together/desk.slg:58`.
pub fn undo(d: &Desk) -> R<Did> {
    let no: Int = match rt::handled(rt::catch(|| Ok(*rt::list::last(&d.done)?)))? {
        Some(x) => x,
        None => return Err(rt::fail("NothingToUndo", vec![])),
    };
    let did: Did = act(d, &crate::together::model::Act::new_undo(no)?)?;
    let tmp4 = did.clone();
    let mut tmp1 = did.desk.clone();
    let tmp2 = rt::list::take(&d.done, rt::int::sub(rt::int::count(d.done.len()), 1)?)?;
    rt::claim(crate::conform::list_no(&tmp2)?, "field `done`")?;
    tmp1.done = tmp2;
    let tmp3 = rt::list::concat(&d.undone, &[no]);
    rt::claim(crate::conform::list_no(&tmp3)?, "field `undone`")?;
    tmp1.undone = tmp3;
    let mut tmp5 = tmp4;
    let tmp6 = tmp1;
    tmp5.desk = tmp6;
    Ok(tmp5)
}

/// does again what was undone last, until something new is typed
///
/// Fn `together.desk.redo`, `together/desk.slg:65`.
pub fn redo(d: &Desk) -> R<Did> {
    let no: Int = match rt::handled(rt::catch(|| Ok(*rt::list::last(&d.undone)?)))? {
        Some(x) => x,
        None => return Err(rt::fail("NothingToRedo", vec![])),
    };
    let did: Did = act(d, &crate::together::model::Act::new_redo(no)?)?;
    let tmp4 = did.clone();
    let mut tmp1 = did.desk.clone();
    let tmp2 = rt::list::concat(&d.done, &[no]);
    rt::claim(crate::conform::list_no(&tmp2)?, "field `done`")?;
    tmp1.done = tmp2;
    let tmp3 = rt::list::take(
        &d.undone,
        rt::int::sub(rt::int::count(d.undone.len()), 1)?,
    )?;
    rt::claim(crate::conform::list_no(&tmp3)?, "field `undone`")?;
    tmp1.undone = tmp3;
    let mut tmp5 = tmp4;
    let tmp6 = tmp1;
    tmp5.desk = tmp6;
    Ok(tmp5)
}

/// somebody else's change, whenever it comes and however often
///
/// Fn `together.desk.hear`, `together/desk.slg:75`.
pub fn hear(d: &Desk, c: &crate::together::model::Change) -> R<Desk> {
    let mut tmp1 = d.to_owned();
    let tmp2 = crate::together::shared::hear(&d.text, c)?;
    tmp1.text = tmp2;
    Ok(tmp1)
}

/// of these changes, those that have not come: neither in nor waiting for another
///
/// Fn `together.desk.lacks`, `together/desk.slg:78`.
pub fn lacks(
    d: &Desk,
    of: &[crate::together::model::Change],
) -> R<Vec<crate::together::model::Change>> {
    let heard: BTreeMap<Int, Int> = d.text.heard.clone();
    let waiting: BTreeSet<crate::together::model::Change> = d.text.waiting.clone();
    rt::list::filter(
        of,
        |it: &crate::together::model::Change| -> R<bool> {
            Ok(
                (!crate::together::shared::has(&heard, &it.name)?)
                    && (!waiting.contains(it)),
            )
        },
    )
}
