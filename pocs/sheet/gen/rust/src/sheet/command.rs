//! Module `sheet.command`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Opt, R, Show};
use crate::machine::Machine;

/// a word that is none of these: =<formula>, put <cell> <content>, insert <line>, delete <line>, undo, redo
///
/// Record `sheet.command.NotAnEdit`, `sheet/command.slg:10`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NotAnEdit {
    pub word: String,
}

impl Show for NotAnEdit {
    fn show(&self) -> String {
        rt::show::record("NotAnEdit", &[("word", self.word.show())])
    }
}

/// Sum `sheet.command.Command`, `sheet/command.slg:21`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Command {
    Ask { formula: String },
    Put { at: crate::sheet::cell::Cell, typed: String },
    Insert { line: crate::sheet::cell::Line },
    Delete { line: crate::sheet::cell::Line },
    Undo,
    Redo,
}

impl Show for Command {
    fn show(&self) -> String {
        match self {
            Command::Ask { formula } => {
                rt::show::record("Ask", &[("formula", formula.show())])
            }
            Command::Put { at, typed } => {
                rt::show::record("Put", &[("at", at.show()), ("typed", typed.show())])
            }
            Command::Insert { line } => {
                rt::show::record("Insert", &[("line", line.show())])
            }
            Command::Delete { line } => {
                rt::show::record("Delete", &[("line", line.show())])
            }
            Command::Undo => "Undo".to_string(),
            Command::Redo => "Redo".to_string(),
        }
    }
}

/// the last word, when what was typed is asked for and not what it is worth
///
/// Constant `sheet.command.typed_word`, `sheet/command.slg:58`.
pub const TYPED_WORD: &str = "typed";

/// a number is a row, letters are a column
///
/// Fn `sheet.command.line_named`, `sheet/command.slg:13`.
pub fn line_named(word: &str) -> R<Opt<crate::sheet::cell::Line>> {
    let tmp1 = (
        crate::sheet::cell::row_named(word)?,
        crate::sheet::cell::col_named(word)?,
    );
    Ok(
        if let Opt::Some(n) = &tmp1.0 {
            Opt::Some(crate::sheet::cell::Line::new_row(*n)?)
        } else if let Opt::Some(n) = &tmp1.1 {
            Opt::Some(crate::sheet::cell::Line::new_col(*n)?)
        } else {
            Opt::None
        },
    )
}

/// one word of the command line; all that comes after the cell of a `put` is typed into it, spaces too
///
/// Fn `sheet.command.command`, `sheet/command.slg:29`.
pub fn command(word: &str) -> R<Command> {
    if word.starts_with("=") {
        return Ok(Command::Ask {
            formula: word.to_owned(),
        });
    }
    let parts: Vec<String> = rt::text::split(word, " ")?;
    let place: String = match rt::list::get(&parts, 1) {
        Opt::Some(x) => x,
        Opt::None => String::from(""),
    };
    let tmp1 = (rt::list::first(&parts)?.to_owned(), rt::int::count(parts.len()));
    Ok(
        if tmp1.0 == "put" {
            Command::Put {
                at: match crate::sheet::cell::named(&place)? {
                    Opt::Some(x) => x,
                    Opt::None => {
                        return Err(rt::fail("NotAnEdit", vec![word.to_owned().show()]));
                    }
                },
                typed: rt::list::drop(&parts, 2)?.join(" "),
            }
        } else if tmp1.0 == "insert" && tmp1.1 == 2 {
            Command::Insert {
                line: match line_named(&place)? {
                    Opt::Some(x) => x,
                    Opt::None => {
                        return Err(rt::fail("NotAnEdit", vec![word.to_owned().show()]));
                    }
                },
            }
        } else if tmp1.0 == "delete" && tmp1.1 == 2 {
            Command::Delete {
                line: match line_named(&place)? {
                    Opt::Some(x) => x,
                    Opt::None => {
                        return Err(rt::fail("NotAnEdit", vec![word.to_owned().show()]));
                    }
                },
            }
        } else if tmp1.0 == "undo" && tmp1.1 == 1 {
            Command::Undo
        } else if tmp1.0 == "redo" && tmp1.1 == 1 {
            Command::Redo
        } else {
            return Err(rt::fail("NotAnEdit", vec![word.to_owned().show()]))
        },
    )
}

/// a CSV file in, a word for each edit, a CSV file out: what the cells show, or with `typed` as the last word what was typed into them. A formula as a word asks what it is worth then and there, and when one is asked only the answers come out, a line each
///
/// Rule `sheet.command.run`, `sheet/command.slg:61`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn run(m: &mut Machine, input: &str, words: &[String]) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            crate::sheet::book::open(m, &crate::sheet::csv::read(input)?)?;
            let as_typed: bool = rt::int::count(words.len()) > 0
                && rt::list::last(words)? == TYPED_WORD;
            let mut answers: Vec<String> = Vec::<String>::new();
            for word in if as_typed {
                rt::list::take(words, rt::int::count(words.len()) - 1)?
            } else {
                words.to_owned()
            } {
                let tmp1 = command(&word)?;
                match &tmp1 {
                    Command::Ask { formula, .. } => {
                        answers
                            .push(
                                format!("{}\n", crate::sheet::book::asked(m, formula)?),
                            );
                    }
                    Command::Put { at, typed, .. } => {
                        crate::sheet::book::put(m, at, typed)?;
                    }
                    Command::Insert { line, .. } => {
                        crate::sheet::book::insert(m, line)?;
                    }
                    Command::Delete { line, .. } => {
                        crate::sheet::book::delete(m, line)?;
                    }
                    Command::Undo => {
                        crate::sheet::book::undo(m)?;
                    }
                    Command::Redo => {
                        crate::sheet::book::redo(m)?;
                    }
                };
            }
            let tmp7 = if rt::int::count(answers.len()) > 0 {
                answers.join("")
            } else {
                crate::sheet::csv::write(&crate::sheet::book::table(m, as_typed)?)?
            };
            crate::machine::out_write(m, tmp7)?;
            Ok(())
        },
    )
}

/// Test `sheet.command.edits_come_after_the_file`, `sheet/command.slg:85`.
pub fn edits_come_after_the_file(m: &mut Machine) -> R<()> {
    run(m, "1,2\n=A1+B1\n", &Vec::<String>::new())?;
    rt::assert(crate::machine::out_text(m)? == "1,2\r\n3,\r\n")?;
    Ok(())
}

/// a file is saved as it was typed, or its formulas would be gone, with its last line, whether or not a line break ends it; and one that is empty stays so
///
/// Test `sheet.command.a_file_comes_out_as_it_was_typed`, `sheet/command.slg:90`.
pub fn a_file_comes_out_as_it_was_typed(m: &mut Machine) -> R<()> {
    run(m, "1,=A1", &[String::from("typed")])?;
    rt::assert(crate::machine::out_text(m)? == "1,=A1\r\n")?;
    run(m, "", &Vec::<String>::new())?;
    rt::assert(crate::machine::out_text(m)? == "1,=A1\r\n")?;
    Ok(())
}

/// Test `sheet.command.every_edit_has_its_words`, `sheet/command.slg:98`.
pub fn every_edit_has_its_words(m: &mut Machine) -> R<()> {
    run(
        m,
        "1,2\n=A1+B1\n",
        &[
            String::from("put A1 =B1 * 2"),
            String::from("insert 1"),
            String::from("insert A"),
            String::from("delete B"),
            String::from("undo"),
            String::from("redo"),
            String::from("undo"),
            String::from("typed"),
        ],
    )?;
    rt::assert(crate::machine::out_text(m)? == ",,\r\n,=C2*2,2\r\n,=B2+C2,\r\n")?;
    Ok(())
}

/// Test `sheet.command.a_formula_is_answered_where_it_stands`, `sheet/command.slg:108`.
pub fn a_formula_is_answered_where_it_stands(m: &mut Machine) -> R<()> {
    run(
        m,
        "1,2\n",
        &[
            String::from("=SUM(1:1)"),
            String::from("=A1+B1"),
            String::from("put A1 5"),
            String::from("=A1+B1"),
            String::from("=C9"),
        ],
    )?;
    rt::assert(crate::machine::out_text(m)? == "#ERROR!\n3\n7\n0\n")?;
    run(m, "1,2\n", &[String::from("=A1-B1")])?;
    rt::assert(crate::machine::out_text(m)? == "#ERROR!\n3\n7\n0\n-1\n")?;
    Ok(())
}

/// Test `sheet.command.what_is_no_edit_is_refused`, `sheet/command.slg:115`.
pub fn what_is_no_edit_is_refused(m: &mut Machine) -> R<()> {
    let tmp1 = rt::settle(run(m, "1\n", &[String::from("sort")]))?;
    rt::expect_fail(tmp1, "NotAnEdit", vec![String::from("sort").show()])?;
    let tmp2 = rt::settle(run(m, "1\n", &[String::from("undo"), String::from("undo")]))?;
    rt::expect_fail(tmp2, "NothingToUndo", vec![])?;
    let tmp3 = rt::settle(
        run(
            m,
            "1\n",
            &[String::from("undo"), String::from("redo"), String::from("redo")],
        ),
    )?;
    rt::expect_fail(tmp3, "NothingToRedo", vec![])?;
    let tmp4 = rt::settle(run(m, "1\"\n", &Vec::<String>::new()))?;
    rt::expect_fail(tmp4, "BadCsv", vec![1_i128.show()])?;
    rt::assert(
        crate::machine::out_text(m)?.is_empty()
            && rt::int::count(m.world.cells.len()) == 0,
    )?;
    Ok(())
}
