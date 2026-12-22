//! Module `sheet.book`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range, Show};
use crate::machine::Machine;
use std::collections::{BTreeMap, BTreeSet};

/// Record `sheet.book.Change`, `sheet/book.slg:21`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Change {
    pub was: Opt<crate::sheet::content::Content>,
    pub now: Opt<crate::sheet::content::Content>,
}

impl Show for Change {
    fn show(&self) -> String {
        rt::show::record("Change", &[("was", self.was.show()), ("now", self.now.show())])
    }
}

/// one step of the history: every cell it changed, with what was there and what is there now
///
/// Type `sheet.book.Edit`, `sheet/book.slg:23`.
/// Checked against `Map[Cell, Change]` wherever a value of it is given.
pub type Edit = BTreeMap<crate::sheet::cell::Cell, Change>;

/// who has to wait for whom: for each changed cell, and each that reads one however far, who reads it; and how many of them each has to wait for
///
/// Record `sheet.book.Plan`, `sheet/book.slg:112`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Plan {
    pub feeds: BTreeMap<crate::sheet::cell::Cell, BTreeSet<crate::sheet::cell::Cell>>,
    pub waits: BTreeMap<crate::sheet::cell::Cell, Int>,
}

impl Show for Plan {
    fn show(&self) -> String {
        rt::show::record(
            "Plan",
            &[("feeds", self.feeds.show()), ("waits", self.waits.show())],
        )
    }
}

impl Plan {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        feeds: Option<
            BTreeMap<crate::sheet::cell::Cell, BTreeSet<crate::sheet::cell::Cell>>,
        >,
        waits: Option<BTreeMap<crate::sheet::cell::Cell, Int>>,
    ) -> R<Self> {
        let feeds = feeds.unwrap_or_default();
        let waits = waits.unwrap_or_default();
        Ok(Plan { feeds, waits })
    }
}

/// Sum `sheet.book.Move`, `sheet/book.slg:170`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Move {
    Do { step: BTreeMap<crate::sheet::cell::Cell, Change> },
    Back,
    Again,
}

impl Show for Move {
    fn show(&self) -> String {
        match self {
            Move::Do { step } => rt::show::record("Do", &[("step", step.show())]),
            Move::Back => "Back".to_string(),
            Move::Again => "Again".to_string(),
        }
    }
}

/// what a formula reads; anything else reads nothing
///
/// Fn `sheet.book.reads`, `sheet/book.slg:32`.
pub fn reads(
    c: &Opt<crate::sheet::content::Content>,
) -> R<BTreeSet<crate::sheet::cell::Block>> {
    let mut found: BTreeSet<crate::sheet::cell::Block> = BTreeSet::<
        crate::sheet::cell::Block,
    >::new();
    for b in blocks(c)? {
        let tmp1 = b.clone();
        found.insert(tmp1);
    }
    Ok(found.clone())
}

/// Fn `sheet.book.blocks`, `sheet/book.slg:39`.
pub fn blocks(
    c: &Opt<crate::sheet::content::Content>,
) -> R<Vec<crate::sheet::cell::Block>> {
    Ok(
        if let Opt::Some(tmp1) = c
            && let crate::sheet::content::Content::Formula { is: e, .. } = tmp1
        {
            crate::sheet::formula::reads(e)?
        } else {
            Vec::<crate::sheet::cell::Block>::new()
        },
    )
}

/// from A1 to the last row and the last column where anything is
///
/// Fn `sheet.book.extent`, `sheet/book.slg:44`.
pub fn extent(m: &mut Machine) -> R<crate::sheet::cell::Block> {
    if rt::int::count(m.world.cells.len()) == 0 {
        return crate::sheet::cell::Block::new(1, 1, 1, 1);
    }
    let there: Vec<crate::sheet::cell::Cell> = m
        .world
        .cells
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    crate::sheet::cell::Block::new(
        1,
        1,
        rt::list::last(&there)?.row,
        rt::list::max_by(
                &there,
                |it: &crate::sheet::cell::Cell| -> R<Int> { Ok(it.col) },
            )?
            .col,
    )
}

/// the part of a block where anything is, so that a sum over a whole column looks at the rows in use
///
/// Fn `sheet.book.within`, `sheet/book.slg:52`.
pub fn within(
    b: &crate::sheet::cell::Block,
    used: &crate::sheet::cell::Block,
) -> R<crate::sheet::cell::Block> {
    let mut tmp1 = b.to_owned();
    let tmp2 = b.bottom.min(used.bottom).max(b.top);
    rt::claim(crate::conform::row_no(&tmp2)?, "field `bottom`")?;
    tmp1.bottom = tmp2;
    let tmp3 = b.right.min(used.right).max(b.left);
    rt::claim(crate::conform::col_no(&tmp3)?, "field `right`")?;
    tmp1.right = tmp3;
    Ok(tmp1)
}

/// goes through the block or through what the sheet holds, whichever is shorter
///
/// Fn `sheet.book.sight`, `sheet/book.slg:62`.
pub fn sight(
    m: &mut Machine,
    e: &crate::sheet::formula::Expr,
    used: &crate::sheet::cell::Block,
) -> R<BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value>> {
    let mut found: BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value> = BTreeMap::<
        crate::sheet::cell::Cell,
        crate::sheet::value::Value,
    >::new();
    for b in crate::sheet::formula::reads(e)? {
        let near: crate::sheet::cell::Block = within(&b, used)?;
        let tmp1 = crate::sheet::cell::size_of(&near)?;
        let there: Vec<crate::sheet::cell::Cell> = if tmp1
            <= rt::int::count(m.world.values.len())
        {
            {
                let tmp2 = crate::sheet::cell::cells_of(&near)?;
                rt::list::filter(
                    &tmp2,
                    |it: &crate::sheet::cell::Cell| -> R<bool> {
                        Ok(m.world.values.contains_key(it))
                    },
                )?
            }
        } else {
            rt::list::filter(
                &m.world.values.keys().cloned().collect::<Vec<_>>(),
                |it: &crate::sheet::cell::Cell| -> R<bool> {
                    crate::sheet::cell::holds(&near, it)
                },
            )?
        };
        for at in &there {
            let tmp3 = rt::list::map_at(&m.world.values, at)?.to_owned();
            let tmp4 = at.to_owned();
            found.insert(tmp4, tmp3);
        }
    }
    Ok(found.clone())
}

/// Fn `sheet.book.worth`, `sheet/book.slg:76`.
pub fn worth(
    m: &mut Machine,
    c: &crate::sheet::content::Content,
    used: &crate::sheet::cell::Block,
) -> R<crate::sheet::value::Value> {
    Ok(
        match c {
            crate::sheet::content::Content::Formula { is: e, .. } => {
                crate::sheet::calc::worth(e, &sight(m, e, used)?)?
            }
            _ => crate::sheet::content::alone(c)?,
        },
    )
}

/// who reads a cell: the formulas that name it, and those with a block around it
///
/// Fn `sheet.book.read_by`, `sheet/book.slg:82`.
pub fn read_by(
    m: &mut Machine,
    at: &crate::sheet::cell::Cell,
    wide: &[crate::sheet::cell::Block],
) -> R<BTreeSet<crate::sheet::cell::Cell>> {
    let mut found: BTreeSet<crate::sheet::cell::Cell> = match rt::handled(
        rt::catch(|| Ok(
            rt::list::map_get(&m.world.readers, &crate::sheet::cell::just(at)?),
        )),
    )? {
        Some(Opt::Some(x)) => x,
        _ => BTreeSet::<crate::sheet::cell::Cell>::new(),
    };
    for b in rt::list::filter(
        wide,
        |it: &crate::sheet::cell::Block| -> R<bool> { crate::sheet::cell::holds(it, at) },
    )? {
        found = rt::list::union(&found, rt::list::map_at(&m.world.readers, &b)?);
    }
    Ok(found.clone())
}

/// Fn `sheet.book.set_of`, `sheet/book.slg:90`.
pub fn set_of(
    those: &[crate::sheet::cell::Cell],
) -> R<BTreeSet<crate::sheet::cell::Cell>> {
    let mut found: BTreeSet<crate::sheet::cell::Cell> = BTreeSet::<
        crate::sheet::cell::Cell,
    >::new();
    for at in those {
        let tmp1 = at.to_owned();
        found.insert(tmp1);
    }
    Ok(found.clone())
}

/// of the cells that wait for one another, those that wait for themselves; the others only read one that does
///
/// Fn `sheet.book.circles`, `sheet/book.slg:96`.
pub fn circles(
    waiting: &BTreeSet<crate::sheet::cell::Cell>,
    feeds: &BTreeMap<crate::sheet::cell::Cell, BTreeSet<crate::sheet::cell::Cell>>,
) -> R<BTreeMap<crate::sheet::cell::Cell, Vec<crate::sheet::cell::Cell>>> {
    let mut reads_of: BTreeMap<
        crate::sheet::cell::Cell,
        BTreeSet<crate::sheet::cell::Cell>,
    > = BTreeMap::<crate::sheet::cell::Cell, BTreeSet<crate::sheet::cell::Cell>>::new();
    for from in waiting.iter().cloned().collect::<Vec<_>>() {
        for to in rt::list::filter(
            &rt::list::map_at(feeds, &from)?.iter().cloned().collect::<Vec<_>>(),
            |it: &crate::sheet::cell::Cell| -> R<bool> { Ok(waiting.contains(it)) },
        )? {
            let tmp1 = rt::list::union(
                &match rt::list::map_get(&reads_of, &to) {
                    Opt::Some(x) => x,
                    Opt::None => BTreeSet::<crate::sheet::cell::Cell>::new(),
                },
                &BTreeSet::from([from.clone()]),
            );
            let tmp2 = to.clone();
            reads_of.insert(tmp2, tmp1);
        }
    }
    let mut found: BTreeMap<crate::sheet::cell::Cell, Vec<crate::sheet::cell::Cell>> = BTreeMap::<
        crate::sheet::cell::Cell,
        Vec<crate::sheet::cell::Cell>,
    >::new();
    for at in waiting.iter().cloned().collect::<Vec<_>>() {
        let way: Vec<crate::sheet::cell::Cell> = crate::sheet::circle::through(
            &at,
            &reads_of,
        )?;
        if rt::int::count(way.len()) > 0 {
            let tmp3 = way.clone();
            let tmp4 = at.clone();
            found.insert(tmp4, tmp3);
        }
    }
    Ok(found.clone())
}

/// Fn `sheet.book.plan`, `sheet/book.slg:115`.
pub fn plan(m: &mut Machine, changed: &[crate::sheet::cell::Cell]) -> R<Plan> {
    let wide: Vec<crate::sheet::cell::Block> = rt::list::filter(
        &m.world.readers.keys().cloned().collect::<Vec<_>>(),
        |it: &crate::sheet::cell::Block| -> R<bool> {
            Ok(crate::sheet::cell::size_of(it)? > 1)
        },
    )?;
    let mut feeds: BTreeMap<
        crate::sheet::cell::Cell,
        BTreeSet<crate::sheet::cell::Cell>,
    > = BTreeMap::<crate::sheet::cell::Cell, BTreeSet<crate::sheet::cell::Cell>>::new();
    let mut waits: BTreeMap<crate::sheet::cell::Cell, Int> = BTreeMap::<
        crate::sheet::cell::Cell,
        Int,
    >::new();
    let mut front: Vec<crate::sheet::cell::Cell> = changed.to_owned();
    while rt::int::count(front.len()) > 0 {
        rt::budget::turn()?;
        let mut next: BTreeSet<crate::sheet::cell::Cell> = BTreeSet::<
            crate::sheet::cell::Cell,
        >::new();
        for at in &front {
            let tmp1 = read_by(m, at, &wide)?;
            let tmp2 = at.to_owned();
            feeds.insert(tmp2, tmp1);
            for reader in rt::list::map_at(&feeds, at)?
                .iter()
                .cloned()
                .collect::<Vec<_>>()
            {
                let tmp3 = rt::int::add(
                    match rt::list::map_get(&waits, &reader) {
                        Opt::Some(x) => x,
                        Opt::None => 0,
                    },
                    1,
                )?;
                let tmp4 = reader.clone();
                waits.insert(tmp4, tmp3);
                let tmp5 = reader.clone();
                next.insert(tmp5);
            }
        }
        front = rt::list::filter(
                &next.iter().cloned().collect::<Vec<_>>(),
                |it: &crate::sheet::cell::Cell| -> R<bool> {
                    Ok(!feeds.contains_key(it))
                },
            )?
            .iter()
            .cloned()
            .collect::<BTreeSet<_>>()
            .iter()
            .cloned()
            .collect::<Vec<_>>();
    }
    Plan::new(Some(feeds.clone()), Some(waits.clone()))
}

/// what a move writes: the step it makes, the last one the other way round, or the last one taken back
///
/// Fn `sheet.book.step_of`, `sheet/book.slg:172`.
pub fn step_of(
    m: &mut Machine,
    m_: &Move,
) -> R<BTreeMap<crate::sheet::cell::Cell, Change>> {
    Ok(
        match m_ {
            Move::Do { step, .. } => step.to_owned(),
            Move::Back => turned(rt::list::last(&m.world.past)?)?,
            Move::Again => rt::list::last(&m.world.future)?.to_owned(),
        },
    )
}

/// Fn `sheet.book.turned`, `sheet/book.slg:180`.
pub fn turned(
    step: &BTreeMap<crate::sheet::cell::Cell, Change>,
) -> R<BTreeMap<crate::sheet::cell::Cell, Change>> {
    let mut found: BTreeMap<crate::sheet::cell::Cell, Change> = BTreeMap::<
        crate::sheet::cell::Cell,
        Change,
    >::new();
    for at in step.keys().cloned().collect::<Vec<_>>() {
        let tmp1 = Change {
            was: rt::list::map_at(step, &at)?.now.clone(),
            now: rt::list::map_at(step, &at)?.was.clone(),
        };
        let tmp2 = at.clone();
        found.insert(tmp2, tmp1);
    }
    Ok(found.clone())
}

/// Fn `sheet.book.fits`, `sheet/book.slg:186`.
pub fn fits(
    m: &mut Machine,
    step: &BTreeMap<crate::sheet::cell::Cell, Change>,
) -> R<bool> {
    let tmp1 = step.keys().cloned().collect::<Vec<_>>();
    rt::list::all(
        &tmp1,
        |it: &crate::sheet::cell::Cell| -> R<bool> {
            Ok(rt::list::map_get(&m.world.cells, it) == rt::list::map_at(step, it)?.was)
        },
    )
}

/// only what is another content than before is part of the edit. When nothing is, there is none: it is not remembered, and what was undone can still be done again
///
/// Fn `sheet.book.change`, `sheet/book.slg:224`.
pub fn change(
    m: &mut Machine,
    now: &BTreeMap<crate::sheet::cell::Cell, Opt<crate::sheet::content::Content>>,
) -> R<BTreeMap<crate::sheet::cell::Cell, Change>> {
    let mut step: BTreeMap<crate::sheet::cell::Cell, Change> = BTreeMap::<
        crate::sheet::cell::Cell,
        Change,
    >::new();
    let tmp2 = now.keys().cloned().collect::<Vec<_>>();
    for at in rt::list::filter(
        &tmp2,
        |it: &crate::sheet::cell::Cell| -> R<bool> {
            let tmp1 = rt::list::map_at(now, it)?.to_owned();
            Ok(tmp1 != rt::list::map_get(&m.world.cells, it))
        },
    )? {
        let tmp3 = Change {
            was: rt::list::map_get(&m.world.cells, &at),
            now: rt::list::map_at(now, &at)?.to_owned(),
        };
        let tmp4 = at.clone();
        step.insert(tmp4, tmp3);
    }
    Ok(step.clone())
}

/// what is typed in a cell once its formula reads the lines where they are now
///
/// Fn `sheet.book.moved`, `sheet/book.slg:254`.
pub fn moved(
    c: &crate::sheet::content::Content,
    how: &crate::sheet::shift::Shift,
) -> R<crate::sheet::content::Content> {
    Ok(
        match c {
            crate::sheet::content::Content::Formula { is: e, .. } => {
                crate::sheet::content::Content::Formula {
                    is: crate::sheet::shift::after(e, how)?,
                }
            }
            _ => c.to_owned(),
        },
    )
}

/// Fn `sheet.book.shifted`, `sheet/book.slg:260`.
pub fn shifted(
    m: &mut Machine,
    how: &crate::sheet::shift::Shift,
) -> R<BTreeMap<crate::sheet::cell::Cell, Opt<crate::sheet::content::Content>>> {
    let mut now: BTreeMap<
        crate::sheet::cell::Cell,
        Opt<crate::sheet::content::Content>,
    > = BTreeMap::<crate::sheet::cell::Cell, Opt<crate::sheet::content::Content>>::new();
    for at in m.world.cells.keys().cloned().collect::<Vec<_>>() {
        let tmp1 = at.clone();
        now.insert(tmp1, Opt::None);
    }
    for from in m.world.cells.keys().cloned().collect::<Vec<_>>() {
        let tmp2 = crate::sheet::shift::cell_after(&from, how)?;
        match &tmp2 {
            Opt::Some(to) => {
                let tmp4 = Opt::Some(
                    moved(rt::list::map_at(&m.world.cells, &from)?, how)?,
                );
                let tmp5 = to.to_owned();
                now.insert(tmp5, tmp4);
            }
            Opt::None => {}
        };
    }
    Ok(now.clone())
}

/// nothing is in the last line, and no formula names it, so nothing falls off the sheet and a deletion takes the insertion back
///
/// Fn `sheet.book.has_room`, `sheet/book.slg:273`.
pub fn has_room(m: &mut Machine, line: &crate::sheet::cell::Line) -> R<bool> {
    Ok(
        match line {
            crate::sheet::cell::Line::Row { .. } => {
                rt::list::all(
                    &m.world.cells.keys().cloned().collect::<Vec<_>>(),
                    |it: &crate::sheet::cell::Cell| -> R<bool> {
                        Ok(it.row < crate::sheet::cell::LAST_ROW)
                    },
                )?
                    && rt::list::all(
                        &m.world.readers.keys().cloned().collect::<Vec<_>>(),
                        |it: &crate::sheet::cell::Block| -> R<bool> {
                            Ok(it.bottom < crate::sheet::cell::LAST_ROW)
                        },
                    )?
            }
            crate::sheet::cell::Line::Col { .. } => {
                rt::list::all(
                    &m.world.cells.keys().cloned().collect::<Vec<_>>(),
                    |it: &crate::sheet::cell::Cell| -> R<bool> {
                        Ok(it.col < crate::sheet::cell::LAST_COL)
                    },
                )?
                    && rt::list::all(
                        &m.world.readers.keys().cloned().collect::<Vec<_>>(),
                        |it: &crate::sheet::cell::Block| -> R<bool> {
                            Ok(it.right < crate::sheet::cell::LAST_COL)
                        },
                    )?
            }
        },
    )
}

/// what a person sees in a cell
///
/// Fn `sheet.book.shown`, `sheet/book.slg:307`.
pub fn shown(m: &mut Machine, at: &crate::sheet::cell::Cell) -> R<String> {
    crate::sheet::value::text(
        &match rt::list::map_get(&m.world.values, at) {
            Opt::Some(x) => x,
            Opt::None => crate::sheet::value::Value::Empty,
        },
    )
}

/// what a person finds in it when they open it
///
/// Fn `sheet.book.entry`, `sheet/book.slg:311`.
pub fn entry(m: &mut Machine, at: &crate::sheet::cell::Cell) -> R<String> {
    let tmp1 = rt::list::map_get(&m.world.cells, at);
    Ok(
        match &tmp1 {
            Opt::Some(c) => crate::sheet::content::text(c)?,
            Opt::None => String::from(""),
        },
    )
}

/// what a formula would be worth that is asked and put nowhere
///
/// Fn `sheet.book.asked`, `sheet/book.slg:318`.
pub fn asked(m: &mut Machine, typed: &str) -> R<String> {
    let tmp1 = crate::sheet::content::read(typed)?;
    Ok(
        match &tmp1 {
            Opt::Some(c) => {
                let tmp3 = extent(m)?;
                crate::sheet::value::text(&worth(m, c, &tmp3)?)?
            }
            Opt::None => String::from(""),
        },
    )
}

/// the blocks an arrow comes from when a person looks at this cell
///
/// Fn `sheet.book.read_from`, `sheet/book.slg:325`.
pub fn read_from(
    m: &mut Machine,
    at: &crate::sheet::cell::Cell,
) -> R<Vec<crate::sheet::cell::Block>> {
    Ok(
        reads(&rt::list::map_get(&m.world.cells, at))?
            .iter()
            .cloned()
            .collect::<Vec<_>>(),
    )
}

/// the cells in use as rows of texts: what they show, or what was typed
///
/// Fn `sheet.book.table`, `sheet/book.slg:329`.
pub fn table(m: &mut Machine, as_typed: bool) -> R<Vec<Vec<String>>> {
    if rt::int::count(m.world.cells.len()) == 0 {
        return Ok(Vec::<Vec<String>>::new());
    }
    let used: crate::sheet::cell::Block = extent(m)?;
    let tmp2 = (Range {
        lo: 1,
        hi: used.bottom,
        inclusive: true,
    })
        .list()?;
    rt::list::map(
        &tmp2,
        |&row: &Int| -> R<Vec<String>> {
            let tmp1 = (Range {
                lo: 1,
                hi: used.right,
                inclusive: true,
            })
                .list()?;
            rt::list::map(
                &tmp1,
                |&col: &Int| -> R<String> {
                    let at: crate::sheet::cell::Cell = crate::sheet::cell::Cell::new(
                        row,
                        col,
                    )?;
                    Ok(if as_typed { entry(m, &at)? } else { shown(m, &at)? })
                },
            )
        },
    )
}

/// works out the changed cells and everything that reads them, however far, each after all it reads; what is left then goes in a circle, and what only reads a circle comes after it
///
/// Rule `sheet.book.settle`, `sheet/book.slg:135`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn settle(m: &mut Machine, changed: &BTreeSet<crate::sheet::cell::Cell>) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            let order: Plan = plan(m, &changed.iter().cloned().collect::<Vec<_>>())?;
            let feeds: BTreeMap<
                crate::sheet::cell::Cell,
                BTreeSet<crate::sheet::cell::Cell>,
            > = order.feeds.clone();
            let mut waits: BTreeMap<crate::sheet::cell::Cell, Int> = order.waits.clone();
            let used: crate::sheet::cell::Block = extent(m)?;
            let mut rings: BTreeMap<
                crate::sheet::cell::Cell,
                Vec<crate::sheet::cell::Cell>,
            > = BTreeMap::<
                crate::sheet::cell::Cell,
                Vec<crate::sheet::cell::Cell>,
            >::new();
            let mut front: Vec<crate::sheet::cell::Cell> = rt::list::filter(
                    &changed.iter().cloned().collect::<Vec<_>>(),
                    |it: &crate::sheet::cell::Cell| -> R<bool> {
                        Ok(!waits.contains_key(it))
                    },
                )?
                .iter()
                .cloned()
                .collect::<BTreeSet<_>>()
                .iter()
                .cloned()
                .collect::<Vec<_>>();
            while rt::int::count(front.len()) > 0 || rt::int::count(waits.len()) > 0 {
                rt::budget::turn()?;
                if rt::int::count(front.len()) == 0 {
                    rings = circles(
                        &set_of(&waits.keys().cloned().collect::<Vec<_>>())?,
                        &feeds,
                    )?;
                    front = rings.keys().cloned().collect::<Vec<_>>();
                    for at in &front {
                        let tmp1 = at.to_owned();
                        waits.remove(&tmp1);
                    }
                }
                let mut next: BTreeSet<crate::sheet::cell::Cell> = BTreeSet::<
                    crate::sheet::cell::Cell,
                >::new();
                for at in &front {
                    let tmp2 = rt::list::map_get(&m.world.cells, at);
                    match &tmp2 {
                        Opt::None => {
                            let tmp3 = at.to_owned();
                            m.remove_values(tmp3);
                        }
                        Opt::Some(c) => {
                            let tmp5 = if rings.contains_key(at) {
                                crate::sheet::value::Value::Bad {
                                    is: crate::sheet::value::Trouble::Circle {
                                        through: rt::list::map_at(&rings, at)?.to_owned(),
                                    },
                                }
                            } else {
                                worth(m, c, &used)?
                            };
                            let tmp6 = at.to_owned();
                            m.set_values_at(tmp6, tmp5);
                        }
                    };
                    for reader in rt::list::filter(
                        &rt::list::map_at(&feeds, at)?
                            .iter()
                            .cloned()
                            .collect::<Vec<_>>(),
                        |it: &crate::sheet::cell::Cell| -> R<bool> {
                            Ok(waits.contains_key(it))
                        },
                    )? {
                        let tmp7 = rt::int::sub(*rt::list::map_at(&waits, &reader)?, 1)?;
                        let tmp8 = reader.clone();
                        waits.insert(tmp8, tmp7);
                        if *rt::list::map_at(&waits, &reader)? == 0 {
                            let tmp9 = reader.clone();
                            waits.remove(&tmp9);
                            let tmp10 = reader.clone();
                            next.insert(tmp10);
                        }
                    }
                }
                front = next.iter().cloned().collect::<Vec<_>>();
            }
            Ok(())
        },
    )
}

/// the one place where a cell changes. A step says what it finds, so one made for another sheet is refused. A formula is found by each block it reads, one cell or many: a block is kept whole, with its empty cells, because one of those may be filled later
///
/// Rule `sheet.book.go`, `sheet/book.slg:189`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn go(m: &mut Machine, r#move: &Move) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            rt::guard(
                rt::catch(|| Ok({
                    let tmp1 = step_of(m, r#move)?;
                    fits(m, &tmp1)?
                })),
                "DoesNotFit",
            )?;
            let step: BTreeMap<crate::sheet::cell::Cell, Change> = step_of(m, r#move)?;
            match r#move {
                Move::Do { .. } => {
                    if rt::int::count(step.len()) > 0 {
                        let tmp2 = step.clone();
                        m.push_past(tmp2);
                        m.set_future(
                            Vec::<BTreeMap<crate::sheet::cell::Cell, Change>>::new(),
                        );
                    }
                }
                Move::Back => {
                    let tmp3 = rt::list::last(&m.world.past)?.to_owned();
                    m.push_future(tmp3);
                    let tmp4 = rt::int::count(m.world.past.len()) - 1;
                    let tmp5 = m.world.past.clone();
                    let tmp6 = rt::list::remove(&tmp5, tmp4)?;
                    m.set_past(tmp6);
                }
                Move::Again => {
                    let tmp7 = step.clone();
                    m.push_past(tmp7);
                    let tmp8 = rt::int::count(m.world.future.len()) - 1;
                    let tmp9 = m.world.future.clone();
                    let tmp10 = rt::list::remove(&tmp9, tmp8)?;
                    m.set_future(tmp10);
                }
            };
            for at in step.keys().cloned().collect::<Vec<_>>() {
                for b in reads(&rt::list::map_get(&m.world.cells, &at))?
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
                {
                    let tmp11 = at.clone();
                    let tmp12 = b.clone();
                    m.take_readers_at(tmp12, tmp11)?;
                    if rt::int::count(rt::list::map_at(&m.world.readers, &b)?.len()) == 0
                    {
                        let tmp13 = b.clone();
                        m.remove_readers(tmp13);
                    }
                }
                for b in reads(&rt::list::map_at(&step, &at)?.now)?
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
                {
                    let tmp14 = rt::list::union(
                        &match rt::list::map_get(&m.world.readers, &b) {
                            Opt::Some(x) => x,
                            Opt::None => BTreeSet::<crate::sheet::cell::Cell>::new(),
                        },
                        &BTreeSet::from([at.clone()]),
                    );
                    let tmp15 = b.clone();
                    m.set_readers_at(tmp15, tmp14);
                }
                let tmp16 = &rt::list::map_at(&step, &at)?.now;
                match tmp16 {
                    Opt::Some(c) => {
                        let tmp18 = c.to_owned();
                        let tmp19 = at.clone();
                        m.set_cells_at(tmp19, tmp18);
                    }
                    Opt::None => {
                        let tmp20 = at.clone();
                        m.remove_cells(tmp20);
                    }
                };
            }
            settle(m, &set_of(&step.keys().cloned().collect::<Vec<_>>())?)?;
            Ok(())
        },
    )
}

/// one cell is typed into; typing nothing empties it
///
/// Rule `sheet.book.put`, `sheet/book.slg:234`.
///
/// One atomic step: nothing can end it after its first write.
pub fn put(m: &mut Machine, at: &crate::sheet::cell::Cell, typed: &str) -> R<()> {
    let tmp1 = Move::Do {
        step: change(
            m,
            &rt::map_of(vec![(at.to_owned(), crate::sheet::content::read(typed)?)]),
        )?,
    };
    go(m, &tmp1)?;
    Ok(())
}

/// everything goes and a table comes, from A1 on, in one step: a file is opened
///
/// Rule `sheet.book.open`, `sheet/book.slg:240`.
///
/// One atomic step: nothing can end it after its first write.
pub fn open(m: &mut Machine, rows: &[Vec<String>]) -> R<()> {
    rt::guard(
        rt::catch(|| Ok(
            rt::int::count(rows.len()) <= crate::sheet::cell::LAST_ROW
                && rt::list::all(
                    rows,
                    |it: &Vec<String>| -> R<bool> {
                        Ok(rt::int::count(it.len()) <= crate::sheet::cell::LAST_COL)
                    },
                )?,
        )),
        "TooLarge",
    )?;
    let mut now: BTreeMap<
        crate::sheet::cell::Cell,
        Opt<crate::sheet::content::Content>,
    > = BTreeMap::<crate::sheet::cell::Cell, Opt<crate::sheet::content::Content>>::new();
    for at in m.world.cells.keys().cloned().collect::<Vec<_>>() {
        let tmp1 = at.clone();
        now.insert(tmp1, Opt::None);
    }
    for row in (Range {
        lo: 1,
        hi: rt::int::count(rows.len()),
        inclusive: true,
    })
        .list()?
    {
        for col in (Range {
            lo: 1,
            hi: rt::int::count(rt::list::at(rows, row - 1)?.len()),
            inclusive: true,
        })
            .list()?
        {
            let tmp2 = crate::sheet::content::read(
                rt::list::at(rt::list::at(rows, row - 1)?, col - 1)?,
            )?;
            let tmp3 = crate::sheet::cell::Cell::new(row, col)?;
            now.insert(tmp3, tmp2);
        }
    }
    let tmp4 = Move::Do { step: change(m, &now)? };
    go(m, &tmp4)?;
    Ok(())
}

/// an empty line comes before this one, and formulas go on reading the cells they read
///
/// Rule `sheet.book.insert`, `sheet/book.slg:280`.
///
/// One atomic step: nothing can end it after its first write.
pub fn insert(m: &mut Machine, line: &crate::sheet::cell::Line) -> R<()> {
    rt::guard(has_room(m, line), "NoRoom")?;
    let tmp1 = shifted(
        m,
        &(crate::sheet::shift::Shift::Open {
            line: line.to_owned(),
        }),
    )?;
    let tmp2 = Move::Do {
        step: change(m, &tmp1)?,
    };
    go(m, &tmp2)?;
    Ok(())
}

/// a line goes with what is in it; a formula that read a cell of it says so
///
/// Rule `sheet.book.delete`, `sheet/book.slg:287`.
///
/// One atomic step: nothing can end it after its first write.
pub fn delete(m: &mut Machine, line: &crate::sheet::cell::Line) -> R<()> {
    let tmp1 = shifted(
        m,
        &(crate::sheet::shift::Shift::Close {
            line: line.to_owned(),
        }),
    )?;
    let tmp2 = Move::Do {
        step: change(m, &tmp1)?,
    };
    go(m, &tmp2)?;
    Ok(())
}

/// the last edit is taken back; what it changed is worked out like any other edit
///
/// Rule `sheet.book.undo`, `sheet/book.slg:293`.
///
/// One atomic step: nothing can end it after its first write.
pub fn undo(m: &mut Machine) -> R<()> {
    if !(rt::int::count(m.world.past.len()) > 0) {
        return Err(rt::fail("NothingToUndo", Vec::new()));
    }
    go(m, &Move::Back)?;
    Ok(())
}

/// the last edit that was taken back is done again
///
/// Rule `sheet.book.redo`, `sheet/book.slg:300`.
///
/// One atomic step: nothing can end it after its first write.
pub fn redo(m: &mut Machine) -> R<()> {
    if !(rt::int::count(m.world.future.len()) > 0) {
        return Err(rt::fail("NothingToRedo", Vec::new()));
    }
    go(m, &Move::Again)?;
    Ok(())
}
