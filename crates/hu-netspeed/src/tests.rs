//! Against a small ndt7 server inside the test, encrypted like the real ones.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use rustls::pki_types::PrivateKeyDer;
use rustls::{ClientConfig, RootCertStore, ServerConfig, ServerConnection, StreamOwned};
use tungstenite::handshake::server::{Request, Response};
use tungstenite::{Bytes, Message, WebSocket};

use super::*;

/// Bytes per second that the test server sends and takes.
const PACE: usize = 4_000_000;

struct Slow(StreamOwned<ServerConnection, TcpStream>, Instant, usize);

impl Slow {
    fn wait(&mut self, bytes: usize) -> usize {
        self.2 += bytes;
        let due = Duration::from_secs_f64(self.2 as f64 / PACE as f64);
        thread::sleep(due.saturating_sub(self.1.elapsed()));
        bytes
    }
}

impl Read for Slow {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let most = buffer.len().min(16_384);
        let bytes = self.0.read(&mut buffer[..most])?;
        Ok(self.wait(bytes))
    }
}

impl Write for Slow {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        let bytes = self.0.write(&data[..data.len().min(16_384)])?;
        Ok(self.wait(bytes))
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

/// Starts a server and returns it with a setup that trusts it.
fn serve() -> (Server, Arc<ClientConfig>) {
    let made = rcgen::generate_simple_self_signed(["localhost".to_owned()]).unwrap();
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let key = PrivateKeyDer::Pkcs8(made.signing_key.serialize_der().into());
    let server = ServerConfig::builder_with_provider(Arc::clone(&provider))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![made.cert.der().clone()], key)
        .unwrap();
    let mut roots = RootCertStore::empty();
    roots.add(made.cert.der().clone()).unwrap();
    let client = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();

    let listener = TcpListener::bind("localhost:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = Arc::new(server);
    thread::spawn(move || {
        for stream in listener.incoming() {
            let server = Arc::clone(&server);
            // Connections that only time the delay end here by themselves.
            thread::spawn(move || handle(stream.unwrap(), server));
        }
    });
    (Server::at(&format!("wss://localhost:{port}")).unwrap(), Arc::new(client))
}

fn handle(tcp: TcpStream, tls: Arc<ServerConfig>) {
    let line = StreamOwned::new(ServerConnection::new(tls).unwrap(), tcp);
    let mut path = String::new();
    #[allow(clippy::result_large_err)] // The library's own type.
    let answer = |request: &Request, mut response: Response| {
        path = request.uri().path().to_owned();
        let protocol = request.headers()["sec-websocket-protocol"].clone();
        assert_eq!(protocol, "net.measurementlab.ndt.v7");
        response.headers_mut().insert("sec-websocket-protocol", protocol);
        Ok(response)
    };
    let line = Slow(line, Instant::now(), 0);
    let Ok(socket) = tungstenite::accept_hdr(line, answer) else { return };
    match path.as_str() {
        "/ndt/v7/download" => send(socket),
        "/ndt/v7/upload" => receive(socket),
        other => panic!("{other}"),
    }
}

fn send(mut socket: WebSocket<Slow>) {
    let start = Instant::now();
    let data = Bytes::from(vec![1; 1 << 16]);
    while start.elapsed() < Duration::from_secs(3) {
        if socket.send(Message::Binary(data.clone())).is_err() {
            return;
        }
    }
    let info = r#"{"TCPInfo":{"BytesSent":1000,"BytesRetrans":20,"New":1},"Origin":"server"}"#;
    let _ = socket.send(Message::text(info));
    let _ = socket.close(None);
    let _ = socket.flush();
}

fn receive(mut socket: WebSocket<Slow>) {
    let (start, mut bytes, mut told) = (Instant::now(), 0, Instant::now());
    while let Ok(message) = socket.read() {
        bytes += message.len();
        if told.elapsed() > Duration::from_millis(250) {
            told = Instant::now();
            let info = format!(
                r#"{{"TCPInfo":{{"BytesReceived":{bytes},"ElapsedTime":{}}}}}"#,
                start.elapsed().as_micros()
            );
            if socket.send(Message::text(info)).is_err() {
                return;
            }
        }
    }
}

#[test]
fn measures_a_line_of_known_speed() {
    let (server, tls) = serve();
    let stages = Mutex::new(Vec::new());
    let measured = run_with(&server, &tls, &Stop::default(), &|progress| {
        assert!((0.0..=1.0).contains(&progress.done));
        let mut stages = stages.lock().unwrap();
        if stages.last() != Some(&progress.stage) {
            stages.push(progress.stage);
        }
    })
    .unwrap();
    let expected = PACE as f64 * 8.0 / 1e6;
    let close = |mbps: f64| (mbps / expected - 1.0).abs() < 0.15;
    assert!(close(measured.download_mbps), "{measured:?}, not {expected}");
    assert!(close(measured.upload_mbps), "{measured:?}, not {expected}");
    assert_eq!(measured.sent_again, Some(2.0));
    assert!(measured.delay.ms < 50.0 && measured.grade.is_some(), "{measured:?}");
    assert_eq!(*stages.lock().unwrap(), [Stage::Delay, Stage::Download, Stage::Upload]);
}

#[test]
fn stops_when_asked() {
    let (server, tls) = serve();
    let stop = Stop::default();
    let start = Instant::now();
    let result = run_with(&server, &tls, &stop, &|progress| {
        if progress.stage == Stage::Download {
            stop.stop();
        }
    });
    assert!(matches!(result, Err(SpeedError::Stopped)), "{result:?}");
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_server_with_a_wrong_certificate_is_refused() {
    let (server, _) = serve();
    let (_, other) = serve();
    let result = run_with(&server, &other, &Stop::default(), &|_| {});
    assert!(matches!(result, Err(SpeedError::NoConnection(_))), "{result:?}");
}
