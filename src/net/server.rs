//! A room listening on a TCP port for WebSocket players. Plain `ws://` on the
//! LAN; behind any HTTP tunnel (cloudflared, ngrok, …) players use `wss://`.

use std::collections::HashMap;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use tungstenite::handshake::server::{Request, Response};
use tungstenite::protocol::WebSocketConfig;

use super::io::{HANDSHAKE_TIMEOUT, POLL, pump};
use super::room::{Out, Room, To};
use super::wire::{self, ClientMsg};
use crate::game::Rules;

/// Tried first, so the port to tunnel stays the same between runs.
pub const DEFAULT_PORT: u16 = 7878;
/// Players only send short actions; the room never buffers more than this.
const MAX_FRAME_BYTES: usize = 64 * 1024;

struct Hub {
    room: Room,
    peers: HashMap<u32, Sender<Vec<u8>>>,
    epoch: Instant,
}

impl Hub {
    fn now_ms(&self) -> u64 {
        self.epoch.elapsed().as_millis() as u64
    }

    fn dispatch(&self, outs: Vec<Out>) {
        for out in outs {
            let frame = wire::encode(&out.msg);
            for (cid, peer) in &self.peers {
                if out.to == To::All || out.to == To::One(*cid) {
                    let _ = peer.send(frame.clone());
                }
            }
        }
    }
}

fn lock(hub: &Mutex<Hub>) -> MutexGuard<'_, Hub> {
    hub.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Dropping the server closes the room.
pub struct RoomServer {
    pub port: u16,
    host_key: String,
    stop: Arc<AtomicBool>,
}

impl RoomServer {
    pub fn start(rules: Rules, port: u16) -> io::Result<Self> {
        let listener =
            TcpListener::bind(("0.0.0.0", port)).or_else(|_| TcpListener::bind(("0.0.0.0", 0)))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let stop = Arc::new(AtomicBool::new(false));
        let hub = Arc::new(Mutex::new(Hub {
            room: Room::new(rules),
            peers: HashMap::new(),
            epoch: Instant::now(),
        }));
        let host_key = format!("{:032x}", rand::random::<u128>());
        let flag = Arc::clone(&stop);
        let key = host_key.clone();
        thread::spawn(move || accept_loop(&listener, &hub, &flag, &key));
        Ok(Self {
            port,
            host_key,
            stop,
        })
    }

    /// The address the host's own window joins with; the key never leaves
    /// this process, so nobody outside can take the host's seat.
    pub fn host_url(&self) -> String {
        format!("ws://127.0.0.1:{}/?host={}", self.port, self.host_key)
    }
}

impl Drop for RoomServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn accept_loop(listener: &TcpListener, hub: &Arc<Mutex<Hub>>, stop: &Arc<AtomicBool>, key: &str) {
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                let hub = Arc::clone(hub);
                let stop = Arc::clone(stop);
                let key = key.to_owned();
                thread::spawn(move || serve(stream, &hub, &stop, &key));
            }
            Err(err) if err.kind() == ErrorKind::WouldBlock => {
                {
                    let mut hub = lock(hub);
                    let now = hub.now_ms();
                    let outs = hub.room.tick(now);
                    hub.dispatch(outs);
                }
                thread::sleep(Duration::from_millis(15));
            }
            // A failed accept must not end the room.
            Err(_) => thread::sleep(Duration::from_millis(15)),
        }
    }
}

/// Waits for the request head and reports whether it asks for a WebSocket.
fn wants_websocket(stream: &TcpStream) -> bool {
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut buf = [0u8; 4096];
    loop {
        let seen = match stream.peek(&mut buf) {
            Ok(0) => return false,
            Ok(n) => n,
            Err(err) if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => 0,
            Err(_) => return false,
        };
        let head = String::from_utf8_lossy(&buf[..seen]).to_ascii_lowercase();
        if head.contains("\r\n\r\n") || seen == buf.len() || Instant::now() >= deadline {
            return head
                .lines()
                .any(|line| line.starts_with("upgrade:") && line.contains("websocket"));
        }
        thread::sleep(Duration::from_millis(5));
    }
}

fn serve(stream: TcpStream, hub: &Mutex<Hub>, stop: &AtomicBool, key: &str) {
    // On macOS/BSD an accepted socket inherits the listener's non-blocking mode.
    if stream.set_nonblocking(false).is_err()
        || stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT)).is_err()
        || stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT)).is_err()
    {
        return;
    }
    let _ = stream.set_nodelay(true);
    if !wants_websocket(&stream) {
        // Someone opened the tunnel address in a browser.
        let body = "tycoon-io online room.\nJoin from the game: Join online game, then paste this address.\n";
        let mut stream = stream;
        let _ = stream.read(&mut [0u8; 4096]);
        let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.shutdown(Shutdown::Write);
        return;
    }
    let limits = WebSocketConfig::default()
        .max_message_size(Some(MAX_FRAME_BYTES))
        .max_frame_size(Some(MAX_FRAME_BYTES));
    let mut host = false;
    // The error type is fixed by tungstenite's handshake callback.
    #[allow(clippy::result_large_err)]
    let read_query = |request: &Request, response: Response| {
        let wanted = format!("host={key}");
        host = request
            .uri()
            .query()
            .is_some_and(|query| query.split('&').any(|pair| pair == wanted));
        Ok(response)
    };
    let Ok(mut ws) = tungstenite::accept_hdr_with_config(stream, read_query, Some(limits)) else {
        return;
    };
    if ws.get_ref().set_read_timeout(Some(POLL)).is_err() {
        return;
    }
    let (tx, rx) = mpsc::channel();
    let cid = {
        let mut hub = lock(hub);
        let cid = hub.room.connect(host);
        hub.peers.insert(cid, tx);
        cid
    };
    pump(&mut ws, &rx, stop, |frame| {
        if let Some(msg) = wire::decode::<ClientMsg>(&frame) {
            let mut hub = lock(hub);
            let now = hub.now_ms();
            let outs = hub.room.handle(cid, msg, now);
            hub.dispatch(outs);
        }
    });
    let mut hub = lock(hub);
    hub.peers.remove(&cid);
    let now = hub.now_ms();
    let outs = hub.room.leave(cid, now);
    hub.dispatch(outs);
}

/// This machine's address on the local network, for players in the same room.
pub fn lan_address() -> Option<String> {
    // Connecting a UDP socket sends nothing; it only picks the outgoing interface.
    let socket = std::net::UdpSocket::bind(("0.0.0.0", 0)).ok()?;
    socket.connect(("8.8.8.8", 80)).ok()?;
    Some(socket.local_addr().ok()?.ip().to_string())
}
