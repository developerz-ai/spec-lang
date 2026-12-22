//! Module `together.page`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};
use crate::machine::Machine;
use std::collections::BTreeSet;

/// Type `together.page.Side`, `together/page.slg:15`.
/// Checked against `1..=2` wherever a value of it is given.
pub type Side = Int;

/// a caret stands behind a character and not at a number, so it stays there while others type; and what is on its way waits here
///
/// Record `together.page.Pane`, `together/page.slg:17`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pane {
    pub desk: crate::together::desk::Desk,
    pub caret: Opt<crate::together::model::Key>,
    pub coming: Vec<crate::together::model::Change>,
}

impl Show for Pane {
    fn show(&self) -> String {
        rt::show::record(
            "Pane",
            &[
                ("desk", self.desk.show()),
                ("caret", self.caret.show()),
                ("coming", self.coming.show()),
            ],
        )
    }
}

impl Pane {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        desk: crate::together::desk::Desk,
        caret: Option<Opt<crate::together::model::Key>>,
        coming: Option<Vec<crate::together::model::Change>>,
    ) -> R<Self> {
        let caret = caret.unwrap_or_default();
        let coming = coming.unwrap_or_default();
        Ok(Pane { desk, caret, coming })
    }
}

/// two people, and whether the wire between them is cut
///
/// Record `together.page.Table`, `together/page.slg:20`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Table {
    pub left: Pane,
    pub right: Pane,
    pub apart: bool,
}

impl Show for Table {
    fn show(&self) -> String {
        rt::show::record(
            "Table",
            &[
                ("left", self.left.show()),
                ("right", self.right.show()),
                ("apart", self.apart.show()),
            ],
        )
    }
}

impl Table {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(left: Option<Pane>, right: Option<Pane>, apart: Option<bool>) -> R<Self> {
        let left = match left {
            Some(v) => v,
            None => {
                Pane::new(
                    crate::together::desk::Desk::new(1, None, None, None)?,
                    None,
                    None,
                )?
            }
        };
        let right = match right {
            Some(v) => v,
            None => {
                Pane::new(
                    crate::together::desk::Desk::new(2, None, None, None)?,
                    None,
                    None,
                )?
            }
        };
        let apart = apart.unwrap_or_default();
        Ok(Table { left, right, apart })
    }
}

/// so many characters go at a place, and these come
///
/// Record `together.page.Splice`, `together/page.slg:27`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Splice {
    pub at: Int,
    pub cut: Int,
    pub add: String,
}

impl Show for Splice {
    fn show(&self) -> String {
        rt::show::record(
            "Splice",
            &[("at", self.at.show()), ("cut", self.cut.show()), ("add", self.add.show())],
        )
    }
}

impl Splice {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(at: Int, cut: Int, add: String) -> R<Self> {
        rt::claim(crate::conform::count(&at)?, "field `at`")?;
        rt::claim(crate::conform::count(&cut)?, "field `cut`")?;
        Ok(Splice { at, cut, add })
    }
}

/// neighbours of one hand, in the text or out of it
///
/// Record `together.page.Piece`, `together/page.slg:152`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Piece {
    pub text: String,
    pub by: Int,
    pub gone: bool,
}

impl Show for Piece {
    fn show(&self) -> String {
        rt::show::record(
            "Piece",
            &[
                ("text", self.text.show()),
                ("by", self.by.show()),
                ("gone", self.gone.show()),
            ],
        )
    }
}

impl Piece {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(text: String, by: Int, gone: bool) -> R<Self> {
        rt::claim(crate::conform::site(&by)?, "field `by`")?;
        Ok(Piece { text, by, gone })
    }
}

/// Fn `together.page.pane`, `together/page.slg:25`.
pub fn pane(m: &mut Machine, side: Int) -> R<Pane> {
    rt::claim(crate::conform::side(&side)?, "argument `side` of together.page.pane")?;
    Ok(if side == 1 { m.world.table.left.clone() } else { m.world.table.right.clone() })
}

/// how many characters two texts have alike from the front, `most` at the most: found by halving, since what is alike up to a place is alike before it
///
/// Fn `together.page.alike`, `together/page.slg:30`.
pub fn alike(a: &str, b: &str, most: Int) -> R<Int> {
    let mut sure: Int = 0;
    let mut over: Int = rt::int::add(most, 1)?;
    while rt::int::sub(over, sure)? > 1 {
        rt::budget::turn()?;
        let half: Int = rt::int::shr(rt::int::add(sure, over)?, 1)?;
        if rt::text::take(a, half) == rt::text::take(b, half) {
            sure = half;
        } else {
            over = half;
        }
    }
    Ok(sure)
}

/// a box says only what it holds after a keystroke. The caret tells which of several alike was typed: what stands after it was there before
///
/// Fn `together.page.splice`, `together/page.slg:48`.
pub fn splice(was: &str, now: &str, caret: Int) -> R<Splice> {
    rt::claim(
        crate::conform::count(&caret)?,
        "argument `caret` of together.page.splice",
    )?;
    let same: Int = rt::int::sub(rt::text::size(now), caret)?
        .max(0)
        .min(rt::text::size(was));
    let behind: Int = if rt::text::drop(was, rt::int::sub(rt::text::size(was), same)?)
        == rt::text::drop(now, rt::int::sub(rt::text::size(now), same)?)
    {
        same
    } else {
        0
    };
    let before: Int = alike(
        was,
        now,
        rt::int::sub(rt::text::size(now), behind)?
            .min(rt::int::sub(rt::text::size(was), behind)?),
    )?;
    Splice::new(
        before,
        rt::int::sub(rt::int::sub(rt::text::size(was), behind)?, before)?,
        rt::text::take(
            &rt::text::drop(now, before),
            rt::int::sub(rt::int::sub(rt::text::size(now), behind)?, before)?,
        ),
    )
}

/// Fn `together.page.hears`, `together/page.slg:74`.
pub fn hears(p: &Pane, cs: &[crate::together::model::Change]) -> R<Pane> {
    let mut tmp1 = p.to_owned();
    let tmp2 = rt::list::fold(
        cs,
        p.desk.clone(),
        |
            d: crate::together::desk::Desk,
            c: &crate::together::model::Change,
        | -> R<crate::together::desk::Desk> { crate::together::desk::hear(&d, c) },
    )?;
    tmp1.desk = tmp2;
    let tmp3 = Vec::<crate::together::model::Change>::new();
    tmp1.coming = tmp3;
    Ok(tmp1)
}

/// while the wire is whole, what is on its way is there at once
///
/// Fn `together.page.settled`, `together/page.slg:77`.
pub fn settled(t: &Table) -> R<Table> {
    Ok(
        if t.apart {
            t.to_owned()
        } else {
            {
                let mut tmp1 = t.to_owned();
                let tmp2 = hears(&t.left, &t.left.coming)?;
                tmp1.left = tmp2;
                let tmp3 = hears(&t.right, &t.right.coming)?;
                tmp1.right = tmp3;
                tmp1
            }
        },
    )
}

/// Fn `together.page.sends`, `together/page.slg:82`.
pub fn sends(p: &Pane, c: &crate::together::model::Change) -> R<Pane> {
    let mut tmp1 = p.to_owned();
    let tmp2 = rt::list::concat(&p.coming, std::slice::from_ref(c));
    tmp1.coming = tmp2;
    Ok(tmp1)
}

/// one person did something: it shows on their side, and is on its way to the other
///
/// Fn `together.page.told`, `together/page.slg:84`.
pub fn told(
    m: &mut Machine,
    side: Int,
    d: &crate::together::desk::Did,
    stands: &Opt<crate::together::model::Key>,
) -> R<Table> {
    rt::claim(crate::conform::side(&side)?, "argument `side` of together.page.told")?;
    let mut tmp1 = pane(m, side)?;
    let tmp2 = d.desk.clone();
    tmp1.desk = tmp2;
    let tmp3 = stands.to_owned();
    tmp1.caret = tmp3;
    let here: Pane = tmp1;
    settled(
        &(if side == 1 {
            {
                let tmp4 = m.world.table.clone();
                let tmp5 = here.clone();
                let mut tmp6 = tmp4;
                let tmp7 = tmp5;
                tmp6.left = tmp7;
                let tmp8 = sends(&m.world.table.right, &d.change)?;
                tmp6.right = tmp8;
                tmp6
            }
        } else {
            {
                let tmp9 = m.world.table.clone();
                let mut tmp10 = tmp9;
                let tmp11 = sends(&m.world.table.left, &d.change)?;
                tmp10.left = tmp11;
                let tmp12 = here.clone();
                tmp10.right = tmp12;
                tmp10
            }
        }),
    )
}

/// Fn `together.page.key_before`, `together/page.slg:93`.
pub fn key_before(
    d: &crate::together::desk::Desk,
    at: Int,
) -> R<Opt<crate::together::model::Key>> {
    rt::claim(crate::conform::count(&at)?, "argument `at` of together.page.key_before")?;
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

/// what the box of one side holds
///
/// Fn `together.page.text`, `together/page.slg:133`.
pub fn text(m: &mut Machine, side: Int) -> R<String> {
    rt::claim(crate::conform::side(&side)?, "argument `side` of together.page.text")?;
    crate::together::shared::text(&pane(m, side)?.desk.text)
}

/// where the caret of one side stands: behind its character, or where that was
///
/// Fn `together.page.caret_at`, `together/page.slg:136`.
pub fn caret_at(m: &mut Machine, side: Int) -> R<Int> {
    rt::claim(
        crate::conform::side(&side)?,
        "argument `side` of together.page.caret_at",
    )?;
    let tmp1 = pane(m, side)?.caret;
    let result: Int = match &tmp1 {
        Opt::None => 0,
        Opt::Some(tmp2) => {
            let k = (*tmp2).clone();
            {
                let line: Vec<crate::together::model::Cell> = pane(m, side)?
                    .desk
                    .text
                    .line;
                let upto: Int = match rt::handled(
                    rt::list::position(
                        &line,
                        |it: &crate::together::model::Cell| -> R<bool> {
                            Ok(it.key == k)
                        },
                    ),
                )? {
                    Some(Opt::Some(x)) => x,
                    _ => return Err(rt::fail("NotThere", vec![])),
                };
                let taken_back: BTreeSet<crate::together::model::Name> = pane(m, side)?
                    .desk
                    .text
                    .taken_back;
                rt::int::count(
                    rt::list::filter(
                            &rt::list::take(&line, rt::int::add(upto, 1)?)?,
                            |it: &crate::together::model::Cell| -> R<bool> {
                                crate::together::shared::is_shown(&taken_back, it)
                            },
                        )?
                        .len(),
                )
            }
        }
    };
    rt::claim(crate::conform::count(&result)?, "the result of together.page.caret_at")?;
    Ok(result)
}

/// Fn `together.page.is_apart`, `together/page.slg:147`.
pub fn is_apart(m: &mut Machine) -> R<bool> {
    Ok(m.world.table.apart)
}

/// what waits for the wire on its way to one side, as it will go over it
///
/// Fn `together.page.held_back`, `together/page.slg:149`.
pub fn held_back(m: &mut Machine, side: Int) -> R<Vec<String>> {
    rt::claim(
        crate::conform::side(&side)?,
        "argument `side` of together.page.held_back",
    )?;
    rt::list::map(
        &pane(m, side)?.coming,
        |it: &crate::together::model::Change| -> R<String> {
            crate::together::wire::say(it)
        },
    )
}

/// who typed what, and what was erased and still marks its place
///
/// Fn `together.page.pieces`, `together/page.slg:155`.
pub fn pieces(m: &mut Machine, side: Int) -> R<Vec<Piece>> {
    rt::claim(crate::conform::side(&side)?, "argument `side` of together.page.pieces")?;
    let all: crate::together::shared::Shared = pane(m, side)?.desk.text;
    rt::list::fold(
        &all.line,
        Vec::<Piece>::new(),
        |done: Vec<Piece>, c: &crate::together::model::Cell| -> R<Vec<Piece>> {
            joined(
                &done,
                &Piece::new(
                    c.char.clone(),
                    c.key.of.by,
                    !crate::together::shared::is_shown(&all.taken_back, c)?,
                )?,
            )
        },
    )
}

/// Fn `together.page.joined`, `together/page.slg:167`.
pub fn joined(done: &[Piece], p: &Piece) -> R<Vec<Piece>> {
    if rt::int::count(done.len()) == 0 {
        return Ok(vec![p.to_owned()]);
    }
    let last: Piece = rt::list::last(done)?.to_owned();
    if (last.by != p.by) || (last.gone != p.gone) {
        return Ok(rt::list::concat(done, std::slice::from_ref(p)));
    }
    let tmp3 = rt::list::take(done, rt::int::sub(rt::int::count(done.len()), 1)?)?;
    let mut tmp1 = last.clone();
    let tmp2 = format!("{}{}", last.text, p.text);
    tmp1.text = tmp2;
    Ok(rt::list::concat(&tmp3, &[tmp1]))
}

/// a keystroke, a paste, a word deleted: whatever it was, the box holds this now and its caret is there
///
/// Rule `together.page.typed`, `together/page.slg:96`.
///
/// One atomic step: nothing can end it after its first write.
pub fn typed(m: &mut Machine, side: Int, now: &str, caret: Int) -> R<()> {
    rt::claim(crate::conform::side(&side)?, "argument `side` of together.page.typed")?;
    rt::claim(
        crate::conform::count(&caret)?,
        "argument `caret` of together.page.typed",
    )?;
    let was: crate::together::desk::Desk = pane(m, side)?.desk;
    let s: Splice = splice(&crate::together::shared::text(&was.text)?, now, caret)?;
    let d: crate::together::desk::Did = crate::together::desk::edit(
        &was,
        s.at,
        s.cut,
        &s.add,
    )?;
    let tmp1 = told(m, side, &d, &key_before(&d.desk, caret.min(rt::text::size(now)))?)?;
    m.set_table(tmp1);
    Ok(())
}

/// the caret went somewhere else, and nothing was typed
///
/// Rule `together.page.pointed`, `together/page.slg:105`.
///
/// One atomic step: nothing can end it after its first write.
pub fn pointed(m: &mut Machine, side: Int, at: Int) -> R<()> {
    rt::claim(crate::conform::side(&side)?, "argument `side` of together.page.pointed")?;
    rt::claim(crate::conform::count(&at)?, "argument `at` of together.page.pointed")?;
    rt::guard(
        rt::catch(|| Ok(
            at
                <= rt::int::count(
                    crate::together::shared::shown(&pane(m, side)?.desk.text)?.len(),
                ),
        )),
        "PastTheEnd",
    )?;
    let tmp1 = pane(m, side)?;
    let mut tmp2 = tmp1;
    let tmp3 = key_before(&pane(m, side)?.desk, at)?;
    tmp2.caret = tmp3;
    let here: Pane = tmp2;
    m.set_table(
        if side == 1 {
            {
                let mut tmp4 = m.world.table.clone();
                let tmp5 = here.clone();
                tmp4.left = tmp5;
                tmp4
            }
        } else {
            {
                let mut tmp6 = m.world.table.clone();
                let tmp7 = here.clone();
                tmp6.right = tmp7;
                tmp6
            }
        },
    );
    Ok(())
}

/// one's own last step back, whatever the other did since
///
/// Rule `together.page.undo`, `together/page.slg:113`.
///
/// One atomic step: nothing can end it after its first write.
pub fn undo(m: &mut Machine, side: Int) -> R<()> {
    rt::claim(crate::conform::side(&side)?, "argument `side` of together.page.undo")?;
    let tmp1 = crate::together::desk::undo(&pane(m, side)?.desk)?;
    let tmp2 = pane(m, side)?.caret;
    let tmp3 = told(m, side, &tmp1, &tmp2)?;
    m.set_table(tmp3);
    Ok(())
}

/// and forward again
///
/// Rule `together.page.redo`, `together/page.slg:119`.
///
/// One atomic step: nothing can end it after its first write.
pub fn redo(m: &mut Machine, side: Int) -> R<()> {
    rt::claim(crate::conform::side(&side)?, "argument `side` of together.page.redo")?;
    let tmp1 = crate::together::desk::redo(&pane(m, side)?.desk)?;
    let tmp2 = pane(m, side)?.caret;
    let tmp3 = told(m, side, &tmp1, &tmp2)?;
    m.set_table(tmp3);
    Ok(())
}

/// cut, or joined again: then all that was held back comes at once
///
/// Rule `together.page.flip`, `together/page.slg:125`.
///
/// One atomic step: nothing can end it after its first write.
pub fn flip(m: &mut Machine) -> R<()> {
    let tmp1 = m.world.table.clone();
    let mut tmp2 = tmp1;
    let tmp3 = !m.world.table.apart;
    tmp2.apart = tmp3;
    m.set_table(settled(&tmp2)?);
    Ok(())
}

/// wherever the caret is said to be, the text comes out as the box has it
///
/// Test `together.page.a_splice_gives_what_the_box_holds`, `together/page.slg:68`.
pub fn a_splice_gives_what_the_box_holds(
    _m: &mut Machine,
    was: String,
    now: String,
    caret: Int,
) -> R<()> {
    rt::claim(
        crate::conform::count(&caret)?,
        "argument `caret` of together.page.a_splice_gives_what_the_box_holds",
    )?;
    rt::digest::value("was", &was);
    rt::digest::value("now", &now);
    rt::digest::value("caret", &caret);
    let s: Splice = splice(&was, &now, caret)?;
    rt::assert(
        format!(
            "{}{}{}",
            rt::text::take(&was, s.at),
            s.add,
            rt::text::drop(&was, rt::int::add(s.at, s.cut)?),
        ) == now,
    )?;
    Ok(())
}
