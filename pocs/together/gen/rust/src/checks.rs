//! Every check of the program, as `spec-lang test` names and runs it.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use crate::rt::draw::Mentions;
use crate::rt::program::{Body, Check, LawBody, LawDecl, TestDecl, What};
use crate::machine::{Draw, Trace};

/// The parameters of `together.laws.a_history_ends` besides its trace, drawn after it.
fn law_0(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::together::laws::a_history_ends(
            m,
            t,
        )),
    )
}

/// The parameters of `together.laws.a_change_follows_what_it_speaks_of` besides its trace, drawn after it.
fn law_1(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::together::laws::a_change_follows_what_it_speaks_of(
            m,
            t,
        )),
    )
}

/// The parameters of `together.laws.everybody_has_their_own` besides its trace, drawn after it.
fn law_2(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::together::laws::everybody_has_their_own(
            m,
            t,
        )),
    )
}

/// The parameters of `together.laws.a_desk_is_what_its_person_did` besides its trace, drawn after it.
fn law_3(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::together::laws::a_desk_is_what_its_person_did(
            m,
            t,
        )),
    )
}

/// The parameters of `together.laws.a_text_holds_what_its_changes_say` besides its trace, drawn after it.
fn law_4(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::together::laws::a_text_holds_what_its_changes_say(
            m,
            t,
        )),
    )
}

/// The parameters of `together.laws.same_changes_same_text` besides its trace, drawn after it.
fn law_5(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::together::laws::same_changes_same_text(
            m,
            t,
        )),
    )
}

/// The parameters of `together.laws.one_order_for_all` besides its trace, drawn after it.
fn law_6(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::together::laws::one_order_for_all(
            m,
            t,
        )),
    )
}

/// The parameters of `together.laws.twice_is_once` besides its trace, drawn after it.
fn law_7(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::together::laws::twice_is_once(
            m,
            t,
        )),
    )
}

/// The parameters of `together.laws.what_comes_is_kept` besides its trace, drawn after it.
fn law_8(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::together::laws::what_comes_is_kept(
            m,
            t,
        )),
    )
}

/// The parameters of `together.laws.nothing_comes_from_nothing` besides its trace, drawn after it.
fn law_9(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::together::laws::nothing_comes_from_nothing(
            m,
            t,
        )),
    )
}

/// The parameters of `together.laws.nothing_waits_for_ever` besides its trace, drawn after it.
fn law_10(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::together::laws::nothing_waits_for_ever(
            m,
            t,
        )),
    )
}

/// The parameters of `together.laws.an_edit_does_what_it_says` besides its trace, drawn after it.
fn law_11(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::together::laws::an_edit_does_what_it_says(
            m,
            t,
        )),
    )
}

/// The parameters of `together.laws.nothing_typed_is_lost` besides its trace, drawn after it.
fn law_12(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::together::laws::nothing_typed_is_lost(
            m,
            t,
        )),
    )
}

/// The parameters of `together.laws.undo_leaves_the_others_alone` besides its trace, drawn after it.
fn law_13(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::together::laws::undo_leaves_the_others_alone(
            m,
            t,
        )),
    )
}

/// The parameters of `together.laws.typed_onward_stays_together` besides its trace, drawn after it.
fn law_14(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::together::laws::typed_onward_stays_together(
            m,
            t,
        )),
    )
}

/// The parameters of `together.laws.typed_backward_stays_together` besides its trace, drawn after it.
fn law_15(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::together::laws::typed_backward_stays_together(
            m,
            t,
        )),
    )
}

/// The parameters of `together.laws.a_tie_goes_to_the_lower_number` besides its trace, drawn after it.
fn law_16(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::together::laws::a_tie_goes_to_the_lower_number(
            m,
            t,
        )),
    )
}

/// `together.desk.edit case[0]`.
fn case_0(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::together::desk::edit(
            &crate::together::desk::Desk::new(1, None, None, None)?,
            0,
            0,
            "",
        ),
    )?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NothingToDo", vec![])
}

/// `together.desk.edit case[1]`.
fn case_1(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::together::desk::edit(
            &crate::together::desk::Desk::new(1, None, None, None)?,
            0,
            1,
            "",
        ),
    )?;
    rt::digest::reply(&got);
    rt::row_fail(got, "PastTheEnd", vec![])
}

/// `together.desk.edit case[2]`.
fn case_2(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::together::desk::edit(
            &crate::together::desk::Desk::new(1, None, None, None)?,
            1,
            0,
            "a",
        ),
    )?;
    rt::digest::reply(&got);
    rt::row_fail(got, "PastTheEnd", vec![])
}

/// `together.page.alike case[0]`.
fn case_20(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::page::alike("milk", "mild", 4))?;
    rt::digest::reply(&got);
    let want: Int = 3;
    rt::row_value(got, want)
}

/// `together.page.alike case[1]`.
fn case_21(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::page::alike("a", "a", 1))?;
    rt::digest::reply(&got);
    let want: Int = 1;
    rt::row_value(got, want)
}

/// `together.page.alike case[2]`.
fn case_22(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::page::alike("a", "b", 1))?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `together.page.alike case[3]`.
fn case_23(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::page::alike("ab", "ab", 1))?;
    rt::digest::reply(&got);
    let want: Int = 1;
    rt::row_value(got, want)
}

/// `together.page.alike case[4]`.
fn case_24(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::page::alike("", "", 0))?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `together.page.splice case[0]`.
fn case_25(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::page::splice("milk", "milks", 5))?;
    rt::digest::reply(&got);
    let want: crate::together::page::Splice = crate::together::page::Splice::new(
        4,
        0,
        String::from("s"),
    )?;
    rt::row_value(got, want)
}

/// `together.page.splice case[1]`.
fn case_26(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::page::splice("aa", "aaa", 1))?;
    rt::digest::reply(&got);
    let want: crate::together::page::Splice = crate::together::page::Splice::new(
        0,
        0,
        String::from("a"),
    )?;
    rt::row_value(got, want)
}

/// `together.page.splice case[2]`.
fn case_27(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::page::splice("aa", "aaa", 2))?;
    rt::digest::reply(&got);
    let want: crate::together::page::Splice = crate::together::page::Splice::new(
        1,
        0,
        String::from("a"),
    )?;
    rt::row_value(got, want)
}

/// `together.page.splice case[3]`.
fn case_28(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::page::splice("aa", "aaa", 3))?;
    rt::digest::reply(&got);
    let want: crate::together::page::Splice = crate::together::page::Splice::new(
        2,
        0,
        String::from("a"),
    )?;
    rt::row_value(got, want)
}

/// `together.page.splice case[4]`.
fn case_29(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::page::splice("aaa", "aa", 1))?;
    rt::digest::reply(&got);
    let want: crate::together::page::Splice = crate::together::page::Splice::new(
        1,
        1,
        String::from(""),
    )?;
    rt::row_value(got, want)
}

/// `together.page.splice case[5]`.
fn case_30(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::page::splice("two eggs", "ten eggs", 3))?;
    rt::digest::reply(&got);
    let want: crate::together::page::Splice = crate::together::page::Splice::new(
        1,
        2,
        String::from("en"),
    )?;
    rt::row_value(got, want)
}

/// `together.page.splice case[6]`.
fn case_31(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::page::splice("same", "same", 2))?;
    rt::digest::reply(&got);
    let want: crate::together::page::Splice = crate::together::page::Splice::new(
        2,
        0,
        String::from(""),
    )?;
    rt::row_value(got, want)
}

/// Arguments of `together.page.a_splice_gives_what_the_box_holds` drawn from its parameters' types.
fn draw_32(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::text(m, draw)?;
    let a1 = crate::draw::text(m, draw)?;
    let a2 = crate::draw::count(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::together::page::a_splice_gives_what_the_box_holds(
            m,
            a0,
            a1,
            a2,
        )),
    )
}

/// `together.story.nonsense_is_no_story case[0]`: the row's values.
fn case_40(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("1 sings");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::together::story::nonsense_is_no_story(m, a0))?;
            rt::digest::row(m, &got);
            let want: Vec<String> = Vec::<String>::new();
            rt::row_value(got, want)
        }),
    )
}

/// `together.story.nonsense_is_no_story case[1]`: the row's values.
fn case_41(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::together::story::nonsense_is_no_story(m, a0))?;
            rt::digest::row(m, &got);
            let want: Vec<String> = Vec::<String>::new();
            rt::row_value(got, want)
        }),
    )
}

/// `together.story.nonsense_is_no_story case[2]`: the row's values.
fn case_42(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("0 edits 0 0 a\n0 reads");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::together::story::nonsense_is_no_story(m, a0))?;
            rt::digest::row(m, &got);
            let want: Vec<String> = Vec::<String>::new();
            rt::row_value(got, want)
        }),
    )
}

/// `together.story.nonsense_is_no_story case[3]`: the row's values.
fn case_43(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("1 edits 0 0 a\n1 hears 0\n1 reads");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::together::story::nonsense_is_no_story(m, a0))?;
            rt::digest::row(m, &got);
            let want: Vec<String> = Vec::<String>::new();
            rt::row_value(got, want)
        }),
    )
}

/// `together.story.nonsense_is_no_story case[4]`: the row's values.
fn case_44(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("1 edits 1 0 a");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::together::story::nonsense_is_no_story(m, a0))?;
            rt::digest::row(m, &got);
            let want: Vec<String> = Vec::<String>::new();
            rt::row_value(got, want)
        }),
    )
}

/// `together.story.nonsense_is_no_story case[5]`: the row's values.
fn case_45(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("2 reads");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::together::story::nonsense_is_no_story(m, a0))?;
            rt::digest::row(m, &got);
            let want: Vec<String> = Vec::<String>::new();
            rt::row_value(got, want)
        }),
    )
}

/// `together.story.nonsense_is_no_story case[6]`: the row's values.
fn case_46(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("1 edits 0 0 a\n1 reads");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(crate::together::story::nonsense_is_no_story(m, a0))?;
            rt::digest::row(m, &got);
            let want: Vec<String> = vec![String::from("a")];
            rt::row_value(got, want)
        }),
    )
}

/// Arguments of `together.tests.page.joined_they_read_the_same` drawn from its parameters' types.
fn draw_54(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::list_stroke(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::together::tests::page::joined_they_read_the_same(
            m,
            a0,
        )),
    )
}

/// Arguments of `together.tests.page.a_caret_stands_in_the_text` drawn from its parameters' types.
fn draw_57(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::few(m, draw)?;
    let a1 = crate::draw::range_0_3(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::together::tests::page::a_caret_stands_in_the_text(
            m,
            a0,
            a1,
        )),
    )
}

/// `together.wire.on_one_line case[0]`.
fn case_60(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::on_one_line("a b"))?;
    rt::digest::reply(&got);
    let want: String = String::from("a b");
    rt::row_value(got, want)
}

/// `together.wire.on_one_line case[1]`.
fn case_61(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::on_one_line("a\nb"))?;
    rt::digest::reply(&got);
    let want: String = String::from("a\\nb");
    rt::row_value(got, want)
}

/// `together.wire.on_one_line case[2]`.
fn case_62(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::on_one_line("\\n"))?;
    rt::digest::reply(&got);
    let want: String = String::from("\\\\n");
    rt::row_value(got, want)
}

/// `together.wire.on_one_line case[3]`.
fn case_63(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::on_one_line("\r"))?;
    rt::digest::reply(&got);
    let want: String = String::from("\\r");
    rt::row_value(got, want)
}

/// `together.wire.on_one_line case[4]`.
fn case_64(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::on_one_line(""))?;
    rt::digest::reply(&got);
    let want: String = String::from("");
    rt::row_value(got, want)
}

/// `together.wire.as_typed case[0]`.
fn case_65(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::as_typed("a b"))?;
    rt::digest::reply(&got);
    let want: String = String::from("a b");
    rt::row_value(got, want)
}

/// `together.wire.as_typed case[1]`.
fn case_66(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::as_typed("a\\nb"))?;
    rt::digest::reply(&got);
    let want: String = String::from("a\nb");
    rt::row_value(got, want)
}

/// `together.wire.as_typed case[2]`.
fn case_67(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::as_typed("\\\\n"))?;
    rt::digest::reply(&got);
    let want: String = String::from("\\n");
    rt::row_value(got, want)
}

/// `together.wire.as_typed case[3]`.
fn case_68(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::as_typed("\\\\\\n"))?;
    rt::digest::reply(&got);
    let want: String = String::from("\\\n");
    rt::row_value(got, want)
}

/// `together.wire.as_typed case[4]`.
fn case_69(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::as_typed("\\r"))?;
    rt::digest::reply(&got);
    let want: String = String::from("\r");
    rt::row_value(got, want)
}

/// `together.wire.say case[0]`.
fn case_70(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::together::wire::say(
            &(crate::together::model::Change {
                name: crate::together::model::Name::new(2, 8)?,
                act: crate::together::model::Act::new_undo(7)?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("2.8 undo 7");
    rt::row_value(got, want)
}

/// `together.wire.say case[1]`.
fn case_71(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::together::wire::say(
            &(crate::together::model::Change {
                name: crate::together::model::Name::new(2, 9)?,
                act: crate::together::model::Act::new_redo(7)?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("2.9 redo 7");
    rt::row_value(got, want)
}

/// `together.wire.say case[2]`.
fn case_72(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::together::wire::say(
            &(crate::together::model::Change {
                name: crate::together::model::Name::new(1, 1)?,
                act: crate::together::model::Act::Edit {
                    erased: Vec::<crate::together::model::Key>::new(),
                    typed: String::from("hi all"),
                    after: Opt::None,
                    before: Opt::None,
                },
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("1.1 edit - - - hi all");
    rt::row_value(got, want)
}

/// `together.wire.say case[3]`.
fn case_73(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::together::wire::say(
            &(crate::together::model::Change {
                name: crate::together::model::Name::new(2, 7)?,
                act: crate::together::model::Act::Edit {
                    erased: vec![
                        crate::together::model::Key::new(
                            crate::together::model::Name::new(1, 3)?,
                            1,
                        )?,
                        crate::together::model::Key::new(
                            crate::together::model::Name::new(1, 3)?,
                            2,
                        )?,
                    ],
                    typed: String::from(""),
                    after: Opt::Some(
                        crate::together::model::Key::new(
                            crate::together::model::Name::new(1, 3)?,
                            0,
                        )?,
                    ),
                    before: Opt::Some(
                        crate::together::model::Key::new(
                            crate::together::model::Name::new(1, 4)?,
                            2,
                        )?,
                    ),
                },
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("2.7 edit 1.3.0 1.4.2 1.3.1,1.3.2 ");
    rt::row_value(got, want)
}

/// `together.wire.number case[0]`.
fn case_74(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::number("0"))?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `together.wire.number case[1]`.
fn case_75(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::number("12"))?;
    rt::digest::reply(&got);
    let want: Int = 12;
    rt::row_value(got, want)
}

/// `together.wire.number case[2]`.
fn case_76(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::number(""))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAChange", vec![])
}

/// `together.wire.number case[3]`.
fn case_77(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::number("1a"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAChange", vec![])
}

/// `together.wire.number case[4]`.
fn case_78(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::number("-1"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAChange", vec![])
}

/// `together.wire.counted case[0]`.
fn case_79(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::counted("1"))?;
    rt::digest::reply(&got);
    let want: Int = 1;
    rt::row_value(got, want)
}

/// `together.wire.counted case[1]`.
fn case_80(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::counted("0"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAChange", vec![])
}

/// `together.wire.heard case[0]`.
fn case_81(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::heard("2.8 undo 7"))?;
    rt::digest::reply(&got);
    let want: crate::together::model::Change = crate::together::model::Change {
        name: crate::together::model::Name::new(2, 8)?,
        act: crate::together::model::Act::new_undo(7)?,
    };
    rt::row_value(got, want)
}

/// `together.wire.heard case[1]`.
fn case_82(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::heard("1.1 edit - - - hi  all"))?;
    rt::digest::reply(&got);
    let want: crate::together::model::Change = crate::together::model::Change {
        name: crate::together::model::Name::new(1, 1)?,
        act: crate::together::model::Act::Edit {
            erased: Vec::<crate::together::model::Key>::new(),
            typed: String::from("hi  all"),
            after: Opt::None,
            before: Opt::None,
        },
    };
    rt::row_value(got, want)
}

/// `together.wire.heard case[2]`.
fn case_83(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::heard(""))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAChange", vec![])
}

/// `together.wire.heard case[3]`.
fn case_84(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::heard("hello"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAChange", vec![])
}

/// `together.wire.heard case[4]`.
fn case_85(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::heard("1.1 edit - -"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAChange", vec![])
}

/// `together.wire.heard case[5]`.
fn case_86(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::heard("1.1 edit - - -"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAChange", vec![])
}

/// `together.wire.heard case[6]`.
fn case_87(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::heard("01.1 undo 1"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAChange", vec![])
}

/// `together.wire.heard case[7]`.
fn case_88(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::heard("1.1 undo 1 "))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAChange", vec![])
}

/// `together.wire.heard case[8]`.
fn case_89(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::heard("1.1 erase 1"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAChange", vec![])
}

/// `together.wire.heard case[9]`.
fn case_90(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::heard("1.1.4 undo 1"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAChange", vec![])
}

/// `together.wire.heard case[10]`.
fn case_91(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::heard("0.1 undo 1"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAChange", vec![])
}

/// `together.wire.heard case[11]`.
fn case_92(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::heard("1.0 undo 1"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAChange", vec![])
}

/// `together.wire.heard case[12]`.
fn case_93(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::heard("1.1 undo 0"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAChange", vec![])
}

/// `together.wire.heard case[13]`.
fn case_94(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::together::wire::heard("1.1 redo 0"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAChange", vec![])
}

/// Arguments of `together.wire.what_is_said_is_heard` drawn from its parameters' types.
fn draw_95(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::change(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::together::wire::what_is_said_is_heard(
            m,
            a0,
        )),
    )
}

/// Arguments of `together.wire.a_change_is_one_line` drawn from its parameters' types.
fn draw_96(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::change(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::together::wire::a_change_is_one_line(
            m,
            a0,
        )),
    )
}

/// Every test, by number.
pub static TESTS: &[TestDecl<Machine>] = &[
    TestDecl {
        name: "together.page.a_splice_gives_what_the_box_holds",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "together.story.eggs_and_bread",
        has_params: false,
        given: &[],
        run: crate::together::story::eggs_and_bread,
    },
    TestDecl {
        name: "together.story.fruit_and_bakery",
        has_params: false,
        given: &[],
        run: crate::together::story::fruit_and_bakery,
    },
    TestDecl {
        name: "together.story.five_letters_by_three",
        has_params: false,
        given: &[],
        run: crate::together::story::five_letters_by_three,
    },
    TestDecl {
        name: "together.story.one_types_backward",
        has_params: false,
        given: &[],
        run: crate::together::story::one_types_backward,
    },
    TestDecl {
        name: "together.story.two_type_backward",
        has_params: false,
        given: &[],
        run: crate::together::story::two_type_backward,
    },
    TestDecl {
        name: "together.story.five_letters_without_an_order",
        has_params: false,
        given: &[],
        run: crate::together::story::five_letters_without_an_order,
    },
    TestDecl {
        name: "together.story.back_and_forward_again",
        has_params: false,
        given: &[],
        run: crate::together::story::back_and_forward_again,
    },
    TestDecl {
        name: "together.story.nonsense_is_no_story",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "together.terminal.two_people_type_at_once",
        has_params: false,
        given: &[],
        run: crate::together::terminal::two_people_type_at_once,
    },
    TestDecl {
        name: "together.terminal.what_one_did_can_be_said_again",
        has_params: false,
        given: &[],
        run: crate::together::terminal::what_one_did_can_be_said_again,
    },
    TestDecl {
        name: "together.terminal.a_history_is_told_and_read",
        has_params: false,
        given: &[],
        run: crate::together::terminal::a_history_is_told_and_read,
    },
    TestDecl {
        name: "together.terminal.nobody_types_without_a_number",
        has_params: false,
        given: &[],
        run: crate::together::terminal::nobody_types_without_a_number,
    },
    TestDecl {
        name: "together.terminal.a_line_that_is_no_change_refuses_all",
        has_params: false,
        given: &[],
        run: crate::together::terminal::a_line_that_is_no_change_refuses_all,
    },
    TestDecl {
        name: "together.terminal.what_is_said_can_be_passed_on",
        has_params: false,
        given: &[],
        run: crate::together::terminal::what_is_said_can_be_passed_on,
    },
    TestDecl {
        name: "together.terminal.a_change_waits_for_what_it_speaks_of",
        has_params: false,
        given: &[],
        run: crate::together::terminal::a_change_waits_for_what_it_speaks_of,
    },
    TestDecl {
        name: "together.tests.page.joined_they_read_the_same",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "together.tests.page.cut_and_joined_again",
        has_params: false,
        given: &[],
        run: crate::together::tests::page::cut_and_joined_again,
    },
    TestDecl {
        name: "together.tests.page.a_caret_moves_with_its_character",
        has_params: false,
        given: &[],
        run: crate::together::tests::page::a_caret_moves_with_its_character,
    },
    TestDecl {
        name: "together.tests.page.a_caret_stands_in_the_text",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "together.tests.page.undo_is_ones_own",
        has_params: false,
        given: &[],
        run: crate::together::tests::page::undo_is_ones_own,
    },
    TestDecl {
        name: "together.tests.page.what_is_erased_still_marks_its_place",
        has_params: false,
        given: &[],
        run: crate::together::tests::page::what_is_erased_still_marks_its_place,
    },
    TestDecl {
        name: "together.wire.what_is_said_is_heard",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "together.wire.a_change_is_one_line",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
];

/// Every law over traces, by number.
pub static LAWS: &[LawDecl<Machine>] = &[
    LawDecl {
        name: "together.laws.a_history_ends",
        given: &[],
        traced: &[5, 6, 7],
        start: &[5, 6, 7, 8, 9, 10],
        whole_decides: true,
        ahead: false,
        starts_under: &[1, 2, 3, 4, 5, 6, 10, 12, 14, 15, 16],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[-1, 0, 1, 2, 3, 7, 9],
            ..Mentions::NONE
        },
        draw: law_0,
    },
    LawDecl {
        name: "together.laws.a_change_follows_what_it_speaks_of",
        given: &[],
        traced: &[5, 6, 7],
        start: &[5, 6, 7, 8, 9, 10],
        whole_decides: true,
        ahead: false,
        starts_under: &[1, 2, 3, 4, 5, 6, 10, 12, 14, 15, 16],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[-1, 0, 1, 2, 3, 7, 9],
            ..Mentions::NONE
        },
        draw: law_1,
    },
    LawDecl {
        name: "together.laws.everybody_has_their_own",
        given: &[],
        traced: &[5, 6, 7, 8, 9, 10],
        start: &[5, 6, 7, 8, 9, 10],
        whole_decides: true,
        ahead: false,
        starts_under: &[1, 2, 3, 4, 5, 6, 10, 12, 14, 15, 16],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[-1, 0, 1, 2, 3, 7, 9],
            ..Mentions::NONE
        },
        draw: law_2,
    },
    LawDecl {
        name: "together.laws.a_desk_is_what_its_person_did",
        given: &[],
        traced: &[5, 6, 7, 8, 9, 10],
        start: &[5, 6, 7, 8, 9, 10],
        whole_decides: true,
        ahead: false,
        starts_under: &[1, 2, 3, 4, 5, 6, 10, 12, 14, 15, 16],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[-1, 0, 1, 2, 3, 7, 9],
            ..Mentions::NONE
        },
        draw: law_3,
    },
    LawDecl {
        name: "together.laws.a_text_holds_what_its_changes_say",
        given: &[],
        traced: &[5, 6, 7, 8, 9, 10],
        start: &[5, 6, 7, 8, 9, 10],
        whole_decides: true,
        ahead: false,
        starts_under: &[1, 2, 3, 4, 5, 6, 10, 12, 14, 15, 16],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[-1, 0, 1, 2, 3, 7, 9],
            ..Mentions::NONE
        },
        draw: law_4,
    },
    LawDecl {
        name: "together.laws.same_changes_same_text",
        given: &[],
        traced: &[5, 6, 7, 8, 9, 10],
        start: &[5, 6, 7, 8, 9, 10],
        whole_decides: true,
        ahead: false,
        starts_under: &[1, 2, 3, 4, 5, 6, 10, 12, 14, 15, 16],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[-1, 0, 1, 2, 3, 7, 9],
            ..Mentions::NONE
        },
        draw: law_5,
    },
    LawDecl {
        name: "together.laws.one_order_for_all",
        given: &[],
        traced: &[5, 6, 7, 8, 9, 10],
        start: &[5, 6, 7, 8, 9, 10],
        whole_decides: true,
        ahead: false,
        starts_under: &[1, 2, 3, 4, 5, 6, 10, 12, 14, 15, 16],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[-1, 0, 1, 2, 3, 7, 9],
            ..Mentions::NONE
        },
        draw: law_6,
    },
    LawDecl {
        name: "together.laws.twice_is_once",
        given: &[],
        traced: &[9],
        start: &[5, 6, 7, 8, 9, 10],
        whole_decides: true,
        ahead: false,
        starts_under: &[1, 2, 3, 4, 5, 6, 10, 12, 14, 15, 16],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[-1, 0, 1, 2, 3, 7, 9],
            ..Mentions::NONE
        },
        draw: law_7,
    },
    LawDecl {
        name: "together.laws.what_comes_is_kept",
        given: &[],
        traced: &[8, 10],
        start: &[5, 6, 7, 8, 9, 10],
        whole_decides: true,
        ahead: false,
        starts_under: &[1, 2, 3, 4, 5, 6, 10, 12, 14, 15, 16],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[-1, 0, 1, 2, 3, 7, 9],
            ..Mentions::NONE
        },
        draw: law_8,
    },
    LawDecl {
        name: "together.laws.nothing_comes_from_nothing",
        given: &[],
        traced: &[8, 9],
        start: &[5, 6, 7, 8, 9, 10],
        whole_decides: true,
        ahead: false,
        starts_under: &[1, 2, 3, 4, 5, 6, 10, 12, 14, 15, 16],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[-1, 0, 1, 2, 3, 7, 9],
            ..Mentions::NONE
        },
        draw: law_9,
    },
    LawDecl {
        name: "together.laws.nothing_waits_for_ever",
        given: &[],
        traced: &[5, 6, 7, 8, 9, 10],
        start: &[5, 6, 7, 8, 9, 10],
        whole_decides: true,
        ahead: false,
        starts_under: &[1, 2, 3, 4, 5, 6, 10, 12, 14, 15, 16],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[-1, 0, 1, 2, 3, 7, 9],
            ..Mentions::NONE
        },
        draw: law_10,
    },
    LawDecl {
        name: "together.laws.an_edit_does_what_it_says",
        given: &[],
        traced: &[5],
        start: &[5, 6, 7, 8, 9, 10],
        whole_decides: true,
        ahead: false,
        starts_under: &[1, 2, 3, 4, 5, 6, 10, 12, 14, 15, 16],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[-1, 0, 1, 2, 3, 7, 9],
            ..Mentions::NONE
        },
        draw: law_11,
    },
    LawDecl {
        name: "together.laws.nothing_typed_is_lost",
        given: &[],
        traced: &[5, 6, 7, 8, 9, 10],
        start: &[5, 6, 7, 8, 9, 10],
        whole_decides: true,
        ahead: false,
        starts_under: &[1, 2, 3, 4, 5, 6, 10, 12, 14, 15, 16],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[-1, 0, 1, 2, 3, 7, 9],
            ..Mentions::NONE
        },
        draw: law_12,
    },
    LawDecl {
        name: "together.laws.undo_leaves_the_others_alone",
        given: &[],
        traced: &[5, 6, 7, 8, 9, 10],
        start: &[5, 6, 7, 8, 9, 10],
        whole_decides: true,
        ahead: false,
        starts_under: &[1, 2, 3, 4, 5, 6, 10, 12, 14, 15, 16],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[-1, 0, 1, 2, 3, 7, 9],
            ..Mentions::NONE
        },
        draw: law_13,
    },
    LawDecl {
        name: "together.laws.typed_onward_stays_together",
        given: &[],
        traced: &[5, 6, 7, 8, 9, 10],
        start: &[5, 6, 7, 8, 9, 10],
        whole_decides: true,
        ahead: false,
        starts_under: &[1, 2, 3, 4, 5, 6, 10, 12, 14, 15, 16],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[-1, 0, 1, 2, 3, 7, 9],
            ..Mentions::NONE
        },
        draw: law_14,
    },
    LawDecl {
        name: "together.laws.typed_backward_stays_together",
        given: &[],
        traced: &[5, 6, 7, 8, 9, 10],
        start: &[5, 6, 7, 8, 9, 10],
        whole_decides: true,
        ahead: false,
        starts_under: &[1, 2, 3, 4, 5, 6, 10, 12, 14, 15, 16],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[-1, 0, 1, 2, 3, 7, 9],
            ..Mentions::NONE
        },
        draw: law_15,
    },
    LawDecl {
        name: "together.laws.a_tie_goes_to_the_lower_number",
        given: &[],
        traced: &[5, 6, 7, 8, 9, 10],
        start: &[5, 6, 7, 8, 9, 10],
        whole_decides: true,
        ahead: false,
        starts_under: &[1, 2, 3, 4, 5, 6, 10, 12, 14, 15, 16],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[-1, 0, 1, 2, 3, 7, 9],
            ..Mentions::NONE
        },
        draw: law_16,
    },
];

/// Every check, in the order `spec-lang test` runs them.
pub static CHECKS: &[Check<Machine>] = &[
    Check {
        name: "together.desk.edit case[0]",
        what: What::Case(case_0),
    },
    Check {
        name: "together.desk.edit case[1]",
        what: What::Case(case_1),
    },
    Check {
        name: "together.desk.edit case[2]",
        what: What::Case(case_2),
    },
    Check {
        name: "together.laws.a_history_ends",
        what: What::Law(0),
    },
    Check {
        name: "together.laws.a_change_follows_what_it_speaks_of",
        what: What::Law(1),
    },
    Check {
        name: "together.laws.everybody_has_their_own",
        what: What::Law(2),
    },
    Check {
        name: "together.laws.a_desk_is_what_its_person_did",
        what: What::Law(3),
    },
    Check {
        name: "together.laws.a_text_holds_what_its_changes_say",
        what: What::Law(4),
    },
    Check {
        name: "together.laws.same_changes_same_text",
        what: What::Law(5),
    },
    Check {
        name: "together.laws.one_order_for_all",
        what: What::Law(6),
    },
    Check {
        name: "together.laws.twice_is_once",
        what: What::Law(7),
    },
    Check {
        name: "together.laws.what_comes_is_kept",
        what: What::Law(8),
    },
    Check {
        name: "together.laws.nothing_comes_from_nothing",
        what: What::Law(9),
    },
    Check {
        name: "together.laws.nothing_waits_for_ever",
        what: What::Law(10),
    },
    Check {
        name: "together.laws.an_edit_does_what_it_says",
        what: What::Law(11),
    },
    Check {
        name: "together.laws.nothing_typed_is_lost",
        what: What::Law(12),
    },
    Check {
        name: "together.laws.undo_leaves_the_others_alone",
        what: What::Law(13),
    },
    Check {
        name: "together.laws.typed_onward_stays_together",
        what: What::Law(14),
    },
    Check {
        name: "together.laws.typed_backward_stays_together",
        what: What::Law(15),
    },
    Check {
        name: "together.laws.a_tie_goes_to_the_lower_number",
        what: What::Law(16),
    },
    Check {
        name: "together.page.alike case[0]",
        what: What::Case(case_20),
    },
    Check {
        name: "together.page.alike case[1]",
        what: What::Case(case_21),
    },
    Check {
        name: "together.page.alike case[2]",
        what: What::Case(case_22),
    },
    Check {
        name: "together.page.alike case[3]",
        what: What::Case(case_23),
    },
    Check {
        name: "together.page.alike case[4]",
        what: What::Case(case_24),
    },
    Check {
        name: "together.page.splice case[0]",
        what: What::Case(case_25),
    },
    Check {
        name: "together.page.splice case[1]",
        what: What::Case(case_26),
    },
    Check {
        name: "together.page.splice case[2]",
        what: What::Case(case_27),
    },
    Check {
        name: "together.page.splice case[3]",
        what: What::Case(case_28),
    },
    Check {
        name: "together.page.splice case[4]",
        what: What::Case(case_29),
    },
    Check {
        name: "together.page.splice case[5]",
        what: What::Case(case_30),
    },
    Check {
        name: "together.page.splice case[6]",
        what: What::Case(case_31),
    },
    Check {
        name: "together.page.a_splice_gives_what_the_box_holds",
        what: What::Property {
            test: 0,
            mentions: Mentions {
                ints: &[0, 1],
                ..Mentions::NONE
            },
            draw: draw_32,
        },
    },
    Check {
        name: "together.story.eggs_and_bread",
        what: What::Test(1),
    },
    Check {
        name: "together.story.fruit_and_bakery",
        what: What::Test(2),
    },
    Check {
        name: "together.story.five_letters_by_three",
        what: What::Test(3),
    },
    Check {
        name: "together.story.one_types_backward",
        what: What::Test(4),
    },
    Check {
        name: "together.story.two_type_backward",
        what: What::Test(5),
    },
    Check {
        name: "together.story.five_letters_without_an_order",
        what: What::Test(6),
    },
    Check {
        name: "together.story.back_and_forward_again",
        what: What::Test(7),
    },
    Check {
        name: "together.story.nonsense_is_no_story case[0]",
        what: What::TestCase {
            test: 8,
            args: case_40,
        },
    },
    Check {
        name: "together.story.nonsense_is_no_story case[1]",
        what: What::TestCase {
            test: 8,
            args: case_41,
        },
    },
    Check {
        name: "together.story.nonsense_is_no_story case[2]",
        what: What::TestCase {
            test: 8,
            args: case_42,
        },
    },
    Check {
        name: "together.story.nonsense_is_no_story case[3]",
        what: What::TestCase {
            test: 8,
            args: case_43,
        },
    },
    Check {
        name: "together.story.nonsense_is_no_story case[4]",
        what: What::TestCase {
            test: 8,
            args: case_44,
        },
    },
    Check {
        name: "together.story.nonsense_is_no_story case[5]",
        what: What::TestCase {
            test: 8,
            args: case_45,
        },
    },
    Check {
        name: "together.story.nonsense_is_no_story case[6]",
        what: What::TestCase {
            test: 8,
            args: case_46,
        },
    },
    Check {
        name: "together.terminal.two_people_type_at_once",
        what: What::Test(9),
    },
    Check {
        name: "together.terminal.what_one_did_can_be_said_again",
        what: What::Test(10),
    },
    Check {
        name: "together.terminal.a_history_is_told_and_read",
        what: What::Test(11),
    },
    Check {
        name: "together.terminal.nobody_types_without_a_number",
        what: What::Test(12),
    },
    Check {
        name: "together.terminal.a_line_that_is_no_change_refuses_all",
        what: What::Test(13),
    },
    Check {
        name: "together.terminal.what_is_said_can_be_passed_on",
        what: What::Test(14),
    },
    Check {
        name: "together.terminal.a_change_waits_for_what_it_speaks_of",
        what: What::Test(15),
    },
    Check {
        name: "together.tests.page.joined_they_read_the_same",
        what: What::Property {
            test: 16,
            mentions: Mentions {
                ints: &[-1, 0, 1, 2, 5],
                texts: &[
                    "\n",
                    "\r",
                    " ",
                    " edit ",
                    " redo ",
                    " undo ",
                    ",",
                    "-",
                    ".",
                    "\\",
                    "\\\\",
                    "\\n",
                    "\\r",
                ],
                ..Mentions::NONE
            },
            draw: draw_54,
        },
    },
    Check {
        name: "together.tests.page.cut_and_joined_again",
        what: What::Test(17),
    },
    Check {
        name: "together.tests.page.a_caret_moves_with_its_character",
        what: What::Test(18),
    },
    Check {
        name: "together.tests.page.a_caret_stands_in_the_text",
        what: What::Property {
            test: 19,
            mentions: Mentions {
                ints: &[-1, 0, 1, 2, 3],
                ..Mentions::NONE
            },
            draw: draw_57,
        },
    },
    Check {
        name: "together.tests.page.undo_is_ones_own",
        what: What::Test(20),
    },
    Check {
        name: "together.tests.page.what_is_erased_still_marks_its_place",
        what: What::Test(21),
    },
    Check {
        name: "together.wire.on_one_line case[0]",
        what: What::Case(case_60),
    },
    Check {
        name: "together.wire.on_one_line case[1]",
        what: What::Case(case_61),
    },
    Check {
        name: "together.wire.on_one_line case[2]",
        what: What::Case(case_62),
    },
    Check {
        name: "together.wire.on_one_line case[3]",
        what: What::Case(case_63),
    },
    Check {
        name: "together.wire.on_one_line case[4]",
        what: What::Case(case_64),
    },
    Check {
        name: "together.wire.as_typed case[0]",
        what: What::Case(case_65),
    },
    Check {
        name: "together.wire.as_typed case[1]",
        what: What::Case(case_66),
    },
    Check {
        name: "together.wire.as_typed case[2]",
        what: What::Case(case_67),
    },
    Check {
        name: "together.wire.as_typed case[3]",
        what: What::Case(case_68),
    },
    Check {
        name: "together.wire.as_typed case[4]",
        what: What::Case(case_69),
    },
    Check {
        name: "together.wire.say case[0]",
        what: What::Case(case_70),
    },
    Check {
        name: "together.wire.say case[1]",
        what: What::Case(case_71),
    },
    Check {
        name: "together.wire.say case[2]",
        what: What::Case(case_72),
    },
    Check {
        name: "together.wire.say case[3]",
        what: What::Case(case_73),
    },
    Check {
        name: "together.wire.number case[0]",
        what: What::Case(case_74),
    },
    Check {
        name: "together.wire.number case[1]",
        what: What::Case(case_75),
    },
    Check {
        name: "together.wire.number case[2]",
        what: What::Case(case_76),
    },
    Check {
        name: "together.wire.number case[3]",
        what: What::Case(case_77),
    },
    Check {
        name: "together.wire.number case[4]",
        what: What::Case(case_78),
    },
    Check {
        name: "together.wire.counted case[0]",
        what: What::Case(case_79),
    },
    Check {
        name: "together.wire.counted case[1]",
        what: What::Case(case_80),
    },
    Check {
        name: "together.wire.heard case[0]",
        what: What::Case(case_81),
    },
    Check {
        name: "together.wire.heard case[1]",
        what: What::Case(case_82),
    },
    Check {
        name: "together.wire.heard case[2]",
        what: What::Case(case_83),
    },
    Check {
        name: "together.wire.heard case[3]",
        what: What::Case(case_84),
    },
    Check {
        name: "together.wire.heard case[4]",
        what: What::Case(case_85),
    },
    Check {
        name: "together.wire.heard case[5]",
        what: What::Case(case_86),
    },
    Check {
        name: "together.wire.heard case[6]",
        what: What::Case(case_87),
    },
    Check {
        name: "together.wire.heard case[7]",
        what: What::Case(case_88),
    },
    Check {
        name: "together.wire.heard case[8]",
        what: What::Case(case_89),
    },
    Check {
        name: "together.wire.heard case[9]",
        what: What::Case(case_90),
    },
    Check {
        name: "together.wire.heard case[10]",
        what: What::Case(case_91),
    },
    Check {
        name: "together.wire.heard case[11]",
        what: What::Case(case_92),
    },
    Check {
        name: "together.wire.heard case[12]",
        what: What::Case(case_93),
    },
    Check {
        name: "together.wire.heard case[13]",
        what: What::Case(case_94),
    },
    Check {
        name: "together.wire.what_is_said_is_heard",
        what: What::Property {
            test: 22,
            mentions: Mentions {
                ints: &[0, 1, 2, 3, 10],
                texts: &[
                    "\n",
                    "\r",
                    " ",
                    " edit ",
                    " redo ",
                    " undo ",
                    ",",
                    "-",
                    ".",
                    "0",
                    "1",
                    "2",
                    "3",
                    "4",
                    "5",
                    "6",
                    "7",
                    "8",
                    "9",
                    "\\",
                    "\\\\",
                    "\\n",
                    "\\r",
                    "edit",
                    "redo",
                    "undo",
                ],
                ..Mentions::NONE
            },
            draw: draw_95,
        },
    },
    Check {
        name: "together.wire.a_change_is_one_line",
        what: What::Property {
            test: 23,
            mentions: Mentions {
                ints: &[0, 1],
                texts: &[
                    "\n",
                    "\r",
                    " ",
                    " edit ",
                    " redo ",
                    " undo ",
                    ",",
                    "-",
                    ".",
                    "\\",
                    "\\\\",
                    "\\n",
                    "\\r",
                ],
                ..Mentions::NONE
            },
            draw: draw_96,
        },
    },
];
