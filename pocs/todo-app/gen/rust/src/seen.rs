//! Every value a world, a call or a constant holds, by the type it stands at: what a draw takes again.

use crate::rt::{Int, Opt};
use crate::rt::draw::Seen;
use crate::machine::{Event, World};
use std::collections::{BTreeMap, BTreeSet};

/// The values of each type of which one may be drawn again.
#[derive(Clone, Debug, Default)]
pub struct Typed {
    /// `TaskNo`
    pub task_no: Vec<Int>,
    /// `Title`
    pub title: Vec<String>,
    /// `Int where self >= 1`
    pub int_where2: Vec<Int>,
    /// `Task`
    pub task: Vec<crate::todo::model::Task>,
    /// `Text where is_title(self)`
    pub text_where0: Vec<String>,
    /// `Tag`
    pub tag: Vec<String>,
    /// `Int`
    pub int: Vec<Int>,
    /// `Text`
    pub text: Vec<String>,
    /// `Text where is_tag(self)`
    pub text_where1: Vec<String>,
}

/// Every value a world holds.
pub fn world(world: &World, seen: &mut Seen<Typed>) {
    see_map_task_no_task(&world.tasks, seen);
    see_task_no(&world.next_no, seen);
}

/// Every value the arguments of a call hold.
pub fn event(event: &Event, seen: &mut Seen<Typed>) {
    match event {
        Event::Add { title: x0, tags: x2, .. } => {
            see_title(x0, seen);
            see_set_tag(x2, seen);
        }
        Event::List { tag: x1, .. } => {
            see_option_tag(x1, seen);
        }
        Event::Done { no: x0 } => {
            see_task_no(x0, seen);
        }
        Event::Reopen { no: x0 } => {
            see_task_no(x0, seen);
        }
        Event::Rename { no: x0, title: x1 } => {
            see_task_no(x0, seen);
            see_title(x1, seen);
        }
        Event::Remove { no: x0 } => {
            see_task_no(x0, seen);
        }
        _ => {}
    }
}

/// A value of `Map[TaskNo, Task]`, and what it holds.
fn see_map_task_no_task(
    v: &BTreeMap<Int, crate::todo::model::Task>,
    seen: &mut Seen<Typed>,
) {
    for (k, x) in v {
        see_task_no(k, seen);
        see_task(x, seen);
    }
}

/// A value of `TaskNo`, and what it holds.
fn see_task_no(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.task_no.push(*v);
    see_int_where2(v, seen);
}

/// A value of `Title`, and what it holds.
fn see_title(v: &str, seen: &mut Seen<Typed>) {
    seen.of.title.push(v.to_owned());
    see_text_where0(v, seen);
}

/// A value of `Set[Tag]`, and what it holds.
fn see_set_tag(v: &BTreeSet<String>, seen: &mut Seen<Typed>) {
    for x in v {
        see_tag(x, seen);
    }
}

/// A value of `Option[Tag]`, and what it holds.
fn see_option_tag(v: &Opt<String>, seen: &mut Seen<Typed>) {
    if let Opt::Some(x) = v {
        see_tag(x, seen);
    }
}

/// A value of `Task`, and what it holds.
fn see_task(v: &crate::todo::model::Task, seen: &mut Seen<Typed>) {
    seen.of.task.push(v.to_owned());
    see_task_no(&v.no, seen);
    see_title(&v.title, seen);
    see_set_tag(&v.tags, seen);
}

/// A value of `Int where self >= 1`, and what it holds.
fn see_int_where2(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.int_where2.push(*v);
    see_int(v, seen);
}

/// A value of `Text where is_title(self)`, and what it holds.
fn see_text_where0(v: &str, seen: &mut Seen<Typed>) {
    seen.of.text_where0.push(v.to_owned());
    see_text(v, seen);
}

/// A value of `Tag`, and what it holds.
fn see_tag(v: &str, seen: &mut Seen<Typed>) {
    seen.of.tag.push(v.to_owned());
    see_text_where1(v, seen);
}

/// A value of `Int`, and what it holds.
fn see_int(v: &Int, seen: &mut Seen<Typed>) {
    seen.of.int.push(*v);
    seen.ints.push(*v);
}

/// A value of `Text`, and what it holds.
fn see_text(v: &str, seen: &mut Seen<Typed>) {
    seen.of.text.push(v.to_owned());
    seen.texts.push(v.to_owned());
}

/// A value of `Text where is_tag(self)`, and what it holds.
fn see_text_where1(v: &str, seen: &mut Seen<Typed>) {
    seen.of.text_where1.push(v.to_owned());
    see_text(v, seen);
}
