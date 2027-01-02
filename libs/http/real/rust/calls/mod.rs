//! What a task asks of another machine by `http.call`. `libs/http/README.md`, "How a call leaves", says it for every language.
//! Only an app that calls somebody has this, and the crates that it needs.

mod address;
mod base64;
mod client;
mod reply;

use crate::libs::cli::shell::emit;
use crate::libs::cli::store::json::text;
use crate::libs::cli_waits::clock::moment;
use crate::rt::Int;
use crate::rt::data::Data;
use crate::rt::live::Key;
use crate::rt::time::Time;
use aws_lc_rs::{digest, hmac};
use client::Request;
use std::io;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// No reply came, for the reason that this word says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Lost(&'static str);

/// The value of the operation, or nothing where the call was lost.
pub fn call(name: &str, key: &Key, args: Vec<Data>) -> Option<Data> {
    let began = Instant::now();
    let mut args = args.into_iter();
    let request = args.next()?;
    let call = Call::of(if name == "http.refuse" { request } else { permitted(request)? })?;
    let done = match (name, args.next()) {
        // It is over at once and nothing leaves by it, so whoever is killed before `http.answer` has asked nobody.
        ("http.send", _) => Ok(Data::Unit),
        ("http.refuse", Some(Data::Variant("Inside", _))) => Err(Lost("inside")),
        ("http.refuse", _) => Err(Lost("request")),
        _ => call.request(&id(key)).and_then(|request| client::exchange(&request, client::by_system)).map(|reply| {
            Data::Record(vec![("status", Data::Int(Int::from(reply.status))), ("body", Data::Text(reply.body))])
        }),
    };
    done.map_err(|Lost(why)| tell(&call, key, why, began.elapsed())).ok()
}

/// The call that a `Permitted` has.
fn permitted(data: Data) -> Option<Data> {
    let Data::Record(parts) = data else { return None };
    parts.into_iter().next().map(|(_, call)| call)
}

/// What contract.slg says of a `Call`, in its order there.
struct Call {
    url: String,
    method: &'static str,
    body: String,
    headers: Vec<(String, String)>,
    bearer: Option<String>,
    keys: Vec<(String, String)>,
    signed: Option<String>,
    is_inside: bool,
}

impl Call {
    fn of(data: Data) -> Option<Call> {
        let Data::Record(parts) = data else { return None };
        let mut parts = parts.into_iter().map(|(_, part)| part);
        let mut part = || parts.next();
        Some(Call {
            url: words(part()?)?,
            method: match part()? {
                Data::Variant("Get", _) => "GET",
                Data::Variant("Post", _) => "POST",
                Data::Variant("Put", _) => "PUT",
                Data::Variant("Patch", _) => "PATCH",
                Data::Variant("Delete", _) => "DELETE",
                _ => return None,
            },
            body: words(part()?)?,
            headers: pairs(part()?)?,
            bearer: maybe(part()?)?,
            keys: pairs(part()?)?,
            signed: maybe(part()?)?,
            is_inside: matches!(part()?, Data::Bool(true)),
        })
    }

    /// What `permit` of `libs/http/contract.slg` asks of all but the host, once more where a request leaves: whoever comes
    /// here by another way writes no header line of their own and sends no secret in the clear.
    /// `scripts/strangers/requests.ts` asks both the same.
    fn may_leave(&self) -> bool {
        let to = Address::of(&self.url);
        let is_plain = to.scheme == "http";
        let mut names: Vec<_> =
            self.headers.iter().chain(&self.keys).map(|(name, _)| name.to_ascii_lowercase()).collect();
        let is_name = |name: &String| {
            let is_sign = |b: u8| b.is_ascii_alphanumeric() || b"!#$%&'*+.^_`|~-".contains(&b);
            !name.is_empty() && name.bytes().all(is_sign) && !OWN.contains(&name.as_str())
        };
        let is_open = |(name, value): &(String, String)| {
            !SECRET.iter().any(|secret| name.eq_ignore_ascii_case(secret)) && is_value(value)
        };
        let mut tokens = self.keys.iter().map(|(_, token)| token).chain(&self.bearer).peekable();
        let is_shut = !is_plain || self.is_inside || tokens.peek().is_none();
        let are_names = names.iter().all(is_name);
        let given = names.len();
        names.sort_unstable();
        names.dedup();
        (is_plain || to.scheme == "https")
            && !to.all.contains('@')
            && (self.method != "GET" || self.body.is_empty())
            && are_names
            && names.len() == given
            && self.headers.iter().all(is_open)
            && tokens.all(|token| is_sendable(token))
            && is_shut
    }

    /// What leaves, or why it may not.
    fn request(&self, id: &str) -> Result<Request, Lost> {
        if !self.may_leave() {
            return Err(Lost("request"));
        }
        let to = Address::of(&self.url);
        // Before a name is looked up, and before a proxy is asked, who looks it up itself.
        if !self.is_inside && !address::is_public_host(to.host) {
            return Err(Lost("inside"));
        }
        let is_secure = to.scheme == "https";
        let own: Vec<_> = self.headers.iter().chain(&self.keys).cloned().collect();
        let mut headers = self.said(id, &own).ok_or(Lost("request"))?;
        headers.extend(own);
        Ok(Request {
            method: self.method,
            is_secure,
            host: to.host.to_string(),
            port: to.port.unwrap_or(if is_secure { 443 } else { 80 }),
            target: to.target.to_string(),
            headers,
            body: self.body.clone(),
            is_inside: self.is_inside,
        })
    }

    /// What the runtime says itself, but where the program has said it.
    fn said(&self, id: &str, own: &[(String, String)]) -> Option<Vec<(String, String)>> {
        let given =
            |name: &str| own.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str());
        let line = |name: &str, value: String| (name.to_string(), value);
        let mut all = vec![line("User-Agent", "spec-lang".into())];
        if self.method != "GET" {
            if !self.body.is_empty() {
                all.push(line("Content-Type", "text/plain; charset=utf-8".into()));
            }
            all.push(line("Content-Length", self.body.len().to_string()));
            all.push(line("Idempotency-Key", id.into()));
        }
        all.retain(|(name, _)| given(name).is_none());
        all.insert(0, line("Connection", "close".into()));
        all.extend(self.bearer.iter().map(|token| line("Authorization", format!("Bearer {token}"))));
        if let Some(secret) = &self.signed {
            let name = given("idempotency-key").unwrap_or(id);
            let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let key = base64::read(secret.strip_prefix("whsec_")?)?;
            let key = hmac::Key::new(hmac::HMAC_SHA256, &key);
            let signature = hmac::sign(&key, format!("{name}.{seconds}.{}", self.body).as_bytes());
            all.push(line("Webhook-Id", name.into()));
            all.push(line("Webhook-Timestamp", seconds.to_string()));
            all.push(line("Webhook-Signature", format!("v1,{}", base64::written(signature.as_ref()))));
        }
        Some(all)
    }
}

fn words(data: Data) -> Option<String> {
    if let Data::Text(text) = data { Some(text) } else { None }
}

fn maybe(data: Data) -> Option<Option<String>> {
    match data {
        Data::None => Some(None),
        Data::Some(some) => words(*some).map(Some),
        _ => None,
    }
}

fn pairs(data: Data) -> Option<Vec<(String, String)>> {
    let Data::Map(entries) = data else { return None };
    entries.into_iter().map(|(key, value)| Some((words(key)?, words(value)?))).collect()
}

/// What stands here, or says who asks, or would change where the request ends: no name that a program gives.
const OWN: [&str; 13] = [
    "host",
    "connection",
    "content-length",
    "transfer-encoding",
    "accept-encoding",
    "expect",
    "te",
    "trailer",
    "upgrade",
    "proxy-authorization",
    "webhook-id",
    "webhook-timestamp",
    "webhook-signature",
];

/// These carry a secret, so they come from `bearer` and `keys`.
const SECRET: [&str; 2] = ["authorization", "cookie"];

/// What a value may have: nothing, or printable ASCII with tabs and spaces inside it.
fn is_value(value: &str) -> bool {
    value.trim_matches([' ', '\t']) == value && value.bytes().all(|b| b == b'\t' || (b' '..=b'~').contains(&b))
}

/// What a token may have in a header: printable ASCII, and no space at an end, which nobody would read.
fn is_sendable(token: &str) -> bool {
    !token.is_empty() && token.trim_matches(' ') == token && token.bytes().all(|b| (b' '..=b'~').contains(&b))
}

/// The parts of an address, which a `Url` writes in one way.
struct Address<'a> {
    scheme: &'a str,
    /// What stands between the scheme and the path, a name and a password too.
    all: &'a str,
    /// The host and the port.
    at: &'a str,
    host: &'a str,
    port: Option<u16>,
    /// The path and the query.
    target: &'a str,
}

impl Address<'_> {
    fn of(url: &str) -> Address<'_> {
        let (scheme, rest) = url.split_once("://").unwrap_or(("", url));
        let rest = rest.split('#').next().unwrap_or_default();
        let (all, target) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
        // One with a name and a password in it does not leave, but the line that says so has its host.
        let at = all.rsplit('@').next().unwrap_or_default();
        let (host, port) = match at.rsplit_once(':') {
            Some((host, port)) if !at.ends_with(']') => (host, port.parse().ok()),
            _ => (at, None),
        };
        Address { scheme, all, at, host, port, target }
    }
}

/// The same each time this step of this run is asked again, and of no other step, run or store.
fn id(key: &Key) -> String {
    let hash = digest::digest(&digest::SHA256, format!("{}/{}", key.store, key.run).as_bytes());
    hash.as_ref().iter().take(16).map(|byte| format!("{byte:02x}")).collect()
}

/// Why no reply came, for whoever runs the app. No path, no query, no header and no body: each may be a secret.
fn tell(call: &Call, key: &Key, why: &str, took: Duration) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let at = moment(Time(Int::try_from(now).unwrap_or(0)));
    let to = Address::of(&call.url);
    let task = key.run.split('/').next().unwrap_or_default();
    let mut out = format!("{{\"at\":\"{at}\"");
    for (name, value) in
        [("calls", format!("{}://{}", to.scheme, to.at)), ("task", task.into()), ("key", id(key)), ("why", why.into())]
    {
        out += &format!(",\"{name}\":");
        text(&mut out, &value);
    }
    out += &format!(",\"ms\":{:.1}}}\n", took.as_secs_f64() * 1000.0);
    emit(&mut io::stderr(), &out);
}
