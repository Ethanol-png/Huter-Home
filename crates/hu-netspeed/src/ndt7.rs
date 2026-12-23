use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, StreamOwned};
use serde::Deserialize;
use tungstenite::client::IntoClientRequest;
use tungstenite::http::header::{SEC_WEBSOCKET_PROTOCOL, USER_AGENT};
use tungstenite::http::{HeaderValue, Uri};
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Bytes, Message, WebSocket};

use crate::{Server, SpeedError, Stop, server};

const PROTOCOL: &str = "net.measurementlab.ndt.v7";
/// How long each test runs, and when to give up on one that doesn't end.
const TEST: Duration = Duration::from_secs(10);
const LIMIT: Duration = Duration::from_secs(13);
const SMALLEST: usize = 1 << 13;
const LARGEST: usize = 1 << 20;
const REPORT_EVERY: Duration = Duration::from_millis(250);

trait Line: Read + Write {
    fn tcp(&self) -> &TcpStream;
}

impl Line for TcpStream {
    fn tcp(&self) -> &TcpStream {
        self
    }
}

impl Line for StreamOwned<ClientConnection, TcpStream> {
    fn tcp(&self) -> &TcpStream {
        &self.sock
    }
}

type Socket = WebSocket<Box<dyn Line>>;

/// What the server saw, from its own operating system.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Report {
    #[serde(rename = "TCPInfo")]
    tcp: Option<TcpInfo>,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct TcpInfo {
    bytes_received: f64,
    bytes_sent: f64,
    bytes_retrans: f64,
    /// Microseconds.
    elapsed_time: f64,
}

pub(crate) struct Download {
    pub mbps: f64,
    pub sent_again: Option<f64>,
}

fn mbps(bytes: f64, seconds: f64) -> f64 {
    if seconds > 0.0 { bytes * 8.0 / seconds / 1e6 } else { 0.0 }
}

fn connect(
    server: &Server,
    url: &Uri,
    address: SocketAddr,
    tls: &Arc<ClientConfig>,
) -> Result<Socket, SpeedError> {
    let lost = |e: &dyn std::fmt::Display| SpeedError::NoConnection(e.to_string());
    let tcp = TcpStream::connect_timeout(&address, Duration::from_secs(7)).map_err(|e| lost(&e))?;
    let set_up = tcp
        .set_nodelay(true)
        .and_then(|()| tcp.set_read_timeout(Some(Duration::from_secs(7))))
        .and_then(|()| tcp.set_write_timeout(Some(Duration::from_secs(7))));
    set_up.map_err(|e| lost(&e))?;
    let line: Box<dyn Line> = if server.encrypted() {
        let name = ServerName::try_from(server.host()?.to_owned()).map_err(|e| lost(&e))?;
        let tls = ClientConnection::new(Arc::clone(tls), name).map_err(|e| lost(&e))?;
        Box::new(StreamOwned::new(tls, tcp))
    } else {
        Box::new(tcp)
    };
    let mut request = url.clone().into_client_request().map_err(|e| lost(&e))?;
    let headers = request.headers_mut();
    headers.insert(SEC_WEBSOCKET_PROTOCOL, HeaderValue::from_static(PROTOCOL));
    headers.insert(USER_AGENT, HeaderValue::from_static(server::USER_AGENT));
    let config = WebSocketConfig::default()
        .max_message_size(Some(1 << 24))
        .max_frame_size(Some(1 << 24))
        .read_buffer_size(1 << 17)
        // Hand every message on at once instead of collecting them.
        .write_buffer_size(0);
    let (socket, _) = tungstenite::client::client_with_config(request, line, Some(config))
        .map_err(|e| lost(&e))?;
    Ok(socket)
}

fn is_timeout(error: &tungstenite::Error) -> bool {
    matches!(error, tungstenite::Error::Io(e)
        if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut))
}

/// The server sends as much as it can for ten seconds.
pub(crate) fn download(
    server: &Server,
    address: SocketAddr,
    tls: &Arc<ClientConfig>,
    stop: &Stop,
    progress: &dyn Fn(f64, f64),
) -> Result<Download, SpeedError> {
    let mut socket = connect(server, &server.download, address, tls)?;
    let start = Instant::now();
    let (mut bytes, mut last, mut told) = (0_u64, start, start);
    let mut info = None;
    while start.elapsed() < LIMIT {
        stop.check()?;
        match socket.read() {
            Ok(Message::Binary(data)) => {
                bytes += data.len() as u64;
                last = Instant::now();
            }
            Ok(Message::Text(text)) => {
                bytes += text.len() as u64;
                info = serde_json::from_str::<Report>(&text).ok().and_then(|r| r.tcp).or(info);
            }
            Ok(Message::Close(_)) => break,
            Ok(_) => {}
            // The protocol says to take an abrupt end as the end.
            Err(_) => break,
        }
        if told.elapsed() >= REPORT_EVERY {
            told = Instant::now();
            let seconds = start.elapsed().as_secs_f64();
            progress((seconds / TEST.as_secs_f64()).min(1.0), mbps(bytes as f64, seconds));
        }
    }
    let seconds = (last - start).as_secs_f64();
    // A server that hangs up at once hasn't measured anything.
    if bytes == 0 || seconds < 1.0 {
        return Err(SpeedError::BadAnswer("the download ended too early".to_owned()));
    }
    let sent_again =
        info.filter(|i| i.bytes_sent > 0.0).map(|i| i.bytes_retrans / i.bytes_sent * 100.0);
    Ok(Download { mbps: mbps(bytes as f64, seconds), sent_again })
}

/// This PC sends as much as it can for ten seconds.
///
/// What it hands to Windows isn't at the server yet, so the server's own count
/// is the result.
pub(crate) fn upload(
    server: &Server,
    address: SocketAddr,
    tls: &Arc<ClientConfig>,
    stop: &Stop,
    progress: &dyn Fn(f64, f64),
) -> Result<f64, SpeedError> {
    let mut socket = connect(server, &server.upload, address, tls)?;
    let start = Instant::now();
    let (mut sent, mut told, mut size) = (0_u64, start, SMALLEST);
    // The server ignores what is in it, and the line is encrypted or a test.
    let data = Bytes::from(vec![0x5a; LARGEST]);
    let mut info: Option<TcpInfo> = None;
    let mut over = false;
    while !over && start.elapsed() < TEST {
        stop.check()?;
        // Larger pieces once the line has shown that it is fast, as the
        // protocol suggests.
        if size < LARGEST && size as u64 * 16 <= sent {
            size *= 2;
        }
        match socket.send(Message::Binary(data.slice(..size))) {
            Ok(()) => sent += size as u64,
            Err(e) if is_timeout(&e) => {}
            Err(_) => break,
        }
        if told.elapsed() >= REPORT_EVERY {
            told = Instant::now();
            over = !read_reports(&mut socket, &mut info);
            let seconds = start.elapsed().as_secs_f64();
            let so_far = speed(info).unwrap_or_else(|| mbps(sent as f64, seconds));
            progress((seconds / TEST.as_secs_f64()).min(1.0), so_far);
        }
    }
    read_reports(&mut socket, &mut info);
    let _ = socket.close(None);
    speed(info)
        .ok_or_else(|| SpeedError::BadAnswer("the server didn't say what arrived".to_owned()))
}

fn speed(info: Option<TcpInfo>) -> Option<f64> {
    info.filter(|i| i.elapsed_time > 0.0 && i.bytes_received > 0.0)
        .map(|i| mbps(i.bytes_received, i.elapsed_time / 1e6))
}

/// Reads what has arrived without waiting for more. Returns whether the server
/// is still there.
fn read_reports(socket: &mut Socket, info: &mut Option<TcpInfo>) -> bool {
    if socket.get_ref().tcp().set_nonblocking(true).is_err() {
        return false;
    }
    let here = loop {
        match socket.read() {
            Ok(Message::Text(text)) => {
                *info = serde_json::from_str::<Report>(&text).ok().and_then(|r| r.tcp).or(*info);
            }
            Ok(Message::Close(_)) => break false,
            Ok(_) => {}
            Err(e) => break is_timeout(&e),
        }
    };
    socket.get_ref().tcp().set_nonblocking(false).is_ok() && here
}
