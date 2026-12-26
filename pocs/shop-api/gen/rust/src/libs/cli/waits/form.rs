//! The store of an app in which something waits: the app's states as in any store, then the kernel's under one key. One
//! that stays though nothing waits in it has a store like any other.

use super::turn::Held;
use crate::libs::cli::store::journal::{STEP, step_of};
use crate::libs::cli::store::json::{self, Json, Members};
use crate::libs::cli::store::{self, StoreError};
use crate::rt::Int;
use crate::rt::app::{App, Param, State};
use crate::rt::data::{Data, Shape, Ty};
use crate::rt::live::{Outgoing, Run, Task, Waits};
use crate::rt::program::Program;

/// The states of the kernel that move with the time: how late it is, when each timer is due next, and the count.
const MOVING: [&str; 3] = ["now", "due_next", "counters"];

static INT: Ty = Ty { name: "Int", shape: Shape::Int, range: None, wanted: "", admits: |_| true };
static TEXT: Ty = Ty { name: "Text", shape: Shape::Text, range: None, wanted: "", admits: |_| true };
static LINES: Ty = Ty { name: "List[Text]", shape: Shape::List(&TEXT), range: None, wanted: "", admits: |_| true };
/// The hash of what a pass evaluates by itself, and the first run that began with it.
static BEGUN: Ty =
    Ty { name: "(Text, Int)", shape: Shape::Tuple(&[&TEXT, &INT]), range: None, wanted: "", admits: |_| true };

/// The task and the number of a run.
static RUN: Ty = Ty { name: "(Text, Int)", shape: Shape::Tuple(&[&TEXT, &INT]), range: None, wanted: "", admits: |_| true };
static MAKER: Ty = Ty { name: "Option[Int]", shape: Shape::Option(&INT), range: None, wanted: "", admits: |_| true };

/// The bytes of a world and of what waits in it.
pub fn dump<P: Program>(app: &App<P>, waits: &Waits<P>, held: &Held<P>) -> Result<Vec<u8>, StoreError> {
    if waits.live.is_none() {
        return store::dump(app, held.m.world());
    }
    write(app, waits, held, &store::layout(waits.states))
}

/// What a turn can change beside the time; `None` for what the store cannot hold.
pub fn beside<P: Program>(app: &App<P>, waits: &Waits<P>, held: &Held<P>) -> Option<(Vec<u8>, Vec<Data>)> {
    if waits.live.is_none() {
        return Some((store::dump(app, held.m.world()).ok()?, Vec::new()));
    }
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
    if let Some(outside) = &waits.calls {
        out.push_str("\"calls\":");
        json::array(&mut out, (outside.calls)(&held.m).out.iter(), |out, call| write_call(out, waits, call))
            .map_err(|json::Full| StoreError::Full)?;
        out.push(',');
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
    if waits.live.is_none() {
        let world = store::load(app, held.m.world().clone(), bytes)?;
        held.m.set_world(world);
        held.begins = false;
        return Ok(());
    }
    let document = json::parse(bytes).map_err(|_| StoreError::Unreadable)?;
    let entries = store::entries(&document)?;
    let Some(kernel) = json::member(entries, "kernel") else {
        // The version that wrote it had nothing that waits: that begins now, as in a new store.
        let world = store::load(app, held.m.world().clone(), bytes)?;
        held.m.set_world(world);
        return Ok(());
    };
    let kernel = kernel.members().ok_or(StoreError::Unreadable)?;
    // Before any state: the other version may have others.
    let begun = begun(json::member(kernel, "code"))?;
    if let Some(run) = begun.iter().find(|b| !waits.tasks.iter().any(|t| (t.qualified, t.body) == (&b.task, &b.body))) {
        return Err(StoreError::OtherVersion { run: run.number, task: run.task.clone() });
    }
    let said = json::member(kernel, "lines").ok_or(StoreError::Unreadable)?;
    let mut own_keys = vec!["lines"];
    own_keys.extend((!waits.tasks.is_empty()).then_some("code"));
    own_keys.extend(waits.calls.is_some().then_some("calls"));
    let (own, more) = (store::layout(app.states), store::layout(waits.states));
    store::named(&own, entries, &["version", "kernel"])?;
    store::named(&more, kernel, &own_keys)?;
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
    if let Some(outside) = &waits.calls {
        let Some(Json::Array(calls)) = json::member(kernel, "calls") else { return Err(StoreError::Unreadable) };
        let calls: Option<Vec<Outgoing>> = calls.iter().map(|call| read_call(waits, call)).collect();
        (outside.calls_mut)(&mut held.m).out = calls.ok_or(StoreError::Unreadable)?;
        let live = lives(waits, &waiting);
        if !(outside.calls)(&held.m).out.iter().all(|call| live.contains(&call.run)) {
            return Err(StoreError::Unreadable);
        }
    }
    held.begins = false;
    Ok(())
}

/// `{"run":["parcels.bring",4],"step":[1],"call":"http.call","args":{"url":"/"},"by":null}`.
fn write_call<P: Program>(out: &mut String, waits: &Waits<P>, call: &Outgoing) -> Result<(), json::Full> {
    let ask = &waits.asks[call.ask];
    let run =
        Data::Tuple(vec![Data::Text(waits.tasks[call.run.task].qualified.to_string()), Data::Int(call.run.number)]);
    out.push_str("{\"run\":");
    json::encode(out, &run, &RUN)?;
    out.push_str(",\"step\":");
    json::encode(out, &Data::List(call.step.iter().copied().map(Data::Int).collect()), &STEP)?;
    out.push_str(",\"call\":");
    json::text(out, ask.name);
    out.push_str(",\"args\":{");
    for (i, (param, arg)) in ask.params.iter().zip(&call.args).enumerate() {
        if i > 0 {
            out.push(',');
        }
        json::text(out, param.name);
        out.push(':');
        json::encode(out, arg, param.ty)?;
    }
    out.push_str("},\"by\":");
    json::encode(out, &call.by.map_or(Data::None, |by| Data::Some(Box::new(Data::Int(by)))), &MAKER)?;
    out.push('}');
    Ok(())
}

fn read_call<P: Program>(waits: &Waits<P>, call: &Json) -> Option<Outgoing> {
    let members = call.members().filter(|members| members.len() == 5)?;
    let of = |key: &str, ty| json::decode(json::member(members, key)?, ty);
    let Data::Tuple(run) = of("run", &RUN)? else { return None };
    let [Data::Text(task), Data::Int(number)] = run.as_slice() else { return None };
    let run = Run { task: waits.tasks.iter().position(|t| t.qualified == task)?, number: *number };
    let Data::Text(name) = of("call", &TEXT)? else { return None };
    let ask = waits.asks.iter().position(|a| a.name == name)?;
    let (params, given) = (waits.asks[ask].params, json::member(members, "args")?.members()?);
    let arg = |p: &Param| json::decode(json::member(given, p.name)?, p.ty).filter(|d| (p.ty.admits)(d));
    let args: Vec<Data> = params.iter().map(arg).collect::<Option<_>>()?;
    let by = match of("by", &MAKER)? {
        Data::Some(by) => {
            if let Data::Int(by) = *by {
                Some(by)
            } else {
                None
            }
        }
        _ => None,
    };
    (given.len() == params.len()).then_some(Outgoing {
        run,
        step: step_of(&of("step", &STEP)?)?,
        ask,
        args,
        by,
        came: None,
    })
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
    let live = lives(waits, kernel);
    let of = |(i, t): (usize, &Task)| {
        let number = live.iter().filter(|run| run.task == i).map(|run| run.number).min()?;
        Some(Living { task: t.qualified.to_string(), body: t.body.to_string(), number })
    };
    waits.tasks.iter().enumerate().filter_map(of).collect()
}

/// Every run that lives.
fn lives<P: Program>(waits: &Waits<P>, kernel: &Data) -> Vec<Run> {
    let mut out = Vec::new();
    for (task, t) in waits.tasks.iter().enumerate() {
        let Some(Data::Map(runs)) = kernel.field(t.runs) else { continue };
        for (_, run) in runs {
            if let (Some(Data::Variant("Live", _)), Some(Data::Int(number))) = (run.field("end"), run.field("number")) {
                out.push(Run { task, number: *number });
            }
        }
    }
    out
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
