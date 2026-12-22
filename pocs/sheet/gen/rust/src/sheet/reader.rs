//! Module `sheet.reader`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range, Show};

/// Sum `sheet.reader.Word`, `sheet/reader.slg:18`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Word {
    Figure { is: crate::sheet::number::Literal },
    Letters { is: String },
    Quoted { is: String },
    Mark { is: String },
    Wrong { code: crate::sheet::formula::Code },
}

impl Show for Word {
    fn show(&self) -> String {
        match self {
            Word::Figure { is } => rt::show::record("Figure", &[("is", is.show())]),
            Word::Letters { is } => rt::show::record("Letters", &[("is", is.show())]),
            Word::Quoted { is } => rt::show::record("Quoted", &[("is", is.show())]),
            Word::Mark { is } => rt::show::record("Mark", &[("is", is.show())]),
            Word::Wrong { code } => rt::show::record("Wrong", &[("code", code.show())]),
        }
    }
}

impl Word {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_figure(is: crate::sheet::number::Literal) -> R<Self> {
        rt::claim(crate::conform::unsigned(&is)?, "field `is`")?;
        Ok(Word::Figure { is })
    }
}

/// Record `sheet.reader.Read`, `sheet/reader.slg:89`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Read {
    pub expr: crate::sheet::formula::Expr,
    pub next: Int,
}

impl Show for Read {
    fn show(&self) -> String {
        rt::show::record(
            "Read",
            &[("expr", self.expr.show()), ("next", self.next.show())],
        )
    }
}

/// Record `sheet.reader.ReadList`, `sheet/reader.slg:90`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReadList {
    pub exprs: Vec<crate::sheet::formula::Expr>,
    pub next: Int,
}

impl Show for ReadList {
    fn show(&self) -> String {
        rt::show::record(
            "ReadList",
            &[("exprs", self.exprs.show()), ("next", self.next.show())],
        )
    }
}

/// Constant `sheet.reader.long_marks`, `sheet/reader.slg:21`.
pub fn long_marks() -> R<&'static Vec<String>> {
    static KEPT: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || { Ok(vec![String::from("<>"), String::from("<="), String::from(">=")]) },
    )
}

/// Constant `sheet.reader.short_marks`, `sheet/reader.slg:23`.
pub fn short_marks() -> R<&'static Vec<String>> {
    static KEPT: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    String::from("+"),
                    String::from("-"),
                    String::from("*"),
                    String::from("/"),
                    String::from("^"),
                    String::from("&"),
                    String::from("%"),
                    String::from("="),
                    String::from("<"),
                    String::from(">"),
                    String::from("("),
                    String::from(")"),
                    String::from(","),
                    String::from(":"),
                ],
            )
        },
    )
}

/// a character of a number, a name or a reference
///
/// Fn `sheet.reader.in_word`, `sheet/reader.slg:27`.
pub fn in_word(c: &str) -> R<bool> {
    rt::list::all(
        &rt::text::bytes(c),
        |&it: &Int| -> R<bool> { Ok(crate::sheet::formula::in_name(it)? || it == 36) },
    )
}

/// how many of these characters, from the first on, belong together
///
/// Fn `sheet.reader.run`, `sheet/reader.slg:30`.
pub fn run(cs: &[String]) -> R<Int> {
    Ok(
        match rt::handled(
            rt::catch(|| rt::list::position(
                cs,
                |it: &String| -> R<bool> { Ok(!in_word(it)?) },
            )),
        )? {
            Some(Opt::Some(x)) => x,
            _ => rt::int::count(cs.len()),
        },
    )
}

/// where the text that begins with these characters ends: at a quote mark that is not one of two
///
/// Fn `sheet.reader.closing`, `sheet/reader.slg:33`.
pub fn closing(cs: &[String]) -> R<Int> {
    let mut i: Int = 0;
    while i < rt::int::count(cs.len()) {
        rt::budget::turn()?;
        if rt::list::at(cs, i)? != "\"" {
            i += 1;
        } else if rt::list::get(cs, rt::int::add(i, 1)?) == Opt::Some(String::from("\""))
        {
            i = rt::int::add(i, 2)?;
        } else {
            return Ok(i);
        }
    }
    Err(rt::fail("Unreadable", vec![]))
}

/// Fn `sheet.reader.words`, `sheet/reader.slg:48`.
pub fn words(typed: &str) -> R<Vec<Word>> {
    let cs: Vec<String> = rt::list::map(
        &(Range {
            lo: 0,
            hi: rt::text::size(typed),
            inclusive: false,
        })
            .list()?,
        |&i: &Int| -> R<String> { Ok(rt::text::take(&rt::text::drop(typed, i), 1)) },
    )?;
    let mut found: Vec<Word> = Vec::<Word>::new();
    let mut i: Int = 0;
    while i < rt::int::count(cs.len()) {
        rt::budget::turn()?;
        let c: String = rt::list::at(&cs, i)?.to_owned();
        let rest: Vec<String> = rt::list::drop(&cs, i)?;
        if [
            String::from(" "),
            String::from("\n"),
            String::from("\t"),
            String::from("\r"),
        ]
            .contains(&c)
        {
            i += 1;
        } else if c == "\"" {
            let size: Int = closing(&rt::list::drop(&rest, 1)?)?;
            let tmp1 = Word::Quoted {
                is: rt::text::replace(
                    &rt::list::take(&rt::list::drop(&rest, 1)?, size)?.join(""),
                    "\"\"",
                    "\"",
                )?,
            };
            found.push(tmp1);
            i = rt::int::add(rt::int::add(i, size)?, 2)?;
        } else if in_word(&c)? {
            let word: String = rt::list::take(&rest, run(&rest)?)?.join("");
            let is_figure: bool = c == "." || ("0" <= c.as_str() && c.as_str() <= "9");
            let tmp2 = if is_figure {
                Word::new_figure(
                    match rt::handled(crate::sheet::number::unsigned(&word))? {
                        Some(Opt::Some(x)) => x,
                        _ => return Err(rt::fail("Unreadable", vec![])),
                    },
                )?
            } else {
                Word::Letters { is: word.clone() }
            };
            found.push(tmp2);
            i = rt::int::add(i, rt::text::size(&word))?;
        } else if c == "#" {
            let here: String = rt::text::drop(typed, i);
            let code: crate::sheet::formula::Code = match rt::handled(
                rt::catch(|| rt::list::find(
                    crate::sheet::formula::all_codes()?,
                    |it: &crate::sheet::formula::Code| -> R<bool> {
                        Ok(
                            here
                                .starts_with(crate::sheet::formula::code_text(it)?.as_str()),
                        )
                    },
                )),
            )? {
                Some(Opt::Some(x)) => x,
                _ => return Err(rt::fail("Unreadable", vec![])),
            };
            let tmp3 = Word::Wrong { code: code.clone() };
            found.push(tmp3);
            i = rt::int::add(
                i,
                rt::text::size(&crate::sheet::formula::code_text(&code)?),
            )?;
        } else {
            let pair: String = rt::list::take(&rest, 2)?.join("");
            let mark: String = if long_marks()?.contains(&pair) {
                pair.clone()
            } else {
                c.clone()
            };
            if !(long_marks()?.contains(&mark) || short_marks()?.contains(&mark)) {
                return Err(rt::fail("Unreadable", vec![]));
            }
            let tmp4 = Word::Mark { is: mark.clone() };
            found.push(tmp4);
            i = rt::int::add(i, rt::text::size(&mark))?;
        }
    }
    Ok(found.clone())
}

/// Fn `sheet.reader.marked`, `sheet/reader.slg:92`.
pub fn marked(ws: &[Word], at: Int, mark: &str) -> R<bool> {
    Ok(rt::list::get(ws, at) == Opt::Some(Word::Mark { is: mark.to_owned() }))
}

/// Fn `sheet.reader.operator`, `sheet/reader.slg:94`.
pub fn operator(ws: &[Word], at: Int) -> R<Opt<crate::sheet::formula::Op>> {
    let tmp1 = rt::list::get(ws, at);
    Ok(
        if let Opt::Some(tmp2) = &tmp1 && let Word::Mark { is: mark, .. } = tmp2 {
            rt::list::find(
                crate::sheet::formula::all_ops()?,
                |it: &crate::sheet::formula::Op| -> R<bool> {
                    Ok(crate::sheet::formula::sign(it)? == *mark)
                },
            )?
        } else {
            Opt::None
        },
    )
}

/// signs that bind at least as tightly as `least`, grouped from the left
///
/// Fn `sheet.reader.joined`, `sheet/reader.slg:99`.
pub fn joined(ws: &[Word], at: Int, least: Int) -> R<Read> {
    let _nested = rt::budget::nested()?;
    let mut left: Read = hundredths(ws, at)?;
    let mut op: Opt<crate::sheet::formula::Op> = operator(ws, left.next)?;
    while op != Opt::None {
        rt::budget::turn()?;
        let sign: crate::sheet::formula::Op = match op.clone() {
            Opt::Some(x) => x,
            Opt::None => return Err(rt::fail("Unreadable", vec![])),
        };
        let mine: Int = crate::sheet::formula::strength(&sign)?;
        if mine < least {
            return Ok(left.clone());
        }
        let right: Read = joined(
            ws,
            rt::int::add(left.next, 1)?,
            rt::int::add(mine, 1)?,
        )?;
        left = Read {
            expr: crate::sheet::formula::Expr::Two {
                op: sign.clone(),
                left: Box::new(left.expr.clone()),
                right: Box::new(right.expr.clone()),
            },
            next: right.next,
        };
        op = operator(ws, left.next)?;
    }
    Ok(left.clone())
}

/// Fn `sheet.reader.hundredths`, `sheet/reader.slg:114`.
pub fn hundredths(ws: &[Word], at: Int) -> R<Read> {
    let _nested = rt::budget::nested()?;
    let mut found: Read = signed(ws, at)?;
    while marked(ws, found.next, "%")? {
        rt::budget::turn()?;
        found = Read {
            expr: crate::sheet::formula::Expr::Percent {
                of: Box::new(found.expr.clone()),
            },
            next: rt::int::add(found.next, 1)?,
        };
    }
    Ok(found.clone())
}

/// a minus belongs to what follows it before anything else does; a plus says nothing
///
/// Fn `sheet.reader.signed`, `sheet/reader.slg:122`.
pub fn signed(ws: &[Word], at: Int) -> R<Read> {
    let _nested = rt::budget::nested()?;
    if marked(ws, at, "+")? {
        return signed(ws, rt::int::add(at, 1)?);
    }
    if !marked(ws, at, "-")? {
        return leaf(ws, at);
    }
    let found: Read = signed(ws, rt::int::add(at, 1)?)?;
    Ok(Read {
        expr: crate::sheet::formula::Expr::Negated {
            of: Box::new(found.expr.clone()),
        },
        next: found.next,
    })
}

/// Fn `sheet.reader.leaf`, `sheet/reader.slg:130`.
pub fn leaf(ws: &[Word], at: Int) -> R<Read> {
    let _nested = rt::budget::nested()?;
    let tmp1 = rt::list::get(ws, at);
    Ok(
        if let Opt::Some(tmp2) = &tmp1 && let Word::Figure { is: n, .. } = tmp2 {
            Read {
                expr: crate::sheet::formula::Expr::new_amount(n.to_owned())?,
                next: rt::int::add(at, 1)?,
            }
        } else if let Opt::Some(tmp4) = &tmp1 && let Word::Quoted { is: t, .. } = tmp4 {
            Read {
                expr: crate::sheet::formula::Expr::Quote {
                    text: t.to_owned(),
                },
                next: rt::int::add(at, 1)?,
            }
        } else if let Opt::Some(tmp6) = &tmp1 && let Word::Wrong { code, .. } = tmp6 {
            Read {
                expr: crate::sheet::formula::Expr::Fault {
                    code: code.to_owned(),
                },
                next: rt::int::add(at, 1)?,
            }
        } else if let Opt::Some(tmp8) = &tmp1 && let Word::Mark { is: tmp9, .. } = tmp8
            && tmp9 == "("
        {
            {
                let inside: Read = joined(ws, rt::int::add(at, 1)?, 1)?;
                if !marked(ws, inside.next, ")")? {
                    return Err(rt::fail("Unreadable", vec![]));
                }
                Read {
                    expr: inside.expr.clone(),
                    next: rt::int::add(inside.next, 1)?,
                }
            }
        } else if let Opt::Some(tmp10) = &tmp1
            && let Word::Letters { is: word, .. } = tmp10
        {
            if marked(ws, rt::int::add(at, 1)?, "(")? {
                call(ws, at, word)?
            } else {
                if marked(ws, rt::int::add(at, 1)?, ":")? {
                    area(ws, at)?
                } else {
                    Read {
                        expr: lone(word)?,
                        next: rt::int::add(at, 1)?,
                    }
                }
            }
        } else {
            return Err(rt::fail("Unreadable", vec![]))
        },
    )
}

/// Fn `sheet.reader.call`, `sheet/reader.slg:146`.
pub fn call(ws: &[Word], at: Int, word: &str) -> R<Read> {
    let _nested = rt::budget::nested()?;
    let args: ReadList = listed(ws, rt::int::add(at, 2)?)?;
    let tmp1 = crate::sheet::formula::func_named(word)?;
    Ok(
        match &tmp1 {
            Opt::Some(f) => {
                Read {
                    expr: crate::sheet::formula::Expr::Call {
                        func: f.to_owned(),
                        args: args.exprs.clone(),
                    },
                    next: args.next,
                }
            }
            Opt::None => {
                if !crate::sheet::formula::is_stranger(word)? {
                    return Err(rt::fail("Unreadable", vec![]));
                }
                Read {
                    expr: crate::sheet::formula::Expr::new_unknown(
                        word.to_owned(),
                        args.exprs.clone(),
                    )?,
                    next: args.next,
                }
            }
        },
    )
}

/// what stands between the parentheses of a call, up to and with the one that closes it
///
/// Fn `sheet.reader.listed`, `sheet/reader.slg:157`.
pub fn listed(ws: &[Word], at: Int) -> R<ReadList> {
    let _nested = rt::budget::nested()?;
    if marked(ws, at, ")")? {
        return Ok(ReadList {
            exprs: Vec::<crate::sheet::formula::Expr>::new(),
            next: rt::int::add(at, 1)?,
        });
    }
    let mut found: Vec<crate::sheet::formula::Expr> = Vec::<
        crate::sheet::formula::Expr,
    >::new();
    let mut next: Int = at;
    loop {
        rt::budget::turn()?;
        let arg: Read = joined(ws, next, 1)?;
        let tmp1 = arg.expr.clone();
        found.push(tmp1);
        next = rt::int::add(arg.next, 1)?;
        if marked(ws, arg.next, ")")? {
            return Ok(ReadList {
                exprs: found.clone(),
                next,
            });
        }
        if !marked(ws, arg.next, ",")? {
            return Err(rt::fail("Unreadable", vec![]));
        }
    }
}

/// Fn `sheet.reader.area`, `sheet/reader.slg:171`.
pub fn area(ws: &[Word], at: Int) -> R<Read> {
    let tmp1 = (rt::list::get(ws, at), rt::list::get(ws, rt::int::add(at, 2)?));
    Ok(
        if let Opt::Some(tmp3) = &tmp1.0 && let Word::Letters { is: a, .. } = tmp3
            && let Opt::Some(tmp6) = &tmp1.1 && let Word::Letters { is: b, .. } = tmp6
        {
            {
                let from: crate::sheet::formula::Ref = match rt::handled(reference(a))? {
                    Some(Opt::Some(x)) => x,
                    _ => return Err(rt::fail("Unreadable", vec![])),
                };
                let to: crate::sheet::formula::Ref = match rt::handled(reference(b))? {
                    Some(Opt::Some(x)) => x,
                    _ => return Err(rt::fail("Unreadable", vec![])),
                };
                Read {
                    expr: crate::sheet::formula::Expr::new_many(
                        crate::sheet::formula::between(&from, &to)?,
                    )?,
                    next: rt::int::add(at, 3)?,
                }
            }
        } else {
            return Err(rt::fail("Unreadable", vec![]))
        },
    )
}

/// Fn `sheet.reader.lone`, `sheet/reader.slg:180`.
pub fn lone(word: &str) -> R<crate::sheet::formula::Expr> {
    let tmp1 = (reference(word)?, crate::sheet::formula::truth_named(word)?);
    Ok(
        if let Opt::Some(r) = &tmp1.0 {
            crate::sheet::formula::Expr::At {
                cell: r.to_owned(),
            }
        } else if let Opt::Some(on) = &tmp1.1 {
            crate::sheet::formula::Expr::Truth {
                on: *on,
            }
        } else {
            if crate::sheet::formula::is_name(word)? {
                crate::sheet::formula::Expr::new_named(word.to_owned())?
            } else {
                return Err(rt::fail("Unreadable", vec![]))
            }
        },
    )
}

/// a cell's name, with a `$` before the letters, before the digits, before both or before neither
///
/// Fn `sheet.reader.reference`, `sheet/reader.slg:186`.
pub fn reference(word: &str) -> R<Opt<crate::sheet::formula::Ref>> {
    let col_fixed: bool = word.starts_with("$");
    let bare: String = if col_fixed { rt::text::drop(word, 1) } else { word.to_owned() };
    let split: Int = match rt::handled(
        rt::list::position(
            &rt::text::bytes(&bare),
            |&it: &Int| -> R<bool> { Ok(it == 36 || (48..=57).contains(&it)) },
        ),
    )? {
        Some(Opt::Some(x)) => x,
        _ => rt::text::size(&bare),
    };
    let digits: String = rt::text::drop(&bare, split);
    let row_fixed: bool = digits.starts_with("$");
    let tmp1 = (
        crate::sheet::cell::row_named(
            &(if row_fixed { rt::text::drop(&digits, 1) } else { digits.clone() }),
        )?,
        crate::sheet::cell::col_named(&rt::text::take(&bare, split))?,
    );
    Ok(
        if let Opt::Some(row) = &tmp1.0 && let Opt::Some(col) = &tmp1.1 {
            Opt::Some(
                crate::sheet::formula::Ref::new(
                    *row,
                    *col,
                    Some(row_fixed),
                    Some(col_fixed),
                )?,
            )
        } else {
            Opt::None
        },
    )
}

/// the text after the `=`
///
/// Fn `sheet.reader.read`, `sheet/reader.slg:211`.
pub fn read(typed: &str) -> R<crate::sheet::formula::Expr> {
    let ws: Vec<Word> = words(typed)?;
    let found: Read = joined(&ws, 0, 1)?;
    if found.next != rt::int::count(ws.len()) {
        return Err(rt::fail("Unreadable", vec![]));
    }
    Ok(found.expr.clone())
}
