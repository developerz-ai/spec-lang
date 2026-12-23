//! What an editor offers behind a dot.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod support;

use spec_lang_ir::{DeclRef, Program};
use spec_lang_types::{Member, Type, infer, members_of};
use support::{expressions, program};

const PROGRAM: &str = "
type Seat = Free | Held(by: Text, at: Int) | Sold(by: Text);
type Item(name: Text, seat: Seat);
state items: List[Item] = [];
rule add(name: Text) -> Int = { items.push(Item(name, seat: Free)); return items.size; }
fn of(i: Item, s: Seat, m: Map[Int, Text], ms: List[Map[Int, Text]]) -> Int = {
  i; s; m; ms; none;
  return 1;
}
law l(t: Trace[add]) = t.steps.all(x => x.event.is(add(_)) and x.before == x.after);
";

/// What is offered on the first expression written `text`.
fn offered(p: &Program, text: &str) -> Vec<String> {
    let typed = infer(p).0;
    let e = expressions(p).into_iter().find(|e| p.snippet(e.span) == text).unwrap();
    let t: &Type = typed.ty(e).unwrap();
    members_of(p, t).into_iter().map(|o| format!("{}{}", o.name, o.form)).collect()
}

#[test]
fn a_type_offers_what_it_has() {
    let p = program(PROGRAM);
    assert_eq!(offered(&p, "i"), ["name: Text", "seat: Seat"]);
    assert_eq!(offered(&p, "s"), ["at: Int", "by: Text"]);
    // The state by its name, and what it has: the module has no other.
    let world = offered(&p, "x.before");
    assert!(world.contains(&"items: List[Item]".to_string()), "{world:?}");
    assert!(world.contains(&"get(i: Int) -> Option[Item]".to_string()), "{world:?}");
    assert_eq!(offered(&p, "x.event"), ["name: Text"]);
    let map = offered(&p, "m");
    assert!(map.contains(&"get(k: Int) -> Option[Text]".to_string()), "{map:?}");
    assert!(map.contains(&"keys: List[Int]".to_string()), "{map:?}");
    let list = offered(&p, "ms");
    assert!(list.contains(&"filter(p: Map[Int, Text] -> Bool) -> List[Map[Int, Text]]".to_string()), "{list:?}");
    assert!(list.contains(&"map(f: Map[Int, Text] -> U) -> List[U]".to_string()), "{list:?}");
}

#[test]
fn every_member_read_is_one_offered() {
    for dir in support::projects() {
        let p = spec_lang_ir::load_project(&dir).unwrap_or_else(|e| panic!("{}", e.render()));
        let typed = infer(&p).0;
        for e in expressions(&p) {
            let (recv, name) = match &e.kind {
                spec_lang_ir::ExprKind::Prop { recv, name } => (recv, name.as_str()),
                spec_lang_ir::ExprKind::Method { recv, name, .. } => (recv, name.as_str()),
                _ => continue,
            };
            let t = typed.ty(recv).unwrap();
            let read = typed.member(e);
            let offer = members_of(&p, t).into_iter().find(|o| o.name == *name);
            let offer = offer.unwrap_or_else(|| panic!("{}: `{name}` of {}", p.location(e.span), t.text(&p)));
            // A state of a world is found by its name; which it is depends on who asks.
            if !matches!(read, Some(Member::WorldState(_))) {
                assert_eq!(Some(&offer.member), read, "{}", p.location(e.span));
            }
        }
    }
    let p = program("test t = { assert true; }");
    assert!(p.own().any(|d| matches!(d, DeclRef::Test(_))));
}
