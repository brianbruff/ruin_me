//! The Apple Watch's feed: a small HTTP server on the local network, on threads of its own.
//!
//! It takes two requests, each with the pairing code in an `X-Code` header:
//!
//! - `GET /v1/state?view=V&after=N`: what's tuned, its level, and the waterfall's rows newer than number N.
//! - `POST /v1/tune?freq=HZ`: tunes.
//!
//! It's plain HTTP, so anyone who can read the network's traffic can read the code, and then do those two things.

use crate::controls::Settings;
use sdr_engine::{Receiver, View};
use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub const PORT: u16 = 7373;
/// The hertz of the band a row covers, and the columns it has them in.
const SPAN: f64 = 12_000.0;
const WIDTH: usize = 200;
/// Rows held for the watch: 12 seconds of them as they come.
const ROWS: usize = 120;
/// The most a request can be, and the longest it can take.
const MOST: usize = 4096;
const PATIENCE: Duration = Duration::from_secs(2);
/// Connections served at once.
const AT_ONCE: usize = 8;
/// How long an address is turned away for after a wrong code.
const PENALTY: Duration = Duration::from_secs(1);

/// What the watch can see: a copy made on the app's thread.
#[derive(Default)]
pub struct Snapshot {
    /// The number of the newest row.
    made: u64,
    tuned: f64,
    signal: f32,
    low: f64,
    /// The rows, newest first, a byte for each column: 0 is the palette's first color and 255 its last.
    cells: Vec<u8>,
}

struct Shared {
    code: String,
    /// Tells this run's rows from another's, which have the same numbers.
    run: u64,
    snapshot: Mutex<Snapshot>,
    tunes: mpsc::SyncSender<f64>,
    turned_away: Mutex<HashMap<IpAddr, Instant>>,
    stop: AtomicBool,
}

/// Listens until it's dropped.
pub struct Feed {
    pub code: u32,
    #[cfg(test)]
    pub port: u16,
    /// What to type into the watch.
    pub addresses: Vec<String>,
    /// The frequencies the watch has asked for.
    pub tunes: mpsc::Receiver<f64>,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

/// A number that can't be guessed: the standard library seeds `RandomState` from the system.
fn random() -> u64 {
    RandomState::new().hash_one(0)
}

/// Eight digits.
pub fn new_code() -> u32 {
    10_000_000 + (random() % 90_000_000) as u32
}

impl Feed {
    pub fn start(port: u16, code: u32) -> io::Result<Feed> {
        let listener = TcpListener::bind((Ipv6Addr::UNSPECIFIED, port))
            .or_else(|_| TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let (tunes, asked) = mpsc::sync_channel(16);
        let shared = Arc::new(Shared {
            code: code.to_string(),
            run: random(),
            snapshot: Mutex::default(),
            tunes,
            turned_away: Mutex::default(),
            stop: AtomicBool::new(false),
        });
        let theirs = shared.clone();
        let thread = thread::Builder::new().name("watch feed".into()).spawn(move || listen(listener, theirs))?;
        Ok(Feed {
            code,
            #[cfg(test)]
            port,
            addresses: addresses(port),
            tunes: asked,
            shared,
            thread: Some(thread),
        })
    }

    /// Takes a copy of what there is to see. It never waits long: the server only holds the lock to copy it out.
    pub fn publish(&self, receiver: &Receiver, settings: &Settings) {
        let mut snapshot = lock(&self.shared.snapshot);
        snapshot.signal = receiver.signal();
        if (snapshot.made, snapshot.tuned) == (receiver.made(), receiver.tuned()) {
            return;
        }
        snapshot.made = receiver.made();
        snapshot.tuned = receiver.tuned();
        let view = View::around(snapshot.tuned, SPAN);
        snapshot.low = view.low;
        let noise = receiver.noise();
        let mut columns = [0.0; WIDTH];
        snapshot.cells.clear();
        for row in receiver.rows().iter().take(ROWS) {
            view.columns(&row.db, settings.fall_detector, &mut columns);
            let levels = settings.fall_levels(noise, row.low);
            snapshot.cells.extend(columns.iter().map(|&db| (levels.level(db) * 255.0) as u8));
        }
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        // So that the port is free at once if sharing is turned back on.
        if let Some(thread) = self.thread.take() {
            _ = thread.join();
        }
    }
}

/// The Mac's name on the network, and its address, each with the port if it isn't the usual one.
fn addresses(port: u16) -> Vec<String> {
    let command =
        if cfg!(target_os = "macos") { ("scutil", &["--get", "LocalHostName"][..]) } else { ("hostname", &[][..]) };
    let name = std::process::Command::new(command.0).args(command.1).output().ok();
    let name = name.and_then(|out| String::from_utf8(out.stdout).ok()).map(|name| name.trim().to_string());
    let name = name.filter(|name| !name.is_empty()).map(|name| format!("{name}.local"));
    // Connecting a UDP socket sends nothing: it only asks which of our addresses would be used.
    let ip = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .and_then(|socket| socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).and_then(|()| socket.local_addr()))
        .ok()
        .map(|address| address.ip().to_string());
    let suffix = if port == PORT { String::new() } else { format!(":{port}") };
    name.into_iter().chain(ip).map(|host| format!("{host}{suffix}")).collect()
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn listen(listener: TcpListener, shared: Arc<Shared>) {
    let serving = Arc::new(());
    while !shared.stop.load(Ordering::Relaxed) {
        match listener.accept() {
            // Over the limit, it's closed without an answer.
            Ok((stream, from)) if Arc::strong_count(&serving) <= AT_ONCE => {
                let (shared, serving) = (shared.clone(), serving.clone());
                _ = thread::Builder::new().spawn(move || {
                    _ = serve(stream, from.ip(), &shared);
                    drop(serving);
                });
            }
            Ok(_) => {}
            Err(_) => thread::sleep(Duration::from_millis(30)),
        }
    }
}

/// Answers one request, and closes.
fn serve(mut stream: TcpStream, from: IpAddr, shared: &Shared) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let deadline = Instant::now() + PATIENCE;
    let mut head = Vec::new();
    let mut buffer = [0; 512];
    while !head.windows(4).any(|end| end == b"\r\n\r\n") {
        if head.len() > MOST {
            return reply(&mut stream, "431 Request Header Fields Too Large", "");
        }
        // The deadline is for the whole request, so that a trickle of bytes can't hold a connection.
        let left = deadline.saturating_duration_since(Instant::now()).max(Duration::from_millis(1));
        stream.set_read_timeout(Some(left))?;
        let count = stream.read(&mut buffer)?;
        if count == 0 || Instant::now() > deadline {
            return Ok(());
        }
        head.extend_from_slice(&buffer[..count]);
    }
    let (status, body) = answer(&String::from_utf8_lossy(&head), from, shared);
    reply(&mut stream, status, &body)
}

fn reply(stream: &mut TcpStream, status: &str, body: &str) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )
}

/// The status and body for a request's first line and headers.
fn answer(head: &str, from: IpAddr, shared: &Shared) -> (&'static str, String) {
    let refused = |status| (status, String::new());
    let mut lines = head.split("\r\n\r\n").next().unwrap_or_default().split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (Some(method), Some(target), Some("HTTP/1.1"), None) = (first.next(), first.next(), first.next(), first.next())
    else {
        return refused("400 Bad Request");
    };
    let headers: Option<Vec<_>> = lines.map(|line| line.split_once(':')).collect();
    let Some(headers) = headers else { return refused("400 Bad Request") };
    let header =
        |name: &str| headers.iter().find(|header| header.0.eq_ignore_ascii_case(name)).map(|header| header.1.trim());
    // Neither request has a body.
    if header("Content-Length").is_some_and(|length| length != "0") || header("Transfer-Encoding").is_some() {
        return refused("413 Content Too Large");
    }

    {
        let mut turned_away = lock(&shared.turned_away);
        turned_away.retain(|_, until| *until > Instant::now());
        if turned_away.contains_key(&from) {
            return refused("429 Too Many Requests");
        }
        if header("X-Code") != Some(shared.code.as_str()) {
            turned_away.insert(from, Instant::now() + PENALTY);
            return refused("401 Unauthorized");
        }
    }

    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let value =
        |name: &str| query.split('&').filter_map(|pair| pair.split_once('=')).find(|p| p.0 == name).map(|p| p.1);
    match (method, path) {
        ("GET", "/v1/state") => {
            let after = value("after").and_then(|after| after.parse().ok()).unwrap_or(0);
            ("200 OK", state(shared, value("view").unwrap_or_default(), after))
        }
        ("POST", "/v1/tune") => {
            let band = View::ALL.freq(0.0)..=View::ALL.freq(1.0);
            match value("freq").and_then(|freq| freq.parse::<f64>().ok()).filter(|freq| freq.is_finite()) {
                Some(freq) => {
                    // A flood of them is dropped, not queued.
                    _ = shared.tunes.try_send(freq.clamp(*band.start(), *band.end()));
                    refused("204 No Content")
                }
                None => refused("400 Bad Request"),
            }
        }
        _ => refused("404 Not Found"),
    }
}

/// The snapshot as JSON. The rows after number `after` are sent, or all of them if the watch's are of another view: of
/// another run, or cut around another frequency.
fn state(shared: &Shared, seen: &str, after: u64) -> String {
    let snapshot = lock(&shared.snapshot);
    let view = format!("{:x}-{}", shared.run, snapshot.low);
    let held = snapshot.cells.len() / WIDTH;
    let new = if seen == view { snapshot.made.saturating_sub(after).min(held as u64) as usize } else { held };
    format!(
        "{{\"view\":\"{view}\",\"low\":{},\"span\":{SPAN},\"tuned\":{},\"signal\":{:.1},\"made\":{},\"width\":{WIDTH},\
         \"rows\":\"{}\"}}",
        snapshot.low,
        snapshot.tuned,
        snapshot.signal,
        snapshot.made,
        base64(&snapshot.cells[..new * WIDTH]),
    )
}

fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let mut three = [0; 4];
        three[1..=chunk.len()].copy_from_slice(chunk);
        let number = u32::from_be_bytes(three);
        for i in 0..4 {
            let digit = DIGITS[(number >> (18 - 6 * i) & 63) as usize];
            out.push(if i <= chunk.len() { digit as char } else { '=' });
        }
    }
    out
}

#[cfg(test)]
pub mod tests;
