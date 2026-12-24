//! Every value a world, a call or a constant holds, by the type it stands at: what a draw takes again.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use crate::rt::draw::Seen;
use crate::machine::{Event, World};
use std::collections::BTreeMap;
use crate::rt::exact::Exact;
use crate::rt::id::Id;
use crate::rt::time::Time;

/// The values of each type of which one may be drawn again.
#[derive(Clone, Debug, Default)]
pub struct Typed {
    /// `Id[User]`
    pub id_user: Vec<Id>,
    /// `Money[EUR]`
    pub decimal_2_with_unit: Vec<crate::units::Eur>,
    /// `Time`
    pub time: Vec<Time>,
    /// `Money[EUR] where self >= 0EUR`
    pub decimal_2_with_unit_where3: Vec<crate::units::Eur>,
    /// `Sku`
    pub sku: Vec<String>,
    /// `Text[1..=80]`
    pub text_of_1_to_80: Vec<String>,
    /// `Money[EUR] where self > 0EUR`
    pub decimal_2_with_unit_where4: Vec<crate::units::Eur>,
    /// `1..=1000`
    pub range_1_1000: Vec<Int>,
    /// `List[Line] where 1 <= self.size <= 10`
    pub list_line_where5: Vec<Vec<crate::shop::Line>>,
    /// `Id[Order]`
    pub id_order: Vec<Id>,
    /// `Order`
    pub order: Vec<crate::shop::Order>,
    /// `Good`
    pub good: Vec<crate::shop::Good>,
    /// `Money[EUR] where self >= 0EUR`
    pub decimal_2_with_unit_where2: Vec<crate::units::Eur>,
    /// `Payment`
    pub payment: Vec<crate::shop::Payment>,
    /// `Text`
    pub text: Vec<String>,
    /// `Line`
    pub line: Vec<crate::shop::Line>,
    /// `Text[1..=200]`
    pub text_of_1_to_200: Vec<String>,
    /// `Text[1..=20]`
    pub text_of_1_to_20: Vec<String>,
    /// `Money[EUR] where self > 0EUR`
    pub decimal_2_with_unit_where0: Vec<crate::units::Eur>,
    /// `Int where self >= 0`
    pub int_where1: Vec<Int>,
    /// `1..=99`
    pub range_1_99: Vec<Int>,
    /// `Int`
    pub int: Vec<Int>,
    /// Every length of time, in nanoseconds.
    pub times: Vec<Int>,
    /// Every decimal and every amount of money.
    pub amounts: Vec<Exact>,
}

/// Every value a world holds.
pub fn world(world: &World, seen: &mut Seen<Typed>) {
    if seen.knows(1) {
        see_map_id_order_order(&world.order, seen);
    }
    see_map_sku_good(&world.goods, seen);
    see_map_id_user_decimal_2_with_unit_where2(&world.cards, seen);
    see_list_payment(&world.payments, seen);
    if seen.knows(2) {
        see_map_text_id_user(&world.keys, seen);
    }
}

/// Every value the arguments of a call hold.
pub fn event(event: &Event, seen: &mut Seen<Typed>) {
    match event {
        Event::OrderAdd { owner: x0, lines: x1, total: x2, until: x3, note: x5, .. } => {
            see_id_user(x0, seen);
            see_list_line(x1, seen);
            see_decimal_2_with_unit(x2, seen);
            see_time(x3, seen);
            if seen.knows(1) {
                see_option_text_of_1_to_200(x5, seen);
            }
        }
        Event::Place { by: x0, lines: x1, note: x2 } => {
            see_id_user(x0, seen);
            see_list_line_where5(x1, seen);
            if seen.knows(1) {
                see_option_text_of_1_to_200(x2, seen);
            }
        }
        Event::Pay { by: x0, id: x1 } => {
            see_id_user(x0, seen);
            see_id_order(x1, seen);
        }
        Event::Cancel { by: x0, id: x1 } => {
            see_id_user(x0, seen);
            see_id_order(x1, seen);
        }
        Event::Remark { by: x0, id: x1, note: x2 } => {
            see_id_user(x0, seen);
            see_id_order(x1, seen);
            if seen.knows(1) {
                see_option_text_of_1_to_200(x2, seen);
            }
        }
        _ => {}
    }
}

/// Every value the constants of `shop.goods_are_on_the_shelf_or_in_an_order` hold.
pub fn law_2(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::shop::ANA;
    see_id_user(&c0, seen);
    let c1 = crate::shop::BOB;
    see_id_user(&c1, seen);
    Ok(())
}

/// Every value the constants of `shop.an_order_is_paid_once` hold.
pub fn law_3(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::shop::ANA;
    see_id_user(&c0, seen);
    let c1 = crate::shop::BOB;
    see_id_user(&c1, seen);
    Ok(())
}

/// Every value the constants of `shop.money_is_paid_or_on_a_card` hold.
pub fn law_4(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::shop::ANA;
    see_id_user(&c0, seen);
    let c1 = crate::shop::BOB;
    see_id_user(&c1, seen);
    Ok(())
}

/// Every value the constants of `shop.an_order_names_a_good_once` hold.
pub fn law_5(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::shop::ANA;
    see_id_user(&c0, seen);
    let c1 = crate::shop::BOB;
    see_id_user(&c1, seen);
    Ok(())
}

/// Every value the constants of `shop.only_its_owner_changes_an_order` hold.
pub fn law_6(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::shop::ANA;
    see_id_user(&c0, seen);
    let c1 = crate::shop::BOB;
    see_id_user(&c1, seen);
    Ok(())
}

/// Every value the constants of `shop.an_order_waits_its_time` hold.
pub fn law_7(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::shop::ANA;
    see_id_user(&c0, seen);
    let c1 = crate::shop::BOB;
    see_id_user(&c1, seen);
    Ok(())
}

/// Every value the constants of `shop.an_order_is_its_owners` hold.
pub fn test_4(_m: &mut Machine, seen: &mut Seen<Typed>) -> R<()> {
    let c0 = crate::shop::ANA;
    see_id_user(&c0, seen);
    let c1 = crate::shop::BOB;
    see_id_user(&c1, seen);
    Ok(())
}

/// A value of `Map[Id[Order], Order]`, and what it holds.
fn see_map_id_order_order(v: &BTreeMap<Id, crate::shop::Order>, seen: &mut Seen<Typed>) {
    for (k, x) in v {
        see_id_order(k, seen);
        see_order(x, seen);
    }
}

/// A value of `Map[Sku, Good]`, and what it holds.
fn see_map_sku_good(v: &BTreeMap<String, crate::shop::Good>, seen: &mut Seen<Typed>) {
    for (k, x) in v {
        see_sku(k, seen);
        see_good(x, seen);
    }
}

/// A value of `Map[Id[User], Money[EUR] where self >= 0EUR]`, and what it holds.
fn see_map_id_user_decimal_2_with_unit_where2(
    v: &BTreeMap<Id, crate::units::Eur>,
    seen: &mut Seen<Typed>,
) {
    for (k, x) in v {
        see_id_user(k, seen);
        see_decimal_2_with_unit_where2(x, seen);
    }
}

/// A value of `List[Payment]`, and what it holds.
fn see_list_payment(v: &[crate::shop::Payment], seen: &mut Seen<Typed>) {
    for x in v {
        see_payment(x, seen);
    }
}

/// A value of `Map[Text, Id[User]]`, and what it holds.
fn see_map_text_id_user(v: &BTreeMap<String, Id>, seen: &mut Seen<Typed>) {
    for (k, x) in v {
        see_text(k, seen);
        see_id_user(x, seen);
    }
}

/// A value of `Id[User]`, and what it holds.
fn see_id_user(v: &Id, seen: &mut Seen<Typed>) {
    seen.of.id_user.push(*v);
}

/// A value of `List[Line]`, and what it holds.
fn see_list_line(v: &[crate::shop::Line], seen: &mut Seen<Typed>) {
    for x in v {
        see_line(x, seen);
    }
}

/// A value of `Money[EUR]`, and what it holds.
fn see_decimal_2_with_unit(v: &crate::units::Eur, seen: &mut Seen<Typed>) {
    seen.of.decimal_2_with_unit.push(*v);
    seen.of.amounts.extend(rt::exact::of(v.0, 2));
}

/// A value of `Time`, and what it holds.
fn see_time(v: &Time, seen: &mut Seen<Typed>) {
    seen.of.time.push(*v);
    seen.of.times.push(v.0);
}

/// A value of `Option[Text[1..=200]]`, and what it holds.
fn see_option_text_of_1_to_200(v: &Opt<String>, seen: &mut Seen<Typed>) {
    if let Opt::Some(x) = v {
        see_text_of_1_to_200(x, seen);
    }
}

/// A value of `List[Line] where 1 <= self.size <= 10`, and what it holds.
fn see_list_line_where5(v: &[crate::shop::Line], seen: &mut Seen<Typed>) {
    seen.of.list_line_where5.push(v.to_owned());
    see_list_line(v, seen);
}

/// A value of `Id[Order]`, and what it holds.
fn see_id_order(v: &Id, seen: &mut Seen<Typed>) {
    seen.of.id_order.push(*v);
}

/// A value of `Order`, and what it holds.
fn see_order(v: &crate::shop::Order, seen: &mut Seen<Typed>) {
    seen.of.order.push(v.to_owned());
    see_id_order(&v.id, seen);
    see_id_user(&v.owner, seen);
    see_list_line(&v.lines, seen);
    see_decimal_2_with_unit(&v.total, seen);
    see_time(&v.until, seen);
    if seen.knows(1) {
        see_option_text_of_1_to_200(&v.note, seen);
    }
}

/// A value of `Sku`, and what it holds.
fn see_sku(v: &str, seen: &mut Seen<Typed>) {
    seen.of.sku.push(v.to_owned());
    see_text_of_1_to_20(v, seen);
}

/// A value of `Good`, and what it holds.
fn see_good(v: &crate::shop::Good, seen: &mut Seen<Typed>) {
    seen.of.good.push(v.to_owned());
    see_sku(&v.sku, seen);
    see_text_of_1_to_80(&v.name, seen);
    see_decimal_2_with_unit_where0(&v.price, seen);
    see_int_where1(&v.stock, seen);
}

/// A value of `Money[EUR] where self >= 0EUR`, and what it holds.
fn see_decimal_2_with_unit_where2(v: &crate::units::Eur, seen: &mut Seen<Typed>) {
    seen.of.decimal_2_with_unit_where2.push(*v);
    see_decimal_2_with_unit(v, seen);
}

/// A value of `Payment`, and what it holds.
fn see_payment(v: &crate::shop::Payment, seen: &mut Seen<Typed>) {
    seen.of.payment.push(v.to_owned());
    see_id_order(&v.order, seen);
    see_decimal_2_with_unit(&v.amount, seen);
}

/// A value of `Text`, and what it holds.
fn see_text(v: &str, seen: &mut Seen<Typed>) {
    seen.of.text.push(v.to_owned());
    seen.texts.push(v.to_owned());
}

/// A value of `Line`, and what it holds.
fn see_line(v: &crate::shop::Line, seen: &mut Seen<Typed>) {
    seen.of.line.push(v.to_owned());
    see_sku(&v.sku, seen);
    see_range_1_99(&Int::from(v.count), seen);
}

/// A value of `Text[1..=200]`, and what it holds.
fn see_text_of_1_to_200(v: &str, seen: &mut Seen<Typed>) {
    seen.of.text_of_1_to_200.push(v.to_owned());
    see_text(v, seen);
}

/// A value of `Text[1..=20]`, and what it holds.
fn see_text_of_1_to_20(v: &str, seen: &mut Seen<Typed>) {
    seen.of.text_of_1_to_20.push(v.to_owned());
    see_text(v, seen);
}

/// A value of `Text[1..=80]`, and what it holds.
fn see_text_of_1_to_80(v: &str, seen: &mut Seen<Typed>) {
    seen.of.text_of_1_to_80.push(v.to_owned());
    see_text(v, seen);
}

/// A value of `Money[EUR] where self > 0EUR`, and what it holds.
fn see_decimal_2_with_unit_where0(v: &crate::units::Eur, seen: &mut Seen<Typed>) {
    seen.of.decimal_2_with_unit_where0.push(*v);
    see_decimal_2_with_unit(v, seen);
}

/// A value of `Int where self >= 0`, and what it holds.
fn see_int_where1(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.int_where1.push(*v);
    see_int(v, seen);
}

/// A value of `1..=99`, and what it holds.
fn see_range_1_99(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.range_1_99.push(*v);
    seen.ints.push(*v);
}

/// A value of `Int`, and what it holds.
fn see_int(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.int.push(*v);
    seen.ints.push(*v);
}
