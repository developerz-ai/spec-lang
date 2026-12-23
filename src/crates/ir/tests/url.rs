//! `Address` against the test data of the URL standard, `vectors/urltestdata.json`: every row of it.
//!
//! A row is a text, sometimes the base it stands on, and what the standard makes of it: a failure, or the address with
//! its parts. A `Url` never stands on a base, so of a row with one only what comes out is asked: it has to read as itself.

#![allow(clippy::panic)]

use spec_lang_ir::Address;
use spec_lang_ir::url::NoAddress;
use spec_lang_wire::Json;

const ROWS: &str = include_str!("../vectors/urltestdata.json");

/// The names under which a row has the parts, in the order of [`parts`].
const PARTS: [&str; 10] =
    ["href", "protocol", "username", "password", "host", "hostname", "port", "pathname", "search", "hash"];

fn parts(a: &Address) -> [String; 10] {
    let host = a.host.clone().unwrap_or_default();
    let port = a.port.map_or(String::new(), |n| n.to_string());
    let both = if port.is_empty() { host.clone() } else { format!("{host}:{port}") };
    // The standard's interface does not tell `?` with nothing behind it from no `?`; `href` does.
    let after = |sign: &str, t: &Option<String>| match t.as_deref() {
        None | Some("") => String::new(),
        Some(t) => format!("{sign}{t}"),
    };
    let (query, fragment) = (after("?", &a.query), after("#", &a.fragment));
    let (scheme, path) = (format!("{}:", a.scheme), a.path.to_string());
    [a.to_string(), scheme, a.user.clone(), a.password.clone(), both, host, port, path, query, fragment]
}

#[test]
fn every_row_of_the_standard_holds() {
    let all = Json::parse(ROWS).unwrap_or_else(|e| panic!("{e:?}"));
    let rows: Vec<&Json> = all.as_arr().into_iter().flatten().filter(|r| r.as_obj().is_some()).collect();
    let (mut asked, mut unicode, mut wrong) = (0, Vec::new(), Vec::new());
    for row in &rows {
        let text = |name: &str| row.get(name).and_then(Json::as_str);
        let input = text("input").unwrap_or_default();
        let want = text("href").map(|_| PARTS.map(|part| text(part).unwrap_or_default().to_string()));
        // What fails on a base fails without one.
        let given = if text("base").is_none() || want.is_none() { Some(input) } else { None };
        for text in given.into_iter().chain(want.as_ref().map(|w| w[0].as_str())) {
            asked += 1;
            match (Address::read(text), &want) {
                (Err(NoAddress::Unicode), _) => unicode.push(text.to_string()),
                (Err(NoAddress::Wrong(_)), None) => {}
                (Ok(a), Some(want)) if parts(&a) == *want => {}
                (got, _) => wrong.push(format!("{text:?} is {got:?}, not {want:?}")),
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {asked}:\n{}", wrong.len(), wrong.join("\n"));
    assert_eq!((rows.len(), asked, unicode.len()), (987, 1385, 58));
    // Nothing else is put aside as such a name.
    let named = |t: &String| !t.is_ascii() || t.to_ascii_lowercase().contains("xn--") || t.contains('%');
    assert!(unicode.iter().all(named), "{unicode:?}");
}

/// What the standard says and its rows have no case for.
#[test]
fn so_do_these() {
    let read = |t: &str| Address::read(t).ok().map(|a| a.to_string());
    assert_eq!(read("file:///C:/..").as_deref(), Some("file:///C:/"));
    assert_eq!(read("file:///C:/../../a").as_deref(), Some("file:///C:/a"));
    assert_eq!(read("https://[0000a::]/"), None);
    assert_eq!(read("https://[1:2:3:4:5:6:7::]/").as_deref(), Some("https://[1:2:3:4:5:6:7:0]/"));
}

#[test]
fn a_url_is_written_in_one_way_and_has_a_host() {
    let form = |t: &str| match Address::as_written(t) {
        Ok(_) => "itself".to_string(),
        Err((_, form)) => form.unwrap_or_else(|| "none".into()),
    };
    assert_eq!(form("https://a.example/"), "itself");
    assert_eq!(form("postgres://ada:pw@db.example:5432/shop"), "itself");
    assert_eq!(form("https://a.example"), "https://a.example/");
    assert_eq!(form("HTTPS://A.example:443/x/../y z"), "https://a.example/y%20z");
    assert_eq!(form("http://127.1/"), "http://127.0.0.1/");
    for none in ["a.example", "/a", "", "mailto:a@b.example", "file:///tmp", "data:,x", "https://"] {
        assert_eq!(form(none), "none", "{none}");
    }
}
