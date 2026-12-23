//! The protocol: which version a request speaks, and what a method answers in it.

use crate::tools::Tools;
use spec_lang_wire::rpc::{Fault, Service};
use spec_lang_wire::{Json, Object};

/// Each request says its version and what its client can.
const STATELESS: &str = "2026-07-28";
/// `initialize` says both for the life of the process.
const HANDSHAKE: &str = "2025-11-25";

const VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
const SERVER: &str = "io.modelcontextprotocol/serverInfo";
const UNSUPPORTED_VERSION: i64 = -32022;

/// How long a client may keep the list of tools: it is a part of this binary.
const FRESH_MS: u32 = 3_600_000;

const INSTRUCTIONS: &str = include_str!("instructions.md");

pub(crate) struct Server {
    tools: Tools,
    /// A client has shaken hands, so requests that say no version speak [`HANDSHAKE`].
    greeted: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Era {
    Stateless,
    Handshake,
}

impl Server {
    pub(crate) fn new(tools: Tools) -> Server {
        Server { tools, greeted: false }
    }

    fn era(&self, method: &str, params: &Object) -> Result<Era, Fault> {
        let meta = params.get("_meta").and_then(Json::as_obj);
        let versions = || Json::from_iter([STATELESS, HANDSHAKE]);
        match meta.and_then(|m| m.get(VERSION)).map(|v| v.as_str().unwrap_or_default()) {
            Some(STATELESS) => match meta.and_then(|m| m.get(CAPABILITIES)).and_then(Json::as_obj) {
                Some(_) => Ok(Era::Stateless),
                None => Err(Fault::new(Fault::PARAMS, format!("`_meta` has no `{CAPABILITIES}`"))),
            },
            Some(HANDSHAKE) => Ok(Era::Handshake),
            Some(other) => {
                let data = Object::new().set("supported", versions()).set("requested", other);
                let fault = Fault::new(UNSUPPORTED_VERSION, "Unsupported protocol version");
                Err(Fault { data: Some(data.into()), ..fault })
            }
            None if self.greeted || ["initialize", "ping"].contains(&method) => Ok(Era::Handshake),
            None => {
                let why = format!("`_meta` has no `{VERSION}`: it is {STATELESS}; or begin with `initialize`");
                Err(Fault::new(Fault::PARAMS, why))
            }
        }
    }

    fn call(&mut self, params: &Object) -> Result<Object, Fault> {
        let name = params.get("name").and_then(Json::as_str).unwrap_or_default();
        let arguments = match params.get("arguments") {
            None => Object::new(),
            Some(given) => {
                given.as_obj().cloned().ok_or_else(|| Fault::new(Fault::PARAMS, "`arguments` is an object"))?
            }
        };
        let called = self
            .tools
            .call(name, &arguments)
            .ok_or_else(|| Fault::new(Fault::PARAMS, format!("Unknown tool: {name}")))?;
        let text = called.said.as_str().map_or_else(|| called.said.to_string(), str::to_string);
        let content = Object::new().set("type", "text").set("text", text);
        Ok(Object::new()
            .set("content", Json::from_iter([content]))
            .set_opt("structuredContent", called.said.as_obj().cloned())
            .set("isError", called.failed))
    }
}

fn server_info() -> Object {
    Object::new().set("name", "spec-lang").set("version", env!("CARGO_PKG_VERSION"))
}

fn capabilities() -> Object {
    Object::new().set("tools", Object::new())
}

impl Service for Server {
    const CANCEL: (&'static str, &'static str) = ("notifications/cancelled", "requestId");

    fn cancelled() -> Option<Fault> {
        None
    }

    fn request(&mut self, method: &str, params: &Object) -> Result<Json, Fault> {
        let era = self.era(method, params)?;
        let cached = |result: Object| result.set("ttlMs", FRESH_MS).set("cacheScope", "public");
        let result = match (era, method) {
            (Era::Handshake, "initialize") => {
                self.greeted = true;
                // Whatever version was asked for: a client that does not speak this one ends the connection.
                Object::new()
                    .set("protocolVersion", HANDSHAKE)
                    .set("capabilities", capabilities())
                    .set("serverInfo", server_info())
                    .set("instructions", INSTRUCTIONS)
            }
            (Era::Handshake, "ping") => Object::new(),
            (Era::Handshake, "tools/list") => Object::new().set("tools", Tools::list()),
            (Era::Stateless, "server/discover") => {
                let versions = Json::from_iter([STATELESS, HANDSHAKE]);
                cached(Object::new().set("supportedVersions", versions).set("capabilities", capabilities()))
                    .set("instructions", INSTRUCTIONS)
            }
            (Era::Stateless, "tools/list") => cached(Object::new().set("tools", Tools::list())),
            (_, "tools/call") => self.call(params)?,
            _ => return Err(Fault::no_method(method)),
        };
        Ok(match era {
            Era::Handshake => result.into(),
            Era::Stateless => {
                let meta = Object::new().set(SERVER, server_info());
                result.set("resultType", "complete").set("_meta", meta).into()
            }
        })
    }

    /// None of them asks for anything.
    fn notified(&mut self, _: &str, _: &Object) -> Vec<Json> {
        Vec::new()
    }
}
