//! The interface hash: what a caller is checked against, and no more
//! (`docs/idea/30-type-rules.md` section 9, Pub).

use crate::index::Identities;
use crate::lexed::Lexed;
use crate::pieces::Context;
use spec_lang_check::effects::Effects;
use spec_lang_ir::*;
use std::collections::BTreeSet;

/// The notes of an interface that are taken as written. `@uses` is there as
/// the set of its effects, and what a rule refuses as the set of its errors.
const NOTES: [&str; 7] = ["pre", "post", "fails", "access", "pii", "secret", "tenant"];

/// The parts of the interface of `d`; `None` when it shows all it says, as a `type`, a `const` or a `law` does.
pub(crate) fn interface<'p>(
    p: &'p Program,
    ids: &Identities<'p>,
    cx: &Context<'p>,
    lexed: &Lexed<'p>,
    d: DeclRef,
    inferred: Option<&Effects>,
) -> Option<Vec<Vec<u8>>> {
    let (uses, guards): (&[String], &[Guard]) = match d {
        DeclRef::Fn(f) => (&p.func(f).uses, &[]),
        DeclRef::Rule(r) => (&p.rule(r).uses, &p.rule(r).guards),
        // Whoever names a state sees its type; what it starts with is its body.
        DeclRef::State(_) => (&[], &[]),
        DeclRef::Type(_)
        | DeclRef::Const(_)
        | DeclRef::Test(_)
        | DeclRef::Law(_)
        | DeclRef::App(_)
        | DeclRef::Event(_)
        | DeclRef::Flow(_)
        | DeclRef::Handler(_)
        | DeclRef::Pretend(_)
        | DeclRef::Note(_)
        | DeclRef::Kind(_)
        | DeclRef::Device(_) => return None,
    };
    let mut out = ids.encode(&lexed.signature(cx, &NOTES), d);
    let effects = if uses.is_empty() {
        inferred.map(|e| labels(ids, e)).unwrap_or_default()
    } else {
        uses.iter().map(|label| written(p, ids, p.info(d).module, label)).collect()
    };
    let fails: BTreeSet<&str> = guards.iter().map(|g| g.error.error.name.as_str()).collect();
    out.push(b"uses".to_vec());
    out.extend(effects.into_iter().map(String::into_bytes));
    out.push(b"fails".to_vec());
    out.extend(fails.into_iter().map(|e| e.as_bytes().to_vec()));
    Some(out)
}

/// The labels of a body's effects, each state and event by its identity. A write covers a read.
fn labels(ids: &Identities<'_>, e: &Effects) -> BTreeSet<String> {
    let of = |s: &StateId, verb: &str| format!("{}.{verb}", ids.id(DeclRef::State(*s)));
    let writes = e.writes.iter().map(|s| of(s, "write"));
    let reads = e.reads.difference(&e.writes).map(|s| of(s, "read"));
    let emits = e.emits.iter().map(|e| format!("{}.emit", ids.id(DeclRef::Event(*e))));
    writes.chain(reads).chain(emits).chain(e.world.iter().cloned()).collect()
}

/// A label of `@uses` in module `m`, its state or event by its identity when it names one.
fn written(p: &Program, ids: &Identities<'_>, m: ModuleId, label: &str) -> String {
    let found = label.rsplit_once('.').and_then(|(_, verb)| {
        let states = (0..p.states.len()).filter_map(|i| u32::try_from(i).ok()).map(StateId);
        let effect = |s: StateId| match verb {
            "write" => Effects { writes: [s].into(), ..Effects::default() },
            _ => Effects { reads: [s].into(), ..Effects::default() },
        };
        let events = (0..p.events.len()).filter_map(|i| u32::try_from(i).ok()).map(EventId);
        let emits = events.map(|e| Effects { emits: [e].into(), ..Effects::default() });
        let mut named = states.map(effect).chain(emits).filter(|e| e.labels(p, m).contains(label));
        named.next().and_then(|e| labels(ids, &e).pop_first())
    });
    found.unwrap_or_else(|| label.to_string())
}
