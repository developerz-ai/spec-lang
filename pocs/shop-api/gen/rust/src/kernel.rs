//! Module `kernel`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Failure, Int, Opt, R, Show};
use crate::machine::Machine;
use std::collections::BTreeMap;
use crate::rt::id::Id;
use crate::rt::rounding::Rounding;
use crate::rt::time::Time;
use crate::rt::token::Token;
use crate::rt::url::Url;

/// Record `kernel.Counters`, made for what waits, falls due or is under way.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Counters {
    pub commits: Int,
    pub starts: Int,
    pub ids: Int,
    pub seed: Int,
    pub words: Int,
}

/// Sum `kernel.Item`, made for what waits, falls due or is under way.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Item {}
/// Record `kernel.Queued`, made for what waits, falls due or is under way.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Queued {
    pub commit: Int,
    pub item: Item,
}

/// Sum `kernel.Entry`, made for what waits, falls due or is under way.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Entry {
    Site0 { gave: Result<(), Failure> },
    Site1 { gave: Result<(), Failure> },
    Site2 { gave: Result<crate::http::Reply, Failure> },
    Since { at: Time },
}

/// Record `kernel.Dead`, made for what waits, falls due or is under way.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Dead {
    pub task: String,
    pub key: String,
    pub attempt: Int,
    pub error: String,
    pub at: Time,
}

/// Sum `kernel.HttpCallEnd`, made for what waits, falls due or is under way.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum HttpCallEnd {
    Live,
    Well { reply: crate::http::Reply },
    Failed,
}

/// Record `kernel.HttpCallRun`, made for what waits, falls due or is under way.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HttpCallRun {
    pub number: Int,
    pub key: Int,
    pub args: (
        Url,
        crate::http::Method,
        String,
        BTreeMap<String, String>,
        Opt<Token>,
        BTreeMap<String, Token>,
        Opt<String>,
        bool,
    ),
    pub attempt: Int,
    pub tries: Int,
    pub began: Opt<Time>,
    pub sleeps: Opt<Time>,
    pub journal: BTreeMap<Vec<Int>, Entry>,
    pub end: HttpCallEnd,
}

/// Sum `kernel.HttpCallStarted`, made for what waits, falls due or is under way.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum HttpCallStarted {
    Began { key: Int },
    Joined { key: Int },
    Known { reply: crate::http::Reply },
}

/// Sum `kernel.Turn`, made for what waits, falls due or is under way.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Turn {
    Asked { at: Int },
    RunHttpCall { number: Int, key: Int },
}

/// Sum `kernel.What`, made for what waits, falls due or is under way.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum What {
    Timer0,
}

/// Record `kernel.Due`, made for what waits, falls due or is under way.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Due {
    pub at: Time,
    pub what: What,
}

/// Fn `kernel.next_every`, made for what waits, falls due or is under way.
pub fn next_every(after: Time, d: Time) -> R<Time> {
    Ok(
        Time(
            rt::int::mul(
                rt::int::add(rt::rounding::div(after.0, d.0, Rounding::Floor)?, 1)?,
                d.0,
            )?,
        ),
    )
}

/// Fn `kernel.http_call_said`, made for what waits, falls due or is under way.
pub fn http_call_said(key: Int) -> R<String> {
    Ok(format!("#{}", key.show()))
}

/// Fn `kernel.http_call_noted`, made for what waits, falls due or is under way.
pub fn http_call_noted(m: &mut Machine, key: Int, path: &[Int]) -> R<Opt<Entry>> {
    Ok(
        rt::list::map_get(
            &rt::list::map_at(&m.kernel.http_call_runs, &key)?.journal,
            path,
        ),
    )
}

/// Fn `kernel.shop_order_life_tag`, made for what waits, falls due or is under way.
pub fn shop_order_life_tag(x: &crate::shop::Status) -> R<Int> {
    Ok(
        match x {
            crate::shop::Status::Open => 0,
            crate::shop::Status::Paid => 1,
            crate::shop::Status::Cancelled => 2,
            crate::shop::Status::Expired => 3,
        },
    )
}

/// Fn `kernel.shop_order_life_legal`, made for what waits, falls due or is under way.
pub fn shop_order_life_legal(from: Int, to: Int, via: Int) -> R<bool> {
    Ok(
        (from == 0 && to == 1 && via == 4) || (from == 0 && to == 2 && via == 5)
            || (from == 0 && to == 3 && via == 6),
    )
}

/// Fn `kernel.shop_order_life_tags1`, made for what waits, falls due or is under way.
pub fn shop_order_life_tags1(
    value: &crate::shop::Order,
    key0: Id,
) -> R<BTreeMap<Id, Int>> {
    let mut found: BTreeMap<Id, Int> = BTreeMap::<Id, Int>::new();
    found.insert(key0, shop_order_life_tag(&value.status)?);
    Ok(found)
}

/// Fn `kernel.ready`, made for what waits, falls due or is under way.
pub fn ready(m: &mut Machine) -> R<Vec<Turn>> {
    let first: Vec<Turn> = Vec::<Turn>::new();
    let mut live: Vec<Turn> = Vec::<Turn>::new();
    for run in m.kernel.http_call_runs.values().cloned().collect::<Vec<_>>() {
        if (match &run.end {
            HttpCallEnd::Live => true,
            HttpCallEnd::Well { .. } => false,
            HttpCallEnd::Failed => false,
        })
            && match &run.sleeps {
                Opt::Some(_) => false,
                Opt::None => true,
            }
        {
            live.push(Turn::RunHttpCall {
                number: run.number,
                key: run.key,
            });
        }
    }
    Ok(
        rt::list::concat(
            &first,
            &rt::list::sort_by(
                &live,
                |turn: &Turn| -> R<Int> {
                    Ok(
                        match turn {
                            Turn::Asked { at: at0, .. } => *at0,
                            Turn::RunHttpCall { number: number1, .. } => *number1,
                        },
                    )
                },
                false,
            )?,
        ),
    )
}

/// Fn `kernel.who`, made for what waits, falls due or is under way.
pub fn who(turn: &Turn) -> R<String> {
    Ok(
        match turn {
            Turn::Asked { .. } => String::from(""),
            Turn::RunHttpCall { .. } => String::from("http.call"),
        },
    )
}

/// Fn `kernel.unfinished`, made for what waits, falls due or is under way.
pub fn unfinished(m: &mut Machine) -> R<Int> {
    let mut count: Int = rt::int::count(m.kernel.queue.len());
    count += rt::int::count(m.kernel.http_call_runs.len());
    Ok(count)
}

/// Fn `kernel.due`, made for what waits, falls due or is under way.
pub fn due(m: &mut Machine) -> R<Vec<Due>> {
    Ok(
        rt::list::sort(
            &[
                Due {
                    at: *rt::list::at(&m.kernel.due_next, 0)?,
                    what: What::Timer0,
                },
            ],
            false,
        ),
    )
}

/// Rule `kernel.http_call_start`, made for what waits, falls due or is under way.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn http_call_start(
    m: &mut Machine,
    url: &Url,
    method: Option<crate::http::Method>,
    body: Option<String>,
    headers: Option<BTreeMap<String, String>>,
    bearer: Option<Opt<Token>>,
    keys: Option<BTreeMap<String, Token>>,
    sign: Option<Opt<String>>,
    inside: Option<bool>,
) -> R<HttpCallStarted> {
    rt::undo::atomic(
        m,
        |m| {
            let method = method.unwrap_or(crate::http::Method::Post);
            let body = body.unwrap_or_default();
            let headers = headers.unwrap_or_default();
            let bearer = bearer.unwrap_or_default();
            let keys = keys.unwrap_or_default();
            let sign = sign.unwrap_or_default();
            let inside = inside.unwrap_or_default();
            rt::claim(
                crate::conform::option_secret(&sign)?,
                "argument `sign` of kernel.http_call_start",
            )?;
            let run_key: Int = m.kernel.counters.starts;
            m.set_http_call_runs_at(
                run_key,
                HttpCallRun {
                    number: m.kernel.counters.starts,
                    key: run_key,
                    args: (
                        url.to_owned(),
                        method,
                        body,
                        headers,
                        bearer,
                        keys,
                        sign,
                        inside,
                    ),
                    attempt: 1,
                    tries: 1,
                    began: Opt::None,
                    sleeps: Opt::None,
                    journal: BTreeMap::<Vec<Int>, Entry>::new(),
                    end: HttpCallEnd::Live,
                },
            );
            m.set_counters_starts(rt::int::add(m.kernel.counters.starts, 1)?);
            Ok(HttpCallStarted::Began {
                key: run_key,
            })
        },
    )
}

/// Rule `kernel.http_call_began`, made for what waits, falls due or is under way.
///
/// One atomic step: nothing can end it after its first write.
pub fn http_call_began(m: &mut Machine, key: Int) -> R<()> {
    m.set_http_call_runs_at_began(key, Opt::Some(m.kernel.now))?;
    Ok(())
}

/// Rule `kernel.http_call_wake`, made for what waits, falls due or is under way.
///
/// One atomic step: nothing can end it after its first write.
pub fn http_call_wake(m: &mut Machine, key: Int) -> R<()> {
    m.set_http_call_runs_at_sleeps(key, Opt::None)?;
    Ok(())
}

/// Rule `kernel.http_call_note`, made for what waits, falls due or is under way.
///
/// One atomic step: nothing can end it after its first write.
pub fn http_call_note(m: &mut Machine, key: Int, path: &[Int], entry: &Entry) -> R<()> {
    let tmp1 = entry.to_owned();
    let tmp2 = path.to_owned();
    m.set_http_call_runs_at_journal_at(key, tmp2, tmp1)?;
    Ok(())
}

/// Rule `kernel.http_call_well`, made for what waits, falls due or is under way.
///
/// One atomic step: nothing can end it after its first write.
pub fn http_call_well(m: &mut Machine, key: Int, _reply: &crate::http::Reply) -> R<()> {
    m.remove_http_call_runs(key);
    Ok(())
}

/// Rule `kernel.http_call_failed`, made for what waits, falls due or is under way.
///
/// One atomic step: nothing can end it after its first write.
pub fn http_call_failed(
    m: &mut Machine,
    key: Int,
    _error: &str,
    shown: &str,
    direct: bool,
) -> R<bool> {
    let run: HttpCallRun = rt::list::map_at(&m.kernel.http_call_runs, &key)?.to_owned();
    if !direct {
        let _clause: Int = -1;
        let text: String = format!("#{}", key.show());
        let tmp3 = rt::list::filter(
            &m.kernel.dead,
            |dead: &Dead| -> R<bool> {
                Ok(!(dead.task == "http.call" && dead.key == text))
            },
        )?;
        let tmp1 = text.clone();
        let tmp2 = shown.to_owned();
        m.set_dead(
            rt::list::concat(
                &tmp3,
                &[
                    Dead {
                        task: String::from("http.call"),
                        key: tmp1,
                        attempt: run.attempt,
                        error: tmp2,
                        at: m.kernel.now,
                    },
                ],
            ),
        );
    }
    m.remove_http_call_runs(key);
    Ok(true)
}

/// Rule `kernel.shop_order_life_moved`, made for what waits, falls due or is under way.
///
/// It writes nothing.
pub fn shop_order_life_moved(
    _m: &mut Machine,
    _at: Id,
    from: Int,
    to: Int,
    via: Int,
) -> R<()> {
    if !shop_order_life_legal(from, to, via)? {
        return Err(rt::fail("IllegalMove", vec![]));
    }
    Ok(())
}

/// Rule `kernel.shop_order_life_changed`, made for what waits, falls due or is under way.
///
/// It writes nothing.
pub fn shop_order_life_changed(
    _m: &mut Machine,
    before: &BTreeMap<Id, Int>,
    after: &BTreeMap<Id, Int>,
    via: Int,
) -> R<()> {
    for at in after.keys().cloned().collect::<Vec<_>>() {
        let to: Int = *rt::list::map_at(after, &at)?;
        let tmp1 = rt::list::map_get(before, &at);
        let from: Int = match &tmp1 {
            Opt::Some(tag) => *tag,
            Opt::None => -1,
        };
        if from != to && from != -1 && !shop_order_life_legal(from, to, via)? {
            return Err(rt::fail("IllegalMove", vec![]));
        }
    }
    Ok(())
}

/// Rule `kernel.fired0`, made for what waits, falls due or is under way.
///
/// One atomic step: nothing can end it after its first write.
pub fn fired0(m: &mut Machine) -> R<()> {
    m.set_due_next_at(
        0,
        next_every(*rt::list::at(&m.kernel.due_next, 0)?, Time(60000000000_i128))?,
    )?;
    Ok(())
}

/// Rule `kernel.set`, made for what waits, falls due or is under way.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn set(m: &mut Machine, to: Time) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            m.set_now(to);
            m.set_due_next(vec![next_every(to, Time(60000000000_i128))?]);
            Ok(())
        },
    )
}

/// Rule `kernel.forget`, made for what waits, falls due or is under way.
///
/// One atomic step: nothing can end it after its first write.
pub fn forget(m: &mut Machine) -> R<()> {
    m.set_queue(Vec::<Queued>::new());
    for run in m.kernel.http_call_runs.values().cloned().collect::<Vec<_>>() {
        if match &run.end {
            HttpCallEnd::Live => true,
            HttpCallEnd::Well { .. } => false,
            HttpCallEnd::Failed => false,
        } {
            m.remove_http_call_runs(run.key);
        }
    }
    Ok(())
}
