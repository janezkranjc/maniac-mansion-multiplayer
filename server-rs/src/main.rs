//! Web front end for the shared-world engine.
//!
//! Every game is one engine process that simulates a world for everybody in
//! it. The engine takes commands on its stdin and writes frames, sound and
//! events to file descriptor 3. This server owns those processes, serves the
//! browser client and relays between the two.

mod engine;
mod game;
mod http;
mod profanity;
mod proto;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use tokio::net::TcpListener;
use tokio::sync::mpsc;

use game::Game;

/// Settings, all from the environment.
pub struct Config {
    pub host: String,
    pub port: u16,
    pub engine: String,
    pub engine_cwd: String,
    /// Where the game's data files are.
    pub game_dir: String,
    /// Extra origins allowed to open the WebSocket. The page's own host is
    /// always allowed.
    pub allowed_origins: Vec<String>,
    /// Behind a reverse proxy that sets X-Forwarded-For.
    pub trust_proxy: bool,
    pub max_connections: usize,
    pub max_connections_per_ip: usize,
    /// A player who does nothing for this long gives their kid back.
    pub idle_kick: Duration,
    /// Games people may have open at once, the permanent one included.
    pub max_games: usize,
    /// A game nobody is connected to is closed after this long.
    pub empty_game: Duration,
    /// A world that was played in starts over when nobody has had a kid
    /// in it for this long.
    pub reset_abandoned: Duration,
    /// Games one address may have open at once.
    pub max_games_per_address: usize,
    /// Somebody who only watches (the list of games, or a kid selection
    /// screen) is disconnected after this long.
    pub watch_limit: Duration,
    /// Players in a game where several may play the same kid.
    pub max_players_unlimited: usize,
}

fn env_or(name: &str, default: &str) -> String {
    std::env::var(name).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| default.to_string())
}

fn env_num(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

impl Config {
    fn from_env() -> Config {
        let root = env_or("MANSION_ROOT", concat!(env!("CARGO_MANIFEST_DIR"), "/.."));
        let engine = env_or("MANSION_ENGINE", &format!("{root}/engine-rs/target/release/mansion-engine"));
        let engine_cwd = std::path::Path::new(&engine)
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| ".".into());
        let game_dir = env_or("MANSION_GAME_DIR", &format!("{root}/mansiond"));
        let game_dir = std::fs::canonicalize(&game_dir).map(|p| p.to_string_lossy().into_owned()).unwrap_or(game_dir);
        Config {
            // Listens on this machine only unless told otherwise; put a
            // TLS-terminating reverse proxy in front, or set HOST=0.0.0.0.
            host: env_or("HOST", "127.0.0.1"),
            port: env_num("PORT", 8080) as u16,
            engine,
            engine_cwd,
            game_dir,
            allowed_origins: env_or("ALLOWED_ORIGINS", "")
                .split(',')
                .map(|o| o.trim().to_ascii_lowercase())
                .filter(|o| !o.is_empty())
                .collect(),
            trust_proxy: env_or("TRUST_PROXY", "") == "1",
            max_connections: env_num("MAX_CONNECTIONS", 64) as usize,
            max_connections_per_ip: env_num("MAX_CONNECTIONS_PER_IP", 8) as usize,
            idle_kick: Duration::from_secs(env_num("IDLE_KICK_MINUTES", 10) * 60),
            max_games: env_num("MAX_GAMES", 6).max(1) as usize,
            empty_game: Duration::from_secs(env_num("EMPTY_GAME_SECONDS", env_num("EMPTY_GAME_MINUTES", 5) * 60)),
            reset_abandoned: Duration::from_secs(env_num("RESET_ABANDONED_SECONDS", env_num("RESET_ABANDONED_MINUTES", 10).max(1) * 60)),
            max_games_per_address: env_num("MAX_GAMES_PER_ADDRESS", 2).max(1) as usize,
            watch_limit: Duration::from_secs(env_num("WATCH_LIMIT_SECONDS", env_num("WATCH_LIMIT_MINUTES", 30).max(1) * 60)),
            max_players_unlimited: env_num("MAX_PLAYERS_UNLIMITED", 32).clamp(1, 32) as usize,
        }
    }
}

static CONFIG: OnceLock<Config> = OnceLock::new();

pub fn config() -> &'static Config {
    CONFIG.get().expect("config")
}

pub fn log(msg: &str) {
    println!("[mansion] {msg}");
}

/// Something to send to one browser.
pub enum Out {
    Text(String),
    Binary(Vec<u8>),
    Close(u16, &'static str),
}

pub type Tx = mpsc::Sender<Out>;

/// Everything shared between connections.
pub struct Server {
    pub games: Mutex<Vec<Arc<Game>>>,
    /// Connections that are looking at the list of games.
    pub hub: Mutex<HashMap<u64, Tx>>,
    pub per_ip: Mutex<HashMap<String, usize>>,
    pub connections: AtomicUsize,
    pub next_id: AtomicU64,
}

impl Server {
    pub fn find_game(&self, id: &str) -> Option<Arc<Game>> {
        self.games.lock().unwrap().iter().find(|g| g.id == id).cloned()
    }

    pub fn default_game(&self) -> Option<Arc<Game>> {
        self.games.lock().unwrap().iter().find(|g| g.permanent).cloned()
    }

    /// The list of games, as the browser gets it.
    pub fn games_json(&self) -> String {
        let games = self.games.lock().unwrap();
        let list: Vec<serde_json::Value> = games.iter().map(|g| g.summary()).collect();
        serde_json::json!({
            "type": "games",
            "games": list,
            "canCreate": games.len() < config().max_games,
        })
        .to_string()
    }

    /// Tell everybody on the list of games that it changed.
    pub fn hub_broadcast(&self) {
        let text = self.games_json();
        for tx in self.hub.lock().unwrap().values() {
            let _ = tx.try_send(Out::Text(text.clone()));
        }
    }

    /// Start a new game. Fails, saying why, when there are as many as allowed.
    pub fn create_game(self: &Arc<Self>, name: &str, dupes: bool, edna: bool, permanent: bool, creator: &str, password: Option<String>) -> Result<Arc<Game>, &'static str> {
        let game = {
            let mut games = self.games.lock().unwrap();
            if games.len() >= config().max_games {
                return Err("There are as many games as this server allows.");
            }
            // One visitor must not be able to use up all the games.
            if !permanent && games.iter().filter(|g| !g.permanent && g.creator == creator).count() >= config().max_games_per_address {
                return Err("You have as many games open as one visitor may. Close one by leaving it empty for a while.");
            }
            let game = Arc::new(Game::new(name, dupes, edna, permanent, creator, password));
            games.push(game.clone());
            game
        };
        log(&format!(
            "game {} \"{}\" created ({}{}{})",
            game.id,
            game.name,
            if dupes { "several players per kid" } else { "one player per kid" },
            if edna { ", Edna mode" } else { "" },
            if game.is_locked() { ", with a password" } else { "" }
        ));
        engine::run(game.clone(), self.clone());
        self.hub_broadcast();
        Ok(game)
    }

    /// Close games that have stood empty for a while.
    fn close_empty_games(&self) {
        let mut closed = Vec::new();
        {
            let mut games = self.games.lock().unwrap();
            games.retain(|g| {
                if g.permanent || !g.empty_for(config().empty_game) {
                    return true;
                }
                closed.push(g.clone());
                false
            });
        }
        for g in &closed {
            log(&format!("game {} \"{}\" closed: nobody there", g.id, g.name));
            g.close();
        }
        let open: Vec<Arc<Game>> = self.games.lock().unwrap().clone();
        for g in &open {
            if g.restart_if_abandoned(config().reset_abandoned) {
                log(&format!("game {} \"{}\": nobody has played for a while; starting the world over", g.id, g.name));
            }
        }
        if !closed.is_empty() {
            self.hub_broadcast();
        }
    }

    fn shutdown(&self) {
        for g in self.games.lock().unwrap().iter() {
            g.close();
        }
    }
}

#[tokio::main]
async fn main() {
    let _ = CONFIG.set(Config::from_env());
    let cfg = config();

    let server = Arc::new(Server {
        games: Mutex::new(Vec::new()),
        hub: Mutex::new(HashMap::new()),
        per_ip: Mutex::new(HashMap::new()),
        connections: AtomicUsize::new(0),
        next_id: AtomicU64::new(1),
    });

    let listener = match TcpListener::bind((cfg.host.as_str(), cfg.port)).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[mansion] cannot listen on {}:{}: {e}", cfg.host, cfg.port);
            std::process::exit(1);
        }
    };
    log(&format!("listening on http://{}:{}", cfg.host, cfg.port));

    // One game is always there, so that a visitor has somewhere to go.
    let _ = server.create_game("The Mansion", false, false, true, "", None);

    {
        let server = server.clone();
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_secs(5));
            loop {
                tick.tick().await;
                server.close_empty_games();
            }
        });
    }

    {
        let server = server.clone();
        tokio::spawn(async move {
            use tokio::signal::unix::{signal, SignalKind};
            let mut term = signal(SignalKind::terminate()).expect("signal");
            let mut int = signal(SignalKind::interrupt()).expect("signal");
            tokio::select! {
                _ = term.recv() => {}
                _ = int.recv() => {}
            }
            server.shutdown();
            std::process::exit(0);
        });
    }

    loop {
        let (stream, addr) = match listener.accept().await {
            Ok(v) => v,
            Err(_) => {
                tokio::time::sleep(Duration::from_millis(50)).await;
                continue;
            }
        };
        let server = server.clone();
        tokio::spawn(async move {
            http::serve(server, stream, addr).await;
        });
    }
}
