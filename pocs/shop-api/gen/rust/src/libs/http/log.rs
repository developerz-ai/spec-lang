//! A line for each request on standard error. It has no value that somebody sent but who they are, so none with a label.

use super::answer::{Answer, quoted};
use crate::libs::cli::shell::emit;
use crate::libs::cli_waits::clock::moment;
use crate::rt::time::Time;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// What is known of a request when it is answered.
#[derive(Debug)]
pub struct Asked {
    pub at: SystemTime,
    pub method: String,
    /// The path as the program has it, and what that calls.
    pub route: Option<(&'static str, &'static str)>,
    /// The caller, as JSON.
    pub by: Option<String>,
    /// The code of a stop: `E-CLAIM`.
    pub stop: Option<&'static str>,
}

pub fn note(asked: &Asked, answer: &Answer, took: Duration) {
    let since = asked.at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let at = moment(Time(i128::try_from(since).unwrap_or(0)));
    let mut out = format!("{{\"at\":\"{at}\",\"method\":{}", quoted(&asked.method));
    let mut member = |name: &str, json: Option<String>| {
        out.extend(json.map(|json| format!(",\"{name}\":{json}")));
    };
    member("path", asked.route.map(|(path, _)| quoted(path)));
    member("call", asked.route.map(|(_, call)| quoted(call)));
    member("by", asked.by.clone());
    member("status", Some(answer.status.to_string()));
    member("error", answer.error.as_deref().map(quoted));
    member("stop", asked.stop.map(quoted));
    member("ms", Some(format!("{:.1}", took.as_secs_f64() * 1000.0)));
    out.push_str("}\n");
    emit(&mut std::io::stderr(), &out);
}
