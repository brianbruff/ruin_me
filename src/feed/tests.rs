use super::*;
use crate::controls::Controls;
use sdr_engine::{Complex32, Config, Radio, SAMPLE_RATE};

/// Sends `request` to the feed at `port`, and gives its whole reply.
pub fn ask(port: u16, request: &str) -> String {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut reply = String::new();
    // A connection closed on unread bytes can end in a reset.
    _ = stream.read_to_string(&mut reply);
    reply
}

pub fn get(query: &str, code: u32) -> String {
    format!("GET /v1/state?{query} HTTP/1.1\r\nHost: mac\r\nX-Code: {code}\r\n\r\n")
}

pub fn post(query: &str, code: u32) -> String {
    format!("POST /v1/tune?{query} HTTP/1.1\r\nHost: mac\r\nx-code: {code}\r\nContent-Length: 0\r\n\r\n")
}

fn status(reply: &str) -> &str {
    reply.split(' ').nth(1).unwrap_or_default()
}

/// A value in the reply's JSON.
fn field<'a>(reply: &'a str, name: &str) -> &'a str {
    let from = reply.split_once(&format!("\"{name}\":")).unwrap().1;
    from.split([',', '}']).next().unwrap().trim_matches('"')
}

const CODE: u32 = 12_345_678;

fn feed() -> Feed {
    Feed::start(0, CODE).unwrap()
}

/// `receiver`, after `seconds` more of the band, published.
fn listen_for(feed: &Feed, receiver: &mut Receiver, radio: &mut Radio, seconds: f64) {
    let mut samples = vec![Complex32::default(); (seconds * SAMPLE_RATE) as usize];
    radio.read(&mut samples);
    receiver.push(&samples);
    feed.publish(receiver, &Settings::read(&Controls::default()));
}

/// How many rows a reply has.
fn rows(reply: &str) -> usize {
    let text = field(reply, "rows");
    (text.len() / 4 * 3 - text.matches('=').count()) / WIDTH
}

#[test]
fn base64_is_the_usual() {
    let coded = [&b""[..], b"f", b"fo", b"foo", b"foob"].map(base64);
    assert_eq!(coded, ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]);
}

#[test]
fn a_wrong_or_missing_code_is_refused_and_slowed() {
    let feed = feed();
    let missing = "GET /v1/state HTTP/1.1\r\n\r\n";
    assert_eq!(status(&ask(feed.port, missing)), "401");
    // Even the right one, until the penalty is over.
    assert_eq!(status(&ask(feed.port, &get("", CODE))), "429");
    thread::sleep(PENALTY);
    assert_eq!(status(&ask(feed.port, &post("freq=14074000", CODE + 1))), "401");
    assert!(feed.tunes.try_recv().is_err());
    thread::sleep(PENALTY);
    assert_eq!(status(&ask(feed.port, &get("", CODE))), "200");
}

#[test]
fn malformed_and_oversized_requests_are_refused() {
    let feed = feed();
    let with = |line: &str| format!("{line}\r\nX-Code: {CODE}\r\n\r\n");
    for (request, expected) in [
        (with("nonsense"), "400"),
        (with("GET /v1/state HTTP/1.1\r\nno colon"), "400"),
        (with("GET /settings.txt HTTP/1.1"), "404"),
        (with("GET /../../etc/passwd HTTP/1.1"), "404"),
        (with("DELETE /v1/state HTTP/1.1"), "404"),
        (with("POST /v1/tune HTTP/1.1"), "400"),
        (with("POST /v1/tune?freq=NaN HTTP/1.1"), "400"),
        (with("POST /v1/tune?freq=1 HTTP/1.1\r\nContent-Length: 9"), "413"),
        (format!("GET /{} HTTP/1.1", "a".repeat(MOST + 100)), "431"),
    ] {
        let reply = ask(feed.port, &request);
        // The oversized one may be reset before its answer is read.
        assert!(status(&reply) == expected || (expected == "431" && reply.is_empty()), "{request:.60}: {reply}");
    }
    assert!(feed.tunes.try_recv().is_err());
}

#[test]
fn tuning_is_kept_to_the_band() {
    let feed = feed();
    for (asked, tuned) in [("0", View::ALL.freq(0.0)), ("1e30", View::ALL.freq(1.0)), ("14074000", 14_074_000.0)] {
        assert_eq!(status(&ask(feed.port, &post(&format!("freq={asked}"), CODE))), "204");
        assert_eq!(feed.tunes.recv_timeout(Duration::from_secs(1)), Ok(tuned));
    }
}

#[test]
fn rows_are_neither_repeated_nor_skipped() {
    let feed = feed();
    let (mut receiver, mut radio) = (Receiver::new(Config::default()), Radio::new());
    listen_for(&feed, &mut receiver, &mut radio, 1.0);
    let first = ask(feed.port, &get("", CODE));
    let made: u64 = field(&first, "made").parse().unwrap();
    assert_eq!((made, rows(&first) as u64), (receiver.made(), receiver.made()));
    let seen = field(&first, "view").to_string();
    let again = ask(feed.port, &get(&format!("view={seen}&after={made}"), CODE));
    assert_eq!(rows(&again), 0);

    listen_for(&feed, &mut receiver, &mut radio, 0.5);
    let next = ask(feed.port, &get(&format!("view={seen}&after={made}"), CODE));
    assert_eq!(rows(&next) as u64, receiver.made() - made);

    // Retuned, the rows are cut anew, so all of them come again.
    receiver.tune(14_074_000.0);
    feed.publish(&receiver, &Settings::read(&Controls::default()));
    let retuned = ask(feed.port, &get(&format!("view={seen}&after={}", receiver.made()), CODE));
    assert_ne!(field(&retuned, "view"), seen);
    assert_eq!(rows(&retuned) as u64, receiver.made());

    listen_for(&feed, &mut receiver, &mut radio, 30.0);
    assert_eq!(rows(&ask(feed.port, &get("", CODE))), ROWS);
}

#[test]
fn a_stalled_client_holds_up_nothing() {
    let feed = feed();
    let mut stalled = TcpStream::connect((Ipv4Addr::LOCALHOST, feed.port)).unwrap();
    stalled.write_all(b"GET /v1/state HT").unwrap();
    let (mut receiver, mut radio) = (Receiver::new(Config::default()), Radio::new());
    let started = Instant::now();
    listen_for(&feed, &mut receiver, &mut radio, 0.2);
    assert_eq!(status(&ask(feed.port, &get("", CODE))), "200");
    assert!(started.elapsed() < PATIENCE, "{:?}", started.elapsed());
    // And it's let go of in the end.
    stalled.set_read_timeout(Some(PATIENCE * 3)).unwrap();
    assert_eq!(stalled.read(&mut [0; 1]).unwrap_or(0), 0);
}

#[test]
fn dropping_it_frees_the_port() {
    let port = feed().port;
    assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err());
    assert!(Feed::start(port, CODE).is_ok());
}
