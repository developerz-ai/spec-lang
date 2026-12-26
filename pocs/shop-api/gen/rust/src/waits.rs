//! What the runtime asks of the program for what waits, what falls due and what is under way.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use std::collections::BTreeMap;
use crate::rt::time::Time;
use crate::rt::token::Token;
use crate::rt::url::Url;

impl rt::world::Waits for Machine {
    type Turn = crate::kernel::Turn;
    type Queued = crate::kernel::Queued;
    type Falling = crate::kernel::What;
    fn between(&mut self) -> &mut rt::world::Between<Machine> {
        &mut self.between
    }
    fn counters(&self) -> rt::world::Counters {
        let c = &self.kernel.counters;
        rt::world::Counters {
            commits: c.commits,
            starts: c.starts,
            ids: c.ids,
            seed: c.seed,
            words: c.words,
        }
    }
    fn set_counters(&mut self, c: rt::world::Counters) {
        self.set_counters(crate::kernel::Counters {
            commits: c.commits,
            starts: c.starts,
            ids: c.ids,
            seed: c.seed,
            words: c.words,
        });
    }
    fn now(&self) -> Time {
        self.kernel.now
    }
    fn set_now(&mut self, now: Time) {
        self.kernel.now = now;
    }
    fn set_time(&mut self, to: Time) -> R<()> {
        crate::kernel::set(self, to)
    }
    fn ready(&mut self) -> R<Vec<Self::Turn>> {
        crate::kernel::ready(self)
    }
    fn who(&mut self, turn: Self::Turn) -> R<String> {
        crate::kernel::who(&turn)
    }
    fn unfinished(&mut self) -> R<Int> {
        crate::kernel::unfinished(self)
    }
    fn perform(&mut self, turn: Self::Turn) -> R<()> {
        match turn {
            crate::kernel::Turn::Asked { .. } => {
                Err(rt::stop("E-RUNTIME", "a turn of a queue that nothing waits in"))
            }
            crate::kernel::Turn::RunHttpCall { key, .. } => {
                rt::task::go_on::<_, Call>(self, key)
            }
        }
    }
    fn deliver(&mut self, queued: Self::Queued) -> R<()> {
        match queued.item {}
    }
    fn lane(_queued: &Self::Queued) -> Option<(Int, usize)> {
        None
    }
    fn due(&mut self) -> R<Vec<(Time, Self::Falling)>> {
        Ok(crate::kernel::due(self)?.into_iter().map(|d| (d.at, d.what)).collect())
    }
    fn falls(what: &Self::Falling) -> rt::world::Falls {
        match what {
            crate::kernel::What::Timer0 => {
                rt::world::Falls::Timer(rt::world::Timer {
                    number: 0,
                    rule: 6,
                    timeless: false,
                })
            }
        }
    }
    fn fall(&mut self, what: Self::Falling) -> R<()> {
        let m = self;
        match what {
            crate::kernel::What::Timer0 => {
                crate::kernel::fired0(m)?;
                rt::world::fire(m, |_m| { Ok(crate::machine::Event::Expire {}) })
            }
        }
    }
    fn begin(&mut self, event: Self::Event) -> R<()> {
        match event {
            crate::machine::Event::Call {
                url,
                method,
                body,
                headers,
                bearer,
                keys,
                sign,
                inside,
            } => {
                rt::task::begin::<
                    _,
                    Call,
                >(self, (url, method, body, headers, bearer, keys, sign, inside))
            }
            event => rt::world::called(self, event).map(|_| ()),
        }
    }
}

impl rt::choice::Passes for Machine {
    fn passing() -> &'static [rt::choice::Passing] {
        &[
            rt::choice::Passing {
                timed: false,
                prompt: false,
                crash: false,
                fires: &[],
                caused: &[0],
                calls_out: &[],
                horizon: None,
            },
            rt::choice::Passing {
                timed: false,
                prompt: false,
                crash: false,
                fires: &[],
                caused: &[0],
                calls_out: &[],
                horizon: None,
            },
            rt::choice::Passing {
                timed: true,
                prompt: false,
                crash: false,
                fires: &[6],
                caused: &[3, 4, 5, 6],
                calls_out: &[],
                horizon: None,
            },
            rt::choice::Passing {
                timed: true,
                prompt: false,
                crash: false,
                fires: &[6],
                caused: &[3, 4, 5, 6],
                calls_out: &[],
                horizon: None,
            },
            rt::choice::Passing {
                timed: true,
                prompt: false,
                crash: false,
                fires: &[6],
                caused: &[3, 4, 5, 6],
                calls_out: &[],
                horizon: None,
            },
            rt::choice::Passing {
                timed: true,
                prompt: false,
                crash: false,
                fires: &[6],
                caused: &[3, 4, 5, 6],
                calls_out: &[],
                horizon: None,
            },
            rt::choice::Passing {
                timed: true,
                prompt: false,
                crash: false,
                fires: &[],
                caused: &[3, 4, 5, 8],
                calls_out: &[],
                horizon: None,
            },
            rt::choice::Passing {
                timed: true,
                prompt: false,
                crash: false,
                fires: &[6],
                caused: &[3, 4, 5, 6],
                calls_out: &[],
                horizon: None,
            },
        ]
    }
    fn lengths() -> &'static [Time] {
        &[Time(0), Time(60000000000), Time(900000000000)]
    }
    fn forget(&mut self) -> R<()> {
        crate::kernel::forget(self)
    }
    fn crash() -> Option<(Self::Event, Self::Out)> {
        None
    }
    fn times(seen: &rt::draw::Seen<crate::seen::Typed>) -> &[Int] {
        &seen.of.times
    }
    fn under_way(&self) -> Vec<(usize, &'static str)> {
        let runs = [(!self.kernel.http_call_runs.is_empty(), (10, "http.call"))];
        runs.into_iter().filter_map(|(lives, task)| lives.then_some(task)).collect()
    }
}

impl rt::task::Tasks for Machine {
    type Entry = crate::kernel::Entry;
    type Waited = rt::Never;
    type Facts = rt::Never;
    fn strand(&mut self) -> &mut Option<rt::task::Strand<Machine>> {
        &mut self.strand
    }
    fn since(at: Time) -> Self::Entry {
        crate::kernel::Entry::Since { at }
    }
    fn began(entry: &Self::Entry) -> Option<Time> {
        match entry {
            crate::kernel::Entry::Since { at } => Some(*at),
            _ => None,
        }
    }
}

/// The runs of `http.call`.
#[derive(Debug)]
pub struct Call;

impl rt::task::Task<Machine> for Call {
    type Key = Int;
    type Args = (
        Url,
        crate::http::Method,
        String,
        BTreeMap<String, String>,
        Opt<Token>,
        BTreeMap<String, Token>,
        Opt<String>,
        bool,
    );
    type Reply = crate::http::Reply;
    const NAME: &'static str = "call";
    const WITHIN: Option<rt::task::Within<Self::Reply>> = None;
    fn event(
        (url, method, body, headers, bearer, keys, sign, inside): Self::Args,
    ) -> crate::machine::Event {
        crate::machine::Event::Call {
            url,
            method,
            body,
            headers,
            bearer,
            keys,
            sign,
            inside,
        }
    }
    fn out(reply: Self::Reply) -> crate::machine::Out {
        crate::machine::Out::Reply(reply)
    }
    fn body(
        m: &mut Machine,
        (url, method, body, headers, bearer, keys, sign, inside): Self::Args,
    ) -> R<Self::Reply> {
        crate::http::call(
            m,
            &url,
            Some(method),
            Some(body),
            Some(headers),
            Some(bearer),
            Some(keys),
            Some(sign),
            Some(inside),
        )
    }
    fn start(
        m: &mut Machine,
        (url, method, body, headers, bearer, keys, sign, inside): Self::Args,
    ) -> R<rt::task::Started<Self::Key, Self::Reply>> {
        Ok(
            match crate::kernel::http_call_start(
                m,
                &url,
                Some(method),
                Some(body),
                Some(headers),
                Some(bearer),
                Some(keys),
                Some(sign),
                Some(inside),
            )? {
                crate::kernel::HttpCallStarted::Began { key } => {
                    rt::task::Started::Began(key)
                }
                crate::kernel::HttpCallStarted::Joined { key } => {
                    rt::task::Started::Joined(key)
                }
                crate::kernel::HttpCallStarted::Known { reply } => {
                    rt::task::Started::Known(reply)
                }
            },
        )
    }
    fn args(m: &Machine, key: &Self::Key) -> Option<Self::Args> {
        m.kernel
            .http_call_runs
            .get(key)
            .map(|run| (
                run.args.url.clone(),
                run.args.method.clone(),
                run.args.body.clone(),
                run.args.headers.clone(),
                run.args.bearer.clone(),
                run.args.keys.clone(),
                run.args.sign.clone(),
                run.args.inside,
            ))
    }
    fn since(m: &Machine, key: &Self::Key) -> Option<Time> {
        m.kernel.http_call_runs.get(key)?.began.clone().into()
    }
    fn begin(m: &mut Machine, key: Self::Key) -> R<()> {
        crate::kernel::http_call_began(m, key)
    }
    fn noted(
        m: &mut Machine,
        key: Self::Key,
        path: Vec<Int>,
    ) -> R<Opt<crate::kernel::Entry>> {
        crate::kernel::http_call_noted(m, key, &path)
    }
    fn note(
        m: &mut Machine,
        key: Self::Key,
        path: Vec<Int>,
        entry: crate::kernel::Entry,
    ) -> R<()> {
        crate::kernel::http_call_note(m, key, &path, &entry)
    }
    fn well(m: &mut Machine, key: Self::Key, reply: Self::Reply) -> R<()> {
        crate::kernel::http_call_well(m, key, &reply)
    }
    fn failed(
        m: &mut Machine,
        key: Self::Key,
        error: String,
        shown: String,
        direct: bool,
    ) -> R<bool> {
        crate::kernel::http_call_failed(m, key, &error, &shown, direct)
    }
    fn access(
        _m: &mut Machine,
        (_url, _method, _body, _headers, _bearer, _keys, _sign, _inside): Self::Args,
    ) -> R<()> {
        Ok(())
    }
}

impl rt::task::Kept<()> for crate::kernel::Entry {
    fn keep(site: u32, gave: rt::trace::Reply<()>) -> Option<Self> {
        Some(
            match site {
                0 => {
                    crate::kernel::Entry::Site0 {
                        gave,
                    }
                }
                2 => {
                    crate::kernel::Entry::Site2 {
                        gave,
                    }
                }
                3 => {
                    crate::kernel::Entry::Site3 {
                        gave,
                    }
                }
                _ => return None,
            },
        )
    }
    fn kept(self) -> Option<rt::trace::Reply<()>> {
        match self {
            crate::kernel::Entry::Site0 { gave }
            | crate::kernel::Entry::Site2 { gave }
            | crate::kernel::Entry::Site3 { gave } => Some(gave),
            _ => None,
        }
    }
}

impl rt::task::Kept<crate::http::Reply> for crate::kernel::Entry {
    fn keep(site: u32, gave: rt::trace::Reply<crate::http::Reply>) -> Option<Self> {
        Some(
            match site {
                1 => {
                    crate::kernel::Entry::Site1 {
                        gave,
                    }
                }
                _ => return None,
            },
        )
    }
    fn kept(self) -> Option<rt::trace::Reply<crate::http::Reply>> {
        match self {
            crate::kernel::Entry::Site1 { gave } => Some(gave),
            _ => None,
        }
    }
}
