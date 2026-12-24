//! Every check of the program, as `spec-lang test` names and runs it.

use crate::rt::{self, R};
use crate::machine::Machine;
use crate::rt::draw::Mentions;
use crate::rt::program::{Body, Check, Given, LawBody, LawDecl, TestDecl, What};
use crate::machine::{Draw, Trace};
use crate::rt::id::Id;
use crate::rt::time::Time;

/// `@given(shop.goods -> ..)` of `shop.nine_packets`.
fn given_0_0(m: &mut Machine) -> R<()> {
    let v = rt::map_of(
        vec![
            (
                String::from("tea"),
                crate::shop::Good::new(
                    String::from("tea"),
                    String::from("Tea"),
                    crate::units::Eur(300),
                    5,
                )?,
            ),
        ],
    );
    rt::claim(crate::conform::map_sku_good(&v)?, "the `@given` value of shop.goods")?;
    m.world.goods = v;
    Ok(())
}

/// `@given(shop.cards -> ..)` of `shop.nine_packets`.
fn given_0_1(m: &mut Machine) -> R<()> {
    let v = rt::map_of(
        vec![
            (crate::shop::ANA, crate::units::Eur(2000)),
            (crate::shop::BOB, crate::units::Eur(0)),
        ],
    );
    rt::claim(
        crate::conform::map_id_user_decimal_2_with_unit_where2(&v)?,
        "the `@given` value of shop.cards",
    )?;
    m.world.cards = v;
    Ok(())
}

/// `@given(shop.Order -> ..)` of `shop.nine_packets`.
fn given_0_2(m: &mut Machine) -> R<()> {
    let v = rt::map_of(
        vec![
            (
                Id(1),
                crate::shop::Order::new(
                    Id(1),
                    crate::shop::ANA,
                    vec![crate::shop::Line::new(String::from("tea"), 3)?],
                    crate::units::Eur(900),
                    Time(900000000000_i128),
                    None,
                    None,
                )?,
            ),
            (
                Id(2),
                crate::shop::Order::new(
                    Id(2),
                    crate::shop::BOB,
                    vec![crate::shop::Line::new(String::from("tea"), 1)?],
                    crate::units::Eur(300),
                    Time(900000000000_i128),
                    Some(crate::shop::Status::Paid),
                    None,
                )?,
            ),
        ],
    );
    m.world.order = v;
    Ok(())
}

/// `@given(shop.payments -> ..)` of `shop.nine_packets`.
fn given_0_3(m: &mut Machine) -> R<()> {
    let v = vec![
        crate::shop::Payment {
            order: Id(2),
            amount: crate::units::Eur(300),
        },
    ];
    m.world.payments = v;
    Ok(())
}

/// `@given(shop.cards -> ..)` of `shop.a_shop_with_customers`.
fn given_1_0(m: &mut Machine) -> R<()> {
    let v = rt::map_of(
        vec![
            (crate::shop::ANA, crate::units::Eur(10000)),
            (crate::shop::BOB, crate::units::Eur(500)),
        ],
    );
    rt::claim(
        crate::conform::map_id_user_decimal_2_with_unit_where2(&v)?,
        "the `@given` value of shop.cards",
    )?;
    m.world.cards = v;
    Ok(())
}

/// `@given(shop.Order -> ..)` of `shop.the_newest_is_last`.
fn given_7_0(m: &mut Machine) -> R<()> {
    let v = rt::map_of(
        vec![
            (
                Id(1),
                crate::shop::Order::new(
                    Id(1),
                    crate::shop::ANA,
                    Vec::<crate::shop::Line>::new(),
                    crate::units::Eur(300),
                    Time(1020000000000_i128),
                    None,
                    None,
                )?,
            ),
            (
                Id(2),
                crate::shop::Order::new(
                    Id(2),
                    crate::shop::ANA,
                    Vec::<crate::shop::Line>::new(),
                    crate::units::Eur(300),
                    Time(900000000000_i128),
                    None,
                    None,
                )?,
            ),
            (
                Id(3),
                crate::shop::Order::new(
                    Id(3),
                    crate::shop::ANA,
                    Vec::<crate::shop::Line>::new(),
                    crate::units::Eur(300),
                    Time(960000000000_i128),
                    None,
                    None,
                )?,
            ),
            (
                Id(4),
                crate::shop::Order::new(
                    Id(4),
                    crate::shop::ANA,
                    Vec::<crate::shop::Line>::new(),
                    crate::units::Eur(300),
                    Time(900000000000_i128),
                    None,
                    None,
                )?,
            ),
        ],
    );
    m.world.order = v;
    Ok(())
}

/// The parameters of `shop.Order.a_new_row_is_one_more` besides its trace, drawn after it.
fn law_0(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::shop::order_a_new_row_is_one_more(
            m,
            t,
        )),
    )
}

/// The parameters of `shop.Order.a_row_has_the_id_it_stands_under` besides its trace, drawn after it.
fn law_1(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::shop::order_a_row_has_the_id_it_stands_under(
            m,
            t,
        )),
    )
}

/// The parameters of `shop.goods_are_on_the_shelf_or_in_an_order` besides its trace, drawn after it.
fn law_2(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::shop::goods_are_on_the_shelf_or_in_an_order(
            m,
            t,
        )),
    )
}

/// The parameters of `shop.an_order_is_paid_once` besides its trace, drawn after it.
fn law_3(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::shop::an_order_is_paid_once(
            m,
            t,
        )),
    )
}

/// The parameters of `shop.money_is_paid_or_on_a_card` besides its trace, drawn after it.
fn law_4(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::shop::money_is_paid_or_on_a_card(
            m,
            t,
        )),
    )
}

/// The parameters of `shop.an_order_names_a_good_once` besides its trace, drawn after it.
fn law_5(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::shop::an_order_names_a_good_once(
            m,
            t,
        )),
    )
}

/// The parameters of `shop.only_its_owner_changes_an_order` besides its trace, drawn after it.
fn law_6(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::shop::only_its_owner_changes_an_order(
            m,
            t,
        )),
    )
}

/// The parameters of `shop.an_order_waits_its_time` besides its trace, drawn after it.
fn law_7(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::shop::an_order_waits_its_time(
            m,
            t,
        )),
    )
}

/// Arguments of `shop.an_order_is_its_owners` drawn from its parameters' types.
fn draw_12(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::id_user(m, draw)?;
    Ok(Box::new(move |m: &mut Machine| crate::shop::an_order_is_its_owners(m, a0)))
}

/// Every test, by number.
pub static TESTS: &[TestDecl<Machine>] = &[
    TestDecl {
        name: "shop.nine_packets",
        has_params: false,
        given: &[
            Given::State(given_0_0),
            Given::State(given_0_1),
            Given::State(given_0_2),
            Given::State(given_0_3),
        ],
        run: crate::shop::nine_packets,
    },
    TestDecl {
        name: "shop.a_shop_with_customers",
        has_params: false,
        given: &[Given::State(given_1_0)],
        run: crate::shop::a_shop_with_customers,
    },
    TestDecl {
        name: "shop.two_customers_are_invited",
        has_params: false,
        given: &[],
        run: crate::shop::two_customers_are_invited,
    },
    TestDecl {
        name: "shop.what_is_on_the_shelf",
        has_params: false,
        given: &[Given::Test(1)],
        run: crate::shop::what_is_on_the_shelf,
    },
    TestDecl {
        name: "shop.an_order_is_its_owners",
        has_params: true,
        given: &[Given::Test(1)],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "shop.a_word_for_whoever_packs_it",
        has_params: false,
        given: &[Given::Test(1)],
        run: crate::shop::a_word_for_whoever_packs_it,
    },
    TestDecl {
        name: "shop.orders_are_found_by_how_they_stand",
        has_params: false,
        given: &[Given::Test(1)],
        run: crate::shop::orders_are_found_by_how_they_stand,
    },
    TestDecl {
        name: "shop.the_newest_is_last",
        has_params: false,
        given: &[Given::State(given_7_0)],
        run: crate::shop::the_newest_is_last,
    },
    TestDecl {
        name: "shop.the_last_second",
        has_params: false,
        given: &[Given::Test(1)],
        run: crate::shop::the_last_second,
    },
    TestDecl {
        name: "shop.the_last_cent",
        has_params: false,
        given: &[Given::Test(1)],
        run: crate::shop::the_last_cent,
    },
    TestDecl {
        name: "shop.a_card_that_has_too_little",
        has_params: false,
        given: &[Given::Test(1)],
        run: crate::shop::a_card_that_has_too_little,
    },
    TestDecl {
        name: "shop.the_last_one",
        has_params: false,
        given: &[Given::Test(1)],
        run: crate::shop::the_last_one,
    },
];

/// Every law over traces, by number.
pub static LAWS: &[LawDecl<Machine>] = &[
    LawDecl {
        name: "shop.Order.a_new_row_is_one_more",
        given: &[],
        traced: &[0],
        start: &[0, 1, 2, 3, 4, 5, 8],
        whole_decides: true,
        ahead: false,
        starts_under: &[],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[0, 1, 10, 99, 1000],
            times: &[900000000000_i128],
            fractions: &[(0, 1), (100, 1)],
            texts: &["/orders", "/orders/{id}", "/orders/{id}/note", "/orders/{id}/pay"],
            ..Mentions::NONE
        },
        draw: law_0,
    },
    LawDecl {
        name: "shop.Order.a_row_has_the_id_it_stands_under",
        given: &[],
        traced: &[0],
        start: &[0, 1, 2, 3, 4, 5, 8],
        whole_decides: true,
        ahead: false,
        starts_under: &[1],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[0, 1, 10, 99, 1000],
            times: &[900000000000_i128],
            fractions: &[(0, 1), (100, 1)],
            texts: &["/orders", "/orders/{id}", "/orders/{id}/note", "/orders/{id}/pay"],
            ..Mentions::NONE
        },
        draw: law_1,
    },
    LawDecl {
        name: "shop.goods_are_on_the_shelf_or_in_an_order",
        given: &[Given::Test(0)],
        traced: &[3, 4, 5],
        start: &[],
        whole_decides: true,
        ahead: false,
        starts_under: &[],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[0, 1, 2, 3, 5, 9, 10, 99],
            times: &[60000000000_i128, 900000000000_i128],
            fractions: &[(0, 1), (3, 1), (9, 1), (20, 1)],
            texts: &["/orders", "/orders/{id}", "/orders/{id}/pay", "Tea", "tea"],
            consts: crate::seen::law_2,
            ..Mentions::NONE
        },
        draw: law_2,
    },
    LawDecl {
        name: "shop.an_order_is_paid_once",
        given: &[Given::Test(0)],
        traced: &[3, 4, 5],
        start: &[],
        whole_decides: true,
        ahead: false,
        starts_under: &[],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[0, 1, 2, 3, 5, 10, 99],
            times: &[60000000000_i128, 900000000000_i128],
            fractions: &[(0, 1), (3, 1), (9, 1), (20, 1)],
            texts: &["/orders", "/orders/{id}", "/orders/{id}/pay", "Tea", "tea"],
            consts: crate::seen::law_3,
            ..Mentions::NONE
        },
        draw: law_3,
    },
    LawDecl {
        name: "shop.money_is_paid_or_on_a_card",
        given: &[Given::Test(0)],
        traced: &[3, 4, 5],
        start: &[],
        whole_decides: true,
        ahead: false,
        starts_under: &[],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[0, 1, 2, 3, 5, 10, 99],
            times: &[60000000000_i128, 900000000000_i128],
            fractions: &[(0, 1), (3, 1), (9, 1), (20, 1), (23, 1)],
            texts: &["/orders", "/orders/{id}", "/orders/{id}/pay", "Tea", "tea"],
            consts: crate::seen::law_4,
            ..Mentions::NONE
        },
        draw: law_4,
    },
    LawDecl {
        name: "shop.an_order_names_a_good_once",
        given: &[Given::Test(0)],
        traced: &[3, 4, 5],
        start: &[],
        whole_decides: true,
        ahead: false,
        starts_under: &[],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[0, 1, 2, 3, 5, 10, 99],
            times: &[60000000000_i128, 900000000000_i128],
            fractions: &[(0, 1), (3, 1), (9, 1), (20, 1)],
            texts: &["/orders", "/orders/{id}", "/orders/{id}/pay", "Tea", "tea"],
            consts: crate::seen::law_5,
            ..Mentions::NONE
        },
        draw: law_5,
    },
    LawDecl {
        name: "shop.only_its_owner_changes_an_order",
        given: &[Given::Test(0)],
        traced: &[3, 4, 5, 8],
        start: &[],
        whole_decides: true,
        ahead: false,
        starts_under: &[],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[0, 1, 2, 3, 5, 10, 99],
            times: &[900000000000_i128],
            fractions: &[(0, 1), (3, 1), (9, 1), (20, 1)],
            texts: &[
                "/orders",
                "/orders/{id}",
                "/orders/{id}/note",
                "/orders/{id}/pay",
                "Tea",
                "tea",
            ],
            consts: crate::seen::law_6,
            ..Mentions::NONE
        },
        draw: law_6,
    },
    LawDecl {
        name: "shop.an_order_waits_its_time",
        given: &[Given::Test(0)],
        traced: &[3, 4, 5],
        start: &[],
        whole_decides: true,
        ahead: false,
        starts_under: &[],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[0, 1, 2, 3, 5, 10, 99],
            times: &[60000000000_i128, 900000000000_i128],
            fractions: &[(0, 1), (3, 1), (9, 1), (20, 1)],
            texts: &["/orders", "/orders/{id}", "/orders/{id}/pay", "Tea", "tea"],
            consts: crate::seen::law_7,
            ..Mentions::NONE
        },
        draw: law_7,
    },
];

/// Every check, in the order `spec-lang test` runs them.
pub static CHECKS: &[Check<Machine>] = &[
    Check {
        name: "shop.Order.a_new_row_is_one_more",
        what: What::Law(0),
    },
    Check {
        name: "shop.Order.a_row_has_the_id_it_stands_under",
        what: What::Law(1),
    },
    Check {
        name: "shop.nine_packets",
        what: What::Test(0),
    },
    Check {
        name: "shop.goods_are_on_the_shelf_or_in_an_order",
        what: What::Law(2),
    },
    Check {
        name: "shop.an_order_is_paid_once",
        what: What::Law(3),
    },
    Check {
        name: "shop.money_is_paid_or_on_a_card",
        what: What::Law(4),
    },
    Check {
        name: "shop.an_order_names_a_good_once",
        what: What::Law(5),
    },
    Check {
        name: "shop.only_its_owner_changes_an_order",
        what: What::Law(6),
    },
    Check {
        name: "shop.an_order_waits_its_time",
        what: What::Law(7),
    },
    Check {
        name: "shop.a_shop_with_customers",
        what: What::Test(1),
    },
    Check {
        name: "shop.two_customers_are_invited",
        what: What::Test(2),
    },
    Check {
        name: "shop.what_is_on_the_shelf",
        what: What::Test(3),
    },
    Check {
        name: "shop.an_order_is_its_owners",
        what: What::Property {
            test: 4,
            mentions: Mentions {
                ints: &[0, 1, 2, 5, 9, 10, 99, 1000],
                times: &[900000000000_i128],
                fractions: &[(0, 1), (7, 2), (5, 1), (40, 1), (100, 1)],
                texts: &[
                    "/orders",
                    "/orders/{id}",
                    "/orders/{id}/note",
                    "/orders/{id}/pay",
                    "Cup",
                    "Tea",
                    "cup",
                    "mine now",
                    "tea",
                ],
                consts: crate::seen::test_4,
                ..Mentions::NONE
            },
            draw: draw_12,
        },
    },
    Check {
        name: "shop.a_word_for_whoever_packs_it",
        what: What::Test(5),
    },
    Check {
        name: "shop.orders_are_found_by_how_they_stand",
        what: What::Test(6),
    },
    Check {
        name: "shop.the_newest_is_last",
        what: What::Test(7),
    },
    Check {
        name: "shop.the_last_second",
        what: What::Test(8),
    },
    Check {
        name: "shop.the_last_cent",
        what: What::Test(9),
    },
    Check {
        name: "shop.a_card_that_has_too_little",
        what: What::Test(10),
    },
    Check {
        name: "shop.the_last_one",
        what: What::Test(11),
    },
];
