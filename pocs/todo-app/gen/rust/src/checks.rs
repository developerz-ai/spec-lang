//! Every check of the program, as `spec-lang test` names and runs it.

use crate::rt::{self, R};
use crate::machine::Machine;
use crate::rt::draw::Mentions;
use crate::rt::program::{Body, Check, Given, LawBody, LawDecl, TestDecl, What};
use crate::machine::{Draw, Trace};
use std::collections::BTreeSet;

/// `@given(todo.board.tasks -> ..)` of `todo.board.three_open_one_done`.
fn given_0_0(m: &mut Machine) -> R<()> {
    let v = rt::map_of(
        vec![
            (
                1,
                crate::todo::model::Task::new(
                    1,
                    String::from("low one"),
                    None,
                    Some(crate::todo::model::Priority::Low),
                    None,
                )?,
            ),
            (
                2,
                crate::todo::model::Task::new(
                    2,
                    String::from("plain"),
                    None,
                    None,
                    None,
                )?,
            ),
            (
                3,
                crate::todo::model::Task::new(
                    3,
                    String::from("urgent"),
                    None,
                    Some(crate::todo::model::Priority::High),
                    Some(BTreeSet::from([String::from("work")])),
                )?,
            ),
            (
                4,
                crate::todo::model::Task::new(
                    4,
                    String::from("finished"),
                    Some(crate::todo::model::Status::Done),
                    None,
                    Some(BTreeSet::from([String::from("work"), String::from("home")])),
                )?,
            ),
        ],
    );
    rt::claim(
        crate::conform::map_task_no_task(&v)?,
        "the `@given` value of todo.board.tasks",
    )?;
    m.world.tasks = v;
    Ok(())
}

/// `@given(todo.board.next_no -> ..)` of `todo.board.three_open_one_done`.
fn given_0_1(m: &mut Machine) -> R<()> {
    let v = 5;
    rt::claim(crate::conform::task_no(&v)?, "the `@given` value of todo.board.next_no")?;
    m.world.next_no = v;
    Ok(())
}

/// The parameters of `todo.laws.numbers_below_next` besides its trace, drawn after it.
fn law_0(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::todo::laws::numbers_below_next(
            m,
            t,
        )),
    )
}

/// The parameters of `todo.laws.next_only_grows` besides its trace, drawn after it.
fn law_1(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::todo::laws::next_only_grows(
            m,
            t,
        )),
    )
}

/// The parameters of `todo.laws.others_untouched` besides its trace, drawn after it.
fn law_2(m: &mut Machine, draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    let a1 = crate::draw::task_no(m, draw)?;
    rt::digest::value("k", &a1);
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::todo::laws::others_untouched(
            m,
            t,
            a1,
        )),
    )
}

/// The parameters of `todo.laws.clear_keeps_every_open_task` besides its trace, drawn after it.
fn law_3(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::todo::laws::clear_keeps_every_open_task(
            m,
            t,
        )),
    )
}

/// The parameters of `todo.laws.reads_change_nothing` besides its trace, drawn after it.
fn law_4(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::todo::laws::reads_change_nothing(
            m,
            t,
        )),
    )
}

/// The parameters of `todo.laws.refusal_changes_nothing` besides its trace, drawn after it.
fn law_5(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::todo::laws::refusal_changes_nothing(
            m,
            t,
        )),
    )
}

/// The parameters of `todo.laws.stored_under_its_number` besides its trace, drawn after it.
fn law_6(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::todo::laws::stored_under_its_number(
            m,
            t,
        )),
    )
}

/// `todo.model.is_title case[0]`.
fn case_8(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_title("milk"))?;
    rt::digest::reply(&got);
    let want: bool = true;
    rt::row_value(got, want)
}

/// `todo.model.is_title case[1]`.
fn case_9(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_title(""))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `todo.model.is_title case[2]`.
fn case_10(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_title("   "))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `todo.model.is_title case[3]`.
fn case_11(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_title("a\tb"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `todo.model.is_title case[4]`.
fn case_12(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_title("\u{3000}"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `todo.model.is_title case[5]`.
fn case_13(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_title("a\u{2028}b"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `todo.model.is_title case[6]`.
fn case_14(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_title("a\u{85}b"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `todo.model.is_title case[7]`.
fn case_15(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_title("a\u{2029}b"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `todo.model.is_title case[8]`.
fn case_16(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_title("a b~"))?;
    rt::digest::reply(&got);
    let want: bool = true;
    rt::row_value(got, want)
}

/// `todo.model.is_title case[9]`.
fn case_17(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_title("a\u{1f}b"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `todo.model.is_title case[10]`.
fn case_18(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_title("a\u{7f}b"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `todo.model.is_tag case[0]`.
fn case_19(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_tag("home"))?;
    rt::digest::reply(&got);
    let want: bool = true;
    rt::row_value(got, want)
}

/// `todo.model.is_tag case[1]`.
fn case_20(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_tag("deep-work"))?;
    rt::digest::reply(&got);
    let want: bool = true;
    rt::row_value(got, want)
}

/// `todo.model.is_tag case[2]`.
fn case_21(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_tag("Home"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `todo.model.is_tag case[3]`.
fn case_22(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_tag(""))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `todo.model.is_tag case[4]`.
fn case_23(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_tag("a b"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `todo.model.is_tag case[5]`.
fn case_24(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_tag("-x"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `todo.model.is_tag case[6]`.
fn case_25(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_tag("--all"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `todo.model.is_tag case[7]`.
fn case_26(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_tag("az-09"))?;
    rt::digest::reply(&got);
    let want: bool = true;
    rt::row_value(got, want)
}

/// `todo.model.is_tag case[8]`.
fn case_27(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_tag("a`"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `todo.model.is_tag case[9]`.
fn case_28(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_tag("a{"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `todo.model.is_tag case[10]`.
fn case_29(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_tag("a/"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `todo.model.is_tag case[11]`.
fn case_30(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_tag("a:"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `todo.model.is_tag case[12]`.
fn case_31(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::model::is_tag("a,"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `todo.render.tag_text case[0]`.
fn case_32(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::todo::render::tag_text(&BTreeSet::<String>::new()))?;
    rt::digest::reply(&got);
    let want: String = String::from("");
    rt::row_value(got, want)
}

/// `todo.render.tag_text case[1]`.
fn case_33(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::todo::render::tag_text(
            &BTreeSet::from([String::from("work"), String::from("home")]),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from(" #home #work");
    rt::row_value(got, want)
}

/// `todo.render.line case[0]`.
fn case_34(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::todo::render::line(
            &crate::todo::model::Task::new(1, String::from("milk"), None, None, None)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("1 [ ] milk");
    rt::row_value(got, want)
}

/// `todo.render.line case[1]`.
fn case_35(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::todo::render::line(
            &crate::todo::model::Task::new(
                2,
                String::from("ship"),
                Some(crate::todo::model::Status::Done),
                Some(crate::todo::model::Priority::High),
                Some(BTreeSet::from([String::from("work")])),
            )?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("2 [x] ship !high #work");
    rt::row_value(got, want)
}

/// Arguments of `todo.tests.scenarios.unknown_numbers_are_refused` drawn from its parameters' types.
fn draw_46(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::task_no(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::todo::tests::scenarios::unknown_numbers_are_refused(
            m,
            a0,
        )),
    )
}

/// Every test, by number.
pub static TESTS: &[TestDecl<Machine>] = &[
    TestDecl {
        name: "todo.board.three_open_one_done",
        has_params: false,
        given: &[Given::State(given_0_0), Given::State(given_0_1)],
        run: crate::todo::board::three_open_one_done,
    },
    TestDecl {
        name: "todo.tests.scenarios.numbers_start_at_one",
        has_params: false,
        given: &[],
        run: crate::todo::tests::scenarios::numbers_start_at_one,
    },
    TestDecl {
        name: "todo.tests.scenarios.numbers_are_never_reused",
        has_params: false,
        given: &[],
        run: crate::todo::tests::scenarios::numbers_are_never_reused,
    },
    TestDecl {
        name: "todo.tests.scenarios.empty_board_says_so",
        has_params: false,
        given: &[],
        run: crate::todo::tests::scenarios::empty_board_says_so,
    },
    TestDecl {
        name: "todo.tests.scenarios.list_ranks_urgent_first",
        has_params: false,
        given: &[Given::Test(0)],
        run: crate::todo::tests::scenarios::list_ranks_urgent_first,
    },
    TestDecl {
        name: "todo.tests.scenarios.list_all_and_by_tag",
        has_params: false,
        given: &[Given::Test(0)],
        run: crate::todo::tests::scenarios::list_all_and_by_tag,
    },
    TestDecl {
        name: "todo.tests.scenarios.done_and_reopen_move_once",
        has_params: false,
        given: &[Given::Test(0)],
        run: crate::todo::tests::scenarios::done_and_reopen_move_once,
    },
    TestDecl {
        name: "todo.tests.scenarios.add_keeps_what_was_said",
        has_params: false,
        given: &[],
        run: crate::todo::tests::scenarios::add_keeps_what_was_said,
    },
    TestDecl {
        name: "todo.tests.scenarios.rename_keeps_the_rest",
        has_params: false,
        given: &[Given::Test(0)],
        run: crate::todo::tests::scenarios::rename_keeps_the_rest,
    },
    TestDecl {
        name: "todo.tests.scenarios.clear_removes_only_done",
        has_params: false,
        given: &[Given::Test(0)],
        run: crate::todo::tests::scenarios::clear_removes_only_done,
    },
    TestDecl {
        name: "todo.tests.scenarios.the_shortest_and_the_longest_that_fit",
        has_params: false,
        given: &[],
        run: crate::todo::tests::scenarios::the_shortest_and_the_longest_that_fit,
    },
    TestDecl {
        name: "todo.tests.scenarios.unknown_numbers_are_refused",
        has_params: true,
        given: &[Given::Test(0)],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
];

/// Every law over traces, by number.
pub static LAWS: &[LawDecl<Machine>] = &[
    LawDecl {
        name: "todo.laws.numbers_below_next",
        given: &[],
        traced: &[0, 2, 3, 4, 5, 6],
        start: &[0, 1, 2, 3, 4, 5, 6, 7],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 6],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[0, 1, 2, 32, 45, 48, 57, 97, 122, 127, 200],
            texts: &[
                " ",
                " !high",
                " !low",
                " #",
                " [",
                " done",
                " open, ",
                "-",
                "] ",
                "added ",
                "cleared ",
                "nothing to do",
                "removed ",
                "x",
                "\u{85}",
                "\u{2028}",
                "\u{2029}",
            ],
            ..Mentions::NONE
        },
        draw: law_0,
    },
    LawDecl {
        name: "todo.laws.next_only_grows",
        given: &[],
        traced: &[0],
        start: &[0, 1, 2, 3, 4, 5, 6, 7],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 6],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[0, 1, 2, 32, 45, 48, 57, 97, 122, 127, 200],
            texts: &[
                " ",
                " !high",
                " !low",
                " #",
                " [",
                " done",
                " open, ",
                "-",
                "] ",
                "added ",
                "cleared ",
                "nothing to do",
                "removed ",
                "x",
                "\u{85}",
                "\u{2028}",
                "\u{2029}",
            ],
            ..Mentions::NONE
        },
        draw: law_1,
    },
    LawDecl {
        name: "todo.laws.others_untouched",
        given: &[],
        traced: &[2, 3, 4, 5],
        start: &[0, 1, 2, 3, 4, 5, 6, 7],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 6],
        binds_stored: false,
        has_params: true,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[0, 1, 2, 32, 45, 48, 57, 97, 122, 127, 200],
            texts: &[
                " ",
                " !high",
                " !low",
                " #",
                " [",
                " done",
                " open, ",
                "-",
                "] ",
                "added ",
                "cleared ",
                "nothing to do",
                "removed ",
                "x",
                "\u{85}",
                "\u{2028}",
                "\u{2029}",
            ],
            ..Mentions::NONE
        },
        draw: law_2,
    },
    LawDecl {
        name: "todo.laws.clear_keeps_every_open_task",
        given: &[],
        traced: &[0, 2, 3, 4, 5, 6],
        start: &[0, 1, 2, 3, 4, 5, 6, 7],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 6],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[0, 1, 2, 32, 45, 48, 57, 97, 122, 127, 200],
            texts: &[
                " ",
                " !high",
                " !low",
                " #",
                " [",
                " done",
                " open, ",
                "-",
                "] ",
                "added ",
                "cleared ",
                "nothing to do",
                "removed ",
                "x",
                "\u{85}",
                "\u{2028}",
                "\u{2029}",
            ],
            ..Mentions::NONE
        },
        draw: law_3,
    },
    LawDecl {
        name: "todo.laws.reads_change_nothing",
        given: &[],
        traced: &[1, 7],
        start: &[0, 1, 2, 3, 4, 5, 6, 7],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 6],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[0, 1, 2, 32, 45, 48, 57, 97, 122, 127, 200],
            texts: &[
                " ",
                " !high",
                " !low",
                " #",
                " [",
                " done",
                " open, ",
                "-",
                "] ",
                "added ",
                "cleared ",
                "nothing to do",
                "removed ",
                "x",
                "\u{85}",
                "\u{2028}",
                "\u{2029}",
            ],
            ..Mentions::NONE
        },
        draw: law_4,
    },
    LawDecl {
        name: "todo.laws.refusal_changes_nothing",
        given: &[],
        traced: &[0, 2, 3, 4, 5, 6],
        start: &[0, 1, 2, 3, 4, 5, 6, 7],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 6],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[0, 1, 2, 32, 45, 48, 57, 97, 122, 127, 200],
            texts: &[
                " ",
                " !high",
                " !low",
                " #",
                " [",
                " done",
                " open, ",
                "-",
                "] ",
                "added ",
                "cleared ",
                "nothing to do",
                "removed ",
                "x",
                "\u{85}",
                "\u{2028}",
                "\u{2029}",
            ],
            ..Mentions::NONE
        },
        draw: law_5,
    },
    LawDecl {
        name: "todo.laws.stored_under_its_number",
        given: &[],
        traced: &[0, 2, 3, 4, 5, 6],
        start: &[0, 1, 2, 3, 4, 5, 6, 7],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 6],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[0, 1, 2, 32, 45, 48, 57, 97, 122, 127, 200],
            texts: &[
                " ",
                " !high",
                " !low",
                " #",
                " [",
                " done",
                " open, ",
                "-",
                "] ",
                "added ",
                "cleared ",
                "nothing to do",
                "removed ",
                "x",
                "\u{85}",
                "\u{2028}",
                "\u{2029}",
            ],
            ..Mentions::NONE
        },
        draw: law_6,
    },
];

/// Every check, in the order `spec-lang test` runs them.
pub static CHECKS: &[Check<Machine>] = &[
    Check {
        name: "todo.board.three_open_one_done",
        what: What::Test(0),
    },
    Check {
        name: "todo.laws.numbers_below_next",
        what: What::Law(0),
    },
    Check {
        name: "todo.laws.next_only_grows",
        what: What::Law(1),
    },
    Check {
        name: "todo.laws.others_untouched",
        what: What::Law(2),
    },
    Check {
        name: "todo.laws.clear_keeps_every_open_task",
        what: What::Law(3),
    },
    Check {
        name: "todo.laws.reads_change_nothing",
        what: What::Law(4),
    },
    Check {
        name: "todo.laws.refusal_changes_nothing",
        what: What::Law(5),
    },
    Check {
        name: "todo.laws.stored_under_its_number",
        what: What::Law(6),
    },
    Check {
        name: "todo.model.is_title case[0]",
        what: What::Case(case_8),
    },
    Check {
        name: "todo.model.is_title case[1]",
        what: What::Case(case_9),
    },
    Check {
        name: "todo.model.is_title case[2]",
        what: What::Case(case_10),
    },
    Check {
        name: "todo.model.is_title case[3]",
        what: What::Case(case_11),
    },
    Check {
        name: "todo.model.is_title case[4]",
        what: What::Case(case_12),
    },
    Check {
        name: "todo.model.is_title case[5]",
        what: What::Case(case_13),
    },
    Check {
        name: "todo.model.is_title case[6]",
        what: What::Case(case_14),
    },
    Check {
        name: "todo.model.is_title case[7]",
        what: What::Case(case_15),
    },
    Check {
        name: "todo.model.is_title case[8]",
        what: What::Case(case_16),
    },
    Check {
        name: "todo.model.is_title case[9]",
        what: What::Case(case_17),
    },
    Check {
        name: "todo.model.is_title case[10]",
        what: What::Case(case_18),
    },
    Check {
        name: "todo.model.is_tag case[0]",
        what: What::Case(case_19),
    },
    Check {
        name: "todo.model.is_tag case[1]",
        what: What::Case(case_20),
    },
    Check {
        name: "todo.model.is_tag case[2]",
        what: What::Case(case_21),
    },
    Check {
        name: "todo.model.is_tag case[3]",
        what: What::Case(case_22),
    },
    Check {
        name: "todo.model.is_tag case[4]",
        what: What::Case(case_23),
    },
    Check {
        name: "todo.model.is_tag case[5]",
        what: What::Case(case_24),
    },
    Check {
        name: "todo.model.is_tag case[6]",
        what: What::Case(case_25),
    },
    Check {
        name: "todo.model.is_tag case[7]",
        what: What::Case(case_26),
    },
    Check {
        name: "todo.model.is_tag case[8]",
        what: What::Case(case_27),
    },
    Check {
        name: "todo.model.is_tag case[9]",
        what: What::Case(case_28),
    },
    Check {
        name: "todo.model.is_tag case[10]",
        what: What::Case(case_29),
    },
    Check {
        name: "todo.model.is_tag case[11]",
        what: What::Case(case_30),
    },
    Check {
        name: "todo.model.is_tag case[12]",
        what: What::Case(case_31),
    },
    Check {
        name: "todo.render.tag_text case[0]",
        what: What::Case(case_32),
    },
    Check {
        name: "todo.render.tag_text case[1]",
        what: What::Case(case_33),
    },
    Check {
        name: "todo.render.line case[0]",
        what: What::Case(case_34),
    },
    Check {
        name: "todo.render.line case[1]",
        what: What::Case(case_35),
    },
    Check {
        name: "todo.tests.scenarios.numbers_start_at_one",
        what: What::Test(1),
    },
    Check {
        name: "todo.tests.scenarios.numbers_are_never_reused",
        what: What::Test(2),
    },
    Check {
        name: "todo.tests.scenarios.empty_board_says_so",
        what: What::Test(3),
    },
    Check {
        name: "todo.tests.scenarios.list_ranks_urgent_first",
        what: What::Test(4),
    },
    Check {
        name: "todo.tests.scenarios.list_all_and_by_tag",
        what: What::Test(5),
    },
    Check {
        name: "todo.tests.scenarios.done_and_reopen_move_once",
        what: What::Test(6),
    },
    Check {
        name: "todo.tests.scenarios.add_keeps_what_was_said",
        what: What::Test(7),
    },
    Check {
        name: "todo.tests.scenarios.rename_keeps_the_rest",
        what: What::Test(8),
    },
    Check {
        name: "todo.tests.scenarios.clear_removes_only_done",
        what: What::Test(9),
    },
    Check {
        name: "todo.tests.scenarios.the_shortest_and_the_longest_that_fit",
        what: What::Test(10),
    },
    Check {
        name: "todo.tests.scenarios.unknown_numbers_are_refused",
        what: What::Property {
            test: 11,
            mentions: Mentions {
                ints: &[1, 2, 3, 4, 5, 32, 45, 48, 57, 97, 122, 127, 200],
                texts: &[
                    " ",
                    " !high",
                    " !low",
                    " #",
                    " [",
                    "-",
                    "] ",
                    "finished",
                    "home",
                    "low one",
                    "plain",
                    "removed ",
                    "urgent",
                    "work",
                    "x",
                    "\u{85}",
                    "\u{2028}",
                    "\u{2029}",
                ],
                ..Mentions::NONE
            },
            draw: draw_46,
        },
    },
];
