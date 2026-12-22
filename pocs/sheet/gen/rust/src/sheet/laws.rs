//! Module `sheet.laws`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range, Show};
use crate::machine::Machine;
use std::collections::{BTreeMap, BTreeSet};

/// Type `sheet.laws.Sheet`, `sheet/laws.slg:17`.
/// Checked against `Map[Cell, Content]` wherever a value of it is given.
pub type Sheet = BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content>;

/// Rule set `sheet.laws.Edited`, `sheet/laws.slg:35`.
/// The calls of `sheet.book.put`, `sheet.book.open`, `sheet.book.insert`, `sheet.book.delete`, `sheet.book.undo`, `sheet.book.redo`, `sheet.book.go`, `sheet.command.run`, `sheet.tests.corner.play`, `sheet.tests.corner.insert`, `sheet.tests.corner.delete`: a value of it is a `crate::machine::Event` of one of them.
pub type Edited = crate::machine::Event;

/// Rule set `sheet.laws.Nearby`, `sheet/laws.slg:48`.
/// The calls of `sheet.tests.corner.play`, `sheet.tests.corner.insert`, `sheet.tests.corner.delete`, `sheet.book.undo`, `sheet.book.redo`: a value of it is a `crate::machine::Event` of one of them.
pub type Nearby = crate::machine::Event;

/// a history as somebody would write it who has all the time and room: the sheet before each edit, and after each that was taken back
///
/// Record `sheet.laws.Told`, `sheet/laws.slg:60`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Told {
    pub past: Vec<BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content>>,
    pub future: Vec<BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content>>,
    pub right: bool,
}

impl Show for Told {
    fn show(&self) -> String {
        rt::show::record(
            "Told",
            &[
                ("past", self.past.show()),
                ("future", self.future.show()),
                ("right", self.right.show()),
            ],
        )
    }
}

impl Told {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        past: Option<
            Vec<BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content>>,
        >,
        future: Option<
            Vec<BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content>>,
        >,
        right: Option<bool>,
    ) -> R<Self> {
        let past = past.unwrap_or_default();
        let future = future.unwrap_or_default();
        let right = right.unwrap_or(true);
        Ok(Told { past, future, right })
    }
}

/// each step finds what the one before it left, going on or going back
///
/// Fn `sheet.laws.hangs_together`, `sheet/laws.slg:19`.
pub fn hangs_together(
    cells: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content>,
    steps: &[BTreeMap<crate::sheet::cell::Cell, crate::sheet::book::Change>],
    back: bool,
) -> R<bool> {
    let mut now: BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content> = cells
        .to_owned();
    for step in rt::list::reversed(steps) {
        for at in step.keys().cloned().collect::<Vec<_>>() {
            let change: crate::sheet::book::Change = rt::list::map_at(&step, &at)?
                .to_owned();
            if rt::list::map_get(&now, &at)
                != (if back { change.now.clone() } else { change.was.clone() })
            {
                return Ok(false);
            }
            let tmp1 = if back { change.was.clone() } else { change.now.clone() };
            match &tmp1 {
                Opt::Some(c) => {
                    let tmp3 = c.to_owned();
                    let tmp4 = at.clone();
                    now.insert(tmp4, tmp3);
                }
                Opt::None => {
                    let tmp5 = at.clone();
                    now.remove(&tmp5);
                }
            };
        }
    }
    Ok(true)
}

/// nothing is asked about an edit made before the first step: what was there then is not known
///
/// Fn `sheet.laws.told`, `sheet/laws.slg:63`.
pub fn told(
    so_far: &Told,
    before: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content>,
    after: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content>,
    undone: bool,
    redone: bool,
) -> R<Told> {
    if undone {
        return Told::new(
            Some(
                rt::list::take(
                    &so_far.past,
                    (rt::int::count(so_far.past.len()) - 1).max(0),
                )?,
            ),
            Some(rt::list::concat(&so_far.future, std::slice::from_ref(before))),
            Some(
                so_far.right
                    && (rt::int::count(so_far.past.len()) == 0
                        || *rt::list::last(&so_far.past)? == *after),
            ),
        );
    }
    if redone {
        return Told::new(
            Some(rt::list::concat(&so_far.past, std::slice::from_ref(before))),
            Some(
                rt::list::take(
                    &so_far.future,
                    (rt::int::count(so_far.future.len()) - 1).max(0),
                )?,
            ),
            Some(
                so_far.right
                    && (rt::int::count(so_far.future.len()) == 0
                        || *rt::list::last(&so_far.future)? == *after),
            ),
        );
    }
    if *before == *after {
        return Ok(so_far.to_owned());
    }
    Told::new(
        Some(rt::list::concat(&so_far.past, std::slice::from_ref(before))),
        None,
        Some(so_far.right),
    )
}

/// who reads what, with every cell where it is after the change; a cell that went reads nothing and is read by nobody
///
/// Fn `sheet.laws.moved`, `sheet/laws.slg:98`.
pub fn moved(
    reads: &BTreeMap<crate::sheet::cell::Cell, BTreeSet<crate::sheet::cell::Cell>>,
    how: &crate::sheet::shift::Shift,
) -> R<BTreeMap<crate::sheet::cell::Cell, BTreeSet<crate::sheet::cell::Cell>>> {
    let mut found: BTreeMap<
        crate::sheet::cell::Cell,
        BTreeSet<crate::sheet::cell::Cell>,
    > = BTreeMap::<crate::sheet::cell::Cell, BTreeSet<crate::sheet::cell::Cell>>::new();
    for at in reads.keys().cloned().collect::<Vec<_>>() {
        for read in rt::list::map_at(reads, &at)?.iter().cloned().collect::<Vec<_>>() {
            let tmp1 = (
                crate::sheet::shift::cell_after(&at, how)?,
                crate::sheet::shift::cell_after(&read, how)?,
            );
            if let Opt::Some(from) = &tmp1.0 && let Opt::Some(to) = &tmp1.1 {
                {
                    let tmp6 = rt::list::union(
                        &match rt::list::map_get(&found, from) {
                            Opt::Some(x) => x,
                            Opt::None => BTreeSet::<crate::sheet::cell::Cell>::new(),
                        },
                        &BTreeSet::from([to.to_owned()]),
                    );
                    let tmp7 = from.to_owned();
                    found.insert(tmp7, tmp6);
                }
            } else {
                {}
            };
        }
    }
    Ok(found.clone())
}

/// Fn `sheet.laws.read_on`, `sheet/laws.slg:112`.
pub fn read_on(
    before: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content>,
    after: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content>,
    how: &crate::sheet::shift::Shift,
) -> R<bool> {
    Ok(
        crate::sheet::plain::reads(after)?
            == moved(&crate::sheet::plain::reads(before)?, how)?,
    )
}

/// only the cells that a circle names have other names afterwards
///
/// Fn `sheet.laws.worth_on`, `sheet/laws.slg:115`.
pub fn worth_on(
    before: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value>,
    after: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value>,
    how: &crate::sheet::shift::Shift,
) -> R<bool> {
    rt::list::all(
        &before.keys().cloned().collect::<Vec<_>>(),
        |c: &crate::sheet::cell::Cell| -> R<bool> {
            let to: crate::sheet::cell::Cell = match rt::handled(
                crate::sheet::shift::cell_after(c, how),
            )? {
                Some(Opt::Some(x)) => x,
                _ => c.to_owned(),
            };
            Ok(
                rt::list::map_get(after, &to)
                    == Opt::Some(rt::list::map_at(before, c)?.to_owned())
                    || crate::sheet::tests::circles::ring(rt::list::map_at(before, c)?)?
                        != Vec::<crate::sheet::cell::Cell>::new(),
            )
        },
    )
}

/// the order in which cells are filled does not matter, nor whether they come one by one or all at once
///
/// Test `sheet.laws.filled_in_any_order`, `sheet/laws.slg:131`.
pub fn filled_in_any_order(
    m: &mut Machine,
    what: BTreeMap<crate::sheet::tests::corner::Spot, crate::sheet::tests::corner::Typed>,
) -> R<()> {
    rt::digest::value("what", &what);
    for s in what.keys().cloned().collect::<Vec<_>>() {
        crate::sheet::tests::corner::play(m, &s, rt::list::map_at(&what, &s)?)?;
    }
    let one_by_one: BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value> = m
        .world
        .values
        .clone();
    crate::sheet::book::open(m, &Vec::<Vec<String>>::new())?;
    rt::assert(rt::int::count(m.world.values.len()) == 0)?;
    for s in rt::list::reversed(&what.keys().cloned().collect::<Vec<_>>()) {
        crate::sheet::tests::corner::play(m, &s, rt::list::map_at(&what, &s)?)?;
    }
    rt::assert(m.world.values == one_by_one)?;
    crate::sheet::book::open(m, &Vec::<Vec<String>>::new())?;
    crate::sheet::book::open(
        m,
        &rt::list::map(
            &(Range {
                lo: 1,
                hi: 4,
                inclusive: true,
            })
                .list()?,
            |&r: &Int| -> R<Vec<String>> {
                rt::list::map(
                    &(Range {
                        lo: 1,
                        hi: 3,
                        inclusive: true,
                    })
                        .list()?,
                    |&c: &Int| -> R<String> {
                        crate::sheet::tests::corner::typed(
                            &match rt::handled(
                                rt::catch(|| Ok(
                                    rt::list::map_get(
                                        &what,
                                        &crate::sheet::tests::corner::Spot::new(r, c)?,
                                    ),
                                )),
                            )? {
                                Some(Opt::Some(x)) => x,
                                _ => crate::sheet::tests::corner::Typed::Nothing,
                            },
                        )
                    },
                )
            },
        )?,
    )?;
    rt::assert(m.world.values == one_by_one)?;
    Ok(())
}

/// a sheet saved with its formulas and opened again is the same sheet
///
/// Test `sheet.laws.saved_and_opened_again`, `sheet/laws.slg:145`.
pub fn saved_and_opened_again(
    m: &mut Machine,
    what: BTreeMap<crate::sheet::tests::corner::Spot, crate::sheet::tests::corner::Typed>,
) -> R<()> {
    rt::digest::value("what", &what);
    for s in what.keys().cloned().collect::<Vec<_>>() {
        crate::sheet::tests::corner::play(m, &s, rt::list::map_at(&what, &s)?)?;
    }
    let kept: BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content> = m
        .world
        .cells
        .clone();
    let saved: String = crate::sheet::csv::write(&crate::sheet::book::table(m, true)?)?;
    crate::sheet::book::open(m, &Vec::<Vec<String>>::new())?;
    crate::sheet::book::open(m, &crate::sheet::csv::read(&saved)?)?;
    rt::assert(m.world.cells == kept)?;
    Ok(())
}

/// each formula is found by what it reads now, and by nothing it read before. And the history is one of this sheet: going back through it, every step finds what it left, and so does going on through what was taken back
///
/// Law `sheet.laws.readers_and_history_fit_the_cells`, `sheet/laws.slg:50`.
pub fn readers_and_history_fit_the_cells(
    _m: &mut Machine,
    t: crate::machine::Trace,
) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::World| -> R<bool> {
            Ok(
                w.readers == crate::sheet::plain::readers(&w.cells)?
                    && hangs_together(&w.cells, &w.past, true)?
                    && hangs_together(&w.cells, &w.future, false)?,
            )
        },
    )
}

/// working out only what changed gives what working out everything gives
///
/// Law `sheet.laws.worth_what_it_should_be`, `sheet/laws.slg:56`.
pub fn worth_what_it_should_be(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::World| -> R<bool> {
            Ok(w.values == crate::sheet::plain::values(&w.cells)?)
        },
    )
}

/// undo after any edits gives the sheet before them, redo the one after
///
/// Law `sheet.laws.the_history_is_what_was`, `sheet/laws.slg:83`.
pub fn the_history_is_what_was(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    Ok(
        rt::list::fold(
                &t.steps,
                Told::new(None, None, None)?,
                |so_far: Told, s: &crate::machine::Step| -> R<Told> {
                    told(
                        &so_far,
                        &s.before.cells,
                        &s.after.cells,
                        (matches!(&s.event, crate::machine::Event::Undo { .. }))
                            && (s.reply.is_ok()),
                        (matches!(&s.event, crate::machine::Event::Redo { .. }))
                            && (s.reply.is_ok()),
                    )
                },
            )?
            .right,
    )
}

/// whatever line comes or goes, a formula reads the cells it read, where they are now; and an empty line that comes moves values and changes none
///
/// Law `sheet.laws.a_line_moves_what_is_there`, `sheet/laws.slg:122`.
pub fn a_line_moves_what_is_there(
    _m: &mut Machine,
    t: crate::machine::Trace,
) -> R<bool> {
    rt::list::all(
        &t.steps,
        |s: &crate::machine::Step| -> R<bool> {
            Ok(
                ((!((matches!(
                    &s.event,
                    crate::machine::Event::SheetTestsCornerInsert { .. }
                )) && (s.reply.is_ok())))
                    || (read_on(
                        &s.before.cells,
                        &s.after.cells,
                        &(crate::sheet::shift::Shift::Open {
                            line: crate::sheet::tests::corner::line(
                                &match &s.event {
                                    crate::machine::Event::SheetTestsCornerInsert {
                                        near: x,
                                        ..
                                    } => x.clone(),
                                    crate::machine::Event::SheetTestsCornerDelete {
                                        near: x,
                                        ..
                                    } => x.clone(),
                                    #[allow(unreachable_patterns)]
                                    _ => {
                                        return Err(
                                            rt::stop(
                                                "E-TYPE-MISMATCH",
                                                "the event has no argument `near`",
                                            ),
                                        );
                                    }
                                },
                            )?,
                        }),
                    )?
                        && worth_on(
                            &s.before.values,
                            &s.after.values,
                            &(crate::sheet::shift::Shift::Open {
                                line: crate::sheet::tests::corner::line(
                                    &match &s.event {
                                        crate::machine::Event::SheetTestsCornerInsert {
                                            near: x,
                                            ..
                                        } => x.clone(),
                                        crate::machine::Event::SheetTestsCornerDelete {
                                            near: x,
                                            ..
                                        } => x.clone(),
                                        #[allow(unreachable_patterns)]
                                        _ => {
                                            return Err(
                                                rt::stop(
                                                    "E-TYPE-MISMATCH",
                                                    "the event has no argument `near`",
                                                ),
                                            );
                                        }
                                    },
                                )?,
                            }),
                        )?))
                    && ((!((matches!(
                        &s.event,
                        crate::machine::Event::SheetTestsCornerDelete { .. }
                    )) && (s.reply.is_ok())))
                        || read_on(
                            &s.before.cells,
                            &s.after.cells,
                            &(crate::sheet::shift::Shift::Close {
                                line: crate::sheet::tests::corner::line(
                                    &match &s.event {
                                        crate::machine::Event::SheetTestsCornerInsert {
                                            near: x,
                                            ..
                                        } => x.clone(),
                                        crate::machine::Event::SheetTestsCornerDelete {
                                            near: x,
                                            ..
                                        } => x.clone(),
                                        #[allow(unreachable_patterns)]
                                        _ => {
                                            return Err(
                                                rt::stop(
                                                    "E-TYPE-MISMATCH",
                                                    "the event has no argument `near`",
                                                ),
                                            );
                                        }
                                    },
                                )?,
                            }),
                        )?),
            )
        },
    )
}
