//! An editor that talks to the server: it sends what an editor sends, and keeps what it is told.
#![allow(dead_code, reason = "each test file uses some of it")]

use spec_lang_cache::Store;
use spec_lang_wire::{Json, Object};
use std::collections::BTreeMap;
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

/// Far more than an answer takes: a server that says nothing fails the test.
const PATIENCE: Duration = Duration::from_secs(60);

struct Input {
    from: Receiver<Vec<u8>>,
    rest: Vec<u8>,
}

impl Read for Input {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.rest.is_empty() {
            self.rest = self.from.recv().unwrap_or_default();
        }
        let n = buf.len().min(self.rest.len());
        buf[..n].copy_from_slice(&self.rest[..n]);
        self.rest.drain(..n);
        Ok(n)
    }
}

/// Gives each whole message.
struct Output {
    to: Sender<Json>,
    text: Vec<u8>,
}

impl Write for Output {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.text.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let text = String::from_utf8(std::mem::take(&mut self.text)).unwrap();
        let (head, body) = text.split_once("\r\n\r\n").unwrap();
        assert_eq!(head, format!("Content-Length: {}", body.len()));
        // The editor may have gone.
        let _ = self.to.send(Json::parse(body).unwrap());
        Ok(())
    }
}

pub struct Editor {
    pub dir: PathBuf,
    to: Option<Sender<Vec<u8>>>,
    from: Receiver<Json>,
    server: Option<JoinHandle<bool>>,
    next: u32,
    /// The diagnostics each file shows, by its path in the project.
    shown: BTreeMap<String, Vec<Json>>,
    /// Requests of the server.
    pub asked: Vec<Json>,
    /// The texts of the open documents.
    pub docs: BTreeMap<String, String>,
}

pub fn json(text: &str) -> Json {
    Json::parse(text).unwrap_or_else(|e| panic!("{e}: {text}"))
}

pub fn get<'a>(json: &'a Json, path: &str) -> &'a Json {
    path.split('/').fold(json, |j, key| {
        let found = key.parse::<usize>().map_or_else(|_| j.get(key), |i| j.as_arr().and_then(|a| a.get(i)));
        found.unwrap_or_else(|| panic!("no {key} of {path} in {json}"))
    })
}

/// `1:4-1:9`: the lines and units of a range, from 0.
pub fn range(json: &Json) -> String {
    let at = |end: &str| {
        let place = |key: &str| get(json, &format!("{end}/{key}")).as_int().unwrap();
        format!("{}:{}", place("line"), place("character"))
    };
    format!("{}-{}", at("start"), at("end"))
}

impl Editor {
    /// An editor that has nothing open, in a new directory with these files.
    pub fn new(name: &str, files: &[(&str, &str)]) -> Editor {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("lsp-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        for (path, text) in files {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let ((to, input), (output, from)) = (channel(), channel());
        let input = BufReader::new(Input { from: input, rest: Vec::new() });
        let output = Output { to: output, text: Vec::new() };
        let server = std::thread::Builder::new()
            .stack_size(64 << 20)
            .spawn(move || spec_lang_lsp::serve(Store::Off, input, output).unwrap());
        Editor {
            dir,
            to: Some(to),
            from,
            server: Some(server.unwrap()),
            next: 0,
            shown: BTreeMap::new(),
            asked: Vec::new(),
            docs: BTreeMap::new(),
        }
    }

    /// The same, which has begun as an editor does.
    pub fn open_on(name: &str, files: &[(&str, &str)]) -> Editor {
        let mut e = Editor::new(name, files);
        let folder = e.uri("");
        let can = r#"{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}"#;
        let params = format!(
            r#"{{"processId":null,"capabilities":{can},"workspaceFolders":[{{"uri":"{folder}","name":"w"}}]}}"#
        );
        e.ask("initialize", &params).unwrap();
        e.tell("initialized", "{}");
        e
    }

    /// As an editor writes it: of `D:\\w`, `file:///D%3A/w`.
    pub fn uri(&self, path: &str) -> String {
        let path = self.dir.join(path).display().to_string();
        let path = if cfg!(windows) { format!("/{}", path.replace('\\', "/").replace(':', "%3A")) } else { path };
        format!("file://{path}").trim_end_matches('/').to_string()
    }

    pub fn send(&self, message: &str) {
        let framed = format!("Content-Length: {}\r\nContent-Type: x\r\n\r\n{message}", message.len());
        self.to.as_ref().unwrap().send(framed.into_bytes()).unwrap();
    }

    pub fn tell(&self, method: &str, params: &str) {
        self.send(&format!(r#"{{"jsonrpc":"2.0","method":"{method}","params":{params}}}"#));
    }

    /// The result of a request, or its error.
    pub fn ask(&mut self, method: &str, params: &str) -> Result<Json, Json> {
        self.next += 1;
        self.send(&format!(r#"{{"jsonrpc":"2.0","id":{},"method":"{method}","params":{params}}}"#, self.next));
        let id = Json::from(self.next);
        loop {
            let said = self.hear();
            if said.get("id") == Some(&id) {
                return match said.get("error") {
                    Some(e) => Err(e.clone()),
                    None => Ok(get(&said, "result").clone()),
                };
            }
        }
    }

    /// The next message, taken note of.
    pub fn hear(&mut self) -> Json {
        let said = self.from.recv_timeout(PATIENCE).expect("the server says nothing");
        match said.get("method").and_then(Json::as_str) {
            Some("textDocument/publishDiagnostics") => {
                let uri = get(&said, "params/uri").as_str().unwrap();
                let path = uri.strip_prefix(&format!("{}/", self.uri(""))).unwrap_or(uri).to_string();
                self.shown.insert(path, get(&said, "params/diagnostics").as_arr().unwrap().to_vec());
            }
            Some(_) if said.get("id").is_some() => self.asked.push(said.clone()),
            _ => {}
        }
        said
    }

    /// Wait until a file shows these diagnostics: `E-NAME-UNKNOWN 1:4-1:9`, in this order.
    pub fn shows(&mut self, path: &str, want: &[&str]) -> Vec<Json> {
        loop {
            let shown = self.shown.get(path).cloned();
            let is = |d: &Json| format!("{} {}", get(d, "code").as_str().unwrap(), range(get(d, "range")));
            if let Some(all) = shown.filter(|all| all.iter().map(is).collect::<Vec<_>>() == want) {
                return all;
            }
            let last: Vec<String> = self.shown.values().flatten().map(Json::to_string).collect();
            let said = self.from.recv_timeout(Duration::from_secs(20));
            let said = said.unwrap_or_else(|_| panic!("{path} does not show {want:?}: {last:#?}"));
            self.note(said);
        }
    }

    fn note(&mut self, said: Json) {
        let (to, from) = channel();
        to.send(said).unwrap();
        let all = std::mem::replace(&mut self.from, from);
        self.hear();
        self.from = all;
    }

    pub fn open(&mut self, path: &str) {
        let text = std::fs::read_to_string(self.dir.join(path)).unwrap();
        let doc =
            Object::new().set("uri", self.uri(path)).set("languageId", "slg").set("version", 1).set("text", &text);
        self.tell("textDocument/didOpen", &Json::from(Object::new().set("textDocument", doc)).to_string());
        self.docs.insert(path.to_string(), text);
    }

    pub fn change(&mut self, path: &str, text: &str) {
        let doc = Object::new().set("uri", self.uri(path)).set("version", 2);
        let changes = Json::from_iter([Object::new().set("text", text)]);
        let params = Object::new().set("textDocument", doc).set("contentChanges", changes);
        self.tell("textDocument/didChange", &Json::from(params).to_string());
        self.docs.insert(path.to_string(), text.to_string());
    }

    pub fn save(&mut self, path: &str) {
        std::fs::write(self.dir.join(path), &self.docs[path]).unwrap();
        self.tell("textDocument/didSave", &format!(r#"{{"textDocument":{{"uri":"{}"}}}}"#, self.uri(path)));
    }

    /// The parameters of a request about the place of `mark` in a document: the byte where `|` stands in it.
    pub fn at(&self, path: &str, mark: &str, more: &str) -> String {
        let text = &self.docs[path];
        let offset = text.find(&mark.replace('|', "")).expect(mark) + mark.find('|').unwrap();
        let before = &text[..offset];
        let line = before.matches('\n').count();
        let unit = before.rsplit('\n').next().unwrap().encode_utf16().count();
        let uri = self.uri(path);
        format!(r#"{{"textDocument":{{"uri":"{uri}"}},"position":{{"line":{line},"character":{unit}}}{more}}}"#)
    }

    /// The files with an edit of the server: open documents, then others, from disk.
    pub fn applied(&self, edit: &Json) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        let mut apply = |uri: &str, edits: &Json| {
            let path = uri.strip_prefix(&format!("{}/", self.uri(""))).unwrap().to_string();
            let disk = || std::fs::read_to_string(self.dir.join(&path)).unwrap_or_default();
            let mut text = self.docs.get(&path).cloned().unwrap_or_else(disk);
            for e in edits.as_arr().unwrap().iter().rev() {
                let place = |end: &str| byte(&text, get(e, &format!("range/{end}")));
                let (lo, hi) = (place("start"), place("end"));
                text.replace_range(lo..hi, get(e, "newText").as_str().unwrap());
            }
            out.insert(path, text);
        };
        for (uri, edits) in edit.get("changes").and_then(Json::as_obj).into_iter().flat_map(Object::iter) {
            apply(uri, edits);
        }
        out
    }

    /// Close the pipe, and give what the server returns.
    pub fn end(mut self) -> bool {
        self.to = None;
        self.server.take().unwrap().join().unwrap()
    }
}

fn byte(text: &str, place: &Json) -> usize {
    let number = |key: &str| usize::try_from(get(place, key).as_int().unwrap()).unwrap();
    let start: usize = text.split_inclusive('\n').take(number("line")).map(str::len).sum();
    let mut units = 0;
    let line = text[start..].chars().take_while(|c| {
        units += c.len_utf16();
        units <= number("character")
    });
    start + line.map(char::len_utf8).sum::<usize>()
}
