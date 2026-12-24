//! Module `http`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range, Show};
use crate::machine::Machine;
use std::collections::BTreeMap;
use crate::rt::pattern::Regex;
use crate::rt::token::Token;
use crate::rt::url::Url;

/// what a request says beside its address: a text, in headers and signed as they are written here
///
/// Record `http.Call`, `http/contract.slg:3`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Call {
    pub url: Url,
    pub body: String,
    pub headers: BTreeMap<String, String>,
    pub signed: Opt<Token>,
}

impl Show for Call {
    fn show(&self) -> String {
        rt::show::record(
            "Call",
            &[
                ("url", self.url.show()),
                ("body", self.body.show()),
                ("headers", self.headers.show()),
                ("signed", self.signed.show()),
            ],
        )
    }
}

impl Call {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        url: Url,
        body: Option<String>,
        headers: Option<BTreeMap<String, String>>,
        signed: Option<Opt<Token>>,
    ) -> R<Self> {
        let body = body.unwrap_or_default();
        let headers = headers.unwrap_or_default();
        let signed = signed.unwrap_or_default();
        Ok(Call { url, body, headers, signed })
    }
}

/// 200 is well, 404 is not there, 503 is not now; whoever says it did answer
///
/// Type `http.Status`, `http/contract.slg:14`.
/// Checked against `100..=599` wherever a value of it is given.
pub type Status = Int;

/// Record `http.Reply`, `http/contract.slg:17`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Reply {
    pub status: Int,
    pub body: String,
}

impl Show for Reply {
    fn show(&self) -> String {
        rt::show::record(
            "Reply",
            &[("status", self.status.show()), ("body", self.body.show())],
        )
    }
}

impl Reply {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(status: Int, body: Option<String>) -> R<Self> {
        rt::claim(crate::conform::status(&status)?, "field `status`")?;
        let body = body.unwrap_or_default();
        Ok(Reply { status, body })
    }
}

/// addresses that begin alike: of IPv6 only the first half counts, for a network ends there
///
/// Record `http.Net`, `http/contract.slg:89`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Net {
    pub first: Int,
    pub last: Int,
}

impl Show for Net {
    fn show(&self) -> String {
        rt::show::record(
            "Net",
            &[("first", self.first.show()), ("last", self.last.show())],
        )
    }
}

/// Constant `http.NAME`, `http/contract.slg:50`.
pub fn name() -> R<Regex> {
    Ok(&crate::patterns::P1)
}

/// Constant `http.ADDRESS_4`, `http/contract.slg:54`.
pub fn address_4() -> R<Regex> {
    Ok(&crate::patterns::P0)
}

/// Constant `http.ADDRESS_6`, `http/contract.slg:57`.
pub fn address_6() -> R<Regex> {
    Ok(&crate::patterns::P3)
}

/// Constant `http.GROUP`, `http/contract.slg:58`.
pub fn group() -> R<Regex> {
    Ok(&crate::patterns::P2)
}

/// Constant `http.KEPT_NAMES`, `http/contract.slg:63`.
pub fn kept_names() -> R<&'static Vec<String>> {
    static KEPT: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    String::from("alt"),
                    String::from("arpa"),
                    String::from("invalid"),
                    String::from("local"),
                    String::from("localhost"),
                    String::from("onion"),
                    String::from("test"),
                    String::from("internal"),
                    String::from("corp"),
                    String::from("home"),
                    String::from("mail"),
                    String::from("intranet"),
                    String::from("lan"),
                    String::from("private"),
                    String::from("localdomain"),
                    String::from("svc"),
                    String::from("consul"),
                ],
            )
        },
    )
}

/// Constant `http.KEPT_4`, `http/contract.slg:70`.
pub fn kept_4() -> R<&'static Vec<Net>> {
    static KEPT: std::sync::OnceLock<Vec<Net>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            rt::list::map(
                &[
                    String::from("0.0.0.0/8"),
                    String::from("10.0.0.0/8"),
                    String::from("100.64.0.0/10"),
                    String::from("127.0.0.0/8"),
                    String::from("169.254.0.0/16"),
                    String::from("172.16.0.0/12"),
                    String::from("192.0.0.0/24"),
                    String::from("192.0.2.0/24"),
                    String::from("192.31.196.0/24"),
                    String::from("192.52.193.0/24"),
                    String::from("192.88.99.0/24"),
                    String::from("192.168.0.0/16"),
                    String::from("192.175.48.0/24"),
                    String::from("198.18.0.0/15"),
                    String::from("198.51.100.0/24"),
                    String::from("203.0.113.0/24"),
                    String::from("224.0.0.0/4"),
                    String::from("240.0.0.0/4"),
                ],
                |t: &String| -> R<Net> { net(t, 32) },
            )
        },
    )
}

/// Constant `http.GIVEN_6`, `http/contract.slg:79`.
pub fn given_6() -> R<&'static Vec<Net>> {
    static KEPT: std::sync::OnceLock<Vec<Net>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            rt::list::map(
                &[
                    String::from("2001:200::/23"),
                    String::from("2001:400::/22"),
                    String::from("2001:800::/21"),
                    String::from("2001:1200::/23"),
                    String::from("2001:1400::/22"),
                    String::from("2001:1800::/21"),
                    String::from("2001:2000::/19"),
                    String::from("2001:4000::/21"),
                    String::from("2001:4800::/22"),
                    String::from("2001:4c00::/23"),
                    String::from("2001:5000::/20"),
                    String::from("2001:8000::/18"),
                    String::from("2003::/18"),
                    String::from("2400::/11"),
                    String::from("2600::/12"),
                    String::from("2610::/23"),
                    String::from("2620::/23"),
                    String::from("2630::/12"),
                    String::from("2800::/12"),
                    String::from("2a00::/11"),
                    String::from("2c00::/12"),
                ],
                |t: &String| -> R<Net> { net(t, 64) },
            )
        },
    )
}

/// Constant `http.KEPT_6`, `http/contract.slg:87`.
pub fn kept_6() -> R<&'static Vec<Net>> {
    static KEPT: std::sync::OnceLock<Vec<Net>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            rt::list::map(
                &[String::from("2001:db8::/32"), String::from("2620:4f:8000::/48")],
                |t: &String| -> R<Net> { net(t, 64) },
            )
        },
    )
}

/// Constant `http.DIGITS`, `http/contract.slg:117`.
pub fn digits() -> R<&'static Vec<String>> {
    static KEPT: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    String::from("0"),
                    String::from("1"),
                    String::from("2"),
                    String::from("3"),
                    String::from("4"),
                    String::from("5"),
                    String::from("6"),
                    String::from("7"),
                    String::from("8"),
                    String::from("9"),
                    String::from("a"),
                    String::from("b"),
                    String::from("c"),
                    String::from("d"),
                    String::from("e"),
                    String::from("f"),
                ],
            )
        },
    )
}

/// whether it was signed with this secret, which is all that whoever gets it can find out
///
/// Fn `http.Call.verifies`, `http/contract.slg:10`.
pub fn call_verifies(c: &Call, with: &Token) -> R<bool> {
    Ok(c.signed == Opt::Some(with.to_owned()))
}

/// Fn `http.Reply.ok`, `http/contract.slg:18`.
pub fn reply_ok(r: &Reply) -> R<bool> {
    Ok(200 <= r.status && r.status < 300)
}

/// whether everybody reaches this host, as far as its spelling says. Who calls where somebody else says must not be led to their own machine, or to what stands beside it. Public is only what is written in one of three ways, for a resolver reads more: `0x7f.1` is 127.0.0.1 to it. A name that is public can lead inside all the same: whoever connects asks that of the address
///
/// Fn `http.is_public`, `http/contract.slg:35`.
pub fn is_public(host: &str) -> R<bool> {
    if address_4()?.automaton.matches(host) {
        return Ok(
            !rt::list::any(
                kept_4()?,
                |it: &Net| -> R<bool> { net_holds(it, read_4(host)?) },
            )?,
        );
    }
    if address_6()?.automaton.matches(host) {
        let at: Opt<Int> = read_6(
            &rt::text::lower(
                &rt::text::take(&rt::text::drop(host, 1), rt::text::size(host) - 2),
            ),
        )?;
        return Ok(
            match &at {
                Opt::Some(a) => {
                    rt::list::any(
                        given_6()?,
                        |it: &Net| -> R<bool> { net_holds(it, *a) },
                    )?
                        && (!rt::list::any(
                            kept_6()?,
                            |it: &Net| -> R<bool> { net_holds(it, *a) },
                        )?)
                }
                _ => false,
            },
        );
    }
    let labels: Vec<String> = rt::text::split(&rt::text::lower(host), ".")?;
    Ok(
        (name()?.automaton.matches(host) && rt::text::size(host) <= 253
            && rt::list::all(
                &labels,
                |it: &String| -> R<bool> { Ok(rt::text::size(it) <= 63) },
            )?)
            && {
                let tmp2 = rt::list::last(&labels)?.to_owned();
                !{
                    let tmp3 = kept_names()?.to_owned();
                    tmp3.contains(&tmp2)
                }
            },
    )
}

/// Fn `http.Net.holds`, `http/contract.slg:91`.
pub fn net_holds(n: &Net, address: Int) -> R<bool> {
    Ok(n.first <= address && address <= n.last)
}

/// one as the registries write it, `10.0.0.0/8`; `size` is how many bits an address has here
///
/// Fn `http.net`, `http/contract.slg:94`.
pub fn net(t: &str, size: Int) -> R<Net> {
    let parts: Vec<String> = rt::text::split(t, "/")?;
    let first: Int = if size == 32 {
        read_4(rt::list::at(&parts, 0)?)?
    } else {
        match rt::handled(rt::catch(|| read_6(rt::list::at(&parts, 0)?)))? {
            Some(Opt::Some(x)) => x,
            _ => return Err(rt::fail("Missing", vec![])),
        }
    };
    Ok(Net {
        first,
        last: rt::int::sub(
            rt::int::add(
                first,
                rt::int::pow(
                    2,
                    rt::int::sub(size, number(rt::list::at(&parts, 1)?, 10)?)?,
                )?,
            )?,
            1,
        )?,
    })
}

/// Fn `http.read_4`, `http/contract.slg:101`.
pub fn read_4(t: &str) -> R<Int> {
    rt::list::fold(
        &rt::text::split(t, ".")?,
        0,
        |all: Int, part: &String| -> R<Int> {
            rt::int::add(rt::int::mul(all, 256)?, number(part, 10)?)
        },
    )
}

/// the first half of an IPv6 address; `none` is what is not one
///
/// Fn `http.read_6`, `http/contract.slg:103`.
pub fn read_6(t: &str) -> R<Opt<Int>> {
    let halves: Vec<String> = rt::text::split(t, "::")?;
    let first: Vec<String> = groups(rt::list::at(&halves, 0)?)?;
    let last: Vec<String> = if rt::int::count(halves.len()) == 2 {
        groups(rt::list::at(&halves, 1)?)?
    } else {
        Vec::<String>::new()
    };
    let left_out: Int = (8 - rt::int::count(first.len())) - rt::int::count(last.len());
    let all: Vec<String> = rt::list::concat(
        &rt::list::concat(
            &first,
            &rt::list::map(
                &(Range {
                    lo: 0,
                    hi: left_out,
                    inclusive: false,
                })
                    .list()?,
                |_i: &Int| -> R<String> { Ok(String::from("0")) },
            )?,
        ),
        &last,
    );
    let is_whole: bool = (rt::int::count(halves.len()) == 1 && left_out == 0)
        || (rt::int::count(halves.len()) == 2 && left_out > 0);
    if !is_whole
        || (!rt::list::all(
            &all,
            |it: &String| -> R<bool> { Ok(self::group()?.automaton.matches(it)) },
        )?)
    {
        return Ok(Opt::None);
    }
    Ok(
        Opt::Some(
            rt::list::fold(
                &rt::list::take(&all, 4)?,
                0,
                |n: Int, group: &String| -> R<Int> {
                    rt::int::add(rt::int::mul(n, 65536)?, number(group, 16)?)
                },
            )?,
        ),
    )
}

/// Fn `http.groups`, `http/contract.slg:115`.
pub fn groups(t: &str) -> R<Vec<String>> {
    Ok(if t.is_empty() { Vec::<String>::new() } else { rt::text::split(t, ":")? })
}

/// Fn `http.number`, `http/contract.slg:121`.
pub fn number(t: &str, base: Int) -> R<Int> {
    rt::list::fold(
        &rt::list::map(
            &(Range {
                lo: 0,
                hi: rt::text::size(t),
                inclusive: false,
            })
                .list()?,
            |&at: &Int| -> R<Int> {
                Ok(
                    match rt::handled(
                        rt::catch(|| rt::list::position(
                            digits()?,
                            |d: &String| -> R<bool> {
                                Ok(*d == rt::text::take(&rt::text::drop(t, at), 1))
                            },
                        )),
                    )? {
                        Some(Opt::Some(x)) => x,
                        _ => 0,
                    },
                )
            },
        )?,
        0,
        |n: Int, &digit: &Int| -> R<Int> { rt::int::add(rt::int::mul(n, base)?, digit) },
    )
}

/// asks another machine and waits for its answer: a 503 is one, and none is `Unreachable`
///
/// Rule `http.call`, `http/contract.slg:21`.
///
/// A pass over a run of it: each step it makes is one atomic step (`rt::task`).
pub fn call(
    m: &mut Machine,
    url: &Url,
    body: Option<String>,
    headers: Option<BTreeMap<String, String>>,
    sign: Option<Opt<Token>>,
) -> R<Reply> {
    let body = body.unwrap_or_default();
    let headers = headers.unwrap_or_default();
    let sign = sign.unwrap_or_default();
    let request: Call = Call::new(
        url.to_owned(),
        Some(body.clone()),
        Some(headers.clone()),
        Some(sign.clone()),
    )?;
    rt::task::step(
        m,
        0,
        |m| rt::task::send(
            m,
            Some("Unreachable"),
            |m| crate::machine::http_send(m, request.clone()),
        ),
    )?;
    rt::task::step(
        m,
        1,
        |m| rt::task::send(
            m,
            Some("Unreachable"),
            |m| crate::machine::http_answer(m, request.clone()),
        ),
    )
}
