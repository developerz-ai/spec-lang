//! The interface hash: what a caller is checked against, and no more
//! (`docs/idea/30-type-rules.md` section 9, Pub).

use crate::hash::Parts;
use crate::index::Identities;
use crate::lexed::Lexed;
use crate::pieces::Context;
use spec_lang_check::effects::Effects;
use spec_lang_ir::*;
use std::collections::BTreeSet;

/// The notes of an interface that are taken as written. `@uses` is there as
/// the set of its effects, and what a rule refuses as the set of its errors; one that names entries is there as written
/// too, with their keys.
const NOTES: [&str; 7] = ["pre", "post", "fails", "access", "pii", "secret", "tenant"];

/// The parts of the interface of `d`; `None` when it shows all it says, as a `type`, a `const` or a `law` does.
pub(crate) fn interface<'p>(
    p: &'p Program,
    ids: &Identities<'p>,
    cx: &Context<'p>,
    lexed: &Lexed<'p>,
    d: DeclRef,
    inferred: Option<&Effects>,
) -> Option<Parts> {
    let (uses, rule): (Vec<String>, Option<&RuleDecl>) = match d {
        DeclRef::Fn(f) => (p.func(f).uses.clone(), None),
        DeclRef::Rule(r) => (p.rule(r).labels(), Some(p.rule(r))),
        // Whoever names a state sees its type; what it starts with is its body.
        DeclRef::State(_) => (Vec::new(), None),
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
    let names_entries = rule.is_some_and(|r| !r.entries.is_empty());
    let notes: Vec<&str> = NOTES.into_iter().chain(names_entries.then_some("uses")).collect();
    let mut out = ids.encode(&lexed.signature(cx, &notes), d);
    let effects = if uses.is_empty() {
        inferred.map(|e| labels(p, ids, e)).unwrap_or_default()
    } else {
        uses.iter().map(|label| written(p, ids, p.info(d).module, label)).collect()
    };
    let clauses = rule.into_iter().flat_map(RuleDecl::clauses);
    // An error that is declared keeps its identity when it is called something else.
    let error = |e: &'p ErrorRef| e.ty.map_or(e.name.as_str(), |t| ids.id(DeclRef::Type(t)));
    let fails: BTreeSet<&str> = clauses.map(|(_, g)| error(&g.error.error)).collect();
    out.push(&[b"uses"]);
    effects.iter().for_each(|e| out.push(&[e.as_bytes()]));
    out.push(&[b"fails"]);
    fails.iter().for_each(|e| out.push(&[e.as_bytes()]));
    Some(out)
}

/// The labels of a body's effects, each state, event, device and handler by its identity. A write covers a read, but
/// that of a device, which can tell the two apart.
fn labels(p: &Program, ids: &Identities<'_>, e: &Effects) -> BTreeSet<String> {
    let of = |s: &StateId, verb: &str| format!("{}.{verb}", ids.id(DeclRef::State(*s)));
    let writes = e.writes.iter().map(|s| of(s, "write"));
    let reads = e.reads.difference(&e.writes).map(|s| of(s, "read"));
    let emits = e.emits.iter().map(|e| format!("{}.emit", ids.id(DeclRef::Event(*e))));
    let devices = e.devices.iter().map(|(d, written)| {
        let verb = if *written { "write" } else { "read" };
        format!("{}.{verb}", ids.id(DeclRef::Type(p.device(*d).ty)))
    });
    writes.chain(reads).chain(emits).chain(devices).chain(e.world.iter().map(|l| world(p, ids, l))).collect()
}

/// An effect of a handler. One that the program declares goes by its identity; a library's word is part of its hash.
fn world(p: &Program, ids: &Identities<'_>, label: &str) -> String {
    let Some((name, verb)) = label.rsplit_once('.') else { return label.to_string() };
    let own = p.modules.iter().filter(|m| m.library.is_none()).flat_map(|m| &m.decls);
    let mut of = own.filter(|d| match d {
        DeclRef::Handler(h) => {
            let h = p.handler(*h);
            !p.is_core(&h.info) && h.info.name == name && h.labels.iter().any(|l| l == label)
        }
        _ => false,
    });
    of.next().map_or_else(|| label.to_string(), |h| format!("{}.{verb}", ids.id(*h)))
}

/// A label of `@uses` in module `m`, its place by its identity when it names one.
fn written(p: &Program, ids: &Identities<'_>, m: ModuleId, label: &str) -> String {
    let found = label.rsplit_once('.').and_then(|(_, verb)| {
        let states = (0..p.states.len()).filter_map(|i| u32::try_from(i).ok()).map(StateId);
        let effect = |s: StateId| match verb {
            "write" => Effects { writes: [s].into(), ..Effects::default() },
            _ => Effects { reads: [s].into(), ..Effects::default() },
        };
        let events = (0..p.events.len()).filter_map(|i| u32::try_from(i).ok()).map(EventId);
        let emits = events.map(|e| Effects { emits: [e].into(), ..Effects::default() });
        let devices = (0..).map(DeviceId).take(p.devices.len());
        let accesses = devices.map(|d| Effects { devices: [(d, verb == "write")].into(), ..Effects::default() });
        let mut named = states.map(effect).chain(emits).chain(accesses).filter(|e| e.labels(p, m).contains(label));
        named.next().and_then(|e| labels(p, ids, &e).pop_first())
    });
    found.unwrap_or_else(|| world(p, ids, label))
}
