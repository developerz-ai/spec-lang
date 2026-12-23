//! Module `sheet.content`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};

/// Sum `sheet.content.Content`, `sheet/content.slg:17`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Content {
    Figure { is: crate::sheet::number::Literal },
    Words { is: String },
    Answer { is: bool },
    Formula { is: crate::sheet::formula::Expr },
    Unread { typed: String },
}

impl Show for Content {
    fn show(&self) -> String {
        match self {
            Content::Figure { is } => rt::show::record("Figure", &[("is", is.show())]),
            Content::Words { is } => rt::show::record("Words", &[("is", is.show())]),
            Content::Answer { is } => rt::show::record("Answer", &[("is", is.show())]),
            Content::Formula { is } => rt::show::record("Formula", &[("is", is.show())]),
            Content::Unread { typed } => {
                rt::show::record("Unread", &[("typed", typed.show())])
            }
        }
    }
}

/// a longer text is no formula: somebody writes one by hand, and reading takes time
///
/// Constant `sheet.content.longest`, `sheet/content.slg:14`.
pub const LONGEST: Int = 1000;

/// Fn `sheet.content.formula`, `sheet/content.slg:24`.
pub fn formula(typed: &str) -> R<Content> {
    Ok(
        match rt::handled(
            rt::catch(|| Ok(
                if rt::text::size(typed) > LONGEST {
                    Content::Unread {
                        typed: typed.to_owned(),
                    }
                } else {
                    Content::Formula {
                        is: crate::sheet::reader::read(&rt::text::drop(typed, 1))?,
                    }
                },
            )),
        )? {
            Some(x) => x,
            None => {
                Content::Unread {
                    typed: typed.to_owned(),
                }
            }
        },
    )
}

/// nothing typed is nothing there; an apostrophe in front says that the rest is a text, whatever it looks like
///
/// Fn `sheet.content.read`, `sheet/content.slg:27`.
pub fn read(typed: &str) -> R<Opt<Content>> {
    if typed.is_empty() {
        return Ok(Opt::None);
    }
    if typed.starts_with("'") {
        return Ok(
            Opt::Some(Content::Words {
                is: rt::text::drop(typed, 1),
            }),
        );
    }
    if typed.starts_with("=") {
        return Ok(Opt::Some(formula(typed)?));
    }
    let tmp1 = (
        crate::sheet::number::read(typed)?,
        crate::sheet::formula::truth_named(typed)?,
    );
    Ok(
        if let Opt::Some(n) = &tmp1.0 {
            Opt::Some(Content::Figure {
                is: n.to_owned(),
            })
        } else if let Opt::Some(on) = &tmp1.1 {
            Opt::Some(Content::Answer { is: *on })
        } else {
            Opt::Some(Content::Words {
                is: typed.to_owned(),
            })
        },
    )
}

/// what the formula bar shows: typed again, it is the same content, so a text that reads as something else gets its apostrophe
///
/// Fn `sheet.content.text`, `sheet/content.slg:52`.
pub fn text(c: &Content) -> R<String> {
    Ok(
        match c {
            Content::Figure { is: n, .. } => crate::sheet::number::spelled(n)?,
            Content::Words { is: t, .. } => {
                if read(t)? == Opt::Some(c.to_owned()) {
                    t.to_owned()
                } else {
                    format!("'{}", t)
                }
            }
            Content::Answer { is: on, .. } => crate::sheet::value::flag_text(*on)?,
            Content::Formula { is: e, .. } => {
                format!("={}", crate::sheet::writer::text(e)?)
            }
            Content::Unread { typed: t, .. } => t.to_owned(),
        },
    )
}

/// what a content that reads nothing is worth by itself
///
/// Fn `sheet.content.alone`, `sheet/content.slg:69`.
pub fn alone(c: &Content) -> R<crate::sheet::value::Value> {
    Ok(
        match c {
            Content::Figure { is: n, .. } => {
                crate::sheet::value::Value::Num {
                    is: crate::sheet::number::worth(n)?,
                }
            }
            Content::Words { is: t, .. } => {
                crate::sheet::value::Value::Str {
                    is: t.to_owned(),
                }
            }
            Content::Answer { is: on, .. } => {
                crate::sheet::value::Value::Flag {
                    is: *on,
                }
            }
            Content::Formula { .. } => {
                crate::sheet::value::Value::Bad {
                    is: crate::sheet::value::Trouble::Unreadable,
                }
            }
            Content::Unread { .. } => {
                crate::sheet::value::Value::Bad {
                    is: crate::sheet::value::Trouble::Unreadable,
                }
            }
        },
    )
}
