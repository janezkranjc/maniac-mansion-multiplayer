//! Connections: the two static files, and the WebSocket the game runs over.

use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, Role, WebSocketConfig};
use tokio_tungstenite::tungstenite::{Error as WsError, Message};
use tokio_tungstenite::WebSocketStream;

use crate::game::Game;
use crate::proto::{clean_name, clean_password};
use crate::{config, log, Out, Server};

// Only these files are served; nothing else on disk is reachable.
const INDEX_HTML: &str = include_str!("../../server/public/index.html");
const CLIENT_JS: &str = include_str!("../../server/public/client.js");

const SECURITY_HEADERS: &str = "Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; \
connect-src 'self' ws: wss:; img-src 'self' data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n\
X-Content-Type-Options: nosniff\r\n\
X-Frame-Options: DENY\r\n\
Referrer-Policy: no-referrer\r\n\
Cross-Origin-Opener-Policy: same-origin\r\n\
Cross-Origin-Resource-Policy: same-origin\r\n\
Permissions-Policy: camera=(), microphone=(), geolocation=()\r\n\
Cache-Control: no-cache\r\n";

const MAX_HEAD: usize = 8192;
const HEAD_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_WS_MESSAGE: usize = 1024;

// Per connection limits on what a browser may send.
const MSG_BURST: f64 = 120.0; // messages allowed in a burst
const MSG_PER_SECOND: f64 = 60.0; // sustained (the page sends ~20 mouse updates a second)
const JOIN_INTERVAL: Duration = Duration::from_millis(1500);
const SAY_INTERVAL: Duration = Duration::from_millis(1500);
const CREATE_INTERVAL: Duration = Duration::from_secs(10);
/// After a wrong password, the next try waits this long.
const UNLOCK_INTERVAL: Duration = Duration::from_secs(2);
const PING_INTERVAL: Duration = Duration::from_secs(30);
/// Messages waiting to go out to one browser; beyond this, frames are skipped.
const OUT_QUEUE: usize = 48;

struct Request {
    method: String,
    path: String,
    query: String,
    headers: Vec<(String, String)>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
}

async fn read_head(stream: &mut TcpStream) -> Option<Request> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    loop {
        if buf.windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
        if buf.len() >= MAX_HEAD {
            return None;
        }
        let n = stream.read(&mut chunk).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    let end = buf.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&buf[..end]).ok()?;
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let method = first.next()?.to_string();
    let target = first.next()?;
    if !first.next()?.starts_with("HTTP/1.") {
        return None;
    }
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target.to_string(), String::new()),
    };
    let mut headers = Vec::new();
    for line in lines {
        if headers.len() >= 50 {
            return None;
        }
        let (k, v) = line.split_once(':')?;
        headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
    }
    Some(Request { method, path, query, headers })
}

async fn respond(stream: &mut TcpStream, status: &str, content_type: &str, extra: &str, body: &[u8], head_only: bool) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n{extra}{SECURITY_HEADERS}\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes()).await;
    if !head_only {
        let _ = stream.write_all(body).await;
    }
    let _ = stream.shutdown().await;
}

fn client_address(req: &Request, addr: &SocketAddr) -> String {
    if config().trust_proxy {
        // The last entry is the one our own proxy added.
        if let Some(last) = req.header("x-forwarded-for").and_then(|f| f.split(',').map(str::trim).filter(|p| !p.is_empty()).last()) {
            return last.to_string();
        }
    }
    addr.ip().to_string()
}

/// A browser on another site must not be able to drive this server through
/// its visitor: the page that opens the socket has to be ours.
fn origin_allowed(req: &Request) -> bool {
    let Some(origin) = req.header("origin") else { return true }; // not a browser
    let origin = origin.to_ascii_lowercase();
    let Some((_, rest)) = origin.split_once("://") else { return false };
    let host = rest.split('/').next().unwrap_or("");
    if !host.is_empty() && Some(host) == req.header("host").map(|h| h.to_ascii_lowercase()).as_deref() {
        return true;
    }
    config().allowed_origins.iter().any(|o| *o == origin)
}

pub async fn serve(server: Arc<Server>, mut stream: TcpStream, addr: SocketAddr) {
    let _ = stream.set_nodelay(true);
    let req = match tokio::time::timeout(HEAD_TIMEOUT, read_head(&mut stream)).await {
        Ok(Some(r)) => r,
        Ok(None) => {
            respond(&mut stream, "400 Bad Request", "text/plain", "", b"Bad request", false).await;
            return;
        }
        Err(_) => return,
    };

    let head_only = req.method == "HEAD";
    if req.method != "GET" && !head_only {
        respond(&mut stream, "405 Method Not Allowed", "text/plain", "Allow: GET, HEAD\r\n", b"Method not allowed", false).await;
        return;
    }

    match req.path.as_str() {
        "/" | "/index.html" => respond(&mut stream, "200 OK", "text/html; charset=utf-8", "", INDEX_HTML.as_bytes(), head_only).await,
        "/client.js" => respond(&mut stream, "200 OK", "text/javascript; charset=utf-8", "", CLIENT_JS.as_bytes(), head_only).await,
        "/ws" => upgrade(server, stream, addr, req).await,
        _ => respond(&mut stream, "404 Not Found", "text/plain", "", b"Not found", head_only).await,
    }
}

async fn upgrade(server: Arc<Server>, mut stream: TcpStream, addr: SocketAddr, req: Request) {
    let is_upgrade = req.header("upgrade").map(|u| u.eq_ignore_ascii_case("websocket")).unwrap_or(false);
    let key = req.header("sec-websocket-key");
    let (true, Some(key)) = (is_upgrade, key) else {
        respond(&mut stream, "400 Bad Request", "text/plain", "", b"WebSocket only", false).await;
        return;
    };
    if !origin_allowed(&req) {
        respond(&mut stream, "403 Forbidden", "text/plain", "", b"Forbidden", false).await;
        return;
    }
    let ip = client_address(&req, &addr);

    // Count the connection in, or turn it away.
    if server.connections.fetch_add(1, Ordering::SeqCst) >= config().max_connections {
        server.connections.fetch_sub(1, Ordering::SeqCst);
        respond(&mut stream, "503 Service Unavailable", "text/plain", "", b"Server full", false).await;
        return;
    }
    let too_many = {
        let mut per_ip = server.per_ip.lock().unwrap();
        let n = per_ip.entry(ip.clone()).or_insert(0);
        if *n >= config().max_connections_per_ip {
            true
        } else {
            *n += 1;
            false
        }
    };
    if too_many {
        server.connections.fetch_sub(1, Ordering::SeqCst);
        respond(&mut stream, "429 Too Many Requests", "text/plain", "", b"Too many connections", false).await;
        return;
    }

    let accept = derive_accept_key(key.as_bytes());
    let head = format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n");
    if stream.write_all(head.as_bytes()).await.is_ok() {
        // "?hub=1": start at the list of games. Without it the connection
        // goes straight to the permanent game's kid selection screen.
        let start_in_hub = req.query.split('&').any(|p| p == "hub=1");
        connection(&server, stream, &ip, start_in_hub).await;
    }

    server.connections.fetch_sub(1, Ordering::SeqCst);
    let mut per_ip = server.per_ip.lock().unwrap();
    if let Some(n) = per_ip.get_mut(&ip) {
        *n -= 1;
        if *n == 0 {
            per_ip.remove(&ip);
        }
    }
}

/// Where one browser is: on the list of games, or in a game.
struct Conn {
    id: u64,
    ip: String,
    tx: crate::Tx,
    game: Option<Arc<Game>>,
    last_join: Option<Instant>,
    last_say: Option<Instant>,
    last_create: Option<Instant>,
    last_wrong_password: Option<Instant>,
}

impl Conn {
    fn send_json(&self, v: Value) {
        let _ = self.tx.try_send(Out::Text(v.to_string()));
    }

    fn to_hub(&mut self, server: &Server) {
        if let Some(g) = self.game.take() {
            if g.exit(self.id) {
                server.hub_broadcast();
            }
        }
        server.hub.lock().unwrap().insert(self.id, self.tx.clone());
        let _ = self.tx.try_send(Out::Text(server.games_json()));
    }

    fn to_game(&mut self, server: &Server, game: Arc<Game>) {
        if let Some(g) = self.game.take() {
            if g.exit(self.id) {
                server.hub_broadcast();
            }
        }
        server.hub.lock().unwrap().remove(&self.id);
        game.enter(self.id, self.tx.clone());
        self.game = Some(game);
    }

    fn gone(&mut self, server: &Server) {
        server.hub.lock().unwrap().remove(&self.id);
        if let Some(g) = self.game.take() {
            if g.exit(self.id) {
                server.hub_broadcast();
            }
        }
    }

    fn on_text(&mut self, server: &Arc<Server>, text: &str) {
        let Ok(msg) = serde_json::from_str::<Value>(text) else { return };
        let Some(kind) = msg.get("type").and_then(Value::as_str) else { return };
        let now = Instant::now();
        let too_soon = |last: Option<Instant>, gap: Duration| last.map(|t| now.duration_since(t) < gap).unwrap_or(false);
        match kind {
            "games" => self.to_hub(server),
            "enter" => {
                let Some(id) = msg.get("game").and_then(Value::as_str) else { return };
                match server.find_game(id) {
                    Some(g) if !g.is_closed() => {
                        if g.is_locked() {
                            let tried = msg.get("password").and_then(Value::as_str).unwrap_or("");
                            if tried.trim().is_empty() {
                                self.send_json(serde_json::json!({ "type": "locked", "game": g.id }));
                                return;
                            }
                            if too_soon(self.last_wrong_password, UNLOCK_INTERVAL) {
                                self.send_json(serde_json::json!({ "type": "locked", "game": g.id, "reason": "Wait a moment before trying again." }));
                                return;
                            }
                            if !g.opens_with(tried) {
                                self.last_wrong_password = Some(now);
                                self.send_json(serde_json::json!({ "type": "locked", "game": g.id, "reason": "That is not the password." }));
                                return;
                            }
                        }
                        self.to_game(server, g)
                    }
                    _ => self.send_json(serde_json::json!({ "type": "error", "reason": "That game is no longer there." })),
                }
            }
            "create" => {
                if too_soon(self.last_create, CREATE_INTERVAL) {
                    self.send_json(serde_json::json!({ "type": "error", "reason": "Wait a little before starting another game." }));
                    return;
                }
                let name = clean_name(msg.get("name").and_then(Value::as_str).unwrap_or(""));
                let dupes = msg.get("dupes").and_then(Value::as_bool).unwrap_or(false);
                let edna = msg.get("edna").and_then(Value::as_bool).unwrap_or(false);
                let password = clean_password(msg.get("password").and_then(Value::as_str).unwrap_or(""));
                match server.create_game(&name, dupes, edna, false, &self.ip, password) {
                    Ok(g) => {
                        self.last_create = Some(now);
                        self.to_game(server, g);
                    }
                    Err(reason) => self.send_json(serde_json::json!({ "type": "error", "reason": reason })),
                }
            }
            "join" => {
                let Some(g) = &self.game else { return };
                let Some(kid) = msg.get("kid").and_then(Value::as_u64) else { return };
                if !g.can_join(self.id) {
                    return;
                }
                if too_soon(self.last_join, JOIN_INTERVAL) {
                    self.send_json(serde_json::json!({ "type": "rejected" }));
                    return;
                }
                self.last_join = Some(now);
                g.join(self.id, kid.min(255) as u8);
            }
            "leave" => {
                if let Some(g) = &self.game {
                    if g.leave(self.id) {
                        server.hub_broadcast();
                    }
                }
            }
            "pictures" => {
                if let Some(g) = &self.game {
                    g.send_pictures(self.id);
                }
            }
            "say" => {
                let Some(g) = &self.game else { return };
                let Some(text) = msg.get("text").and_then(Value::as_str) else { return };
                if too_soon(self.last_say, SAY_INTERVAL) {
                    return;
                }
                self.last_say = Some(now);
                g.say(self.id, text);
            }
            _ => {}
        }
    }
}

async fn connection(server: &Arc<Server>, stream: TcpStream, ip: &str, start_in_hub: bool) {
    let mut cfg = WebSocketConfig::default();
    cfg.max_message_size = Some(MAX_WS_MESSAGE);
    cfg.max_frame_size = Some(MAX_WS_MESSAGE);
    let ws = WebSocketStream::from_raw_socket(stream, Role::Server, Some(cfg)).await;
    let (mut sink, mut source) = ws.split();

    let (tx, mut rx) = mpsc::channel::<Out>(OUT_QUEUE);
    let mut conn = Conn {
        id: server.next_id.fetch_add(1, Ordering::SeqCst),
        ip: ip.to_string(),
        tx,
        game: None,
        last_join: None,
        last_say: None,
        last_create: None,
        last_wrong_password: None,
    };

    match server.default_game() {
        Some(g) if !start_in_hub => conn.to_game(server, g),
        _ => conn.to_hub(server),
    }

    let mut tokens = MSG_BURST;
    let mut token_time = Instant::now();
    let mut alive = true;
    // When this browser last had a kid; somebody who only watches does not
    // get to hold a connection for ever.
    let mut last_played = Instant::now();
    let mut ping = tokio::time::interval(PING_INTERVAL);
    ping.tick().await;

    let close = |code: u16, reason: &'static str| {
        Message::Close(Some(CloseFrame { code: CloseCode::from(code), reason: reason.into() }))
    };

    loop {
        tokio::select! {
            out = rx.recv() => {
                let msg = match out {
                    Some(Out::Text(t)) => Message::Text(t),
                    Some(Out::Binary(b)) => Message::Binary(b),
                    Some(Out::Close(code, reason)) => {
                        let _ = sink.send(close(code, reason)).await;
                        break;
                    }
                    None => break,
                };
                // A browser that stops reading must not hold this task forever.
                match tokio::time::timeout(Duration::from_secs(20), sink.send(msg)).await {
                    Ok(Ok(())) => {}
                    _ => break,
                }
            }
            incoming = source.next() => {
                let msg = match incoming {
                    Some(Ok(m)) => m,
                    Some(Err(WsError::Capacity(_))) => {
                        let _ = sink.send(close(1009, "Message too big")).await;
                        break;
                    }
                    _ => break,
                };
                // Token bucket: a browser that floods is disconnected.
                let now = Instant::now();
                tokens = (tokens + now.duration_since(token_time).as_secs_f64() * MSG_PER_SECOND).min(MSG_BURST);
                token_time = now;
                if tokens < 1.0 {
                    log(&format!("closing {ip}: too many messages"));
                    // Say why, give the browser a moment to take it in (reading
                    // and discarding what it is still sending), then cut it off.
                    let _ = tokio::time::timeout(Duration::from_secs(1), sink.send(close(1008, "Too many messages"))).await;
                    let _ = tokio::time::timeout(Duration::from_secs(1), async {
                        while let Some(Ok(m)) = source.next().await {
                            if matches!(m, Message::Close(_)) {
                                break;
                            }
                        }
                    })
                    .await;
                    break;
                }
                tokens -= 1.0;
                match msg {
                    Message::Text(t) => conn.on_text(server, &t),
                    Message::Binary(b) => {
                        if let Some(g) = &conn.game {
                            g.input(conn.id, &b);
                        }
                    }
                    Message::Pong(_) => alive = true,
                    Message::Close(_) => break,
                    _ => {}
                }
                // The game this browser was in may have been closed.
                if conn.game.as_ref().map(|g| g.is_closed()).unwrap_or(false) {
                    conn.game = None;
                    conn.to_hub(server);
                }
            }
            _ = ping.tick() => {
                // Housekeeping: drop connections that went away without
                // saying so, and take kids back from players who stopped playing.
                if !alive {
                    break;
                }
                alive = false;
                if sink.send(Message::Ping(Vec::new())).await.is_err() {
                    break;
                }
                if let Some(g) = &conn.game {
                    if g.is_closed() {
                        conn.game = None;
                        conn.to_hub(server);
                    } else if g.kick_if_idle(conn.id) {
                        server.hub_broadcast();
                    }
                }
                if conn.game.as_ref().map(|g| g.is_playing(conn.id)).unwrap_or(false) {
                    last_played = Instant::now();
                } else if last_played.elapsed() > config().watch_limit {
                    let _ = tokio::time::timeout(Duration::from_secs(1), sink.send(close(1001, "Watched for too long"))).await;
                    break;
                }
            }
        }
    }

    conn.gone(server);
}
