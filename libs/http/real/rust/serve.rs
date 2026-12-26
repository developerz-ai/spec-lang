//! The server: it listens, a thread reads each connection and writes its answers, and the thread that began it has the
//! world.

use super::answer::{Answer, Told, bad, stopped, wrong};
use super::desk::{Desk, Done, Request};
use super::log::{Asked, note};
use super::request::{self, Sent};
use super::routes::{Found, Routes};
use super::wire::{Bad, Ended, Head, PATIENCE, Reply, Wire, reply};
use crate::libs::cli::shell::{Failure, emit};
use crate::libs::cli_waits::calls::Ticket;
use crate::libs::cli_waits::sender::Sender;
use crate::libs::cli_waits::signal;
use crate::libs::cli_waits::threads;
use crate::libs::cli_waits::turn::{App, Turns};
use crate::libs::cli_waits::{LAST, Late};
use crate::rt::live::Came;
use crate::rt::program::Program;
use std::io::{self, ErrorKind};
use std::net::{TcpListener, TcpStream};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread::{self, Builder};
use std::time::{Duration, Instant, SystemTime};

pub const USAGE: &str = "serve [--host <address>] [--port <number>]  answers requests, at 127.0.0.1:8080 if it is not told where";

const HOST: &str = "127.0.0.1";
const PORT: u16 = 8080;

/// Each connection has a thread.
const MOST_AT_ONCE: usize = 1024;
/// What reading the head of a request needs; what it carries is read where its call is made.
const STACK: usize = 512 * 1024;
/// While the last answers go out it looks so often whether they have.
const CLOSING: Duration = Duration::from_millis(10);

enum Input {
    Request(Request),
    Reply(Ticket, Came),
    /// Whoever runs it wants it to end.
    Stop,
}

/// What every connection has a hand on.
struct Shared<P: Program> {
    routes: Routes<P>,
    to: mpsc::Sender<Input>,
    connections: AtomicUsize,
    /// The requests that are read and not answered.
    open: AtomicUsize,
    is_closing: AtomicBool,
}

/// One more, until it is dropped.
struct Counted<'a>(&'a AtomicUsize);

impl<'a> Counted<'a> {
    fn in_(count: &'a AtomicUsize) -> Self {
        count.fetch_add(1, Ordering::SeqCst);
        Counted(count)
    }
}

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

pub fn serve<P: Program>(app: &App<P>, arguments: &[String]) -> Result<ExitCode, Failure> {
    let (host, port) = place(arguments).map_err(Failure::Usage)?;
    let answers = app
        .manifest
        .answers
        .ok_or_else(|| Failure::Stopped("E-RUNTIME: the app was not printed for a library that answers".to_string()))?;
    let (to, from) = mpsc::channel();
    let (stop, replies) = (to.clone(), to.clone());
    // Listens first: whoever sees that it has its place may ask it to stop.
    signal::hear(move || drop(stop.send(Input::Stop))).map_err(|e| Failure::Stopped(format!("signals: {e}")))?;
    // Nobody hears it when the process ends, and then its call is made again.
    let told = move |ticket, came| drop(replies.send(Input::Reply(ticket, came)));
    let mut sender = Sender::of(Turns::of(app, Duration::ZERO, Arc::new(told)), app.store.as_ref());
    sender.stay(signal::is_told)?;
    if signal::is_told() {
        return Ok(ExitCode::SUCCESS);
    }
    let shared = Arc::new(Shared {
        routes: Routes::of(app.manifest),
        to,
        connections: AtomicUsize::new(0),
        open: AtomicUsize::new(0),
        is_closing: AtomicBool::new(false),
    });
    let mut desk = Desk::of(sender, &shared.routes, Told { answers, sentence: app.manifest.sentence });
    // What is due comes first, and a store that nobody can read is told before anybody asks.
    let mut left = desk.turn()?;

    let refused = |e: io::Error| Failure::Stopped(format!("cannot listen on {host}:{port}: {}", code(&e)));
    let listener = TcpListener::bind((host.as_str(), port)).map_err(refused)?;
    let port = listener.local_addr().map_or(port, |at| at.port());
    let shown = if host.contains(':') { format!("[{host}]") } else { host.clone() };
    emit(&mut io::stderr(), &format!("listening on http://{shown}:{port}\n"));
    {
        let shared = Arc::clone(&shared);
        threads::begin(Builder::new(), move || listen(&listener, &shared))
            .map_err(|why| Failure::Stopped(format!("cannot listen on {host}:{port}: {why}")))?;
    }

    let mut late = Late::default();
    // Told to end, it waits so long for the calls to the outside that are out.
    let mut end: Option<Instant> = None;
    loop {
        late.say(&left);
        desk.sender.turns.calls.go_out();
        left.lines = desk.sender.send(std::mem::take(&mut left.lines))?;
        let is_closing = shared.is_closing.load(Ordering::SeqCst);
        if is_closing {
            desk.sender.turns.calls.close();
            let end = *end.get_or_insert_with(|| Instant::now() + LAST);
            let is_waited = desk.sender.turns.calls.is_out() && Instant::now() < end;
            if desk.is_empty() && shared.open.load(Ordering::SeqCst) == 0 && !is_waited {
                desk.sender.finish();
                return Ok(ExitCode::SUCCESS);
            }
        }
        let store = app.store.as_ref();
        let mut is_due = left.more || desk.sender.turns.is_changed() || desk.sender.turns.calls.is_ready(store);
        if !is_due && desk.is_empty() {
            let wait = app.wait(left.next)?;
            match from.recv_timeout(if is_closing { wait.min(CLOSING) } else { wait }) {
                Ok(input) => hear(input, &mut desk, &shared),
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {}
            }
            is_due = desk.sender.turns.is_changed()
                || app.wait(left.next)?.is_zero()
                || desk.sender.turns.calls.is_ready(store);
        }
        while desk.has_room() {
            let Ok(input) = from.try_recv() else { break };
            hear(input, &mut desk, &shared);
        }
        if is_due || !desk.is_empty() {
            left = desk.turn()?;
        }
    }
}

fn hear<P: Program>(input: Input, desk: &mut Desk<'_, P>, shared: &Shared<P>) {
    match input {
        Input::Request(request) => desk.ask(request),
        Input::Reply(ticket, came) => desk.sender.turns.calls.keep(ticket, came),
        Input::Stop => shared.is_closing.store(true, Ordering::SeqCst),
    }
}

/// Where it listens, or what is wrong with the arguments.
fn place(arguments: &[String]) -> Result<(String, u16), String> {
    let (mut host, mut port) = (None, None);
    let mut rest = arguments.iter();
    while let Some(flag) = rest.next() {
        let place = match flag.as_str() {
            "--host" => &mut host,
            "--port" => &mut port,
            _ => return Err(format!("unexpected argument \"{flag}\"")),
        };
        let value = rest.next().ok_or_else(|| format!("{flag} needs a value"))?;
        if place.replace(value.clone()).is_some() {
            return Err(format!("{flag} given twice"));
        }
    }
    let port = match port {
        Some(text) => {
            let digits = text.bytes().all(|b| b.is_ascii_digit()) && text.len() <= 5;
            text.parse().ok().filter(|_| digits).ok_or("--port: not a port")?
        }
        None => PORT,
    };
    Ok((host.unwrap_or_else(|| HOST.to_string()), port))
}

/// The name of an error of the system that a user can do something about.
fn code(e: &io::Error) -> String {
    match e.kind() {
        ErrorKind::AddrInUse => "EADDRINUSE".into(),
        ErrorKind::AddrNotAvailable => "EADDRNOTAVAIL".into(),
        ErrorKind::PermissionDenied => "EACCES".into(),
        _ => e.to_string(),
    }
}

fn listen<P: Program>(listener: &TcpListener, shared: &Arc<Shared<P>>) {
    loop {
        let Ok((stream, _)) = listener.accept() else {
            // No more files may be open; some connection ends soon.
            thread::sleep(CLOSING);
            continue;
        };
        if shared.is_closing.load(Ordering::SeqCst) {
            continue;
        }
        if shared.connections.load(Ordering::SeqCst) >= MOST_AT_ONCE {
            turn_away(stream);
            continue;
        }
        let shared = Arc::clone(shared);
        // One that no thread is there for is closed.
        let _ = threads::begin(Builder::new().stack_size(STACK), move || {
            let _one = Counted::in_(&shared.connections);
            if let Ok(wire) = Wire::of(stream) {
                talk(wire, &shared.open, &shared.is_closing, |head, body, asked| answered(&shared, head, body, asked));
            }
        });
    }
}

/// Says that there is no room, when that can be said at once.
fn turn_away(stream: TcpStream) {
    let asked = Asked { at: SystemTime::now(), method: "-".into(), route: None, by: None, stop: None };
    let answer = wrong(503, "Busy", &[]);
    let body = answer.body.as_deref();
    let bytes = reply(&Reply { status: 503, body, headers: &answer.headers, is_head: false, is_last: true });
    if stream.set_nonblocking(true).is_ok() {
        let _ = io::Write::write(&mut &stream, &bytes);
    }
    note(&asked, &answer, Duration::ZERO);
}

/// The requests of one connection, one after the other, each counted in `open`. A panic of `answer` is a 500 to its request.
fn talk(
    mut wire: Wire,
    open: &AtomicUsize,
    is_closing: &AtomicBool,
    answer: impl Fn(&Head, Vec<u8>, &mut Asked) -> Result<Answer, Ended>,
) {
    loop {
        let end = Instant::now() + PATIENCE;
        let read = wire.head(end);
        let _one = Counted::in_(open);
        let began = Instant::now();
        let mut asked = Asked { at: SystemTime::now(), method: "-".into(), route: None, by: None, stop: None };
        let said = read.and_then(|head| {
            asked.method.clone_from(&head.method);
            let body = wire.body(&head, end)?;
            let said = catch_unwind(AssertUnwindSafe(|| answer(&head, body, &mut asked)));
            let answer = said.unwrap_or_else(|_| {
                asked.stop = Some("E-RUNTIME");
                Ok(stopped())
            })?;
            Ok((head, answer))
        });
        let (answer, is_head, goes_on) = match said {
            Ok((head, answer)) => (answer, head.method == "HEAD", head.goes_on),
            Err(Ended::Gone) => return,
            Err(Ended::Bad(Bad(status))) => {
                (Answer { status, body: None, headers: Vec::new(), error: None }, false, false)
            }
        };
        let is_last = !goes_on || is_closing.load(Ordering::SeqCst);
        let (status, body) = (answer.status, answer.body.as_deref());
        let written = wire.write(&reply(&Reply { status, body, headers: &answer.headers, is_head, is_last }));
        note(&asked, &answer, began.elapsed());
        if written.is_err() {
            return;
        }
        if is_last {
            return wire.end();
        }
    }
}

fn answered<P: Program>(shared: &Shared<P>, head: &Head, body: Vec<u8>, asked: &mut Asked) -> Result<Answer, Ended> {
    let (path, query) = request::target(&head.target);
    let Some(found) = shared.routes.find(&path) else {
        return Ok(bad("the path is not UTF-8, percent-encoded", None));
    };
    if found.is_empty() {
        return Ok(wrong(404, "NotFound", &[]));
    }
    let allowed = ("Allow", allow(&found));
    if head.method == "OPTIONS" {
        return Ok(Answer { status: 204, body: None, headers: vec![allowed], error: None });
    }
    let method = if head.method == "HEAD" { "GET" } else { &head.method };
    let Some(one) = found.into_iter().find(|f| f.route.method == method) else {
        let mut answer = wrong(405, "MethodNotAllowed", &[]);
        answer.headers.push(allowed);
        return Ok(answer);
    };
    let Found { route, words } = one;
    asked.route = Some((route.path, route.called.qualified()));
    if route.method != "GET" && request::is_of_another_site(head) {
        return Ok(wrong(403, "CrossSite", &[]));
    }
    if route.method == "GET" && (!body.is_empty() || head.header("transfer-encoding").is_some()) {
        return Ok(bad("a GET has no body", None));
    }
    if !body.is_empty() && !request::is_json(head.header("content-type").as_deref()) {
        let why = super::answer::quoted("a body is Content-Type: application/json");
        return Ok(wrong(415, "UnsupportedMediaType", &[("why", why)]));
    }
    let number = shared.routes.all.iter().position(|r| std::ptr::eq(r, route)).unwrap_or_default();
    let (to, from) = mpsc::sync_channel(1);
    let key = request::key(&shared.routes.callers, head);
    let sent = Sent { path: words, query: query.to_string(), body };
    let request = Request { route: number, key, sent, to };
    shared.to.send(Input::Request(request)).map_err(|_| Ended::Gone)?;
    let Done { answer, by, stop } = from.recv().map_err(|_| Ended::Gone)?;
    (asked.by, asked.stop) = (by, stop);
    Ok(answer)
}

fn allow<P: Program>(found: &[Found<'_, P>]) -> String {
    let mut all: Vec<&str> = found.iter().map(|f| f.route.method).chain(["OPTIONS"]).collect();
    if all.contains(&"GET") {
        all.push("HEAD");
    }
    all.sort_unstable();
    all.dedup();
    all.join(", ")
}

#[cfg(test)]
mod tests {
    use super::super::log::Asked;
    use super::super::wire::{Head, Wire};
    use super::talk;
    use std::env;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::process::Command;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::thread;

    /// Asked by the one below, in a process of its own: the lines of a server go to standard error whoever asks, and a
    /// green check has none that says 500.
    #[test]
    #[ignore = "it writes the lines of a server"]
    fn panics() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let at = listener.local_addr().unwrap();
        let client = thread::spawn(move || {
            let mut stream = TcpStream::connect(at).unwrap();
            stream.write_all(b"GET /a HTTP/1.1\r\nHost: a\r\n\r\n").unwrap();
            stream.write_all(b"GET /b HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n").unwrap();
            let mut heard = String::new();
            stream.read_to_string(&mut heard).unwrap();
            heard
        });
        let open = AtomicUsize::new(0);
        let wire = Wire::of(listener.accept().unwrap().0).unwrap();
        talk(wire, &open, &AtomicBool::new(false), |_: &Head, _: Vec<u8>, _: &mut Asked| panic!("a test"));
        assert_eq!(client.join().unwrap().matches("HTTP/1.1 500 ").count(), 2);
        assert_eq!(open.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_panic_on_a_connection_is_a_500_to_its_request() {
        let name = module_path!().split_once("::").map_or("", |(_, inside)| inside);
        let mut again = Command::new(env::current_exe().expect("this test"));
        let ran =
            again.args(["--ignored", "--exact", "--nocapture", &format!("{name}::panics")]).output().expect("ran");
        let said = String::from_utf8_lossy(&ran.stderr);
        assert!(ran.status.success(), "{said}");
        assert_eq!(said.matches(r#""status":500,"error":"Stopped","stop":"E-RUNTIME""#).count(), 2, "{said}");
    }
}
