//! Every value a world, a call or a constant holds, by the type it stands at: what a draw takes again.

use crate::rt::{Int, Opt};
use crate::rt::draw::Seen;
use crate::machine::{Event, World};
use std::collections::{BTreeMap, BTreeSet};

/// The values of each type of which one may be drawn again.
#[derive(Clone, Debug, Default)]
pub struct Typed {
    /// `Text`
    pub text: Vec<String>,
    /// `Count`
    pub count: Vec<Int>,
    /// `Few`
    pub few: Vec<String>,
    /// `0..=3`
    pub range_0_3: Vec<Int>,
    /// `Change`
    pub change: Vec<crate::together::model::Change>,
    /// `Table`
    pub table: Vec<crate::together::page::Table>,
    /// `Seat`
    pub seat: Vec<Int>,
    /// `Place`
    pub place: Vec<Int>,
    /// `Cut`
    pub cut: Vec<Int>,
    /// `Int where self >= 0`
    pub int_where5: Vec<Int>,
    /// `Stroke`
    pub stroke: Vec<crate::together::tests::page::Stroke>,
    /// `Text where self.size <= 2`
    pub text_where4: Vec<String>,
    /// `Name`
    pub name: Vec<crate::together::model::Name>,
    /// `Act`
    pub act: Vec<crate::together::model::Act>,
    /// `Pane`
    pub pane: Vec<crate::together::page::Pane>,
    /// `Desk`
    pub desk: Vec<crate::together::desk::Desk>,
    /// `1..=3`
    pub range_1_3: Vec<Int>,
    /// `0..=9`
    pub range_0_9: Vec<Int>,
    /// `0..=2`
    pub range_0_2: Vec<Int>,
    /// `Int`
    pub int: Vec<Int>,
    /// `Side`
    pub side: Vec<Int>,
    /// `0..=5`
    pub range_0_5: Vec<Int>,
    /// `Site`
    pub site: Vec<Int>,
    /// `No`
    pub no: Vec<Int>,
    /// `Shared`
    pub shared: Vec<crate::together::shared::Shared>,
    /// `1..=2`
    pub range_1_2: Vec<Int>,
    /// `Int where self >= 1`
    pub int_where0: Vec<Int>,
    /// `Int where self >= 1`
    pub int_where1: Vec<Int>,
    /// `Key`
    pub key: Vec<crate::together::model::Key>,
    /// `Int where self >= 0`
    pub int_where2: Vec<Int>,
    /// `Cell`
    pub cell: Vec<crate::together::model::Cell>,
    /// `Text where self.size == 1`
    pub text_where3: Vec<String>,
}

/// Every value a world holds.
pub fn world(world: &World, seen: &mut Seen<Typed>) {
    see_table(&world.table, seen);
    see_map_seat_desk(&world.desks, seen);
    see_list_change(&world.sent, seen);
    see_option_desk(&world.mine, seen);
    see_list_change(&world.log, seen);
}

/// Every value the arguments of a call hold.
pub fn event(event: &Event, seen: &mut Seen<Typed>) {
    match event {
        Event::TogetherRoomEdit { who: x0, at: x1, cut: x2, add: x3 } => {
            see_seat(x0, seen);
            see_place(x1, seen);
            see_cut(x2, seen);
            see_few(x3, seen);
        }
        Event::TogetherRoomUndo { who: x0 } => {
            see_seat(x0, seen);
        }
        Event::TogetherRoomRedo { who: x0 } => {
            see_seat(x0, seen);
        }
        Event::Bring { to: x0, nth: x1 } => {
            see_seat(x0, seen);
            see_place(x1, seen);
        }
        Event::BringAgain { to: x0, nth: x1 } => {
            see_seat(x0, seen);
            see_place(x1, seen);
        }
        Event::BringAll { to: x0 } => {
            see_seat(x0, seen);
        }
        _ => {}
    }
}

/// A value of `Table`, and what it holds.
fn see_table(v: &crate::together::page::Table, seen: &mut Seen<Typed>) {
    seen.of.table.push(v.to_owned());
    see_pane(&v.left, seen);
    see_pane(&v.right, seen);
}

/// A value of `Map[Seat, Desk]`, and what it holds.
fn see_map_seat_desk(
    v: &BTreeMap<Int, crate::together::desk::Desk>,
    seen: &mut Seen<Typed>,
) {
    for (k, x) in v {
        see_seat(k, seen);
        see_desk(x, seen);
    }
}

/// A value of `List[Change]`, and what it holds.
fn see_list_change(v: &[crate::together::model::Change], seen: &mut Seen<Typed>) {
    for x in v {
        see_change(x, seen);
    }
}

/// A value of `Option[Desk]`, and what it holds.
fn see_option_desk(v: &Opt<crate::together::desk::Desk>, seen: &mut Seen<Typed>) {
    if let Opt::Some(x) = v {
        see_desk(x, seen);
    }
}

/// A value of `Seat`, and what it holds.
fn see_seat(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.seat.push(*v);
    see_range_1_3(v, seen);
}

/// A value of `Place`, and what it holds.
fn see_place(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.place.push(*v);
    see_range_0_9(v, seen);
}

/// A value of `Cut`, and what it holds.
fn see_cut(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.cut.push(*v);
    see_range_0_2(v, seen);
}

/// A value of `Few`, and what it holds.
fn see_few(v: &str, seen: &mut Seen<Typed>) {
    seen.of.few.push(v.to_owned());
    see_text_where4(v, seen);
}

/// A value of `Pane`, and what it holds.
fn see_pane(v: &crate::together::page::Pane, seen: &mut Seen<Typed>) {
    seen.of.pane.push(v.to_owned());
    see_desk(&v.desk, seen);
    see_option_key(&v.caret, seen);
    see_list_change(&v.coming, seen);
}

/// A value of `Desk`, and what it holds.
fn see_desk(v: &crate::together::desk::Desk, seen: &mut Seen<Typed>) {
    seen.of.desk.push(v.to_owned());
    see_site(&v.site, seen);
    see_list_no(&v.done, seen);
    see_list_no(&v.undone, seen);
    see_shared(&v.text, seen);
}

/// A value of `Change`, and what it holds.
fn see_change(v: &crate::together::model::Change, seen: &mut Seen<Typed>) {
    seen.of.change.push(v.to_owned());
    see_name(&v.name, seen);
    see_act(&v.act, seen);
}

/// A value of `1..=3`, and what it holds.
fn see_range_1_3(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_1_3.push(*v);
    seen.ints.push(*v);
}

/// A value of `0..=9`, and what it holds.
fn see_range_0_9(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_0_9.push(*v);
    seen.ints.push(*v);
}

/// A value of `0..=2`, and what it holds.
fn see_range_0_2(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_0_2.push(*v);
    seen.ints.push(*v);
}

/// A value of `Text where self.size <= 2`, and what it holds.
fn see_text_where4(v: &str, seen: &mut Seen<Typed>) {
    seen.of.text_where4.push(v.to_owned());
    see_text(v, seen);
}

/// A value of `Option[Key]`, and what it holds.
fn see_option_key(v: &Opt<crate::together::model::Key>, seen: &mut Seen<Typed>) {
    if let Opt::Some(x) = v {
        see_key(x, seen);
    }
}

/// A value of `Site`, and what it holds.
fn see_site(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.site.push(*v);
    see_int_where0(v, seen);
}

/// A value of `List[No]`, and what it holds.
fn see_list_no(v: &[Int], seen: &mut Seen<Typed>) {
    for x in v {
        see_no(x, seen);
    }
}

/// A value of `Shared`, and what it holds.
fn see_shared(v: &crate::together::shared::Shared, seen: &mut Seen<Typed>) {
    seen.of.shared.push(v.to_owned());
    see_list_cell(&v.line, seen);
    see_set_name(&v.taken_back, seen);
    see_map_site_no(&v.heard, seen);
    see_set_change(&v.waiting, seen);
}

/// A value of `Name`, and what it holds.
fn see_name(v: &crate::together::model::Name, seen: &mut Seen<Typed>) {
    seen.of.name.push(v.to_owned());
    see_site(&v.by, seen);
    see_no(&v.no, seen);
}

/// A value of `Act`, and what it holds.
fn see_act(v: &crate::together::model::Act, seen: &mut Seen<Typed>) {
    seen.of.act.push(v.to_owned());
    match v {
        crate::together::model::Act::Edit {
            erased: x0,
            typed: x1,
            after: x2,
            before: x3,
        } => {
            see_list_key(x0, seen);
            see_text(x1, seen);
            see_option_key(x2, seen);
            see_option_key(x3, seen);
        }
        crate::together::model::Act::Undo { no: x0 } => {
            see_no(x0, seen);
        }
        crate::together::model::Act::Redo { no: x0 } => {
            see_no(x0, seen);
        }
    }
}

/// A value of `Text`, and what it holds.
fn see_text(v: &str, seen: &mut Seen<Typed>) {
    seen.of.text.push(v.to_owned());
    seen.texts.push(v.to_owned());
}

/// A value of `Key`, and what it holds.
fn see_key(v: &crate::together::model::Key, seen: &mut Seen<Typed>) {
    seen.of.key.push(v.to_owned());
    see_name(&v.of, seen);
    see_int_where2(&v.nth, seen);
}

/// A value of `Int where self >= 1`, and what it holds.
fn see_int_where0(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.int_where0.push(*v);
    see_int(v, seen);
}

/// A value of `No`, and what it holds.
fn see_no(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.no.push(*v);
    see_int_where1(v, seen);
}

/// A value of `List[Cell]`, and what it holds.
fn see_list_cell(v: &[crate::together::model::Cell], seen: &mut Seen<Typed>) {
    for x in v {
        see_cell(x, seen);
    }
}

/// A value of `Set[Name]`, and what it holds.
fn see_set_name(v: &BTreeSet<crate::together::model::Name>, seen: &mut Seen<Typed>) {
    for x in v {
        see_name(x, seen);
    }
}

/// A value of `Map[Site, No]`, and what it holds.
fn see_map_site_no(v: &BTreeMap<Int, Int>, seen: &mut Seen<Typed>) {
    for (k, x) in v {
        see_site(k, seen);
        see_no(x, seen);
    }
}

/// A value of `Set[Change]`, and what it holds.
fn see_set_change(v: &BTreeSet<crate::together::model::Change>, seen: &mut Seen<Typed>) {
    for x in v {
        see_change(x, seen);
    }
}

/// A value of `List[Key]`, and what it holds.
fn see_list_key(v: &[crate::together::model::Key], seen: &mut Seen<Typed>) {
    for x in v {
        see_key(x, seen);
    }
}

/// A value of `Int where self >= 0`, and what it holds.
fn see_int_where2(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.int_where2.push(*v);
    see_int(v, seen);
}

/// A value of `Int`, and what it holds.
fn see_int(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.int.push(*v);
    seen.ints.push(*v);
}

/// A value of `Int where self >= 1`, and what it holds.
fn see_int_where1(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.int_where1.push(*v);
    see_int(v, seen);
}

/// A value of `Cell`, and what it holds.
fn see_cell(v: &crate::together::model::Cell, seen: &mut Seen<Typed>) {
    seen.of.cell.push(v.to_owned());
    see_key(&v.key, seen);
    see_text_where3(&v.char, seen);
    see_option_key(&v.after, seen);
    see_option_key(&v.before, seen);
    see_set_name(&v.erased_by, seen);
}

/// A value of `Text where self.size == 1`, and what it holds.
fn see_text_where3(v: &str, seen: &mut Seen<Typed>) {
    seen.of.text_where3.push(v.to_owned());
    see_text(v, seen);
}
