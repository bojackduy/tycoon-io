//! A player's connection to a room. Connecting and all socket work happen on a
//! background thread, so the interface never waits on the network.

use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use tungstenite::client::IntoClientRequest;
use tungstenite::http::HeaderValue;
use tungstenite::stream::MaybeTlsStream;

use super::io::{HANDSHAKE_TIMEOUT, POLL, pump};
use super::url::Endpoint;
use super::wire::{self, ClientMsg, ServerMsg};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub enum NetEvent {
    Connected,
    Msg(ServerMsg),
    /// The connection failed or ended; carries the reason.
    Closed(String),
}

pub struct NetClient {
    tx: Sender<Vec<u8>>,
    rx: Receiver<NetEvent>,
    stop: Arc<AtomicBool>,
}

impl NetClient {
    pub fn connect(endpoint: Endpoint) -> Self {
        let (tx, outbound) = mpsc::channel();
        let (events, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        thread::spawn(move || {
            let reason = match open(&endpoint) {
                Ok(mut ws) => {
                    let _ = events.send(NetEvent::Connected);
                    pump(&mut ws, &outbound, &flag, |frame| {
                        if let Some(msg) = wire::decode::<ServerMsg>(&frame) {
                            let _ = events.send(NetEvent::Msg(msg));
                        }
                    });
                    tr!("Mất kết nối với phòng.", "Disconnected from the room.").to_owned()
                }
                Err(reason) => reason,
            };
            let _ = events.send(NetEvent::Closed(reason));
        });
        Self { tx, rx, stop }
    }

    pub fn send(&self, msg: &ClientMsg) {
        let _ = self.tx.send(wire::encode(msg));
    }

    pub fn try_recv(&self) -> Option<NetEvent> {
        self.rx.try_recv().ok()
    }
}

impl Drop for NetClient {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

type Socket = tungstenite::WebSocket<MaybeTlsStream<TcpStream>>;

fn open(endpoint: &Endpoint) -> Result<Socket, String> {
    let addrs = (endpoint.host.as_str(), endpoint.port)
        .to_socket_addrs()
        .map_err(|err| format!("{}: {err}", endpoint.host))?;
    let mut last = format!("{}: ?", endpoint.host);
    let mut stream = None;
    for addr in addrs {
        // A plain `connect` can block for over a minute on an unreachable host.
        match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) {
            Ok(found) => {
                stream = Some(found);
                break;
            }
            Err(err) => last = format!("{}: {err}", endpoint.host),
        }
    }
    let stream = stream.ok_or(last)?;
    stream
        .set_read_timeout(Some(HANDSHAKE_TIMEOUT))
        .and_then(|()| stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT)))
        .map_err(|err| err.to_string())?;
    let _ = stream.set_nodelay(true);
    let mut request = endpoint
        .url()
        .into_client_request()
        .map_err(|err| err.to_string())?;
    // ngrok's free tier answers browser-looking requests with a warning page.
    request
        .headers_mut()
        .insert("ngrok-skip-browser-warning", HeaderValue::from_static("1"));
    if endpoint.tls {
        // rustls needs one process-wide crypto provider; a second install is harmless.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    let (ws, _) = tungstenite::client_tls(request, stream).map_err(|err| match err {
        tungstenite::HandshakeError::Failure(err) => tr!(
            format!("Không phải phòng tycoon-io: {err}"),
            format!("Not a tycoon-io room: {err}")
        ),
        tungstenite::HandshakeError::Interrupted(_) => {
            tr!("Bắt tay quá lâu.", "The handshake timed out.").to_owned()
        }
    })?;
    let tcp = match ws.get_ref() {
        MaybeTlsStream::Plain(tcp) => tcp,
        MaybeTlsStream::Rustls(tls) => tls.get_ref(),
        _ => return Err("Unsupported stream".to_owned()),
    };
    tcp.set_read_timeout(Some(POLL))
        .map_err(|err| err.to_string())?;
    Ok(ws)
}
