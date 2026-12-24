//! The store of an app in which something waits: the app's states as in any store, then the kernel's under one key.

use super::turn::Held;
use crate::libs::cli::store::json::{self, Json, Members};
use crate::libs::cli::store::{self, StoreError};
use crate::rt::Int;
use crate::rt::app::{App, State};
use crate::rt::data::{Data, Shape, Ty};
use crate::rt::live::Waits;
use crate::rt::program::Program;

/// The states of the kernel that move with the time: how late it is, when each timer is due next, and the count.
const MOVING: [&str; 3] = ["now", "due_next", "counters"];

static INT: Ty = Ty { name: "Int", shape: Shape::Int, range: None, wanted: "", admits: |_| true };
static TEXT: Ty = Ty { name: "Text", shape: Shape::Text, range: None, wanted: "", admits: |_| true };
static LINES: Ty = Ty { name: "List[Text]", shape: Shape::List(&TEXT), range: None, wanted: "", admits: |_| true };
/// The hash of what a pass evaluates by itself, and the first run that began with it.
static BEGUN: Ty =
    Ty { name: "(Text, Int)", shape: Shape::Tuple(&[&TEXT, &INT]), range: None, wanted: "", admits: |_| true };

/// The bytes of a world and of what waits in it.
pub fn dump<P: Program>(app: &App<P>, waits: &Waits<P>, held: &Held<P>) -> Result<Vec<u8>, StoreError> {
    write(app, waits, held, &store::layout(waits.states))
}

/// What a turn can change beside the time; `None` for what the store cannot hold.
pub fn beside<P: Program>(app: &App<P>, waits: &Waits<P>, held: &Held<P>) -> Option<(Vec<u8>, Vec<Data>)> {
    let mut resting = store::layout(waits.states);
    resting.retain(|s| !MOVING.contains(&s.key));
    let kernel = (waits.kernel_data)(&held.m);
    let counted = match kernel.field("counters") {
        Some(Data::Record(counters)) => {
            counters.iter().filter(|(n, _)| *n != "commits").map(|(_, d)| d.clone()).collect()
        }
        _ => Vec::new(),
    };
    Some((write(app, waits, held, &resting).ok()?, counted))
}

fn write<P: Program>(
    app: &App<P>,
    waits: &Waits<P>,
    held: &Held<P>,
    states: &[&'static State],
) -> Result<Vec<u8>, StoreError> {
    let kernel = (waits.kernel_data)(&held.m);
    let mut out = String::new();
    store::members(&mut out, &store::layout(app.states), &(app.world_data)(held.m.world()))?;
    out.push_str(",\"kernel\":{");
    if !waits.tasks.is_empty() {
        out.push_str("\"code\":{");
        for (i, run) in living(waits, &kernel).into_iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            json::text(&mut out, &run.task);
            out.push(':');
            let begun = Data::Tuple(vec![Data::Text(run.body), Data::Int(run.number)]);
            json::encode(&mut out, &begun, &BEGUN).map_err(|json::Full| StoreError::Full)?;
        }
        out.push_str("},");
    }
    out.push_str("\"lines\":");
    let lines = Data::List(held.lines.iter().cloned().map(Data::Text).collect());
    json::encode(&mut out, &lines, &LINES).map_err(|json::Full| StoreError::Full)?;
    store::members(&mut out, states, &kernel)?;
    out.push('}');
    store::document(&out)
}

/// Reads the store's bytes into a machine that is at its beginning.
pub fn load<P: Program>(app: &App<P>, waits: &Waits<P>, held: &mut Held<P>, bytes: &[u8]) -> Result<(), StoreError> {
    let document = json::parse(bytes).map_err(|_| StoreError::Unreadable)?;
    let entries = store::entries(&document)?;
    let kernel = json::member(entries, "kernel").ok_or(StoreError::NoState("kernel"))?;
    let kernel = kernel.members().ok_or(StoreError::Unreadable)?;
    // Before any state: the other version may have others.
    let begun = begun(json::member(kernel, "code"))?;
    if let Some(run) = begun.iter().find(|b| !waits.tasks.iter().any(|t| (t.qualified, t.body) == (&b.task, &b.body))) {
        return Err(StoreError::OtherVersion { run: run.number, task: run.task.clone() });
    }
    let said = json::member(kernel, "lines").ok_or(StoreError::Unreadable)?;
    let (own, more) = (store::layout(app.states), store::layout(waits.states));
    store::named(&own, entries, &["version", "kernel"])?;
    store::named(&more, kernel, if waits.tasks.is_empty() { &["lines"] } else { &["lines", "code"] })?;
    let (states, waiting) = (store::values(&own, entries)?, store::values(&more, kernel)?);
    let live = living(waits, &waiting);
    if begun.len() != live.len() || !live.iter().all(|run| begun.contains(run)) {
        return Err(StoreError::Unreadable);
    }
    (waits.data_kernel)(&mut held.m, &waiting).ok_or(StoreError::Unreadable)?;
    let world = store::world_of(app, held.m.world().clone(), &states)?;
    held.m.set_world(world);
    held.lines = match json::decode(said, &LINES) {
        Some(Data::List(lines)) => super::texts(lines),
        _ => return Err(StoreError::Unreadable),
    };
    held.begins = false;
    Ok(())
}

/// The first run of a task that lives, and the hash of what a pass over it evaluates by itself.
#[derive(Debug, PartialEq, Eq)]
struct Living {
    task: String,
    body: String,
    number: Int,
}

/// By task, in the order of the program: only a run that lives needs the body it began with.
fn living<P: Program>(waits: &Waits<P>, kernel: &Data) -> Vec<Living> {
    let first = |runs: &Data| {
        let Data::Map(runs) = runs else { return None };
        let live = runs.iter().filter(|(_, r)| matches!(r.field("end"), Some(Data::Variant("Live", _))));
        live.filter_map(|(_, r)| if let Some(Data::Int(n)) = r.field("number") { Some(*n) } else { None }).min()
    };
    let of = |t: &crate::rt::live::Task| {
        let number = first(kernel.field(t.runs)?)?;
        Some(Living { task: t.qualified.to_string(), body: t.body.to_string(), number })
    };
    waits.tasks.iter().filter_map(of).collect()
}

/// `{"parcels.bring":["9f3c0a71d25be846",3]}`.
fn begun(code: Option<&Json>) -> Result<Vec<Living>, StoreError> {
    let Some(code) = code else { return Ok(Vec::new()) };
    let one = |(task, of): &(String, Json)| match json::decode(of, &BEGUN)? {
        Data::Tuple(items) => match items.as_slice() {
            [Data::Text(body), Data::Int(number)] => {
                Some(Living { task: task.clone(), body: body.clone(), number: *number })
            }
            _ => None,
        },
        _ => None,
    };
    let members: Option<&Members> = code.members();
    members.and_then(|all| all.iter().map(one).collect()).ok_or(StoreError::Unreadable)
}
