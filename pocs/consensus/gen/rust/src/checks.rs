//! Every check of the program, as `spec-lang test` names and runs it.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use crate::rt::draw::Mentions;
use crate::rt::program::{Body, Check, Given, LawBody, LawDecl, TestDecl, What};
use crate::machine::{Draw, Trace};
use std::collections::BTreeSet;

/// The parameters of `raft.cluster.every_world_was_come_to` besides its trace, drawn after it.
fn law_0(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::raft::cluster::every_world_was_come_to(
            m,
            t,
        )),
    )
}

/// The parameters of `raft.laws.election_safety` besides its trace, drawn after it.
fn law_1(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::raft::laws::election_safety(
            m,
            t,
        )),
    )
}

/// The parameters of `raft.laws.leader_append_only` besides its trace, drawn after it.
fn law_2(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::raft::laws::leader_append_only(
            m,
            t,
        )),
    )
}

/// The parameters of `raft.laws.log_matching` besides its trace, drawn after it.
fn law_3(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::raft::laws::log_matching(
            m,
            t,
        )),
    )
}

/// The parameters of `raft.laws.leader_completeness` besides its trace, drawn after it.
fn law_4(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::raft::laws::leader_completeness(
            m,
            t,
        )),
    )
}

/// The parameters of `raft.laws.state_machine_safety` besides its trace, drawn after it.
fn law_5(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::raft::laws::state_machine_safety(
            m,
            t,
        )),
    )
}

/// `raft.model.up_to_date case[0]`.
fn case_6(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::raft::model::up_to_date(
            &crate::raft::model::Place::new(2, 1)?,
            &crate::raft::model::Place::new(1, 5)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: bool = true;
    rt::row_value(got, want)
}

/// `raft.model.up_to_date case[1]`.
fn case_7(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::raft::model::up_to_date(
            &crate::raft::model::Place::new(1, 5)?,
            &crate::raft::model::Place::new(2, 1)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `raft.model.up_to_date case[2]`.
fn case_8(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::raft::model::up_to_date(
            &crate::raft::model::Place::new(2, 3)?,
            &crate::raft::model::Place::new(2, 3)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: bool = true;
    rt::row_value(got, want)
}

/// `raft.model.up_to_date case[3]`.
fn case_9(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::raft::model::up_to_date(
            &crate::raft::model::Place::new(2, 2)?,
            &crate::raft::model::Place::new(2, 3)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `raft.model.majority case[0]`.
fn case_10(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::raft::model::majority(&BTreeSet::from([1, 2, 3]), &BTreeSet::from([1, 2])),
    )?;
    rt::digest::reply(&got);
    let want: bool = true;
    rt::row_value(got, want)
}

/// `raft.model.majority case[1]`.
fn case_11(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::raft::model::majority(
            &BTreeSet::from([1, 2, 3]),
            &BTreeSet::from([1, 4, 5]),
        ),
    )?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `raft.model.majority case[2]`.
fn case_12(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::raft::model::majority(
            &BTreeSet::from([1, 2, 3, 4]),
            &BTreeSet::from([1, 2]),
        ),
    )?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `raft.model.majority case[3]`.
fn case_13(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::raft::model::majority(&BTreeSet::<Int>::new(), &BTreeSet::from([1])),
    )?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// Arguments of `raft.tests.middle.figure_3_from_the_middle_of_figure_8` drawn from its parameters' types.
fn draw_24(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::list_list_step(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::raft::tests::middle::figure_3_from_the_middle_of_figure_8(
            m,
            a0,
        )),
    )
}

/// Arguments of `raft.tests.middle.figure_3_from_two_leaders_apart` drawn from its parameters' types.
fn draw_25(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::list_list_step(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::raft::tests::middle::figure_3_from_two_leaders_apart(
            m,
            a0,
        )),
    )
}

/// `raft.wire.written case[0]`.
fn case_44(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::raft::wire::written(
            &crate::raft::model::Message::new(
                1,
                2,
                3,
                crate::raft::model::Says::AskVote {
                    last: crate::raft::model::Place::new(2, 7)?,
                },
            )?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("1 2 3 ask 2 7");
    rt::row_value(got, want)
}

/// `raft.wire.written case[1]`.
fn case_45(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::raft::wire::written(
            &crate::raft::model::Message::new(
                2,
                1,
                3,
                crate::raft::model::Says::Vote {
                    yes: true,
                },
            )?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("2 1 3 yes");
    rt::row_value(got, want)
}

/// `raft.wire.written case[2]`.
fn case_46(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::raft::wire::written(
            &crate::raft::model::Message::new(
                2,
                1,
                3,
                crate::raft::model::Says::Vote {
                    yes: false,
                },
            )?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("2 1 3 no");
    rt::row_value(got, want)
}

/// `raft.wire.written case[3]`.
fn case_47(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::raft::wire::written(
            &crate::raft::model::Message::new(
                1,
                3,
                3,
                crate::raft::model::Says::new_append(
                    crate::raft::model::Place::new(0, 0)?,
                    Vec::<crate::raft::model::Entry>::new(),
                    0,
                )?,
            )?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("1 3 3 append 0 0 0");
    rt::row_value(got, want)
}

/// `raft.wire.written case[4]`.
fn case_48(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::raft::wire::written(
            &crate::raft::model::Message::new(
                1,
                3,
                3,
                crate::raft::model::Says::new_append(
                    crate::raft::model::Place::new(2, 7)?,
                    vec![
                        crate::raft::model::Entry::new(
                            2,
                            crate::raft::model::What::new_put(9)?,
                        )?,
                        crate::raft::model::Entry::new(
                            3,
                            crate::raft::model::What::new_cluster(
                                BTreeSet::from([1, 3]),
                            )?,
                        )?,
                    ],
                    6,
                )?,
            )?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("1 3 3 append 2 7 6 2:9 3=1,3");
    rt::row_value(got, want)
}

/// `raft.wire.written case[5]`.
fn case_49(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::raft::wire::written(
            &crate::raft::model::Message::new(
                3,
                1,
                3,
                crate::raft::model::Says::new_appended(Opt::Some(8))?,
            )?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("3 1 3 upto 8");
    rt::row_value(got, want)
}

/// `raft.wire.written case[6]`.
fn case_50(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::raft::wire::written(
            &crate::raft::model::Message::new(
                3,
                1,
                3,
                crate::raft::model::Says::new_appended(Opt::None)?,
            )?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("3 1 3 lacks");
    rt::row_value(got, want)
}

/// `raft.wire.read case[0]`.
fn case_51(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::raft::wire::read("1 2 3 ask 2 7"))?;
    rt::digest::reply(&got);
    let want: crate::raft::model::Message = crate::raft::model::Message::new(
        1,
        2,
        3,
        crate::raft::model::Says::AskVote {
            last: crate::raft::model::Place::new(2, 7)?,
        },
    )?;
    rt::row_value(got, want)
}

/// `raft.wire.read case[1]`.
fn case_52(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::raft::wire::read(""))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAMessage", vec![])
}

/// `raft.wire.read case[2]`.
fn case_53(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::raft::wire::read("1 2 3"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAMessage", vec![])
}

/// `raft.wire.read case[3]`.
fn case_54(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::raft::wire::read("1 2 3 yes please"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAMessage", vec![])
}

/// `raft.wire.read case[4]`.
fn case_55(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::raft::wire::read("1 2 03 yes"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAMessage", vec![])
}

/// `raft.wire.read case[5]`.
fn case_56(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::raft::wire::read("1 6 3 yes"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAMessage", vec![])
}

/// `raft.wire.read case[6]`.
fn case_57(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::raft::wire::read("1 2 x yes"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAMessage", vec![])
}

/// `raft.wire.read case[7]`.
fn case_58(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::raft::wire::read("1 2 3 append 0 0 0 1:10"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAMessage", vec![])
}

/// `raft.wire.read case[8]`.
fn case_59(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::raft::wire::read("1 2 3 append 0 0 0 1=2,2"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAMessage", vec![])
}

/// `raft.wire.read case[9]`.
fn case_60(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::raft::wire::read("1 2 3 append 0 0 0 1"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAMessage", vec![])
}

/// `raft.wire.read case[10]`.
fn case_61(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::raft::wire::read("1 2 99999999999999999999999999999999999999999 yes"),
    )?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAMessage", vec![])
}

/// `raft.wire.number_of case[0]`.
fn case_62(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::raft::wire::number_of("0"))?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `raft.wire.number_of case[1]`.
fn case_63(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::raft::wire::number_of("907"))?;
    rt::digest::reply(&got);
    let want: Int = 907;
    rt::row_value(got, want)
}

/// `raft.wire.number_of case[2]`.
fn case_64(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::raft::wire::number_of("k"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAMessage", vec![])
}

/// `raft.wire.number_of case[3]`.
fn case_65(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::raft::wire::number_of("1:"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAMessage", vec![])
}

/// `raft.wire.number_of case[4]`.
fn case_66(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::raft::wire::number_of("1/"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAMessage", vec![])
}

/// `raft.wire.number_of case[5]`.
fn case_67(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::raft::wire::number_of("100000000000000000000000000000"),
    )?;
    rt::digest::reply(&got);
    let want: Int = 100000000000000000000000000000_i128;
    rt::row_value(got, want)
}

/// `raft.wire.number_of case[6]`.
fn case_68(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::raft::wire::number_of("1000000000000000000000000000000"),
    )?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAMessage", vec![])
}

/// Arguments of `raft.wire.every_message_comes_back` drawn from its parameters' types.
fn draw_69(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::message(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::raft::wire::every_message_comes_back(
            m,
            a0,
        )),
    )
}

/// Arguments of `raft.wire.any_line_is_answered` drawn from its parameters' types.
fn draw_70(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::message(m, draw)?;
    let a1 = crate::draw::range_0_60(m, draw)?;
    let a2 = crate::draw::range_0_3(m, draw)?;
    let a3 = crate::draw::text(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::raft::wire::any_line_is_answered(
            m,
            a0,
            a1,
            a2,
            a3,
        )),
    )
}

/// Every test, by number.
pub static TESTS: &[TestDecl<Machine>] = &[
    TestDecl {
        name: "raft.tests.histories.a_majority_makes_a_leader",
        has_params: false,
        given: &[],
        run: crate::raft::tests::histories::a_majority_makes_a_leader,
    },
    TestDecl {
        name: "raft.tests.histories.an_older_entry_on_a_majority_is_not_committed",
        has_params: false,
        given: &[],
        run: crate::raft::tests::histories::an_older_entry_on_a_majority_is_not_committed,
    },
    TestDecl {
        name: "raft.tests.histories.an_entry_of_its_own_term_commits_the_older_one",
        has_params: false,
        given: &[],
        run: crate::raft::tests::histories::an_entry_of_its_own_term_commits_the_older_one,
    },
    TestDecl {
        name: "raft.tests.histories.a_new_leader_waits_before_it_changes_the_cluster",
        has_params: false,
        given: &[],
        run: crate::raft::tests::histories::a_new_leader_waits_before_it_changes_the_cluster,
    },
    TestDecl {
        name: "raft.tests.lines.a_server_leads_and_agrees",
        has_params: false,
        given: &[],
        run: crate::raft::tests::lines::a_server_leads_and_agrees,
    },
    TestDecl {
        name: "raft.tests.lines.it_changes_the_cluster_once_at_a_time",
        has_params: false,
        given: &[Given::Test(4)],
        run: crate::raft::tests::lines::it_changes_the_cluster_once_at_a_time,
    },
    TestDecl {
        name: "raft.tests.lines.it_tells_the_others_that_it_leads",
        has_params: false,
        given: &[Given::Test(4)],
        run: crate::raft::tests::lines::it_tells_the_others_that_it_leads,
    },
    TestDecl {
        name: "raft.tests.lines.a_server_that_stands_for_election_changes_nothing",
        has_params: false,
        given: &[],
        run: crate::raft::tests::lines::a_server_that_stands_for_election_changes_nothing,
    },
    TestDecl {
        name: "raft.tests.lines.it_comes_back_with_what_it_stored",
        has_params: false,
        given: &[Given::Test(4)],
        run: crate::raft::tests::lines::it_comes_back_with_what_it_stored,
    },
    TestDecl {
        name: "raft.tests.lines.only_a_message_to_it_is_heard",
        has_params: false,
        given: &[Given::Test(4)],
        run: crate::raft::tests::lines::only_a_message_to_it_is_heard,
    },
    TestDecl {
        name: "raft.tests.middle.figure_3_from_the_middle_of_figure_8",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "raft.tests.middle.figure_3_from_two_leaders_apart",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "raft.tests.moves.a_message_arrives_once_or_twice_or_never",
        has_params: false,
        given: &[],
        run: crate::raft::tests::moves::a_message_arrives_once_or_twice_or_never,
    },
    TestDecl {
        name: "raft.tests.moves.whoever_leads_is_found",
        has_params: false,
        given: &[],
        run: crate::raft::tests::moves::whoever_leads_is_found,
    },
    TestDecl {
        name: "raft.tests.moves.of_two_leaders_the_next_is_found",
        has_params: false,
        given: &[],
        run: crate::raft::tests::moves::of_two_leaders_the_next_is_found,
    },
    TestDecl {
        name: "raft.tests.moves.a_server_that_stops_is_the_one_named",
        has_params: false,
        given: &[],
        run: crate::raft::tests::moves::a_server_that_stops_is_the_one_named,
    },
    TestDecl {
        name: "raft.tests.moves.what_is_committed_is_applied",
        has_params: false,
        given: &[],
        run: crate::raft::tests::moves::what_is_committed_is_applied,
    },
    TestDecl {
        name: "raft.tests.moves.what_arrives_is_heard",
        has_params: false,
        given: &[],
        run: crate::raft::tests::moves::what_arrives_is_heard,
    },
    TestDecl {
        name: "raft.tests.moves.nothing_arrives_where_nothing_was_sent",
        has_params: false,
        given: &[],
        run: crate::raft::tests::moves::nothing_arrives_where_nothing_was_sent,
    },
    TestDecl {
        name: "raft.tests.turns.one_vote_in_a_term",
        has_params: false,
        given: &[],
        run: crate::raft::tests::turns::one_vote_in_a_term,
    },
    TestDecl {
        name: "raft.tests.turns.no_vote_for_the_past_nor_for_an_older_log",
        has_params: false,
        given: &[],
        run: crate::raft::tests::turns::no_vote_for_the_past_nor_for_an_older_log,
    },
    TestDecl {
        name: "raft.tests.turns.a_leader_whose_term_is_over_is_refused",
        has_params: false,
        given: &[],
        run: crate::raft::tests::turns::a_leader_whose_term_is_over_is_refused,
    },
    TestDecl {
        name: "raft.tests.turns.a_message_that_shows_less_cuts_nothing_off",
        has_params: false,
        given: &[],
        run: crate::raft::tests::turns::a_message_that_shows_less_cuts_nothing_off,
    },
    TestDecl {
        name: "raft.tests.turns.a_vote_that_comes_late_does_not_count",
        has_params: false,
        given: &[],
        run: crate::raft::tests::turns::a_vote_that_comes_late_does_not_count,
    },
    TestDecl {
        name: "raft.tests.turns.whoever_is_not_in_the_cluster_waits",
        has_params: false,
        given: &[],
        run: crate::raft::tests::turns::whoever_is_not_in_the_cluster_waits,
    },
    TestDecl {
        name: "raft.tests.turns.a_leader_shows_each_server_what_it_lacks",
        has_params: false,
        given: &[],
        run: crate::raft::tests::turns::a_leader_shows_each_server_what_it_lacks,
    },
    TestDecl {
        name: "raft.tests.turns.what_a_majority_holds_is_committed",
        has_params: false,
        given: &[],
        run: crate::raft::tests::turns::what_a_majority_holds_is_committed,
    },
    TestDecl {
        name: "raft.tests.turns.an_answer_that_comes_late_takes_nothing_back",
        has_params: false,
        given: &[],
        run: crate::raft::tests::turns::an_answer_that_comes_late_takes_nothing_back,
    },
    TestDecl {
        name: "raft.tests.turns.one_change_of_the_cluster_at_a_time",
        has_params: false,
        given: &[],
        run: crate::raft::tests::turns::one_change_of_the_cluster_at_a_time,
    },
    TestDecl {
        name: "raft.tests.turns.a_cluster_of_one",
        has_params: false,
        given: &[],
        run: crate::raft::tests::turns::a_cluster_of_one,
    },
    TestDecl {
        name: "raft.wire.every_message_comes_back",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "raft.wire.any_line_is_answered",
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
        name: "raft.cluster.every_world_was_come_to",
        given: &[],
        traced: &[0],
        start: &[0],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 1, 3, 4, 5],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[0, 1, 2, 3, 4, 5, 9, 99],
            consts: crate::seen::law_0,
            ..Mentions::NONE
        },
        draw: law_0,
    },
    LawDecl {
        name: "raft.laws.election_safety",
        given: &[],
        traced: &[0],
        start: &[0],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 1, 3, 4, 5],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[0, 1, 2, 3, 4, 5, 9, 99],
            consts: crate::seen::law_1,
            ..Mentions::NONE
        },
        draw: law_1,
    },
    LawDecl {
        name: "raft.laws.leader_append_only",
        given: &[],
        traced: &[0],
        start: &[0],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 1, 3, 4, 5],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[0, 1, 2, 3, 4, 5, 9, 99],
            consts: crate::seen::law_2,
            ..Mentions::NONE
        },
        draw: law_2,
    },
    LawDecl {
        name: "raft.laws.log_matching",
        given: &[],
        traced: &[0],
        start: &[0],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 1, 3, 4, 5],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[0, 1, 2, 3, 4, 5, 9, 99],
            consts: crate::seen::law_3,
            ..Mentions::NONE
        },
        draw: law_3,
    },
    LawDecl {
        name: "raft.laws.leader_completeness",
        given: &[],
        traced: &[0],
        start: &[0],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 1, 3, 4, 5],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[0, 1, 2, 3, 4, 5, 9, 99],
            consts: crate::seen::law_4,
            ..Mentions::NONE
        },
        draw: law_4,
    },
    LawDecl {
        name: "raft.laws.state_machine_safety",
        given: &[],
        traced: &[0],
        start: &[0],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 1, 3, 4, 5],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[0, 1, 2, 3, 4, 5, 9, 99],
            consts: crate::seen::law_5,
            ..Mentions::NONE
        },
        draw: law_5,
    },
];

/// Every check, in the order `spec-lang test` runs them.
pub static CHECKS: &[Check<Machine>] = &[
    Check {
        name: "raft.cluster.every_world_was_come_to",
        what: What::Law(0),
    },
    Check {
        name: "raft.laws.election_safety",
        what: What::Law(1),
    },
    Check {
        name: "raft.laws.leader_append_only",
        what: What::Law(2),
    },
    Check {
        name: "raft.laws.log_matching",
        what: What::Law(3),
    },
    Check {
        name: "raft.laws.leader_completeness",
        what: What::Law(4),
    },
    Check {
        name: "raft.laws.state_machine_safety",
        what: What::Law(5),
    },
    Check {
        name: "raft.model.up_to_date case[0]",
        what: What::Case(case_6),
    },
    Check {
        name: "raft.model.up_to_date case[1]",
        what: What::Case(case_7),
    },
    Check {
        name: "raft.model.up_to_date case[2]",
        what: What::Case(case_8),
    },
    Check {
        name: "raft.model.up_to_date case[3]",
        what: What::Case(case_9),
    },
    Check {
        name: "raft.model.majority case[0]",
        what: What::Case(case_10),
    },
    Check {
        name: "raft.model.majority case[1]",
        what: What::Case(case_11),
    },
    Check {
        name: "raft.model.majority case[2]",
        what: What::Case(case_12),
    },
    Check {
        name: "raft.model.majority case[3]",
        what: What::Case(case_13),
    },
    Check {
        name: "raft.tests.histories.a_majority_makes_a_leader",
        what: What::Test(0),
    },
    Check {
        name: "raft.tests.histories.an_older_entry_on_a_majority_is_not_committed",
        what: What::Test(1),
    },
    Check {
        name: "raft.tests.histories.an_entry_of_its_own_term_commits_the_older_one",
        what: What::Test(2),
    },
    Check {
        name: "raft.tests.histories.a_new_leader_waits_before_it_changes_the_cluster",
        what: What::Test(3),
    },
    Check {
        name: "raft.tests.lines.a_server_leads_and_agrees",
        what: What::Test(4),
    },
    Check {
        name: "raft.tests.lines.it_changes_the_cluster_once_at_a_time",
        what: What::Test(5),
    },
    Check {
        name: "raft.tests.lines.it_tells_the_others_that_it_leads",
        what: What::Test(6),
    },
    Check {
        name: "raft.tests.lines.a_server_that_stands_for_election_changes_nothing",
        what: What::Test(7),
    },
    Check {
        name: "raft.tests.lines.it_comes_back_with_what_it_stored",
        what: What::Test(8),
    },
    Check {
        name: "raft.tests.lines.only_a_message_to_it_is_heard",
        what: What::Test(9),
    },
    Check {
        name: "raft.tests.middle.figure_3_from_the_middle_of_figure_8",
        what: What::Property {
            test: 10,
            mentions: Mentions {
                ints: &[0, 1, 2, 3, 4, 5, 9, 99],
                ..Mentions::NONE
            },
            draw: draw_24,
        },
    },
    Check {
        name: "raft.tests.middle.figure_3_from_two_leaders_apart",
        what: What::Property {
            test: 11,
            mentions: Mentions {
                ints: &[0, 1, 2, 3, 4, 5, 9, 99],
                ..Mentions::NONE
            },
            draw: draw_25,
        },
    },
    Check {
        name: "raft.tests.moves.a_message_arrives_once_or_twice_or_never",
        what: What::Test(12),
    },
    Check {
        name: "raft.tests.moves.whoever_leads_is_found",
        what: What::Test(13),
    },
    Check {
        name: "raft.tests.moves.of_two_leaders_the_next_is_found",
        what: What::Test(14),
    },
    Check {
        name: "raft.tests.moves.a_server_that_stops_is_the_one_named",
        what: What::Test(15),
    },
    Check {
        name: "raft.tests.moves.what_is_committed_is_applied",
        what: What::Test(16),
    },
    Check {
        name: "raft.tests.moves.what_arrives_is_heard",
        what: What::Test(17),
    },
    Check {
        name: "raft.tests.moves.nothing_arrives_where_nothing_was_sent",
        what: What::Test(18),
    },
    Check {
        name: "raft.tests.turns.one_vote_in_a_term",
        what: What::Test(19),
    },
    Check {
        name: "raft.tests.turns.no_vote_for_the_past_nor_for_an_older_log",
        what: What::Test(20),
    },
    Check {
        name: "raft.tests.turns.a_leader_whose_term_is_over_is_refused",
        what: What::Test(21),
    },
    Check {
        name: "raft.tests.turns.a_message_that_shows_less_cuts_nothing_off",
        what: What::Test(22),
    },
    Check {
        name: "raft.tests.turns.a_vote_that_comes_late_does_not_count",
        what: What::Test(23),
    },
    Check {
        name: "raft.tests.turns.whoever_is_not_in_the_cluster_waits",
        what: What::Test(24),
    },
    Check {
        name: "raft.tests.turns.a_leader_shows_each_server_what_it_lacks",
        what: What::Test(25),
    },
    Check {
        name: "raft.tests.turns.what_a_majority_holds_is_committed",
        what: What::Test(26),
    },
    Check {
        name: "raft.tests.turns.an_answer_that_comes_late_takes_nothing_back",
        what: What::Test(27),
    },
    Check {
        name: "raft.tests.turns.one_change_of_the_cluster_at_a_time",
        what: What::Test(28),
    },
    Check {
        name: "raft.tests.turns.a_cluster_of_one",
        what: What::Test(29),
    },
    Check {
        name: "raft.wire.written case[0]",
        what: What::Case(case_44),
    },
    Check {
        name: "raft.wire.written case[1]",
        what: What::Case(case_45),
    },
    Check {
        name: "raft.wire.written case[2]",
        what: What::Case(case_46),
    },
    Check {
        name: "raft.wire.written case[3]",
        what: What::Case(case_47),
    },
    Check {
        name: "raft.wire.written case[4]",
        what: What::Case(case_48),
    },
    Check {
        name: "raft.wire.written case[5]",
        what: What::Case(case_49),
    },
    Check {
        name: "raft.wire.written case[6]",
        what: What::Case(case_50),
    },
    Check {
        name: "raft.wire.read case[0]",
        what: What::Case(case_51),
    },
    Check {
        name: "raft.wire.read case[1]",
        what: What::Case(case_52),
    },
    Check {
        name: "raft.wire.read case[2]",
        what: What::Case(case_53),
    },
    Check {
        name: "raft.wire.read case[3]",
        what: What::Case(case_54),
    },
    Check {
        name: "raft.wire.read case[4]",
        what: What::Case(case_55),
    },
    Check {
        name: "raft.wire.read case[5]",
        what: What::Case(case_56),
    },
    Check {
        name: "raft.wire.read case[6]",
        what: What::Case(case_57),
    },
    Check {
        name: "raft.wire.read case[7]",
        what: What::Case(case_58),
    },
    Check {
        name: "raft.wire.read case[8]",
        what: What::Case(case_59),
    },
    Check {
        name: "raft.wire.read case[9]",
        what: What::Case(case_60),
    },
    Check {
        name: "raft.wire.read case[10]",
        what: What::Case(case_61),
    },
    Check {
        name: "raft.wire.number_of case[0]",
        what: What::Case(case_62),
    },
    Check {
        name: "raft.wire.number_of case[1]",
        what: What::Case(case_63),
    },
    Check {
        name: "raft.wire.number_of case[2]",
        what: What::Case(case_64),
    },
    Check {
        name: "raft.wire.number_of case[3]",
        what: What::Case(case_65),
    },
    Check {
        name: "raft.wire.number_of case[4]",
        what: What::Case(case_66),
    },
    Check {
        name: "raft.wire.number_of case[5]",
        what: What::Case(case_67),
    },
    Check {
        name: "raft.wire.number_of case[6]",
        what: What::Case(case_68),
    },
    Check {
        name: "raft.wire.every_message_comes_back",
        what: What::Property {
            test: 30,
            mentions: Mentions {
                ints: &[0, 1, 2, 3, 4, 5, 9, 10, 30, 48, 57],
                texts: &[
                    " ",
                    ",",
                    ":",
                    "=",
                    "append",
                    "append ",
                    "ask",
                    "ask ",
                    "lacks",
                    "no",
                    "upto",
                    "upto ",
                    "yes",
                ],
                ..Mentions::NONE
            },
            draw: draw_69,
        },
    },
    Check {
        name: "raft.wire.any_line_is_answered",
        what: What::Property {
            test: 31,
            mentions: Mentions {
                ints: &[0, 1, 2, 3, 4, 5, 9, 10, 30, 48, 57, 60],
                texts: &[
                    " ",
                    ",",
                    ":",
                    "=",
                    "append",
                    "append ",
                    "ask",
                    "ask ",
                    "lacks",
                    "no",
                    "upto",
                    "upto ",
                    "yes",
                ],
                ..Mentions::NONE
            },
            draw: draw_70,
        },
    },
];
