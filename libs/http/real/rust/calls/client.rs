//! One request to another machine and its reply, on a connection of its own. `libs/http/README.md`, "How a call leaves", says
//! it for every language.

use super::Lost;
use super::address::is_public;
use super::base64;
use super::reply::{Reader, Reply, is_late};
use crate::libs::cli_waits::threads;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::env;
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::sync::{Arc, mpsc};
use std::thread::Builder;
use std::time::{Duration, Instant};

const CONNECT: Duration = Duration::from_secs(10);
const WHOLE: Duration = Duration::from_secs(60);

#[derive(Debug)]
pub struct Request {
    pub method: &'static str,
    pub is_secure: bool,
    /// As the address has it, an IPv6 one in its brackets.
    pub host: String,
    pub port: u16,
    /// The path and the query.
    pub target: String,
    /// All that leave but `Host`, in their order.
    pub headers: Vec<(String, String)>,
    pub body: String,
    /// Whether a machine that not everybody reaches may be asked.
    pub is_inside: bool,
}

/// The addresses of a name, none where it has none.
pub type Resolve = fn(&str) -> Vec<IpAddr>;

pub fn by_system(host: &str) -> Vec<IpAddr> {
    let mut all = Vec::new();
    for one in (host, 0).to_socket_addrs().into_iter().flatten().map(|at| at.ip()) {
        if !all.contains(&one) {
            all.push(one);
        }
    }
    all
}

/// A connection that gives up when its time is over.
struct Timed {
    socket: TcpStream,
    until: Instant,
}

impl Timed {
    fn left(&self) -> io::Result<Option<Duration>> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() { Err(io::ErrorKind::TimedOut.into()) } else { Ok(Some(left)) }
    }
}

impl Read for Timed {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.socket.set_read_timeout(self.left()?)?;
        self.socket.read(into)
    }
}

impl Write for Timed {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.socket.set_write_timeout(self.left()?)?;
        self.socket.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.socket.flush()
    }
}

pub fn exchange(request: &Request, resolve: Resolve) -> Result<Reply, Lost> {
    let began = Instant::now();
    let proxy = Proxy::of(request)?;
    let mut plain = connection(request, proxy.as_ref(), resolve, began + CONNECT)?;
    let bytes = written(request, proxy.as_ref());
    if !request.is_secure {
        plain.until = began + WHOLE;
        return answered(plain, false, &bytes);
    }
    if let Some(proxy) = &proxy {
        tunnel(&mut plain, request, proxy)?;
    }
    let mut secure = secured(plain, bare(&request.host))?;
    secure.sock.until = began + WHOLE;
    answered(secure, true, &bytes)
}

fn answered(mut on: impl Read + Write, is_secure: bool, bytes: &[u8]) -> Result<Reply, Lost> {
    match on.write_all(bytes).and_then(|()| on.flush()) {
        Err(e) if is_late(&e) => Err(Lost("time")),
        // Who takes no more may have said why.
        _ => Reader::new(on, is_secure).reply(true),
    }
}

/// The bytes of a request. To a proxy that passes it on, its first line has the whole address.
fn written(request: &Request, proxy: Option<&Proxy>) -> Vec<u8> {
    let Request { method, host, port, target, headers, body, is_secure, .. } = request;
    let at = if *port == if *is_secure { 443 } else { 80 } { host.clone() } else { format!("{host}:{port}") };
    let passed_on = proxy.filter(|_| !is_secure);
    let whole = passed_on.map_or_else(String::new, |_| format!("http://{at}"));
    let mut head = format!("{method} {whole}{target} HTTP/1.1\r\nHost: {at}\r\n");
    if let Some(own) = passed_on.and_then(|p| p.authorization.as_ref()) {
        head += &format!("Proxy-Authorization: {own}\r\n");
    }
    for (name, value) in headers {
        head += &format!("{name}: {value}\r\n");
    }
    [head.as_bytes(), b"\r\n", body.as_bytes()].concat()
}

fn bare(host: &str) -> &str {
    host.strip_prefix('[').and_then(|h| h.strip_suffix(']')).unwrap_or(host)
}

/// Connects to the machine or the proxy before it.
fn connection(request: &Request, proxy: Option<&Proxy>, resolve: Resolve, until: Instant) -> Result<Timed, Lost> {
    let (host, port) = proxy.map_or((&request.host, request.port), |p| (&p.host, p.port));
    let host = bare(host);
    // Looked up once: what is connected to is an address that was asked about, wherever the name leads a moment later.
    let addresses = host.parse().map_or_else(|_| addresses(host, resolve, until), |one| vec![one]);
    if addresses.is_empty() {
        return Err(Lost(if proxy.is_some() { "proxy" } else { "address" }));
    }
    if proxy.is_none() && !request.is_inside && !addresses.iter().all(|one| is_public(*one)) {
        return Err(Lost("inside"));
    }
    for (left, address) in (1..=u32::try_from(addresses.len()).unwrap_or(u32::MAX)).rev().zip(&addresses) {
        // One that says nothing leaves time for the others.
        let share = until.saturating_duration_since(Instant::now()) / left;
        if share.is_zero() {
            break;
        }
        if let Ok(socket) = TcpStream::connect_timeout(&SocketAddr::new(*address, port), share) {
            let _ = socket.set_nodelay(true);
            return Ok(Timed { socket, until });
        }
    }
    Err(Lost(if proxy.is_some() { "proxy" } else { "connect" }))
}

/// Asked on a thread of its own: a resolver takes longer than a call may.
fn addresses(host: &str, resolve: Resolve, until: Instant) -> Vec<IpAddr> {
    let (told, hears) = mpsc::channel();
    let host = host.to_string();
    let begun = threads::begin(Builder::new(), move || {
        let _ = told.send(resolve(&host));
    });
    match begun {
        Ok(()) => hears.recv_timeout(until.saturating_duration_since(Instant::now())).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

/// Asks a proxy for a way to that machine, on which it sees nothing but bytes.
fn tunnel(plain: &mut Timed, request: &Request, proxy: &Proxy) -> Result<(), Lost> {
    let to = format!("{}:{}", request.host, request.port);
    let own = proxy.authorization.as_ref().map_or_else(String::new, |a| format!("Proxy-Authorization: {a}\r\n"));
    let asked = format!("CONNECT {to} HTTP/1.1\r\nHost: {to}\r\n{own}\r\n");
    plain.write_all(asked.as_bytes()).map_err(|_| Lost("proxy"))?;
    let mut reader = Reader::new(plain, false);
    match reader.reply(false) {
        Ok(Reply { status: 200..=299, .. }) if reader.is_all_read() => Ok(()),
        _ => Err(Lost("proxy")),
    }
}

/// The certificates that are trusted: those of the file that `SSL_CERT_FILE` names, else the system's.
fn roots() -> RootCertStore {
    let found = match env::var_os("SSL_CERT_FILE").filter(|file| !file.is_empty()) {
        Some(file) => rustls_native_certs::load_certs_from_paths(Some(Path::new(&file)), None),
        None => rustls_native_certs::load_native_certs(),
    };
    let mut roots = RootCertStore::empty();
    roots.add_parsable_certificates(found.certs);
    roots
}

/// TLS on a connection, with whoever proves to be this host.
fn secured(mut plain: Timed, host: &str) -> Result<StreamOwned<ClientConnection, Timed>, Lost> {
    let roots = roots();
    if roots.is_empty() {
        return Err(Lost("certificate"));
    }
    let config = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|_| Lost("connect"))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from(host.to_string()).map_err(|_| Lost("certificate"))?;
    let mut tls = ClientConnection::new(Arc::new(config), name).map_err(|_| Lost("connect"))?;
    while tls.is_handshaking() {
        tls.complete_io(&mut plain).map_err(|e| {
            let why = e.get_ref().and_then(|inner| inner.downcast_ref::<rustls::Error>());
            Lost(if matches!(why, Some(rustls::Error::InvalidCertificate(_))) { "certificate" } else { "connect" })
        })?;
    }
    Ok(StreamOwned::new(tls, plain))
}

/// The proxy that the environment names for a request.
struct Proxy {
    host: String,
    port: u16,
    /// What it is told of who asks: `Basic ..`, from the name and password in its address.
    authorization: Option<String>,
}

impl Proxy {
    fn of(request: &Request) -> Result<Option<Proxy>, Lost> {
        let first = |names: &[&str]| names.iter().filter_map(|n| env::var(n).ok()).find(|value| !value.is_empty());
        // A server that is started for each request has a header `Proxy` as HTTP_PROXY: only the small one counts.
        let names: &[&str] = if request.is_secure { &["https_proxy", "HTTPS_PROXY"] } else { &["http_proxy"] };
        let Some(said) = first(names) else { return Ok(None) };
        let left_out = first(&["no_proxy", "NO_PROXY"]).unwrap_or_default();
        if is_left_out(&request.host.to_ascii_lowercase(), &left_out) {
            return Ok(None);
        }
        Proxy::read(&said).map(Some).ok_or(Lost("proxy"))
    }

    /// `http://name:password@host:port`, of which all but the host may be missing.
    fn read(said: &str) -> Option<Proxy> {
        let (scheme, rest) = said.split_once("://").unwrap_or(("http", said));
        let rest = rest.split(['/', '?', '#']).next()?;
        let (user, at) = rest.rsplit_once('@').map_or((None, rest), |(user, at)| (Some(user), at));
        let (host, port) = match at.rsplit_once(':') {
            Some((host, port)) if !at.ends_with(']') => (host, port.parse().ok()?),
            _ => (at, 80),
        };
        let authorization = user.map(|user| {
            let (name, password) = user.split_once(':').unwrap_or((user, ""));
            let own = [&without_percents(name)[..], b":", &without_percents(password)[..]].concat();
            format!("Basic {}", base64::written(&own))
        });
        (scheme.eq_ignore_ascii_case("http") && !host.is_empty()).then(|| Proxy {
            host: host.into(),
            port,
            authorization,
        })
    }
}

fn is_left_out(host: &str, list: &str) -> bool {
    list.split(',').any(|part| {
        let part = part.trim().to_ascii_lowercase();
        let kept = part.strip_prefix('.').unwrap_or(&part);
        kept == "*" || (!kept.is_empty() && (host == kept || host.ends_with(&format!(".{kept}"))))
    })
}

fn without_percents(text: &str) -> Vec<u8> {
    let mut plain = Vec::new();
    let mut rest = text.as_bytes();
    while let [first, more @ ..] = rest {
        let byte = more.get(..2).filter(|_| *first == b'%').and_then(|d| str::from_utf8(d).ok());
        match byte.and_then(|digits| u8::from_str_radix(digits, 16).ok()) {
            Some(byte) => {
                plain.push(byte);
                rest = &more[2..];
            }
            None => {
                plain.push(*first);
                rest = more;
            }
        }
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::{Request, Resolve, exchange};
    use std::io::ErrorKind;
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// Why a call of a name that has these addresses is lost.
    fn why(port: u16, is_inside: bool, resolve: Resolve) -> &'static str {
        let (host, target) = ("a.example".to_string(), "/".to_string());
        let (headers, body) = (Vec::new(), String::new());
        let request = Request { method: "GET", is_secure: false, host, port, target, headers, body, is_inside };
        exchange(&request, resolve).map_or_else(|lost| lost.0, |_| "a reply")
    }

    /// Whoever owns a name says what its addresses are, and may say otherwise each time.
    #[test]
    fn a_name_leads_nobody_inside() {
        // It answers nobody, so whoever comes here stays in its line.
        let here = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = here.local_addr().unwrap().port();
        let inside: [Resolve; 4] = [
            |_| vec!["127.0.0.1".parse().unwrap()],
            |_| vec!["::1".parse().unwrap()],
            |_| vec!["::ffff:127.0.0.1".parse().unwrap()],
            |_| vec!["8.8.8.8".parse().unwrap(), "127.0.0.1".parse().unwrap()],
        ];
        for resolve in inside {
            assert_eq!(why(port, false, resolve), "inside");
        }
        static ASKED: AtomicU32 = AtomicU32::new(0);
        let turns: Resolve = |_| {
            let is_first = ASKED.fetch_add(1, Ordering::Relaxed) == 0;
            vec![if is_first { "::1" } else { "127.0.0.1" }.parse().unwrap()]
        };
        assert_eq!(why(port, true, turns), "connect");
        assert_eq!(ASKED.load(Ordering::Relaxed), 1, "it is looked up once, and goes to what it was told");
        here.set_nonblocking(true).unwrap();
        assert_eq!(here.accept().unwrap_err().kind(), ErrorKind::WouldBlock, "nobody came here");
        assert_eq!(why(port, false, |_| Vec::new()), "address");
    }
}
