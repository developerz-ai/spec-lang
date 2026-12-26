//! Module `http`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range, Show};
use crate::machine::Machine;
use std::collections::BTreeMap;
use crate::rt::pattern::Regex;
use crate::rt::token::Token;
use crate::rt::url::Url;

/// Sum `http.Method`, `http/contract.slg:5`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl Show for Method {
    fn show(&self) -> String {
        match self {
            Method::Get => "Get".to_string(),
            Method::Post => "Post".to_string(),
            Method::Put => "Put".to_string(),
            Method::Patch => "Patch".to_string(),
            Method::Delete => "Delete".to_string(),
        }
    }
}

/// signs what is sent, so that whoever gets it knows who sent it: the secret of Standard Webhooks, 24 to 64 bytes in base64
///
/// Type `http.Secret`, `http/contract.slg:7`.
/// Checked against `Text where self.matches(SECRET)` wherever a value of it is given.
pub type Secret = String;

/// Sum `http.Refused`, `http/contract.slg:19`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Refused {
    Malformed,
    Inside,
}

impl Show for Refused {
    fn show(&self) -> String {
        match self {
            Refused::Malformed => "Malformed".to_string(),
            Refused::Inside => "Inside".to_string(),
        }
    }
}

/// what a request says beside its address: a text, in headers and signed as they are written here
///
/// Record `http.Call`, `http/contract.slg:21`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Call {
    pub url: Url,
    pub method: Method,
    pub body: String,
    pub headers: BTreeMap<String, String>,
    pub bearer: Opt<Token>,
    pub keys: BTreeMap<String, Token>,
    pub signed: Opt<String>,
    pub inside: bool,
}

impl Show for Call {
    fn show(&self) -> String {
        rt::show::record(
            "Call",
            &[
                ("url", self.url.show()),
                ("method", self.method.show()),
                ("body", self.body.show()),
                ("headers", self.headers.show()),
                ("bearer", self.bearer.show()),
                ("keys", self.keys.show()),
                ("signed", self.signed.show()),
                ("inside", self.inside.show()),
            ],
        )
    }
}

impl Call {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        url: Url,
        method: Option<Method>,
        body: Option<String>,
        headers: Option<BTreeMap<String, String>>,
        bearer: Option<Opt<Token>>,
        keys: Option<BTreeMap<String, Token>>,
        signed: Option<Opt<String>>,
        inside: Option<bool>,
    ) -> R<Self> {
        let method = method.unwrap_or(Method::Post);
        let body = body.unwrap_or_default();
        let headers = headers.unwrap_or_default();
        let bearer = bearer.unwrap_or_default();
        let keys = keys.unwrap_or_default();
        let signed = signed.unwrap_or_default();
        rt::claim(crate::conform::option_secret(&signed)?, "field `signed`")?;
        let inside = inside.unwrap_or_default();
        Ok(Call {
            url,
            method,
            body,
            headers,
            bearer,
            keys,
            signed,
            inside,
        })
    }
}

/// Record `http.Permitted`, `http/contract.slg:37`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Permitted {
    pub call: Call,
}

impl Show for Permitted {
    fn show(&self) -> String {
        rt::show::record("Permitted", &[("call", self.call.show())])
    }
}

/// 200 is well, 404 is not there, 503 is not now; whoever says it did answer
///
/// Type `http.Status`, `http/contract.slg:39`.
/// Checked against `100..=599` wherever a value of it is given.
pub type Status = Int;

/// Record `http.Reply`, `http/contract.slg:42`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Reply {
    pub status: i64,
    pub body: String,
}

impl Show for Reply {
    fn show(&self) -> String {
        rt::show::record(
            "Reply",
            &[("status", Int::from(self.status).show()), ("body", self.body.show())],
        )
    }
}

impl Reply {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(status: Int, body: Option<String>) -> R<Self> {
        rt::claim(crate::conform::status(&status)?, "field `status`")?;
        let body = body.unwrap_or_default();
        Ok(Reply {
            status: rt::word::fit::<i64>(status)?,
            body,
        })
    }
}

/// addresses that begin alike: of IPv6 only the first half counts, for a network ends there
///
/// Record `http.Net`, `http/contract.slg:178`.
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

/// The claim `self.matches(SECRET)`.
pub fn secret_holds(self_: &str) -> R<bool> {
    Ok(secret_2()?.automaton.matches(self_))
}

/// Constant `http.SECRET`, `http/contract.slg:11`.
pub fn secret_2() -> R<Regex> {
    Ok(&crate::patterns::P7)
}

/// Constant `http.HEADER`, `http/contract.slg:103`.
pub fn header() -> R<Regex> {
    Ok(&crate::patterns::P5)
}

/// Constant `http.VALUE`, `http/contract.slg:105`.
pub fn value() -> R<Regex> {
    Ok(&crate::patterns::P2)
}

/// Constant `http.OWN`, `http/contract.slg:108`.
pub fn own() -> R<&'static Vec<String>> {
    static KEPT: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    String::from("host"),
                    String::from("connection"),
                    String::from("content-length"),
                    String::from("transfer-encoding"),
                    String::from("accept-encoding"),
                    String::from("expect"),
                    String::from("te"),
                    String::from("trailer"),
                    String::from("upgrade"),
                    String::from("proxy-authorization"),
                    String::from("webhook-id"),
                    String::from("webhook-timestamp"),
                    String::from("webhook-signature"),
                ],
            )
        },
    )
}

/// Constant `http.NAME`, `http/contract.slg:139`.
pub fn name() -> R<Regex> {
    Ok(&crate::patterns::P3)
}

/// Constant `http.ADDRESS_4`, `http/contract.slg:143`.
pub fn address_4() -> R<Regex> {
    Ok(&crate::patterns::P0)
}

/// Constant `http.ADDRESS_6`, `http/contract.slg:146`.
pub fn address_6() -> R<Regex> {
    Ok(&crate::patterns::P6)
}

/// Constant `http.GROUP`, `http/contract.slg:147`.
pub fn group() -> R<Regex> {
    Ok(&crate::patterns::P4)
}

/// Constant `http.KEPT_NAMES`, `http/contract.slg:152`.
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

/// Constant `http.KEPT_4`, `http/contract.slg:159`.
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

/// Constant `http.GIVEN_6`, `http/contract.slg:168`.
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

/// Constant `http.KEPT_6`, `http/contract.slg:176`.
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

/// Constant `http.DIGITS`, `http/contract.slg:206`.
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
/// Fn `http.Call.verifies`, `http/contract.slg:32`.
pub fn call_verifies(c: &Call, with: &str) -> R<bool> {
    rt::claim(crate::conform::secret(with)?, "argument `with` of http.Call.verifies")?;
    Ok(c.signed == Opt::Some(with.to_owned()))
}

/// Fn `http.Reply.ok`, `http/contract.slg:43`.
pub fn reply_ok(r: &Reply) -> R<bool> {
    Ok(200 <= r.status && r.status < 300)
}

/// whether this request may leave: a `fail` says no more of a secret than that it is not as it has to be. Every runtime (real/) asks the same once more before a byte leaves
///
/// Fn `http.permit`, `http/contract.slg:80`.
pub fn permit(c: &Call) -> R<Permitted> {
    let is_plain: bool = c.url.scheme() == "http";
    let given: Vec<String> = rt::list::concat(
        &c.headers.keys().cloned().collect::<Vec<_>>(),
        &c.keys.keys().cloned().collect::<Vec<_>>(),
    );
    let names: Vec<String> = rt::list::map(
        &given,
        |it: &String| -> R<String> { Ok(rt::text::lower(it)) },
    )?;
    if (((((!(c.url.scheme() == "https" || is_plain)
        || rt::list::at(&rt::text::split(&c.url.0, "/")?, 2)?.to_owned().contains("@")
        || (c.method == Method::Get && !c.body.is_empty())
        || rt::list::any(
            &given,
            |it: &String| -> R<bool> { Ok(!header()?.automaton.matches(it)) },
        )?)
        || rt::list::any(&names, |it: &String| -> R<bool> { Ok(own()?.contains(it)) })?)
        || rt::int::count(rt::list::distinct(&names).len())
            < rt::int::count(names.len()))
        || rt::list::any(
            &c.headers.keys().cloned().collect::<Vec<_>>(),
            |it: &String| -> R<bool> {
                Ok(
                    [String::from("authorization"), String::from("cookie")]
                        .contains(&rt::text::lower(it)),
                )
            },
        )?)
        || rt::list::any(
            &c.headers.values().cloned().collect::<Vec<_>>(),
            |it: &String| -> R<bool> { Ok(!value()?.automaton.matches(it)) },
        )?)
        || (is_plain && !c.inside
            && (c.bearer != Opt::None || c.keys != BTreeMap::<String, Token>::new()))
    {
        return Err(rt::fail("NotSendable", vec![]));
    }
    if !c.inside && !is_public(&c.url.host())? {
        return Err(rt::fail("Unreachable", vec![]));
    }
    Ok(Permitted { call: c.to_owned() })
}

/// whether everybody reaches this host, as far as its spelling says. Who calls where somebody else says must not be led to their own machine, or to what stands beside it. Public is only what is written in one of three ways, for a resolver reads more: `0x7f.1` is 127.0.0.1 to it. A name that is public can lead inside all the same: whoever connects asks that of the address
///
/// Fn `http.is_public`, `http/contract.slg:124`.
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

/// Fn `http.Net.holds`, `http/contract.slg:180`.
pub fn net_holds(n: &Net, address: Int) -> R<bool> {
    Ok(n.first <= address && address <= n.last)
}

/// one as the registries write it, `10.0.0.0/8`; `size` is how many bits an address has here
///
/// Fn `http.net`, `http/contract.slg:183`.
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

/// Fn `http.read_4`, `http/contract.slg:190`.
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
/// Fn `http.read_6`, `http/contract.slg:192`.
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

/// Fn `http.groups`, `http/contract.slg:204`.
pub fn groups(t: &str) -> R<Vec<String>> {
    Ok(if t.is_empty() { Vec::<String>::new() } else { rt::text::split(t, ":")? })
}

/// Fn `http.number`, `http/contract.slg:210`.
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
                    match rt::list::position(
                        digits()?,
                        |d: &String| -> R<bool> {
                            Ok(*d == rt::text::take(&rt::text::drop(t, at), 1))
                        },
                    )? {
                        Opt::Some(x) => x,
                        Opt::None => 0,
                    },
                )
            },
        )?,
        0,
        |n: Int, &digit: &Int| -> R<Int> { rt::int::add(rt::int::mul(n, base)?, digit) },
    )
}

/// a new one, which nobody can guess
///
/// Rule `http.secret`, `http/contract.slg:14`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn secret(m: &mut Machine) -> R<String> {
    rt::undo::atomic(
        m,
        |m| {
            let result: String = format!("whsec_{}", rt::chance::token(m)?.0);
            rt::claim(crate::conform::secret(&result)?, "the result of http.secret")?;
            Ok(result)
        },
    )
}

/// asks another machine and waits for its answer: a 503 is one, and none is `Unreachable`
///
/// Rule `http.call`, `http/contract.slg:46`.
///
/// A pass over a run of it: each step it makes is one atomic step (`rt::task`).
pub fn call(
    m: &mut Machine,
    url: &Url,
    method: Option<Method>,
    body: Option<String>,
    headers: Option<BTreeMap<String, String>>,
    bearer: Option<Opt<Token>>,
    keys: Option<BTreeMap<String, Token>>,
    sign: Option<Opt<String>>,
    inside: Option<bool>,
) -> R<Reply> {
    let method = method.unwrap_or(Method::Post);
    let body = body.unwrap_or_default();
    let headers = headers.unwrap_or_default();
    let bearer = bearer.unwrap_or_default();
    let keys = keys.unwrap_or_default();
    let sign = sign.unwrap_or_default();
    let inside = inside.unwrap_or_default();
    rt::claim(crate::conform::option_secret(&sign)?, "argument `sign` of http.call")?;
    let request: Call = Call::new(
        url.to_owned(),
        Some(method.clone()),
        Some(body.clone()),
        Some(headers.clone()),
        Some(bearer.clone()),
        Some(keys.clone()),
        Some(sign.clone()),
        Some(inside),
    )?;
    let tmp1 = rt::settle(permit(&request))?;
    match &tmp1 {
        Ok(permitted) => {
            rt::task::step(
                m,
                0,
                |m| {
                    let tmp3 = permitted.to_owned();
                    rt::task::send(
                        m,
                        Some("Unreachable"),
                        |m| crate::machine::http_send(m, tmp3.clone()),
                    )
                },
            )?;
            return rt::task::step(
                m,
                1,
                |m| {
                    let tmp4 = permitted.to_owned();
                    rt::task::send(
                        m,
                        Some("Unreachable"),
                        |m| crate::machine::http_answer(m, tmp4.clone()),
                    )
                },
            );
        }
        Err(tmp5) if tmp5.name == "Unreachable" => {
            {
                let kept1: Refused = Refused::Inside;
                rt::task::step(
                    m,
                    2,
                    |m| rt::task::send(
                        m,
                        Some("Unreachable"),
                        |m| crate::machine::http_refuse(
                            m,
                            request.clone(),
                            kept1.clone(),
                        ),
                    ),
                )?
            };
        }
        Err(_) => {
            {
                let kept2: Refused = Refused::Malformed;
                rt::task::step(
                    m,
                    3,
                    |m| rt::task::send(
                        m,
                        Some("Unreachable"),
                        |m| crate::machine::http_refuse(
                            m,
                            request.clone(),
                            kept2.clone(),
                        ),
                    ),
                )?
            };
        }
    }
    Err(rt::fail("Unreachable", vec![]))
}
