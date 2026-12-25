//! What a request says, before anything runs: the arguments of a call, or the answer that it is wrong.

use super::answer::{Answer, bad};
use super::routes::{Asked, Caller, KeyIn, Place, decoded};
use super::wire::Head;
use crate::libs::cli::store::json::{self, Json, Problem, Reading};
use crate::rt::data::{Data, Shape, Ty};
use std::collections::HashMap;

/// The path of a request, and what stands behind its `?`. `.` and `..` lead where a browser takes them.
pub fn target(target: &str) -> (String, &str) {
    let target = target.split('#').next().unwrap_or_default();
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut parts: Vec<&str> = Vec::new();
    let mut all = path.split(['/', '\\']).skip(1).peekable();
    while let Some(part) = all.next() {
        let is_last = all.peek().is_none();
        match part.to_ascii_lowercase().replace("%2e", ".").as_str() {
            "." if is_last => parts.push(""),
            "." => {}
            ".." => {
                parts.pop();
                if is_last {
                    parts.push("");
                }
            }
            _ => parts.push(part),
        }
    }
    (format!("/{}", parts.join("/")), query)
}

/// What a request carries, as it came: a body that is read takes many times its bytes, so it is while its call is made,
/// and no other then.
#[derive(Debug)]
pub struct Sent {
    pub path: Vec<(&'static str, String)>,
    pub query: String,
    pub body: Vec<u8>,
}

/// The same, each by its name.
struct Said<'a> {
    path: &'a [(&'static str, String)],
    query: Vec<(String, Vec<String>)>,
    body: Vec<(String, Json)>,
}

/// The arguments of the call but for the caller, by their places in a list of `size`; one that takes its default is none.
pub fn arguments(params: &[Asked], size: usize, sent: &Sent) -> Result<Vec<Option<Data>>, Answer> {
    let said = &Said { path: &sent.path, query: query(&sent.query)?, body: body(&sent.body)? };
    let is_known = |name: &str, from| params.iter().any(|p| p.param.name == name && p.from == from);
    let query = said.query.iter().map(|(name, _)| (name, Place::Query));
    let body = said.body.iter().map(|(name, _)| (name, Place::Body));
    if let Some((name, _)) = query.chain(body).find(|(name, from)| !is_known(name, *from)) {
        return Err(bad("no parameter of this request", Some(name)));
    }
    let mut out: Vec<Option<Data>> = vec![None; size];
    for p in params {
        out[p.at] = argument(p, said)?;
    }
    Ok(out)
}

fn argument(asked: &Asked, said: &Said<'_>) -> Result<Option<Data>, Answer> {
    let (name, ty) = (asked.param.name, asked.param.ty);
    let worded;
    let given = match asked.from {
        Place::Body => json::member(&said.body, name),
        Place::Path => {
            let word = said.path.iter().find(|(n, _)| *n == name).map_or("", |(_, word)| word);
            worded = word_of(ty, word);
            Some(&worded)
        }
        Place::Query => {
            let words = said.query.iter().find(|(n, _)| n == name).map(|(_, words)| words.as_slice());
            match (&ty.shape, words) {
                (Shape::List(_) | Shape::Set(_), None) if asked.param.has_default => None,
                (Shape::List(of) | Shape::Set(of), words) => {
                    let items = words.unwrap_or_default().iter().map(|w| word_of(of, w)).collect();
                    worded = Json::Array(items);
                    Some(&worded)
                }
                (_, None) => None,
                (_, Some([word])) => {
                    worded = word_of(ty, word);
                    Some(&worded)
                }
                (_, Some(_)) => return Err(bad("given twice", Some(name))),
            }
        }
    };
    match given {
        Some(json) => {
            let read = json::read(json, ty, &Reading::asked(name));
            read.map(Some).map_err(|unfit| bad(&unfit.why, Some(&unfit.at)))
        }
        None if asked.param.has_default => Ok(None),
        None if matches!(ty.shape, Shape::Option(_)) => Ok(Some(Data::None)),
        None => Err(bad(&format!("missing: {}", ty.wanted), Some(name))),
    }
}

/// What a word says for the type: a word for a number is one of JSON, any other is a string.
fn word_of(ty: &Ty, word: &str) -> Json {
    let digits = word.strip_prefix('-').unwrap_or(word);
    let is_whole = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    match &ty.shape {
        Shape::Option(of) => word_of(of, word),
        Shape::Bool if word == "true" || word == "false" => Json::Bool(word == "true"),
        Shape::Int if word == "0" || is_whole && !digits.starts_with('0') => Json::Number(word.to_string()),
        _ => Json::Text(word.to_string()),
    }
}

/// `?tag=a&tag=b`, by name; a `+` is a space, as a form sends it.
fn query(text: &str) -> Result<Vec<(String, Vec<String>)>, Answer> {
    let mut all: Vec<(String, Vec<String>)> = Vec::new();
    // Where each name stands: whoever asks may have thousands.
    let mut places: HashMap<String, usize> = HashMap::new();
    for pair in text.split('&').filter(|pair| !pair.is_empty()) {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        let read = |t: &str| decoded(t.replace('+', " ").as_bytes());
        let (Some(name), Some(value)) = (read(name), read(value)) else {
            return Err(bad("the query string is not UTF-8, percent-encoded", None));
        };
        let at = *places.entry(name.clone()).or_insert(all.len());
        match all.get_mut(at) {
            Some((_, values)) => values.push(value),
            None => all.push((name, vec![value])),
        }
    }
    Ok(all)
}

/// The members of a body; one that is not there has none.
fn body(bytes: &[u8]) -> Result<Vec<(String, Json)>, Answer> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    if std::str::from_utf8(bytes).is_err() {
        return Err(bad("the body is not UTF-8", None));
    }
    match json::parse(bytes) {
        Ok(Json::Object(members)) => Ok(members),
        Ok(_) => Err(bad("the body is not a JSON object", None)),
        Err(Problem::Syntax) => Err(bad("the body is not JSON", None)),
        Err(Problem::Duplicate) => Err(bad("an object of the body has a key twice", None)),
        Err(Problem::Deep) => Err(bad("the body has more than 64 arrays and objects one in another", None)),
    }
}

pub fn is_json(kind: Option<&str>) -> bool {
    let bare = |part: &str| part.trim_matches([' ', '\t']).to_ascii_lowercase();
    let kind = kind.unwrap_or_default();
    let Some((kind, more)) = kind.split_once(';') else { return bare(kind) == "application/json" };
    let Some((name, value)) = more.split_once('=') else { return false };
    let is_utf8 = matches!(bare(value).as_str(), "utf-8" | "\"utf-8\"");
    bare(kind) == "application/json" && bare(name) == "charset" && is_utf8
}

// ---- who asks ----

/// The first caller whose key the request has, by its number, and that key.
pub fn key<P>(callers: &[Caller<P>], head: &Head) -> Option<(usize, String)> {
    callers.iter().enumerate().find_map(|(i, caller)| Some((i, key_in(caller.key, head)?)))
}

fn key_in(key: KeyIn, head: &Head) -> Option<String> {
    let is_token = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~+/=".contains(&b));
    match key {
        KeyIn::Bearer => {
            let said = head.header("authorization")?;
            let (scheme, key) = said.split_once(' ')?;
            let key = key.trim_start_matches(' ');
            (scheme.eq_ignore_ascii_case("bearer") && is_token(key)).then(|| key.to_string())
        }
        KeyIn::Cookie(name) => {
            let said = head.headers.iter().filter(|(n, _)| n == "cookie").flat_map(|(_, pairs)| pairs.split(';'));
            let of = |pair: &str| pair.trim().strip_prefix(name)?.strip_prefix('=').map(str::to_string);
            let mut all = said.filter_map(of);
            let (value, other) = (all.next()?, all.next());
            let is_value = |b: u8| b.is_ascii_graphic() && !b"\",;\\".contains(&b);
            // One that stands twice was put there by somebody else.
            (other.is_none() && !value.is_empty() && value.bytes().all(is_value)).then_some(value)
        }
        KeyIn::Header(name) => {
            let value = head.header(&name.to_ascii_lowercase())?;
            (!value.is_empty() && value.bytes().all(|b| b == b' ' || b.is_ascii_graphic())).then_some(value)
        }
    }
}

/// A browser says of which site the page is that sends it.
pub fn is_of_another_site(head: &Head) -> bool {
    let host = head.header("host");
    let own = |origin: String| {
        let site = origin.strip_prefix("https://").or_else(|| origin.strip_prefix("http://")).unwrap_or(&origin);
        host.as_deref() == Some(site)
    };
    head.header("origin").is_some_and(|origin| !own(origin))
}

#[cfg(test)]
mod tests {
    use super::{Sent, arguments, is_json, target};
    use std::time::{Duration, Instant};

    #[test]
    fn a_path_leads_nowhere_but_down() {
        let to = |t: &'static str| target(t).0;
        assert_eq!(to("/a/b?x=../c"), "/a/b");
        assert_eq!(to("/a/../b"), "/b");
        assert_eq!(to("/../../etc/passwd"), "/etc/passwd");
        assert_eq!(to("/a/%2e%2E/b/./c/."), "/b/c/");
        assert_eq!(to("/a/%2f../b"), "/a/%2f../b");
        assert_eq!(to("/a\\..\\b#c"), "/b");
        assert_eq!(to("/"), "/");
        assert_eq!(target("/a?b=1#c"), ("/a".to_string(), "b=1"));
    }

    /// Far more than a head has room for, so that a second look at all names for each of them takes minutes.
    #[test]
    fn a_name_of_a_query_costs_the_same_behind_many() {
        let names: Vec<String> = (0..200_000).map(|i| format!("n{i}")).collect();
        let began = Instant::now();
        for query in [names.join("&"), "n&".repeat(names.len())] {
            assert!(arguments(&[], 0, &Sent { path: Vec::new(), query, body: Vec::new() }).is_err());
        }
        assert!(began.elapsed() < Duration::from_secs(10), "{:?}", began.elapsed());
    }

    #[test]
    fn a_body_says_that_it_is_json() {
        for good in ["application/json", "Application/JSON; charset=\"UTF-8\"", "application/json ; charset = utf-8 "] {
            assert!(is_json(Some(good)), "{good}");
        }
        let others = ["application/json;", "application/json; char set=utf-8", "application/json; charset=u\"tf-8"];
        let spoilt = ["application/json\u{a0}", "application/json; charset=\"utf-8"];
        let none = ["text/plain", "application/json; charset=latin1", "application/jsonp", ""];
        for bad in none.into_iter().chain(others).chain(spoilt) {
            assert!(!is_json(Some(bad)), "{bad}");
        }
        assert!(!is_json(None));
    }
}
