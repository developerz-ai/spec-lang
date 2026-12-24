//! Module `together.story`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R, Show};
use crate::machine::Machine;
use std::collections::BTreeMap;

/// a desk, and everything that was heard at it, to be passed on
///
/// Record `together.story.Person`, `together/story.slg:17`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Person {
    pub desk: crate::together::desk::Desk,
    pub log: Vec<crate::together::model::Change>,
}

impl Show for Person {
    fn show(&self) -> String {
        rt::show::record(
            "Person",
            &[("desk", self.desk.show()), ("log", self.log.show())],
        )
    }
}

impl Person {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        desk: crate::together::desk::Desk,
        log: Option<Vec<crate::together::model::Change>>,
    ) -> R<Self> {
        let log = log.unwrap_or_default();
        Ok(Person { desk, log })
    }
}

/// Fn `together.story.did`, `together/story.slg:20`.
pub fn did(p: &Person, d: &crate::together::desk::Did) -> R<Person> {
    Person::new(
        d.desk.clone(),
        Some(rt::list::concat(&p.log, std::slice::from_ref(&d.change))),
    )
}

/// told all that somebody else has heard, and that is new here
///
/// Fn `together.story.told`, `together/story.slg:22`.
pub fn told(p: &Person, news: &[crate::together::model::Change]) -> R<Person> {
    let mut now: Person = p.to_owned();
    for c in crate::together::desk::lacks(&p.desk, news)? {
        now = Person::new(
            crate::together::desk::hear(&now.desk, &c)?,
            Some(rt::list::concat(&now.log, &[c])),
        )?;
    }
    Ok(now)
}

/// Fn `together.story.step`, `together/story.slg:31`.
pub fn step(
    p: &Person,
    verb: &str,
    rest: &[String],
    people: &BTreeMap<Int, Person>,
) -> R<Person> {
    Ok(
        if verb == "edits" {
            did(
                p,
                &crate::together::desk::edit(
                    &p.desk,
                    crate::together::wire::number(rt::list::at(rest, 0)?)?,
                    crate::together::wire::number(rt::list::at(rest, 1)?)?,
                    &crate::together::wire::as_typed(
                        &rt::list::drop(rest, 2)?.join(" "),
                    )?,
                )?,
            )?
        } else if verb == "hears" {
            rt::list::fold(
                rest,
                p.to_owned(),
                |q: Person, from: &String| -> R<Person> {
                    told(
                        &q,
                        &rt::list::map_at(
                                people,
                                &crate::together::wire::counted(from)?,
                            )?
                            .log,
                    )
                },
            )?
        } else if verb == "undoes" {
            did(p, &crate::together::desk::undo(&p.desk)?)?
        } else if verb == "redoes" {
            did(p, &crate::together::desk::redo(&p.desk)?)?
        } else {
            return Err(rt::fail("NotAStory", vec![]))
        },
    )
}

/// what was read, each time somebody read
///
/// Fn `together.story.play`, `together/story.slg:47`.
pub fn play(story: &str) -> R<Vec<String>> {
    let mut people: BTreeMap<Int, Person> = BTreeMap::<Int, Person>::new();
    rt::claim(crate::conform::map_site_person(&people)?, "`people`")?;
    let mut read: Vec<String> = Vec::<String>::new();
    for line in rt::text::split(story, "\n")? {
        if !line.is_empty() {
            let words: Vec<String> = rt::text::split(&line, " ")?;
            let who: Int = crate::together::wire::counted(rt::list::at(&words, 0)?)?;
            if rt::list::at(&words, 1)? == "reads" {
                read.push(
                    crate::together::wire::on_one_line(
                        &crate::together::shared::text(
                            &rt::list::map_at(&people, &who)?.desk.text,
                        )?,
                    )?,
                );
            } else {
                let p: Person = match people.get(&who).cloned() {
                    Some(x) => x,
                    None => {
                        Person::new(
                            crate::together::desk::Desk::new(who, None, None, None)?,
                            None,
                        )?
                    }
                };
                let tmp1 = step(
                    &p,
                    rt::list::at(&words, 1)?,
                    &rt::list::drop(&words, 2)?,
                    &people,
                )?;
                rt::claim(crate::conform::site(&who)?, "a write to people")?;
                people.insert(who, tmp1);
            }
        }
    }
    Ok(read)
}

/// figure 1: two people add a line under the same one
///
/// Test `together.story.eggs_and_bread`, `together/story.slg:70`.
pub fn eggs_and_bread(_m: &mut Machine) -> R<()> {
    let apart: String = String::from(
        "1 edits 0 0 milk\\n\n2 hears 1\n1 edits 5 0 eggs\\n\n2 edits 5 0 bread\\n\n",
    );
    rt::assert(
        play(&format!("{}1 hears 2\n2 hears 1\n1 reads\n2 reads", apart))?
            == vec![
                String::from("milk\\neggs\\nbread\\n"),
                String::from("milk\\neggs\\nbread\\n"),
            ],
    )?;
    Ok(())
}

/// figure 2: two people put things on top of a list, and a heading above them
///
/// Test `together.story.fruit_and_bakery`, `together/story.slg:77`.
pub fn fruit_and_bakery(_m: &mut Machine) -> R<()> {
    let list: String = String::from("1 edits 0 0 Shopping\\n\n2 hears 1\n");
    let fruit: String = String::from(
        "1 edits 9 0 * bananas\\n\n1 edits 9 0 * apples\\n\n1 edits 9 0 Fruit:\\n\n",
    );
    let bakery: String = String::from(
        "2 edits 9 0 * cake\\n\n2 edits 9 0 * bread\\n\n2 edits 9 0 Bakery:\\n\n",
    );
    let all: String = String::from(
        "Shopping\\nFruit:\\n* apples\\n* bananas\\nBakery:\\n* bread\\n* cake\\n",
    );
    rt::assert(
        play(
            &format!("{}{}{}1 hears 2\n2 hears 1\n1 reads\n2 reads", list, fruit, bakery),
        )? == vec![all.clone(), all.clone()],
    )?;
    Ok(())
}

/// figure 7: X between A and C, Y between A and B; only AXYBC keeps together what can be kept together
///
/// Test `together.story.five_letters_by_three`, `together/story.slg:86`.
pub fn five_letters_by_three(_m: &mut Machine) -> R<()> {
    let three: String = String::from("1 edits 0 0 A\n2 edits 0 0 B\n3 edits 0 0 C\n");
    let two: String = String::from(
        "3 hears 1\n3 edits 1 0 X\n3 reads\n2 hears 1\n2 edits 1 0 Y\n2 reads\n",
    );
    rt::assert(
        play(&format!("{}{}1 hears 2 3\n2 hears 3\n1 reads\n2 reads", three, two))?
            == vec![
                String::from("AXC"),
                String::from("AYB"),
                String::from("AXYBC"),
                String::from("AXYBC"),
            ],
    )?;
    Ok(())
}

/// appendix A.1.8: RGA makes axb of it
///
/// Test `together.story.one_types_backward`, `together/story.slg:94`.
pub fn one_types_backward(_m: &mut Machine) -> R<()> {
    rt::assert(
        play(
            "1 edits 0 0 b\n1 edits 0 0 a\n2 edits 0 0 x\n1 hears 2\n2 hears 1\n1 reads\n2 reads",
        )? == vec![String::from("abx"), String::from("abx")],
    )?;
    Ok(())
}

/// appendix A.1.9: Yjs 13.6.8 makes axb of it
///
/// Test `together.story.two_type_backward`, `together/story.slg:100`.
pub fn two_type_backward(_m: &mut Machine) -> R<()> {
    let apart: String = String::from(
        "3 edits 0 0 b\n1 hears 3\n1 edits 0 0 a\n2 edits 0 0 x\n",
    );
    rt::assert(
        play(&format!("{}1 hears 2\n2 hears 1\n1 reads\n2 reads", apart))?
            == vec![String::from("xab"), String::from("xab")],
    )?;
    Ok(())
}

/// figure 10: the algorithm of Kleppmann, Gomes, Mulligan and Beresford (PaPoC 2019) has no order for it
///
/// Test `together.story.five_letters_without_an_order`, `together/story.slg:106`.
pub fn five_letters_without_an_order(_m: &mut Machine) -> R<()> {
    let e: String = String::from("1 edits 0 0 a\n2 hears 1\n1 edits 1 0 e\n3 hears 1\n");
    let bcd: String = String::from(
        "2 edits 1 0 c\n1 edits 1 0 d\n2 hears 3\n2 edits 1 0 b\n",
    );
    let read: Vec<String> = play(
        &format!("{}{}1 hears 2\n2 hears 1\n1 reads\n2 reads", e, bcd),
    )?;
    rt::assert(*rt::list::at(&read, 0)? == *rt::list::at(&read, 1)?)?;
    Ok(())
}

/// one's own step back and forward again, told with an empty line between
///
/// Test `together.story.back_and_forward_again`, `together/story.slg:114`.
pub fn back_and_forward_again(_m: &mut Machine) -> R<()> {
    rt::assert(
        play("1 edits 0 0 a\n1 undoes\n1 reads\n\n1 redoes\n1 reads")?
            == vec![String::from(""), String::from("a")],
    )?;
    Ok(())
}

/// Test `together.story.nonsense_is_no_story`, `together/story.slg:119`.
pub fn nonsense_is_no_story(_m: &mut Machine, tale: String) -> R<Vec<String>> {
    rt::digest::value("tale", &tale);
    Ok(rt::handled(play(&tale))?.unwrap_or_default())
}
