//! A generator per declared type a property, law or trace draws from: the engine's draws.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use crate::machine::Draw;
use std::collections::BTreeMap;
use crate::rt::id::Id;
use crate::rt::time::Time;

/// A value of `Id[User]`.
pub fn id_user(m: &mut Machine, draw: &mut Draw<'_>) -> R<Id> {
    let v = match draw.again(m, |of| &of.id_user)? {
        Some(v) => v,
        None => Id(draw.rng.between(1, 9)),
    };
    draw.keep(|seen| {
        seen.of.id_user.push(v);
    });
    Ok(v)
}

/// A value of `Map[Id[Order], Order]`.
pub fn map_id_order_order(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeMap<Id, crate::shop::Order>> {
    let v = {
        let n = draw.open();
        let mut xs = BTreeMap::new();
        for _ in 0..n {
            let k = crate::draw::id_order(m, draw)?;
            let v = crate::draw::order(m, draw)?;
            xs.insert(k, v);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Map[Sku, Good]`.
pub fn map_sku_good(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeMap<String, crate::shop::Good>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            let n = draw.open();
            let mut xs = BTreeMap::new();
            for _ in 0..n {
                let k = crate::draw::sku(m, draw)?;
                let v = crate::draw::good(m, draw)?;
                xs.insert(k, v);
            }
            draw.close();
            xs
        };
        if crate::conform::map_sku_good(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Map[Sku, Good]` found in 400 tries"))
}

/// A value of `Map[Id[User], Money[EUR] where self >= 0EUR]`.
pub fn map_id_user_decimal_2_with_unit_where2(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeMap<Id, crate::units::Eur>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            let n = draw.open();
            let mut xs = BTreeMap::new();
            for _ in 0..n {
                let k = crate::draw::id_user(m, draw)?;
                let v = crate::draw::decimal_2_with_unit_where2(m, draw)?;
                xs.insert(k, v);
            }
            draw.close();
            xs
        };
        if crate::conform::map_id_user_decimal_2_with_unit_where2(&v)? {
            return Ok(v);
        }
    }
    Err(
        rt::stop(
            "E-GEN",
            "no value of `Map[Id[User], Money[EUR] where self >= 0EUR]` found in 400 tries",
        ),
    )
}

/// A value of `List[Payment]`.
pub fn list_payment(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Vec<crate::shop::Payment>> {
    let v = {
        let n = draw.open();
        let mut xs = Vec::new();
        for _ in 0..n {
            xs.push(crate::draw::payment(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Map[Text, Id[User]]`.
pub fn map_text_id_user(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeMap<String, Id>> {
    let v = {
        let n = draw.open();
        let mut xs = BTreeMap::new();
        for _ in 0..n {
            let k = crate::draw::text(m, draw)?;
            let v = crate::draw::id_user(m, draw)?;
            xs.insert(k, v);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `List[Line]`.
pub fn list_line(m: &mut Machine, draw: &mut Draw<'_>) -> R<Vec<crate::shop::Line>> {
    let v = {
        let n = draw.open();
        let mut xs = Vec::new();
        for _ in 0..n {
            xs.push(crate::draw::line(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Money[EUR]`.
pub fn decimal_2_with_unit(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::Eur> {
    let v = match draw.again(m, |of| &of.decimal_2_with_unit)? {
        Some(v) => v,
        None => {
            crate::units::Eur(rt::draw_amount::units(draw, |seen| &seen.of.amounts, 2))
        }
    };
    draw.keep(|seen| {
        seen.of.decimal_2_with_unit.push(v);
        seen.of.amounts.extend(rt::exact::of(v.0, 2));
    });
    Ok(v)
}

/// A value of `Time`.
pub fn time(m: &mut Machine, draw: &mut Draw<'_>) -> R<Time> {
    let v = match draw.again(m, |of| &of.time)? {
        Some(v) => v,
        None => Time(rt::draw_time::any(draw, |seen| &seen.of.times)),
    };
    draw.keep(|seen| {
        seen.of.time.push(v);
        seen.of.times.push(v.0);
    });
    Ok(v)
}

/// A value of `Status`.
pub fn status(_m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::shop::Status> {
    Ok(
        match draw.rng.below(4) {
            0 => crate::shop::Status::Open,
            1 => crate::shop::Status::Paid,
            2 => crate::shop::Status::Cancelled,
            _ => crate::shop::Status::Expired,
        },
    )
}

/// A value of `Option[Text[1..=200]]`.
pub fn option_text_of_1_to_200(m: &mut Machine, draw: &mut Draw<'_>) -> R<Opt<String>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            if draw.rng.chance(1, 3) {
                Opt::None
            } else {
                Opt::Some(crate::draw::text_of_1_to_200(m, draw)?)
            }
        };
        if crate::conform::option_text_of_1_to_200(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Option[Text[1..=200]]` found in 400 tries"))
}

/// A value of `Money[EUR] where self >= 0EUR`.
pub fn decimal_2_with_unit_where3(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::Eur> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.decimal_2_with_unit_where3)? {
            Some(v) => v,
            None => crate::draw::decimal_2_with_unit(m, draw)?,
        };
        if crate::conform::decimal_2_with_unit_where3(&v)? {
            draw.keep(|seen| {
                seen.of.decimal_2_with_unit_where3.push(v);
            });
            return Ok(v);
        }
    }
    Err(
        rt::stop(
            "E-GEN",
            "no value of `Money[EUR] where self >= 0EUR` found in 400 tries",
        ),
    )
}

/// A value of `Sku`.
pub fn sku(m: &mut Machine, draw: &mut Draw<'_>) -> R<String> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.sku)? {
            Some(v) => v,
            None => crate::draw::text_of_1_to_20(m, draw)?,
        };
        if crate::conform::sku(&v)? {
            draw.keep(|seen| {
                seen.of.sku.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Sku` found in 400 tries"))
}

/// A value of `Text[1..=80]`.
pub fn text_of_1_to_80(m: &mut Machine, draw: &mut Draw<'_>) -> R<String> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.text_of_1_to_80)? {
            Some(v) => v,
            None => {
                let t = crate::draw::text(m, draw)?;
                draw.sized(&t, 1, 80)
            }
        };
        if crate::conform::text_of_1_to_80(&v)? {
            draw.keep(|seen| {
                seen.of.text_of_1_to_80.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Text[1..=80]` found in 400 tries"))
}

/// A value of `Money[EUR] where self > 0EUR`.
pub fn decimal_2_with_unit_where4(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::Eur> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.decimal_2_with_unit_where4)? {
            Some(v) => v,
            None => crate::draw::decimal_2_with_unit(m, draw)?,
        };
        if crate::conform::decimal_2_with_unit_where4(&v)? {
            draw.keep(|seen| {
                seen.of.decimal_2_with_unit_where4.push(v);
            });
            return Ok(v);
        }
    }
    Err(
        rt::stop(
            "E-GEN",
            "no value of `Money[EUR] where self > 0EUR` found in 400 tries",
        ),
    )
}

/// A value of `1..=1000`.
pub fn range_1_1000(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_1_1000)? {
            Some(v) => v,
            None => draw.range(1, 1000),
        };
        if crate::conform::range_1_1000(&v)? {
            draw.keep(|seen| {
                seen.of.range_1_1000.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `1..=1000` found in 400 tries"))
}

/// A value of `List[Line] where 1 <= self.size <= 10`.
pub fn list_line_where5(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Vec<crate::shop::Line>> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.list_line_where5)? {
            Some(v) => v,
            None => crate::draw::list_line(m, draw)?,
        };
        if crate::conform::list_line_where5(&v)? {
            draw.keep(|seen| {
                seen.of.list_line_where5.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(
        rt::stop(
            "E-GEN",
            "no value of `List[Line] where 1 <= self.size <= 10` found in 400 tries",
        ),
    )
}

/// A value of `Id[Order]`.
pub fn id_order(m: &mut Machine, draw: &mut Draw<'_>) -> R<Id> {
    let v = match draw.again(m, |of| &of.id_order)? {
        Some(v) => v,
        None => Id(draw.rng.between(1, 9)),
    };
    draw.keep(|seen| {
        seen.of.id_order.push(v);
    });
    Ok(v)
}

/// A value of `Order`.
pub fn order(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::shop::Order> {
    let v = match draw.again(m, |of| &of.order)? {
        Some(mut v) => {
            match draw.other_field(7) {
                Some(0) => v.id = crate::draw::id_order(m, draw)?,
                Some(1) => v.owner = crate::draw::id_user(m, draw)?,
                Some(2) => v.lines = crate::draw::list_line(m, draw)?,
                Some(3) => v.total = crate::draw::decimal_2_with_unit(m, draw)?,
                Some(4) => v.until = crate::draw::time(m, draw)?,
                Some(5) => v.status = crate::draw::status(m, draw)?,
                Some(6) => {
                    v.note = {
                        let around = draw.go_under(1);
                        let v = crate::draw::option_text_of_1_to_200(m, draw)?;
                        draw.come_from(around);
                        v
                    };
                }
                _ => {}
            }
            v
        }
        None => {
            crate::shop::Order {
                id: crate::draw::id_order(m, draw)?,
                owner: crate::draw::id_user(m, draw)?,
                lines: crate::draw::list_line(m, draw)?,
                total: crate::draw::decimal_2_with_unit(m, draw)?,
                until: crate::draw::time(m, draw)?,
                status: crate::draw::status(m, draw)?,
                note: {
                    let around = draw.go_under(1);
                    let v = crate::draw::option_text_of_1_to_200(m, draw)?;
                    draw.come_from(around);
                    v
                },
            }
        }
    };
    draw.keep(|seen| {
        seen.of.order.push(v.clone());
    });
    Ok(v)
}

/// A value of `Good`.
pub fn good(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::shop::Good> {
    let v = match draw.again(m, |of| &of.good)? {
        Some(mut v) => {
            match draw.other_field(4) {
                Some(0) => v.sku = crate::draw::sku(m, draw)?,
                Some(1) => v.name = crate::draw::text_of_1_to_80(m, draw)?,
                Some(2) => v.price = crate::draw::decimal_2_with_unit_where0(m, draw)?,
                Some(3) => v.stock = crate::draw::int_where1(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::shop::Good {
                sku: crate::draw::sku(m, draw)?,
                name: crate::draw::text_of_1_to_80(m, draw)?,
                price: crate::draw::decimal_2_with_unit_where0(m, draw)?,
                stock: crate::draw::int_where1(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.good.push(v.clone());
    });
    Ok(v)
}

/// A value of `Money[EUR] where self >= 0EUR`.
pub fn decimal_2_with_unit_where2(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::Eur> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.decimal_2_with_unit_where2)? {
            Some(v) => v,
            None => crate::draw::decimal_2_with_unit(m, draw)?,
        };
        if crate::conform::decimal_2_with_unit_where2(&v)? {
            draw.keep(|seen| {
                seen.of.decimal_2_with_unit_where2.push(v);
            });
            return Ok(v);
        }
    }
    Err(
        rt::stop(
            "E-GEN",
            "no value of `Money[EUR] where self >= 0EUR` found in 400 tries",
        ),
    )
}

/// A value of `Payment`.
pub fn payment(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::shop::Payment> {
    let v = match draw.again(m, |of| &of.payment)? {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => v.order = crate::draw::id_order(m, draw)?,
                Some(1) => v.amount = crate::draw::decimal_2_with_unit(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::shop::Payment {
                order: crate::draw::id_order(m, draw)?,
                amount: crate::draw::decimal_2_with_unit(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.payment.push(v.clone());
    });
    Ok(v)
}

/// A value of `Text`.
pub fn text(m: &mut Machine, draw: &mut Draw<'_>) -> R<String> {
    let v = match draw.again(m, |of| &of.text)? {
        Some(v) => v,
        None => draw.text(),
    };
    draw.keep(|seen| {
        seen.of.text.push(v.clone());
        seen.texts.push(v.clone());
    });
    Ok(v)
}

/// A value of `Line`.
pub fn line(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::shop::Line> {
    let v = match draw.again(m, |of| &of.line)? {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => v.sku = crate::draw::sku(m, draw)?,
                Some(1) => {
                    v.count = rt::word::fit::<i64>(crate::draw::range_1_99(m, draw)?)?;
                }
                _ => {}
            }
            v
        }
        None => {
            crate::shop::Line {
                sku: crate::draw::sku(m, draw)?,
                count: rt::word::fit::<i64>(crate::draw::range_1_99(m, draw)?)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.line.push(v.clone());
    });
    Ok(v)
}

/// A value of `Text[1..=200]`.
pub fn text_of_1_to_200(m: &mut Machine, draw: &mut Draw<'_>) -> R<String> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.text_of_1_to_200)? {
            Some(v) => v,
            None => {
                let t = crate::draw::text(m, draw)?;
                draw.sized(&t, 1, 200)
            }
        };
        if crate::conform::text_of_1_to_200(&v)? {
            draw.keep(|seen| {
                seen.of.text_of_1_to_200.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Text[1..=200]` found in 400 tries"))
}

/// A value of `Text[1..=20]`.
pub fn text_of_1_to_20(m: &mut Machine, draw: &mut Draw<'_>) -> R<String> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.text_of_1_to_20)? {
            Some(v) => v,
            None => {
                let t = crate::draw::text(m, draw)?;
                draw.sized(&t, 1, 20)
            }
        };
        if crate::conform::text_of_1_to_20(&v)? {
            draw.keep(|seen| {
                seen.of.text_of_1_to_20.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Text[1..=20]` found in 400 tries"))
}

/// A value of `Money[EUR] where self > 0EUR`.
pub fn decimal_2_with_unit_where0(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::units::Eur> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.decimal_2_with_unit_where0)? {
            Some(v) => v,
            None => crate::draw::decimal_2_with_unit(m, draw)?,
        };
        if crate::conform::decimal_2_with_unit_where0(&v)? {
            draw.keep(|seen| {
                seen.of.decimal_2_with_unit_where0.push(v);
            });
            return Ok(v);
        }
    }
    Err(
        rt::stop(
            "E-GEN",
            "no value of `Money[EUR] where self > 0EUR` found in 400 tries",
        ),
    )
}

/// A value of `Int where self >= 0`.
pub fn int_where1(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.int_where1)? {
            Some(v) => v,
            None => crate::draw::int(m, draw)?,
        };
        if crate::conform::int_where1(&v)? {
            draw.keep(|seen| {
                seen.of.int_where1.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Int where self >= 0` found in 400 tries"))
}

/// A value of `1..=99`.
pub fn range_1_99(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_1_99)? {
            Some(v) => v,
            None => draw.range(1, 99),
        };
        if crate::conform::range_1_99(&v)? {
            draw.keep(|seen| {
                seen.of.range_1_99.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `1..=99` found in 400 tries"))
}

/// A value of `Int`.
pub fn int(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    let v = match draw.again(m, |of| &of.int)? {
        Some(v) => v,
        None => draw.int(),
    };
    draw.keep(|seen| {
        seen.of.int.push(v);
        seen.ints.push(v);
    });
    Ok(v)
}
