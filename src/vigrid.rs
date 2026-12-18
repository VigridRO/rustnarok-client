//! Vigrid's Auto bridge: a second TCP connection to the map server the game entered, which speaks lines of text
//! (rathena-vigrid's `src/map/vigrid_auto_bridge.hpp`; Caravan's `Port/vigrid/core/bridge.cpp` and `protocol.cpp`).
//!
//! Wire format, little-endian:
//! - HELLO `0x0F10` C->S: u16 id, u16 len (16), u32 account id, u32 char id, u32 auth code (login_id1).
//! - REQ `0x0F11` C->S: u16 id, u16 len, u16 req_id (> 0), the text (at most 512 bytes).
//! - REPLY `0x0F12` S->C: u16 id, u16 len, u16 req_id, the text: `[vgauto] ...` lines joined by `\n`. A request's reply
//!   may span several packets and ends with the line `[vgauto] end`; req_id 0 is a one-line push with no end line (the
//!   hello's result, `[vgauto] running=1 mapok=0`, ...).
//!
//! One worker thread owns the socket. It waits a settle delay after the map login, connects, says hello, and after
//! `hello ok` sends `get`. Every `key=value` it hears goes into the shared state the Quick bar reads, so nothing is
//! lost while the map is still loading.

use std::collections::{HashMap, VecDeque};
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rustnarok_client::net::MapTicket;

// ponytail: the Auto core isn't wired to a window yet; the allows go with the window.
#[allow(dead_code)]
pub mod auto_layout;
#[allow(dead_code)]
pub mod auto_model;
#[allow(dead_code)]
pub mod auto_session;
pub mod db_client;
pub mod db_layout;
pub mod db_model;
pub mod db_page_view;
pub mod text_wrap;

const HELLO: u16 = 0x0F10;
const REQ: u16 = 0x0F11;
const REPLY: u16 = 0x0F12;
const HEADER_LEN: usize = 6;
const REQ_TEXT_MAX: usize = 512;
/// Unfinished reply text kept per connection before the stream counts as broken.
const PENDING_MAX: usize = 1 << 20;
const PREFIX: &str = "[vgauto] ";
const END_LINE: &str = "[vgauto] end";
/// Replies and pushes kept for the game to take; past this the oldest go.
const KEPT_REPLIES: usize = 256;

/// After a map login, before the first connect: the server only lets in a character that is already in game.
const SETTLE: Duration = Duration::from_millis(3000);
/// For the TCP connect, then for the hello's answer.
const STEP_TIMEOUT: Duration = Duration::from_millis(10_000);
/// The longest the worker blocks on the socket, so requests go out promptly.
const SOCKET_WAIT: Duration = Duration::from_millis(50);
/// A refused hello is tried again only this soon after the map login, at most `REFUSAL_RETRIES` times.
const REFUSAL_WINDOW: Duration = Duration::from_millis(30_000);
const REFUSAL_RETRIES: u32 = 3;

pub fn hello(account_id: u32, character_id: u32, login_id1: u32) -> Vec<u8> {
    let mut packet = Vec::with_capacity(16);
    packet.extend_from_slice(&HELLO.to_le_bytes());
    packet.extend_from_slice(&16u16.to_le_bytes());
    for value in [account_id, character_id, login_id1] {
        packet.extend_from_slice(&value.to_le_bytes());
    }
    packet
}

/// A request; text past 512 bytes is cut, as the server reads no more.
pub fn request(req_id: u16, text: &str) -> Vec<u8> {
    let text = &text.as_bytes()[..text.len().min(REQ_TEXT_MAX)];
    let mut packet = Vec::with_capacity(HEADER_LEN + text.len());
    packet.extend_from_slice(&REQ.to_le_bytes());
    packet.extend_from_slice(&((HEADER_LEN + text.len()) as u16).to_le_bytes());
    packet.extend_from_slice(&req_id.to_le_bytes());
    packet.extend_from_slice(text);
    packet
}

/// One finished reply: a request's lines without the end line (req_id > 0), or one push line (req_id 0).
#[derive(Debug, PartialEq)]
pub struct Reply {
    pub req_id: u16,
    pub lines: Vec<String>,
}

/// Puts REPLY packets back together from the TCP stream.
#[derive(Default)]
pub struct ReplyReader {
    buf: Vec<u8>,
    pending: HashMap<u16, Vec<String>>,
    pending_bytes: usize,
    ready: VecDeque<Reply>,
    broken: bool,
}

impl ReplyReader {
    pub fn feed(&mut self, data: &[u8]) {
        if self.broken {
            return;
        }
        self.buf.extend_from_slice(data);
        let mut pos = 0;
        while !self.broken && self.buf.len() - pos >= HEADER_LEN {
            let at = |i: usize| u16::from_le_bytes([self.buf[pos + i], self.buf[pos + i + 1]]);
            let (id, len, req_id) = (at(0), usize::from(at(2)), at(4));
            if id != REPLY || len < HEADER_LEN {
                self.broken = true;
                break;
            }
            if self.buf.len() - pos < len {
                break;
            }
            let text = String::from_utf8_lossy(&self.buf[pos + HEADER_LEN..pos + len]).into_owned();
            for line in text.split('\n').filter(|line| !line.is_empty()) {
                self.add_line(req_id, line);
            }
            pos += len;
        }
        self.buf.drain(..pos);
    }

    fn add_line(&mut self, req_id: u16, line: &str) {
        if req_id == 0 {
            self.ready.push_back(Reply { req_id, lines: vec![line.to_owned()] });
        } else if line == END_LINE {
            let lines = self.pending.remove(&req_id).unwrap_or_default();
            self.pending_bytes -= lines.iter().map(String::len).sum::<usize>();
            self.ready.push_back(Reply { req_id, lines });
        } else {
            self.pending.entry(req_id).or_default().push(line.to_owned());
            self.pending_bytes += line.len();
            self.broken |= self.pending_bytes > PENDING_MAX;
        }
    }

    pub fn next(&mut self) -> Option<Reply> {
        self.ready.pop_front()
    }

    /// The stream was malformed (wrong packet id, bad length, a runaway reply): drop the connection.
    pub fn broken(&self) -> bool {
        self.broken
    }
}

/// Lines that carry no state of their own: rows, echoes and the offline farm's lines, whose `mapok` is another map's
/// (Caravan's `is_not_state_line`, plus the `list` rows it routes elsewhere, and the Database's lines and warps).
const NOT_STATE: [&str; 10] = ["bag ", "ok ", "lv ", "sold ", "offline", "profile ", "warp ", "list ", "db ", "warpnpc "];

/// The `key=int` words of `[vgauto] ...` state lines; other words are skipped, the last duplicate wins. A key is
/// letters, digits, `_` and `.` (`skillslot.3`).
pub fn parse_kv<'a>(lines: impl IntoIterator<Item = &'a String>) -> Vec<(String, i32)> {
    let is_key = |key: &str| !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.');
    lines
        .into_iter()
        .filter_map(|line| line.strip_prefix(PREFIX))
        .filter(|rest| !NOT_STATE.iter().any(|head| rest.starts_with(head)))
        .flat_map(|rest| rest.split(' '))
        .filter_map(|word| {
            let (key, value) = word.split_once('=')?;
            is_key(key).then_some(())?;
            Some((key.to_owned(), value.parse().ok()?))
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    /// Waiting to connect, connecting, or waiting for the hello's answer.
    Connecting,
    /// Hello accepted: requests go out.
    Ready,
    /// Hello refused for good (a server without the bridge, or a character not in game): nothing more until the next map login.
    Refused,
    /// The connection dropped; a retry is scheduled.
    Lost,
}

struct Shared {
    state: State,
    /// Every `key=value` heard on this map login: `running`, `mapok`, ...
    values: HashMap<String, i32>,
    /// Every reply and push not yet taken by the game (`Bridge::take_replies`).
    replies: VecDeque<Reply>,
}

/// The game's end of the bridge. Dropping it closes the connection and ends the worker.
pub struct Bridge {
    shared: Arc<Mutex<Shared>>,
    requests: Sender<(u16, String)>,
    /// The last request id handed out; the worker's own `get` after a hello takes one too.
    last_id: Arc<AtomicU16>,
}

/// The next request id: 1 to 65535, then 1 again.
fn next_id(last: &AtomicU16) -> u16 {
    let mut id = last.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
    if id == 0 {
        id = last.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
    }
    id
}

impl Bridge {
    /// Starts the worker for this map login; `wake` runs whenever the shared state changed.
    pub fn start(ticket: &MapTicket, wake: impl Fn() + Send + 'static) -> Self {
        let shared = Arc::new(Mutex::new(Shared { state: State::Connecting, values: HashMap::new(), replies: VecDeque::new() }));
        let last_id = Arc::new(AtomicU16::new(0));
        let (requests, queue) = mpsc::channel();
        let (ip, port) = ticket.address;
        let worker = Worker {
            address: SocketAddr::from((ip, port)),
            hello: hello(ticket.account_id, ticket.character_id, ticket.login_id1),
            shared: shared.clone(),
            queue,
            wake: Box::new(wake),
            last_id: last_id.clone(),
        };
        std::thread::spawn(move || worker.run());
        Self { shared, requests, last_id }
    }

    pub fn state(&self) -> State {
        self.shared.lock().unwrap().state
    }

    pub fn value(&self, key: &str) -> Option<i32> {
        self.shared.lock().unwrap().values.get(key).copied()
    }

    /// Queues a request (`start`, `get`, ...) and returns its id, which its reply carries; None when the bridge isn't
    /// Ready, and then nothing is sent.
    pub fn send(&self, text: &str) -> Option<u16> {
        (self.state() == State::Ready).then_some(())?;
        let id = next_id(&self.last_id);
        self.requests.send((id, text.to_owned())).ok()?;
        Some(id)
    }

    /// The replies and pushes heard since the last call, oldest first. Emptied on every accepted hello.
    pub fn take_replies(&self) -> Vec<Reply> {
        self.shared.lock().unwrap().replies.drain(..).collect()
    }
}

struct Worker {
    address: SocketAddr,
    hello: Vec<u8>,
    shared: Arc<Mutex<Shared>>,
    queue: Receiver<(u16, String)>,
    wake: Box<dyn Fn() + Send>,
    last_id: Arc<AtomicU16>,
}

/// How one connection ended.
enum End {
    /// The game dropped its `Bridge`: stop.
    Quit,
    Refused,
    Lost,
}

impl Worker {
    fn run(mut self) {
        let login = Instant::now();
        let (mut refusals, mut losses) = (0u32, 0usize);
        let mut wait = SETTLE;
        loop {
            if !self.sleep(wait) {
                return;
            }
            self.set_state(State::Connecting);
            match self.session() {
                End::Quit => return,
                End::Refused if login.elapsed() <= REFUSAL_WINDOW && refusals < REFUSAL_RETRIES => {
                    refusals += 1;
                    self.set_state(State::Connecting);
                    wait = SETTLE;
                }
                End::Refused => {
                    self.set_state(State::Refused);
                    // Idle until the game drops us at the next map login.
                    while self.queue.recv().is_ok() {}
                    return;
                }
                End::Lost => {
                    self.set_state(State::Lost);
                    wait = Duration::from_millis([5000, 10_000, 30_000][losses.min(2)]);
                    losses += 1;
                }
            }
        }
    }

    /// Sleeps `wait`, dropping requests meanwhile (they are only for a Ready bridge); false once the game is gone.
    fn sleep(&self, wait: Duration) -> bool {
        let until = Instant::now() + wait;
        while Instant::now() < until {
            match self.queue.recv_timeout(until - Instant::now()) {
                Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return false,
            }
        }
        true
    }

    fn session(&mut self) -> End {
        let Ok(mut stream) = TcpStream::connect_timeout(&self.address, STEP_TIMEOUT) else { return End::Lost };
        let _ = stream.set_nodelay(true);
        if stream.set_read_timeout(Some(SOCKET_WAIT)).is_err() || stream.write_all(&self.hello).is_err() {
            return End::Lost;
        }
        let (mut reader, mut buf) = (ReplyReader::default(), [0u8; 4096]);
        let (mut ready, asked) = (false, Instant::now());
        loop {
            if ready {
                loop {
                    match self.queue.try_recv() {
                        Ok((id, text)) => {
                            if stream.write_all(&request(id, &text)).is_err() {
                                return End::Lost;
                            }
                        }
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => return End::Quit,
                    }
                }
            } else if asked.elapsed() > STEP_TIMEOUT {
                return End::Refused;
            }
            match stream.read(&mut buf) {
                // The server closes a refused hello, sometimes without a word.
                Ok(0) => return if ready { End::Lost } else { End::Refused },
                Ok(n) => reader.feed(&buf[..n]),
                Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(_) => return End::Lost,
            }
            if reader.broken() {
                return End::Lost;
            }
            let mut changed = false;
            while let Some(reply) = reader.next() {
                let first = reply.lines.first().map(String::as_str).unwrap_or("");
                if reply.req_id == 0 && first.starts_with("[vgauto] hello ok") {
                    ready = true;
                    let mut shared = self.shared.lock().unwrap();
                    shared.values.clear();
                    shared.replies.clear();
                    drop(shared);
                    self.set_state(State::Ready);
                    if stream.write_all(&request(next_id(&self.last_id), "get")).is_err() {
                        return End::Lost;
                    }
                } else if reply.req_id == 0 && first == "[vgauto] hello refused" {
                    return End::Refused;
                }
                let mut shared = self.shared.lock().unwrap();
                shared.values.extend(parse_kv(&reply.lines));
                if shared.replies.len() == KEPT_REPLIES {
                    shared.replies.pop_front();
                }
                shared.replies.push_back(reply);
                changed = true;
            }
            if changed {
                (self.wake)();
            }
        }
    }

    fn set_state(&self, state: State) {
        let changed = std::mem::replace(&mut self.shared.lock().unwrap().state, state) != state;
        if changed {
            (self.wake)();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(req_id: u16, text: &str) -> Vec<u8> {
        let mut packet = REPLY.to_le_bytes().to_vec();
        packet.extend_from_slice(&((HEADER_LEN + text.len()) as u16).to_le_bytes());
        packet.extend_from_slice(&req_id.to_le_bytes());
        packet.extend_from_slice(text.as_bytes());
        packet
    }

    /// Against a running Vigrid rathena: enters the map, then talks over the bridge. Toggles Auto (and back) only where
    /// the map allows it. `RUSTNAROK_CLIENT_TEST_ACCOUNT=user:password RUSTNAROK_CLIENT_SERVER=127.0.0.1:7900
    /// RUSTNAROK_CLIENT_PACKETVER=20260219 cargo test --release --bin rustnarok-client vigrid_live -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn vigrid_live() {
        use rustnarok_client::net::{self, CharEvent, CharSession, MapEvent, MapSession, login};
        let account = std::env::var("RUSTNAROK_CLIENT_TEST_ACCOUNT").unwrap();
        let (user, password) = account.split_once(':').unwrap();
        let server = std::env::var("RUSTNAROK_CLIENT_SERVER").unwrap_or_else(|_| "127.0.0.1:7900".into());
        net::set_packetver(std::env::var("RUSTNAROK_CLIENT_PACKETVER").map_or(20260219, |v| v.parse().unwrap()));
        let accepted = login(&server, 55, user, password).unwrap();
        let (sender, receiver) = mpsc::channel();
        let mut chars = CharSession::connect(&accepted.char_servers[0], &accepted, move |event| {
            let _ = sender.send(event);
        })
        .unwrap();
        let slot = std::env::var("RUSTNAROK_CLIENT_TEST_SLOT").map_or(0, |slot| slot.parse().unwrap());
        let mut selected = false;
        let (character_id, address) = loop {
            match receiver.recv_timeout(Duration::from_secs(10)).unwrap() {
                CharEvent::ZoneServer { character_id, ip, port, .. } => break (character_id, (ip, port)),
                CharEvent::Characters { .. } if !selected => {
                    selected = true;
                    chars.select(slot).unwrap();
                }
                other => eprintln!("char: {other:?}"),
            }
        };
        drop(chars);
        let ticket = MapTicket { address, account_id: accepted.account_id, character_id, login_id1: accepted.login_id1, sex: accepted.sex };
        let (sender, receiver) = mpsc::channel();
        let mut map = MapSession::connect(&ticket, 0, move |event| {
            let _ = sender.send(event);
        })
        .unwrap();
        loop {
            match receiver.recv_timeout(Duration::from_secs(10)).unwrap() {
                MapEvent::Entered { position, .. } => break eprintln!("entered at {position:?}"),
                MapEvent::Disconnected(error) => panic!("{error}"),
                _ => continue,
            }
        }
        map.loaded(0).unwrap();

        let (woke, wakes) = mpsc::channel();
        let bridge = Bridge::start(&ticket, move || {
            let _ = woke.send(());
        });
        let until = |what: &str, done: &dyn Fn(&Bridge) -> bool| {
            let deadline = Instant::now() + Duration::from_secs(20);
            while !done(&bridge) {
                assert!(Instant::now() < deadline, "no {what}: {:?}, running {:?}", bridge.state(), bridge.value("running"));
                let _ = wakes.recv_timeout(Duration::from_millis(200));
                while receiver.try_recv().is_ok() {}
            }
            eprintln!("{what}: {:?} running={:?} mapok={:?}", bridge.state(), bridge.value("running"), bridge.value("mapok"));
        };
        until("ready", &|bridge| bridge.state() == State::Ready && bridge.value("running").is_some());
        if bridge.value("running") == Some(0) && bridge.value("mapok") != Some(0) {
            assert!(bridge.send("start").is_some() && bridge.send("get").is_some());
            until("started", &|bridge| bridge.value("running") == Some(1));
            assert!(bridge.send("stop").is_some() && bridge.send("get").is_some());
            until("stopped", &|bridge| bridge.value("running") == Some(0));
        } else {
            eprintln!("not toggled: Auto may not run here, or already runs");
        }
        drop(bridge);
        drop(map);
    }

    #[test]
    fn encodes_hello_and_request() {
        assert_eq!(hello(2000001, 150001, 0x11223344), [0x10, 0x0F, 16, 0, 0x81, 0x84, 0x1E, 0, 0xF1, 0x49, 0x02, 0, 0x44, 0x33, 0x22, 0x11]);
        assert_eq!(request(7, "get"), [0x11, 0x0F, 9, 0, 7, 0, b'g', b'e', b't']);
        assert_eq!(request(1, &"x".repeat(600)).len(), HEADER_LEN + REQ_TEXT_MAX);
    }

    #[test]
    fn joins_a_reply_split_over_packets_and_reads() {
        let mut stream = reply(0, "[vgauto] hello ok Razi");
        stream.extend(reply(3, "[vgauto] running=0 mapok=1\n[vgauto] target_mob=0"));
        stream.extend(reply(3, "[vgauto] end"));
        let mut reader = ReplyReader::default();
        // Byte by byte: a packet cut anywhere waits for its rest.
        for byte in &stream {
            reader.feed(std::slice::from_ref(byte));
        }
        assert_eq!(reader.next(), Some(Reply { req_id: 0, lines: vec!["[vgauto] hello ok Razi".into()] }));
        assert_eq!(reader.next(), Some(Reply { req_id: 3, lines: vec!["[vgauto] running=0 mapok=1".into(), "[vgauto] target_mob=0".into()] }));
        assert_eq!(reader.next(), None);
        assert!(!reader.broken());
    }

    #[test]
    fn request_ids_skip_zero() {
        let last = AtomicU16::new(65534);
        assert_eq!([next_id(&last), next_id(&last), next_id(&last)], [65535, 1, 2]);
    }

    #[test]
    fn a_wrong_packet_breaks_the_stream() {
        let mut reader = ReplyReader::default();
        reader.feed(&[0x11, 0x0F, 6, 0, 1, 0]);
        assert!(reader.broken());
        reader.feed(&reply(0, "[vgauto] open"));
        assert_eq!(reader.next(), None);
    }

    #[test]
    fn reads_key_values() {
        let lines = [
            "[vgauto] running=1 mapok=0 skillslot.3=5",
            "[vgauto] name=abc x= =4 a-b=2 running=0",
            "other=9",
            // The offline farm's map, not this one: its mapok must not reach the Quick bar.
            "[vgauto] offline vip=1 mapok=1 map=gl_knt02 x=150",
            "[vgauto] list 3 1002:Poring:1",
        ]
        .map(String::from);
        let values: HashMap<_, _> = parse_kv(&lines).into_iter().collect();
        assert_eq!(values, HashMap::from([("running".into(), 0), ("mapok".into(), 0), ("skillslot.3".into(), 5)]));
    }
}
