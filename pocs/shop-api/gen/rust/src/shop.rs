//! Module `shop`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};
use crate::machine::Machine;
use std::collections::{BTreeMap, BTreeSet};
use crate::rt::id::Id;
use crate::rt::time::Time;

/// Type `shop.Sku`, `shop.slg:9`.
/// Checked against `Text[1..=20]` wherever a value of it is given.
pub type Sku = String;

/// Record `shop.Good`, `shop.slg:11`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Good {
    pub sku: String,
    pub name: String,
    pub price: crate::units::Eur,
    pub stock: Int,
}

impl Show for Good {
    fn show(&self) -> String {
        rt::show::record(
            "Good",
            &[
                ("sku", self.sku.show()),
                ("name", self.name.show()),
                ("price", self.price.show()),
                ("stock", self.stock.show()),
            ],
        )
    }
}

impl Good {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        sku: String,
        name: String,
        price: crate::units::Eur,
        stock: Int,
    ) -> R<Self> {
        rt::claim(crate::conform::sku(&sku)?, "field `sku`")?;
        rt::claim(crate::conform::text_of_1_to_80(&name)?, "field `name`")?;
        rt::claim(crate::conform::decimal_2_with_unit_where0(&price)?, "field `price`")?;
        rt::claim(crate::conform::int_where1(&stock)?, "field `stock`")?;
        Ok(Good { sku, name, price, stock })
    }
}

/// Record `shop.Line`, `shop.slg:18`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Line {
    pub sku: String,
    pub count: i64,
}

impl Show for Line {
    fn show(&self) -> String {
        rt::show::record(
            "Line",
            &[("sku", self.sku.show()), ("count", Int::from(self.count).show())],
        )
    }
}

impl Line {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(sku: String, count: Int) -> R<Self> {
        rt::claim(crate::conform::sku(&sku)?, "field `sku`")?;
        rt::claim(crate::conform::range_1_99(&count)?, "field `count`")?;
        Ok(Line {
            sku,
            count: rt::word::fit::<i64>(count)?,
        })
    }
}

/// Sum `shop.Status`, `shop.slg:20`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Open,
    Paid,
    Cancelled,
    Expired,
}

impl Show for Status {
    fn show(&self) -> String {
        match self {
            Status::Open => "Open".to_string(),
            Status::Paid => "Paid".to_string(),
            Status::Cancelled => "Cancelled".to_string(),
            Status::Expired => "Expired".to_string(),
        }
    }
}

/// Record `shop.Payment`, `shop.slg:22`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Payment {
    pub order: Id,
    pub amount: crate::units::Eur,
}

impl Show for Payment {
    fn show(&self) -> String {
        rt::show::record(
            "Payment",
            &[("order", self.order.show()), ("amount", self.amount.show())],
        )
    }
}

/// Record `shop.Order`, `shop.slg:24`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Order {
    pub id: Id,
    pub owner: Id,
    pub lines: Vec<Line>,
    pub total: crate::units::Eur,
    pub until: Time,
    pub status: Status,
    pub note: Opt<String>,
}

impl Show for Order {
    fn show(&self) -> String {
        rt::show::record(
            "Order",
            &[
                ("id", self.id.show()),
                ("owner", self.owner.show()),
                ("lines", self.lines.show()),
                ("total", self.total.show()),
                ("until", self.until.show()),
                ("status", self.status.show()),
                ("note", self.note.show()),
            ],
        )
    }
}

impl Order {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        id: Id,
        owner: Id,
        lines: Vec<Line>,
        total: crate::units::Eur,
        until: Time,
        status: Option<Status>,
        note: Option<Opt<String>>,
    ) -> R<Self> {
        let status = status.unwrap_or(Status::Open);
        let note = note.unwrap_or_default();
        rt::claim(crate::conform::option_text_of_1_to_200(&note)?, "field `note`")?;
        Ok(Order {
            id,
            owner,
            lines,
            total,
            until,
            status,
            note,
        })
    }
}

/// Record `shop.Short`, `shop.slg:42`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Short {
    pub sku: String,
    pub left: Int,
}

impl Show for Short {
    fn show(&self) -> String {
        rt::show::record(
            "Short",
            &[("sku", self.sku.show()), ("left", self.left.show())],
        )
    }
}

impl Short {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(sku: String, left: Int) -> R<Self> {
        rt::claim(crate::conform::sku(&sku)?, "field `sku`")?;
        Ok(Short { sku, left })
    }
}

/// Record `shop.Declined`, `shop.slg:44`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Declined {
    pub missing: crate::units::Eur,
}

impl Show for Declined {
    fn show(&self) -> String {
        rt::show::record("Declined", &[("missing", self.missing.show())])
    }
}

/// Rule set `shop.Change`, `shop.slg:180`.
/// The calls of `shop.place`, `shop.pay`, `shop.cancel`, `shop.expire`: a value of it is a `crate::machine::Event` of one of them.
pub type Change = crate::machine::Event;

/// The claim `self > 0EUR`.
pub fn claim0(self_: crate::units::Eur) -> R<bool> {
    Ok(self_ > crate::units::Eur(0))
}

/// The claim `self >= 0`.
pub fn claim1(self_: Int) -> R<bool> {
    Ok(self_ >= 0)
}

/// The claim `self >= 0EUR`.
pub fn claim3(self_: crate::units::Eur) -> R<bool> {
    Ok(self_ >= crate::units::Eur(0))
}

/// The claim `self >= 0EUR`.
pub fn claim4(self_: crate::units::Eur) -> R<bool> {
    Ok(self_ >= crate::units::Eur(0))
}

/// The claim `self > 0EUR`.
pub fn claim5(self_: crate::units::Eur) -> R<bool> {
    Ok(self_ > crate::units::Eur(0))
}

/// The claim `1 <= self.size <= 10`.
pub fn claim6(self_: &[Line]) -> R<bool> {
    Ok(1 <= rt::int::count(self_.len()) && rt::int::count(self_.len()) <= 10)
}

/// stable: the module and the name
///
/// Constant `shop.Declined.code`, `shop.slg:44`.
pub const DECLINED_CODE: &str = "shop.Declined";

/// Constant `shop.Declined.status`, `shop.slg:44`.
pub const DECLINED_STATUS: Int = 402;

/// Constant `shop.Declined.retryable`, `shop.slg:44`.
pub const DECLINED_RETRYABLE: bool = false;

/// Constant `shop.ana`, `shop.slg:182`.
pub const ANA: Id = Id(1);

/// Constant `shop.bob`, `shop.slg:184`.
pub const BOB: Id = Id(2);

/// Fn `shop.Declined.cause`, `shop.slg:44`.
pub fn declined_cause(missing: crate::units::Eur) -> R<String> {
    Ok(format!("{} are missing on the card", missing.show()))
}

/// whoever holds a key is its customer
///
/// Fn `shop.who`, `shop.slg:81`.
pub fn who(m: &mut Machine, key: &str) -> R<Opt<Id>> {
    Ok(rt::list::map_get(&m.world.keys, key))
}

/// what is on the shelf, for everybody
///
/// Fn `shop.shelf`, `shop.slg:86`.
pub fn shelf(m: &mut Machine, under: Option<Opt<crate::units::Eur>>) -> R<Vec<Good>> {
    let under = under.unwrap_or_default();
    rt::list::filter(
        &m.world.goods.values().cloned().collect::<Vec<_>>(),
        |it: &Good| -> R<bool> {
            Ok(
                under == Opt::None
                    || (it.price
                        < match under.clone() {
                            Opt::Some(x) => x,
                            Opt::None => it.price,
                        }),
            )
        },
    )
}

/// Fn `shop.order`, `shop.slg:164`.
pub fn order(m: &mut Machine, by: Id, id: Id) -> R<Order> {
    rt::guard(
        rt::catch(|| Ok(rt::list::map_at(&m.world.order, &id)?.owner == by)),
        "NotFound",
    )?;
    Ok(rt::list::map_at(&m.world.order, &id)?.to_owned())
}

/// the newest last; `status` may stand several times
///
/// Fn `shop.mine`, `shop.slg:168`.
pub fn mine(m: &mut Machine, by: Id, status: Option<BTreeSet<Status>>) -> R<Vec<Order>> {
    let status = status.unwrap_or_default();
    rt::list::sort_by(
        &rt::list::filter(
            &m.world.order.values().cloned().collect::<Vec<_>>(),
            |it: &Order| -> R<bool> {
                Ok(
                    it.owner == by
                        && (rt::int::count(status.len()) == 0
                            || status.contains(&it.status)),
                )
            },
        )?,
        |it: &Order| -> R<Time> { Ok(it.until) },
        false,
    )
}

/// Fn `shop.card`, `shop.slg:174`.
pub fn card(m: &mut Machine, by: Id) -> R<crate::units::Eur> {
    Ok(*rt::list::map_at(&m.world.cards, &by)?)
}

/// Fn `shop.held`, `shop.slg:205`.
pub fn held(orders: &BTreeMap<Id, Order>, sku: &str) -> R<Int> {
    rt::claim(crate::conform::sku(sku)?, "argument `sku` of shop.held")?;
    rt::list::sum_by(
        &rt::list::filter(
            &rt::list::flat_map(
                &rt::list::those(
                    &orders.values().cloned().collect::<Vec<_>>(),
                    |it: &Order| -> R<bool> {
                        Ok([Status::Open, Status::Paid].contains(&it.status))
                    },
                )?,
                |it: &Order| -> R<Vec<Line>> { Ok(it.lines.clone()) },
            )?,
            |it: &Line| -> R<bool> { Ok(it.sku == *sku) },
        )?,
        |it: &Line| -> R<Int> { Ok(Int::from(it.count)) },
    )
}

/// a new row, with an id that nothing has or had
///
/// Rule `shop.Order.add`, `shop.slg:24`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn order_add_ends(
    m: &mut Machine,
    owner: Id,
    lines: &[Line],
    total: crate::units::Eur,
    until: Time,
    status: Option<Status>,
    note: Option<Opt<String>>,
) -> R<Id> {
    rt::undo::atomic(
        m,
        |m| {
            let status = status.unwrap_or(Status::Open);
            let note = note.unwrap_or_default();
            rt::claim(
                crate::conform::option_text_of_1_to_200(&note)?,
                "argument `note` of shop.Order.add",
            )?;
            let id: Id = rt::chance::id(m)?;
            let kept1: Order = Order::new(
                id,
                owner,
                lines.to_owned(),
                total,
                until,
                Some(status),
                Some(note),
            )?;
            let was2: BTreeMap<Id, Int> = rt::handled(
                    rt::catch(|| crate::kernel::shop_order_life_tags1(
                        rt::list::map_at(&m.world.order, &id)?,
                        id,
                    )),
                )?
                .unwrap_or_default();
            m.set_order_at(id, kept1);
            let tmp1 = rt::handled(
                    rt::catch(|| crate::kernel::shop_order_life_tags1(
                        rt::list::map_at(&m.world.order, &id)?,
                        id,
                    )),
                )?
                .unwrap_or_default();
            crate::kernel::shop_order_life_changed(m, &was2, &tmp1, 0)?;
            Ok(id)
        },
    )
}

/// a customer with money on a card, and the key that says who they are
///
/// Rule `shop.invite`, `shop.slg:54`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn invite(m: &mut Machine, money: Option<crate::units::Eur>) -> R<Id> {
    rt::undo::atomic(
        m,
        |m| {
            let money = match money {
                Some(x) => x,
                None => crate::units::Eur(10000),
            };
            rt::claim(
                crate::conform::decimal_2_with_unit_where4(&money)?,
                "argument `money` of shop.invite",
            )?;
            let user: Id = rt::chance::id(m)?;
            let key: String = rt::chance::token(m)?.0;
            let tmp1 = key.clone();
            m.set_keys_at(tmp1, user);
            rt::claim(
                crate::conform::decimal_2_with_unit_where3(&money)?,
                "a write to shop.cards",
            )?;
            m.set_cards_at(user, money);
            crate::machine::out_line(m, key)?;
            Ok(user)
        },
    )
}

/// more of a good, or a new one
///
/// Rule `shop.supply`, `shop.slg:66`.
///
/// One atomic step: nothing can end it after its first write.
pub fn supply(
    m: &mut Machine,
    sku: &str,
    name: &str,
    price: crate::units::Eur,
    count: Int,
) -> R<()> {
    rt::claim(crate::conform::sku(sku)?, "argument `sku` of shop.supply")?;
    rt::claim(crate::conform::text_of_1_to_80(name)?, "argument `name` of shop.supply")?;
    rt::claim(
        crate::conform::decimal_2_with_unit_where5(&price)?,
        "argument `price` of shop.supply",
    )?;
    rt::claim(crate::conform::range_1_1000(&count)?, "argument `count` of shop.supply")?;
    let left: Int = rt::handled(
            rt::catch(|| Ok(rt::list::map_at(&m.world.goods, sku)?.stock)),
        )?
        .unwrap_or_default();
    let tmp1 = Good::new(
        sku.to_owned(),
        name.to_owned(),
        price,
        rt::int::add(left, count)?,
    )?;
    let tmp2 = sku.to_owned();
    rt::claim(crate::conform::sku(&tmp2)?, "a write to shop.goods")?;
    m.set_goods_at(tmp2, tmp1);
    Ok(())
}

/// the goods are taken from the shelf at once, and wait fifteen minutes for the money
///
/// Rule `shop.place`, `shop.slg:92`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn place(
    m: &mut Machine,
    by: Id,
    lines: &[Line],
    note: Option<Opt<String>>,
) -> R<Order> {
    rt::undo::atomic(
        m,
        |m| {
            let note = note.unwrap_or_default();
            rt::claim(
                crate::conform::list_line_where6(lines)?,
                "argument `lines` of shop.place",
            )?;
            rt::claim(
                crate::conform::option_text_of_1_to_200(&note)?,
                "argument `note` of shop.place",
            )?;
            rt::guard(
                rt::catch(|| Ok(
                    rt::int::count(
                        rt::list::distinct(
                                &rt::list::map(
                                    lines,
                                    |it: &Line| -> R<String> { Ok(it.sku.clone()) },
                                )?,
                            )
                            .len(),
                    ) == rt::int::count(lines.len()),
                )),
                "Twice",
            )?;
            let mut total: crate::units::Eur = crate::units::Eur(0);
            for line in lines {
                let good: Good = match m.world.goods.get(&line.sku).cloned() {
                    Some(x) => x,
                    None => return Err(rt::fail("NoSuchGood", vec![])),
                };
                if good.stock < Int::from(line.count) {
                    return Err(
                        rt::fail_with(
                            "Short",
                            vec![
                                rt::datum({
                                    let tmp_data1: String = line.sku.clone();
                                    rt::claim(crate::conform::sku(&tmp_data1)?, "`$data1`")?;
                                    tmp_data1
                                }),
                                rt::datum::<Int>(good.stock),
                            ],
                        ),
                    );
                }
                let tmp1 = rt::int::sub(good.stock, Int::from(line.count))?;
                let tmp2 = line.sku.clone();
                rt::claim(crate::conform::int_where1(&tmp1)?, "a write to shop.goods")?;
                m.set_goods_at_stock(tmp2, tmp1)?;
                total = crate::units::Eur(
                    rt::int::add(
                        total.0,
                        rt::int::mul(good.price.0, Int::from(line.count))?,
                    )?,
                );
            }
            let id: Id = rt::chance::id(m)?;
            let tmp3 = lines.to_owned();
            let kept1: Order = Order::new(
                id,
                by,
                tmp3,
                total,
                Time(rt::int::add(m.kernel.now.0, 900000000000_i128)?),
                None,
                Some(note),
            )?;
            let was2: BTreeMap<Id, Int> = rt::handled(
                    rt::catch(|| crate::kernel::shop_order_life_tags1(
                        rt::list::map_at(&m.world.order, &id)?,
                        id,
                    )),
                )?
                .unwrap_or_default();
            m.set_order_at(id, kept1);
            let tmp4 = rt::handled(
                    rt::catch(|| crate::kernel::shop_order_life_tags1(
                        rt::list::map_at(&m.world.order, &id)?,
                        id,
                    )),
                )?
                .unwrap_or_default();
            crate::kernel::shop_order_life_changed(m, &was2, &tmp4, 3)?;
            Ok(rt::list::map_at(&m.world.order, &id)?.to_owned())
        },
    )
}

/// the whole sum leaves the card, or nothing does
///
/// Rule `shop.pay`, `shop.slg:115`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn pay(m: &mut Machine, by: Id, id: Id) -> R<Order> {
    rt::undo::atomic(
        m,
        |m| {
            rt::guard(
                rt::catch(|| Ok(rt::list::map_at(&m.world.order, &id)?.owner == by)),
                "NotFound",
            )?;
            rt::guard(
                rt::catch(|| Ok(
                    rt::list::map_at(&m.world.order, &id)?.status == Status::Open
                        && {
                            let tmp1 = m.kernel.now;
                            tmp1 < rt::list::map_at(&m.world.order, &id)?.until
                        },
                )),
                "Closed",
            )?;
            let total: crate::units::Eur = rt::list::map_at(&m.world.order, &id)?.total;
            let left: crate::units::Eur = crate::units::Eur(
                rt::int::sub(rt::list::map_at(&m.world.cards, &by)?.0, total.0)?,
            );
            if left < crate::units::Eur(0) {
                return Err(
                    rt::fail_with(
                        "Declined",
                        vec![
                            rt::datum::<
                                crate::units::Eur,
                            >(crate::units::Eur(rt::int::neg(left.0)?)),
                        ],
                    ),
                );
            }
            rt::claim(
                crate::conform::decimal_2_with_unit_where3(&left)?,
                "a write to shop.cards",
            )?;
            m.set_cards_at(by, left);
            m.push_payments(Payment {
                order: id,
                amount: total,
            });
            let was1: Int = rt::handled(
                    rt::catch(|| crate::kernel::shop_order_life_tag(
                        &rt::list::map_at(&m.world.order, &id)?.status,
                    )),
                )?
                .unwrap_or(-1);
            m.set_order_at_status(id, Status::Paid)?;
            let tmp2 = crate::kernel::shop_order_life_tag(
                &rt::list::map_at(&m.world.order, &id)?.status,
            )?;
            crate::kernel::shop_order_life_moved(m, id, was1, tmp2, 4)?;
            Ok(rt::list::map_at(&m.world.order, &id)?.to_owned())
        },
    )
}

/// an order that is not paid can be given up, and its goods are for sale again
///
/// Rule `shop.cancel`, `shop.slg:131`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn cancel(m: &mut Machine, by: Id, id: Id) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            rt::guard(
                rt::catch(|| Ok(rt::list::map_at(&m.world.order, &id)?.owner == by)),
                "NotFound",
            )?;
            rt::guard(
                rt::catch(|| Ok(
                    rt::list::map_at(&m.world.order, &id)?.status == Status::Open,
                )),
                "Closed",
            )?;
            let tmp1 = rt::list::map_at(&m.world.order, &id)?.lines.clone();
            back_on_the_shelf(m, &tmp1)?;
            let was1: Int = rt::handled(
                    rt::catch(|| crate::kernel::shop_order_life_tag(
                        &rt::list::map_at(&m.world.order, &id)?.status,
                    )),
                )?
                .unwrap_or(-1);
            m.set_order_at_status(id, Status::Cancelled)?;
            let tmp2 = crate::kernel::shop_order_life_tag(
                &rt::list::map_at(&m.world.order, &id)?.status,
            )?;
            crate::kernel::shop_order_life_moved(m, id, was1, tmp2, 5)?;
            Ok(())
        },
    )
}

/// goods that nobody pays for are for sale again
///
/// Rule `shop.expire`, `shop.slg:141`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn expire(m: &mut Machine) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            let tmp1 = m.world.order.values().cloned().collect::<Vec<_>>();
            for late in rt::list::filter(
                &tmp1,
                |it: &Order| -> R<bool> {
                    Ok(it.status == Status::Open && it.until <= m.kernel.now)
                },
            )? {
                back_on_the_shelf(m, &late.lines)?;
                let kept1: Id = late.id;
                let was2: Int = rt::handled(
                        rt::catch(|| crate::kernel::shop_order_life_tag(
                            &rt::list::map_at(&m.world.order, &kept1)?.status,
                        )),
                    )?
                    .unwrap_or(-1);
                m.set_order_at_status(kept1, Status::Expired)?;
                let tmp2 = crate::kernel::shop_order_life_tag(
                    &rt::list::map_at(&m.world.order, &kept1)?.status,
                )?;
                crate::kernel::shop_order_life_moved(m, kept1, was2, tmp2, 6)?;
            }
            Ok(())
        },
    )
}

/// Rule `shop.back_on_the_shelf`, `shop.slg:151`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn back_on_the_shelf(m: &mut Machine, lines: &[Line]) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            for line in lines {
                let tmp1 = rt::int::add(
                    rt::list::map_at(&m.world.goods, &line.sku)?.stock,
                    Int::from(line.count),
                )?;
                let tmp2 = line.sku.clone();
                rt::claim(crate::conform::int_where1(&tmp1)?, "a write to shop.goods")?;
                m.set_goods_at_stock(tmp2, tmp1)?;
            }
            Ok(())
        },
    )
}

/// a word to whoever packs it, or none
///
/// Rule `shop.remark`, `shop.slg:156`.
///
/// One atomic step: nothing can end it after its first write.
pub fn remark(m: &mut Machine, by: Id, id: Id, note: &Opt<String>) -> R<()> {
    rt::claim(
        crate::conform::option_text_of_1_to_200(note)?,
        "argument `note` of shop.remark",
    )?;
    rt::guard(
        rt::catch(|| Ok(rt::list::map_at(&m.world.order, &id)?.owner == by)),
        "NotFound",
    )?;
    m.set_order_at_note(id, note.to_owned())?;
    Ok(())
}

/// nine packets of tea came in: three wait for the money of ana, one is paid for
///
/// Test `shop.nine_packets`, `shop.slg:186`.
pub fn nine_packets(m: &mut Machine) -> R<()> {
    rt::world::test(m, "shop.nine_packets()");
    Ok(())
}

/// Test `shop.a_shop_with_customers`, `shop.slg:247`.
pub fn a_shop_with_customers(m: &mut Machine) -> R<()> {
    rt::world::test(m, "shop.a_shop_with_customers()");
    rt::world::call(m, |m| supply(m, "tea", "Tea", crate::units::Eur(350), 5))?;
    rt::world::call(m, |m| supply(m, "cup", "Cup", crate::units::Eur(4000), 9))?;
    Ok(())
}

/// each customer has a key of their own, which says who they are and nothing else
///
/// Test `shop.two_customers_are_invited`, `shop.slg:253`.
pub fn two_customers_are_invited(m: &mut Machine) -> R<()> {
    rt::world::test(m, "shop.two_customers_are_invited()");
    let one: Id = rt::world::call(m, |m| invite(m, Some(crate::units::Eur(2000))))?;
    let other: Id = rt::world::call(m, |m| invite(m, None))?;
    let keys_shown: Vec<String> = rt::text::split(&crate::machine::out_text(m)?, "\n")?;
    rt::assert(
        who(m, rt::list::at(&keys_shown, 0)?)? == Opt::Some(one)
            && who(m, rt::list::at(&keys_shown, 1)?)? == Opt::Some(other),
    )?;
    rt::assert(
        card(m, one)? == crate::units::Eur(2000)
            && card(m, other)? == crate::units::Eur(10000),
    )?;
    Ok(())
}

/// Test `shop.what_is_on_the_shelf`, `shop.slg:262`.
pub fn what_is_on_the_shelf(m: &mut Machine) -> R<()> {
    rt::world::test(m, "shop.what_is_on_the_shelf()");
    rt::assert(
        rt::list::map(&shelf(m, None)?, |it: &Good| -> R<String> { Ok(it.sku.clone()) })?
            == vec![String::from("cup"), String::from("tea")],
    )?;
    rt::assert(
        rt::list::map(
            &shelf(m, Some(Opt::Some(crate::units::Eur(4000))))?,
            |it: &Good| -> R<String> { Ok(it.sku.clone()) },
        )? == vec![String::from("tea")],
    )?;
    Ok(())
}

/// an order is seen by its owner and by nobody else
///
/// Test `shop.an_order_is_its_owners`, `shop.slg:268`.
pub fn an_order_is_its_owners(m: &mut Machine, by: Id) -> R<()> {
    rt::world::test(m, &format!("shop.an_order_is_its_owners({})", by.show()));
    rt::digest::value("by", &by);
    let tmp1 = vec![Line::new(String::from("tea"), 2)?];
    let sold: Order = rt::world::call(m, |m| place(m, ANA, &tmp1, None))?;
    rt::assert(
        order(m, ANA, sold.id)? == sold && mine(m, ANA, None)? == vec![sold.clone()],
    )?;
    if by != ANA {
        let tmp2 = rt::settle(order(m, by, sold.id))?;
        rt::expect_fail(tmp2, "NotFound", vec![])?;
        let tmp3 = rt::settle(rt::world::call(m, |m| pay(m, by, sold.id)))?;
        rt::expect_fail(tmp3, "NotFound", vec![])?;
        let tmp4 = rt::settle(rt::world::call(m, |m| cancel(m, by, sold.id)))?;
        rt::expect_fail(tmp4, "NotFound", vec![])?;
        let tmp6 = rt::settle({
            let tmp5 = Opt::Some(String::from("mine now"));
            rt::world::call(m, |m| remark(m, by, sold.id, &tmp5))
        })?;
        rt::expect_fail(tmp6, "NotFound", vec![])?;
        rt::assert(mine(m, by, None)? == Vec::<Order>::new())?;
    }
    Ok(())
}

/// Test `shop.a_word_for_whoever_packs_it`, `shop.slg:282`.
pub fn a_word_for_whoever_packs_it(m: &mut Machine) -> R<()> {
    rt::world::test(m, "shop.a_word_for_whoever_packs_it()");
    let tmp1 = vec![Line::new(String::from("tea"), 1)?];
    let sold: Order = rt::world::call(m, |m| place(m, ANA, &tmp1, None))?;
    let tmp2 = Opt::Some(String::from("a gift"));
    rt::world::call(m, |m| remark(m, ANA, sold.id, &tmp2))?;
    let tmp5 = order(m, ANA, sold.id)?;
    let mut tmp3 = sold.clone();
    let tmp4 = Opt::Some(String::from("a gift"));
    rt::claim(crate::conform::option_text_of_1_to_200(&tmp4)?, "field `note`")?;
    tmp3.note = tmp4;
    rt::assert(tmp5 == tmp3)?;
    Ok(())
}

/// Test `shop.orders_are_found_by_how_they_stand`, `shop.slg:289`.
pub fn orders_are_found_by_how_they_stand(m: &mut Machine) -> R<()> {
    rt::world::test(m, "shop.orders_are_found_by_how_they_stand()");
    let tmp1 = vec![Line::new(String::from("tea"), 1)?];
    let paid: Id = rt::world::call(m, |m| place(m, ANA, &tmp1, None))?.id;
    let tmp2 = vec![Line::new(String::from("cup"), 1)?];
    let open: Id = rt::world::call(m, |m| place(m, ANA, &tmp2, None))?.id;
    rt::world::call(m, |m| pay(m, ANA, paid))?;
    rt::assert(
        rt::list::map(
            &mine(m, ANA, Some(BTreeSet::from([Status::Paid])))?,
            |it: &Order| -> R<Id> { Ok(it.id) },
        )? == vec![paid],
    )?;
    rt::assert(
        rt::list::map(
            &mine(m, ANA, Some(BTreeSet::from([Status::Open])))?,
            |it: &Order| -> R<Id> { Ok(it.id) },
        )? == vec![open],
    )?;
    let tmp3 = mine(m, ANA, Some(BTreeSet::from([Status::Paid, Status::Open])))?;
    rt::assert(
        tmp3 == mine(m, ANA, None)? && rt::int::count(mine(m, ANA, None)?.len()) == 2,
    )?;
    Ok(())
}

/// ids are drawn and say nothing of when an order came: the one that waits longest for its money is the newest, and of two that came at once the lower id is first
///
/// Test `shop.the_newest_is_last`, `shop.slg:299`.
pub fn the_newest_is_last(m: &mut Machine) -> R<()> {
    rt::world::test(m, "shop.the_newest_is_last()");
    rt::assert(
        rt::list::map(&mine(m, ANA, None)?, |it: &Order| -> R<Id> { Ok(it.id) })?
            == vec![Id(2), Id(4), Id(3), Id(1)],
    )?;
    Ok(())
}

/// the shelf is cleared once a minute, and an order that ran out in between is over all the same
///
/// Test `shop.the_last_second`, `shop.slg:312`.
pub fn the_last_second(m: &mut Machine) -> R<()> {
    rt::world::test(m, "shop.the_last_second()");
    rt::world::advance(m, Time(30000000000_i128))?;
    let tmp1 = vec![Line::new(String::from("tea"), 1)?];
    let first: Id = rt::world::call(m, |m| place(m, ANA, &tmp1, None))?.id;
    let tmp2 = vec![Line::new(String::from("tea"), 1)?];
    let second: Id = rt::world::call(m, |m| place(m, ANA, &tmp2, None))?.id;
    rt::world::advance(m, Time(899000000000_i128))?;
    rt::world::call(m, |m| pay(m, ANA, first))?;
    rt::world::advance(m, Time(1000000000))?;
    let tmp3 = rt::settle(rt::world::call(m, |m| pay(m, ANA, second)))?;
    rt::expect_fail(tmp3, "Closed", vec![])?;
    Ok(())
}

/// whoever has the price to the cent can pay it
///
/// Test `shop.the_last_cent`, `shop.slg:324`.
pub fn the_last_cent(m: &mut Machine) -> R<()> {
    rt::world::test(m, "shop.the_last_cent()");
    rt::world::call(m, |m| supply(m, "pot", "Pot", crate::units::Eur(500), 1))?;
    let tmp1 = vec![Line::new(String::from("pot"), 1)?];
    let tmp2 = rt::world::call(m, |m| place(m, BOB, &tmp1, None))?.id;
    rt::world::call(m, |m| pay(m, BOB, tmp2))?;
    rt::assert(card(m, BOB)? == crate::units::Eur(0))?;
    Ok(())
}

/// Test `shop.a_card_that_has_too_little`, `shop.slg:332`.
pub fn a_card_that_has_too_little(m: &mut Machine) -> R<()> {
    rt::world::test(m, "shop.a_card_that_has_too_little()");
    let tmp1 = vec![Line::new(String::from("cup"), 3)?];
    let much: Order = rt::world::call(m, |m| place(m, ANA, &tmp1, None))?;
    let tmp2 = rt::settle(rt::world::call(m, |m| pay(m, ANA, much.id)))?;
    rt::expect_fail(tmp2, "Declined", vec![crate::units::Eur(2000).show()])?;
    rt::assert(
        rt::list::map_at(&m.world.goods, "cup")?.stock == 6
            && card(m, ANA)? == crate::units::Eur(10000),
    )?;
    rt::world::call(m, |m| cancel(m, ANA, much.id))?;
    let tmp3 = rt::settle(rt::world::call(m, |m| cancel(m, ANA, much.id)))?;
    rt::expect_fail(tmp3, "Closed", vec![])?;
    rt::assert(rt::list::map_at(&m.world.goods, "cup")?.stock == 9)?;
    Ok(())
}

/// Test `shop.the_last_one`, `shop.slg:342`.
pub fn the_last_one(m: &mut Machine) -> R<()> {
    rt::world::test(m, "shop.the_last_one()");
    let tmp1 = vec![Line::new(String::from("tea"), 5)?];
    rt::world::call(m, |m| place(m, ANA, &tmp1, None))?;
    let tmp3 = rt::settle(
        rt::catch(|| {
            let tmp2 = vec![Line::new(String::from("tea"), 1)?];
            rt::world::call(m, |m| place(m, BOB, &tmp2, None))
        }),
    )?;
    rt::expect_fail(
        tmp3,
        "Short",
        vec![
            {
                let tmp_data1: String = String::from("tea");
                rt::claim(crate::conform::sku(&tmp_data1)?, "`$data1`")?;
                tmp_data1.clone()
            }
                .show(),
            0_i128.show(),
        ],
    )?;
    rt::world::advance(m, Time(900000000000_i128))?;
    let tmp4 = vec![Line::new(String::from("tea"), 1)?];
    let cup: Order = rt::world::call(m, |m| place(m, BOB, &tmp4, None))?;
    rt::assert(rt::list::map_at(&m.world.goods, "tea")?.stock == 4)?;
    rt::world::call(m, |m| pay(m, BOB, cup.id))?;
    let tmp5 = rt::settle(rt::world::call(m, |m| pay(m, BOB, cup.id)))?;
    rt::expect_fail(tmp5, "Closed", vec![])?;
    rt::assert(card(m, BOB)? == crate::units::Eur(150))?;
    Ok(())
}

/// whoever comes takes nobody's place
///
/// Law `shop.Order.a_new_row_is_one_more`, `shop.slg:24`.
pub fn order_a_new_row_is_one_more(
    _m: &mut Machine,
    t: crate::machine::Trace,
) -> R<bool> {
    rt::list::all(
        &t.steps,
        |s: &crate::machine::Step| -> R<bool> {
            Ok(
                (!(matches!(&s.event, crate::machine::Event::OrderAdd { .. })))
                    || (rt::int::count(s.after.order.len())
                        == (rt::int::count(s.before.order.len()) + 1)
                        && rt::list::all(
                            &s.before.order.keys().cloned().collect::<Vec<_>>(),
                            |&k: &Id| -> R<bool> {
                                Ok(
                                    *rt::list::map_at(&s.after.order, &k)?
                                        == *rt::list::map_at(&s.before.order, &k)?,
                                )
                            },
                        )?),
            )
        },
    )
}

/// a row that is handed on says where it stands
///
/// Law `shop.Order.a_row_has_the_id_it_stands_under`, `shop.slg:24`.
pub fn order_a_row_has_the_id_it_stands_under(
    _m: &mut Machine,
    t: crate::machine::Trace,
) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::Moment| -> R<bool> {
            rt::list::all(
                &w.order.keys().cloned().collect::<Vec<_>>(),
                |&k: &Id| -> R<bool> { Ok(rt::list::map_at(&w.order, &k)?.id == k) },
            )
        },
    )
}

/// what left the shelf is in an order that is open or paid, and nowhere else
///
/// Law `shop.goods_are_on_the_shelf_or_in_an_order`, `shop.slg:211`.
pub fn goods_are_on_the_shelf_or_in_an_order(
    _m: &mut Machine,
    t: crate::machine::Trace,
) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::Moment| -> R<bool> {
            Ok(
                rt::int::add(
                    rt::list::map_at(&w.goods, "tea")?.stock,
                    held(&w.order, "tea")?,
                )? == 9,
            )
        },
    )
}

/// nobody pays twice: a paid order has one payment, of its sum, and any other has none
///
/// Law `shop.an_order_is_paid_once`, `shop.slg:216`.
pub fn an_order_is_paid_once(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::Moment| -> R<bool> {
            rt::list::all(
                &w.order.values().cloned().collect::<Vec<_>>(),
                |o: &Order| -> R<bool> {
                    Ok(
                        rt::list::filter(
                            &w.payments,
                            |it: &Payment| -> R<bool> { Ok(it.order == o.id) },
                        )?
                            == (if o.status == Status::Paid {
                                vec![
                                    Payment {
                                        order: o.id,
                                        amount: o.total,
                                    },
                                ]
                            } else {
                                Vec::<Payment>::new()
                            }),
                    )
                },
            )
        },
    )
}

/// money leaves a card by a payment only
///
/// Law `shop.money_is_paid_or_on_a_card`, `shop.slg:222`.
pub fn money_is_paid_or_on_a_card(
    _m: &mut Machine,
    t: crate::machine::Trace,
) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::Moment| -> R<bool> {
            Ok(
                crate::units::Eur(
                    rt::int::add(
                        rt::list::sum_by(
                            &w.cards.values().cloned().collect::<Vec<_>>(),
                            |x| Ok(x.0),
                        )?,
                        rt::list::sum_by(
                            &w.payments,
                            |it: &Payment| -> R<Int> { Ok(it.amount.0) },
                        )?,
                    )?,
                ) == crate::units::Eur(2300),
            )
        },
    )
}

/// one line for each good, so that whoever packs an order reads one number for it
///
/// Law `shop.an_order_names_a_good_once`, `shop.slg:227`.
pub fn an_order_names_a_good_once(
    _m: &mut Machine,
    t: crate::machine::Trace,
) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::Moment| -> R<bool> {
            rt::list::all(
                &w.order.values().cloned().collect::<Vec<_>>(),
                |o: &Order| -> R<bool> {
                    Ok(
                        rt::int::count(
                            rt::list::distinct(
                                    &rt::list::map(
                                        &o.lines,
                                        |it: &Line| -> R<String> { Ok(it.sku.clone()) },
                                    )?,
                                )
                                .len(),
                        ) == rt::int::count(o.lines.len()),
                    )
                },
            )
        },
    )
}

/// whoever knows the number of an order can do nothing with it: only its owner pays it, gives it up or writes on it
///
/// Law `shop.only_its_owner_changes_an_order`, `shop.slg:232`.
pub fn only_its_owner_changes_an_order(
    _m: &mut Machine,
    t: crate::machine::Trace,
) -> R<bool> {
    rt::list::all(
        &t.steps,
        |s: &crate::machine::Step| -> R<bool> {
            rt::list::all(
                &s.before.order.values().cloned().collect::<Vec<_>>(),
                |o: &Order| -> R<bool> {
                    Ok(
                        (((match &s.event {
                            crate::machine::Event::Place { by: x, .. } => *x,
                            crate::machine::Event::Pay { by: x, .. } => *x,
                            crate::machine::Event::Cancel { by: x, .. } => *x,
                            crate::machine::Event::Remark { by: x, .. } => *x,
                            #[allow(unreachable_patterns)]
                            _ => {
                                return Err(
                                    rt::stop(
                                        "E-TYPE-MISMATCH",
                                        "the event has no argument `by`",
                                    ),
                                );
                            }
                        }) == o.owner)
                            || (o.status == Status::Open
                                && rt::list::map_at(&s.after.order, &o.id)?.status
                                    == Status::Expired))
                            || *rt::list::map_at(&s.after.order, &o.id)? == *o,
                    )
                },
            )
        },
    )
}

/// fifteen minutes are fifteen minutes: no order runs out before, and none holds its goods for a round longer
///
/// Law `shop.an_order_waits_its_time`, `shop.slg:239`.
pub fn an_order_waits_its_time(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::Moment| -> R<bool> {
            rt::list::all(
                &w.order.values().cloned().collect::<Vec<_>>(),
                |o: &Order| -> R<bool> {
                    Ok(
                        (o.status != Status::Expired
                            || o.until <= Time(rt::trace::Moment::at(w)))
                            && (o.status != Status::Open
                                || Time(rt::trace::Moment::at(w))
                                    < Time(rt::int::add(o.until.0, 60000000000_i128)?)),
                    )
                },
            )
        },
    )
}
