//! The methods of the protocol.

use crate::checks::NEWS;
use crate::navigate::{Word, hover_type, word};
use crate::workspace::{Doc, Workspace};
use crate::{complete, diagnose, lens, outline, place, uri};
use spec_lang_cache::Store;
use spec_lang_wire::rpc::{Fault, Service, notification};
use spec_lang_wire::{Json, Object};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

const NOT_INITIALIZED: i64 = -32002;
const CANCELLED: i64 = -32800;
/// The request is well formed, and cannot be done: the editor shows why.
const FAILED: i64 = -32803;

pub(crate) struct Server {
    workspace: Workspace,
    phase: Phase,
    /// What the client says it can do.
    client: Object,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    New,
    Serving,
    ShutDown,
    /// After `exit`, and whether `shutdown` came before it.
    Over {
        shut_down: bool,
    },
}

impl Server {
    /// What is sent through `tell` comes back to it as a message.
    pub(crate) fn new(store: Store, tell: Sender<Option<String>>) -> Server {
        Server { workspace: Workspace::new(store, tell), phase: Phase::New, client: Object::new() }
    }

    pub(crate) fn was_shut_down(&self) -> bool {
        matches!(self.phase, Phase::ShutDown | Phase::Over { shut_down: true })
    }

    fn initialize(&mut self, params: &Object) -> Json {
        self.client = params.get("capabilities").and_then(Json::as_obj).cloned().unwrap_or_default();
        let folders = params.get("workspaceFolders").and_then(Json::as_arr).unwrap_or_default();
        let folders = folders.iter().filter_map(|f| text(f, "uri"));
        self.workspace.folders = folders.filter_map(uri::path).collect();
        if self.workspace.folders.is_empty() {
            self.workspace.folders.extend(params.get("rootUri").and_then(Json::as_str).and_then(uri::path));
        }
        self.phase = Phase::Serving;
        let info = Object::new().set("name", "spec-lang").set("version", env!("CARGO_PKG_VERSION"));
        Object::new().set("capabilities", capabilities()).set("serverInfo", info).into()
    }

    /// Whether the client can do what this path of its capabilities names.
    fn can(&self, path: &[&str]) -> Option<&Json> {
        let (first, rest) = path.split_first()?;
        rest.iter().try_fold(self.client.get(first)?, |j, key| j.get(key))
    }

    /// The document of a request, and the byte its position is.
    fn at<'a>(&self, params: &'a Object) -> Option<(&'a str, u32)> {
        let uri = document(params)?;
        Some((uri, place::offset(&self.workspace.doc(uri)?.text, params.get("position")?)?))
    }

    fn word(&self, params: &Object) -> Option<Word<'_>> {
        let (uri, offset) = self.at(params)?;
        word(&self.workspace, uri, offset)
    }

    fn rename(&self, params: &Object) -> Result<Json, Fault> {
        let failed = |why: String| Fault::new(FAILED, why);
        let to = params.get("newName").and_then(Json::as_str).unwrap_or_default();
        let word = self.word(params).ok_or_else(|| failed("no name of the program stands here".into()))?;
        word.rename(&self.workspace, to).map_err(failed)
    }

    fn actions(&self, doc: &Doc, params: &Object) -> Json {
        let bound = |key: &str| place::offset(&doc.text, params.get("range")?.get(key)?);
        match (bound("start"), bound("end")) {
            (Some(lo), Some(hi)) => diagnose::actions(&self.workspace, doc, lo, hi),
            _ => Json::Null,
        }
    }

    /// What the editor is to show of a project.
    fn publish(&mut self, dir: &Path) -> Vec<Json> {
        let wrong = self.workspace.wrong(dir);
        let of_file = |(path, found): (PathBuf, Vec<&diagnose::Found>)| {
            let all: Json = found.iter().map(|f| f.diagnostic.clone()).collect();
            (path, all)
        };
        let files: Vec<(PathBuf, Json)> = wrong.into_iter().map(of_file).collect();
        let message = |(path, all): (PathBuf, Json)| {
            let uri = self.workspace.text(&path).map_or_else(|| uri::uri(&path), |(uri, _)| uri);
            notification("textDocument/publishDiagnostics", Object::new().set("uri", uri).set("diagnostics", all))
        };
        files.into_iter().map(message).collect()
    }
}

fn capabilities() -> Object {
    let sync = Object::new()
        .set("openClose", true)
        // The whole text each time: a project is read whole too.
        .set("change", 1)
        .set("save", Object::new().set("includeText", false));
    Object::new()
        .set("positionEncoding", "utf-16")
        .set("textDocumentSync", sync)
        .set("hoverProvider", true)
        .set("definitionProvider", true)
        .set("referencesProvider", true)
        .set("documentSymbolProvider", true)
        .set("documentFormattingProvider", true)
        .set("renameProvider", Object::new().set("prepareProvider", true))
        .set("codeLensProvider", Object::new())
        .set("executeCommandProvider", Object::new().set("commands", Json::from_iter([lens::RUN])))
        .set("codeActionProvider", Object::new().set("codeActionKinds", Json::from_iter(["quickfix"])))
        .set("completionProvider", Object::new().set("triggerCharacters", Json::from_iter([".", "@"])))
}

fn text<'a>(json: &'a Json, key: &str) -> Option<&'a str> {
    json.get(key)?.as_str()
}

fn document(params: &Object) -> Option<&str> {
    text(params.get("textDocument")?, "uri")
}

impl Service for Server {
    const CANCEL: (&'static str, &'static str) = ("$/cancelRequest", "id");

    fn cancelled() -> Option<Fault> {
        Some(Fault::new(CANCELLED, "taken back"))
    }

    fn request(&mut self, method: &str, params: &Object) -> Result<Json, Fault> {
        match (self.phase, method) {
            (Phase::New, "initialize") => return Ok(self.initialize(params)),
            (Phase::New, _) => return Err(Fault::new(NOT_INITIALIZED, "begin with `initialize`")),
            (Phase::Serving, "shutdown") => {
                self.phase = Phase::ShutDown;
                return Ok(Json::Null);
            }
            (Phase::Serving, _) => {}
            _ => return Err(Fault::new(Fault::REQUEST, "the server is shut down")),
        }
        // An answer is about the texts the editor has now. What is found on the way is published with the next work.
        self.workspace.catch_up();
        let doc = document(params).and_then(|uri| self.workspace.doc(uri));
        let answer = match method {
            "textDocument/hover" => self.word(params).and_then(|word| word.hover(&self.workspace)).or_else(|| {
                let (uri, offset) = self.at(params)?;
                hover_type(&self.workspace, uri, offset)
            }),
            "textDocument/codeLens" => doc.map(|doc| lens::lenses(&self.workspace, doc)),
            "workspace/executeCommand" => {
                self.run_checks(params).map_err(|why| Fault::new(FAILED, why))?;
                None
            }
            "textDocument/definition" => self.word(params).and_then(|word| word.definition(&self.workspace)),
            "textDocument/references" => {
                let context = params.get("context").and_then(|c| c.get("includeDeclaration"));
                let with_declaration = context.and_then(Json::as_bool).unwrap_or(true);
                match self.word(params).map(|word| word.references(&self.workspace, with_declaration)) {
                    Some(found) => Some(found.map_err(|why| Fault::new(FAILED, why))?),
                    None => None,
                }
            }
            "textDocument/prepareRename" => self.word(params).and_then(|word| word.to_rename(&self.workspace)),
            "textDocument/rename" => Some(self.rename(params)?),
            "textDocument/completion" => {
                self.at(params).map(|(uri, offset)| complete::offers(&self.workspace, uri, offset))
            }
            "textDocument/codeAction" => doc.map(|doc| self.actions(doc, params)),
            "textDocument/documentSymbol" => doc.map(|doc| outline::symbols(&doc.text)),
            "textDocument/formatting" => doc.map(|doc| outline::laid_out(&doc.text)),
            _ => return Err(Fault::no_method(method)),
        };
        Ok(answer.unwrap_or(Json::Null))
    }

    fn notified(&mut self, method: &str, params: &Object) -> Vec<Json> {
        if method == "exit" {
            self.phase = Phase::Over { shut_down: self.phase == Phase::ShutDown };
        }
        if self.phase != Phase::Serving {
            return Vec::new();
        }
        let uri = document(params).unwrap_or_default();
        match method {
            "initialized" => return self.watch(),
            "textDocument/didOpen" => {
                let opened = params.get("textDocument").and_then(|d| text(d, "text"));
                self.workspace.set(uri, opened.unwrap_or_default(), true);
            }
            "textDocument/didChange" => {
                let changes = params.get("contentChanges").and_then(Json::as_arr).unwrap_or_default();
                if let Some(now) = changes.last().and_then(|change| text(change, "text")) {
                    self.workspace.set(uri, now, false);
                }
            }
            "textDocument/didSave" => self.workspace.saved(uri),
            "textDocument/didClose" => self.workspace.close(uri),
            "workspace/didChangeWatchedFiles" => self.workspace.disk_changed(),
            NEWS => self.workspace.hear_of_checks(),
            // Whatever else a client tells is none of this server's concern.
            _ => {}
        }
        Vec::new()
    }

    /// Look at what has changed, once nobody waits for an answer.
    fn work(&mut self) -> Option<Vec<Json>> {
        let worked = self.workspace.work();
        let dirs = self.workspace.to_say();
        if !worked && dirs.is_empty() {
            return None;
        }
        let mut told: Vec<Json> = dirs.iter().flat_map(|dir| self.publish(dir)).collect();
        let refresh = self.can(&["workspace", "codeLens", "refreshSupport"]);
        if !dirs.is_empty() && refresh.and_then(Json::as_bool) == Some(true) {
            told.push(request("lenses", "workspace/codeLens/refresh", None));
        }
        Some(told)
    }

    fn is_over(&self) -> bool {
        matches!(self.phase, Phase::Over { .. })
    }
}

impl Server {
    /// Ask to be told of files that change on disk, of a client that waits to be asked.
    fn watch(&self) -> Vec<Json> {
        let dynamic = self.can(&["workspace", "didChangeWatchedFiles", "dynamicRegistration"]);
        if dynamic.and_then(Json::as_bool) != Some(true) {
            return Vec::new();
        }
        let watchers = ["**/*.slg", "**/spec-lang.lock"].map(|glob| Object::new().set("globPattern", glob));
        let registration = Object::new()
            .set("id", "files")
            .set("method", "workspace/didChangeWatchedFiles")
            .set("registerOptions", Object::new().set("watchers", Json::from_iter(watchers)));
        let params = Object::new().set("registrations", Json::from_iter([registration]));
        vec![request("watch", "client/registerCapability", Some(params))]
    }

    /// The command of a lens: run the checks of one declaration.
    fn run_checks(&mut self, params: &Object) -> Result<(), String> {
        let command = params.get("command").and_then(Json::as_str).unwrap_or_default();
        let given = params.get("arguments").and_then(Json::as_arr).unwrap_or_default();
        match (command, given) {
            (lens::RUN, [uri, decl]) => {
                self.workspace.run_checks(uri.as_str().unwrap_or_default(), decl.as_str().unwrap_or_default())
            }
            _ => Err(format!("this server has the command {} with a document and a declaration", lens::RUN)),
        }
    }
}

/// A request of the server. Nothing is made of the answer.
fn request(id: &str, method: &str, params: Option<Object>) -> Json {
    Object::new().set("jsonrpc", "2.0").set("id", id).set("method", method).set_opt("params", params).into()
}
