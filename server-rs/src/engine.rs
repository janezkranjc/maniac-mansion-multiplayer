//! Running a game's engine process and talking to it.

use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::io::FromRawFd;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::sync_channel;
use std::sync::Arc;
use std::time::Duration;

use crate::game::{EngineHandle, Game, ENGINE_QUEUE};
use crate::{config, log, Server};

/// Nothing the engine sends is bigger than a frame; anything else means the
/// stream is out of step.
const MAX_ENGINE_MESSAGE: usize = 1 << 20;

/// Keep an engine running for this game until the game is closed. A world
/// that ends (the game was won or lost, or the engine crashed) is replaced
/// by a fresh one.
pub fn run(game: Arc<Game>, server: Arc<Server>) {
    std::thread::spawn(move || {
        while !game.is_closed() {
            let wait = match run_once(&game, &server) {
                Ok(()) => Duration::from_secs(1),
                Err(e) => {
                    log(&format!("game {}: engine could not be started: {e}", game.id));
                    Duration::from_secs(5)
                }
            };
            if game.is_closed() {
                break;
            }
            std::thread::sleep(wait);
        }
    });
}

/// Every engine gets a configuration file of its own. The engine rewrites
/// its configuration when it exits, so sharing one between worlds loses it.
fn write_engine_config(game: &Game) -> std::io::Result<String> {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let cfg = config();
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&cfg.run_dir)?;
    let path = format!("{}/{}.ini", cfg.run_dir, game.id);
    let text = format!(
        "[scummvm]\n\n[maniac]\nplatform=pc\ngameid=maniac\ndescription=Maniac Mansion (V2/DOS/English)\n\
language=en\nextra=V2\npath={}\nengineid=scumm\n\
guioptions=sndNoSpeech sndNoMIDI hercGreen hercAmber cga amiga gameOption2 gameOption4 gameOption7 gameOption9 midiPCSpk midiPCJr ega lang_English plat_pc\n",
        cfg.game_dir
    );
    let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&path)?;
    f.write_all(text.as_bytes())?;
    Ok(path)
}

fn run_once(game: &Arc<Game>, server: &Arc<Server>) -> std::io::Result<()> {
    let cfg = config();
    let engine_config = write_engine_config(game)?;

    // The engine writes its output to file descriptor 3.
    let mut fds = [0 as libc::c_int; 2];
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    let (rfd, wfd) = (fds[0], fds[1]);
    unsafe {
        libc::fcntl(rfd, libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(wfd, libc::F_SETFD, libc::FD_CLOEXEC);
    }

    let mut cmd = Command::new(&cfg.engine);
    cmd.args(["-c", &engine_config, "maniac"])
        .current_dir(&cfg.engine_cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        // The engine gets a minimal environment: nothing of the server's own
        // (secrets, and above all the switches that turn on its testing
        // commands).
        .env_clear()
        .env("MANSION_MP", "1");
    if game.dupes {
        cmd.env("MANSION_MP_DUPES", "1");
    }
    for k in ["PATH", "HOME", "LANG", "LC_ALL", "TMPDIR", "TZ"] {
        if let Ok(v) = std::env::var(k) {
            cmd.env(k, v);
        }
    }
    unsafe {
        cmd.pre_exec(move || {
            if wfd == 3 {
                // Already in place; just let it survive the exec.
                if libc::fcntl(3, libc::F_SETFD, 0) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
            } else if libc::dup2(wfd, 3) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }

    log(&format!("game {}: starting engine", game.id));
    let spawned = cmd.spawn();
    unsafe { libc::close(wfd) };
    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => {
            unsafe { libc::close(rfd) };
            return Err(e);
        }
    };
    let mut output = unsafe { File::from_raw_fd(rfd) };

    // Commands go through a queue with its own thread, so that a stuck
    // engine can never hold anything else up.
    let (tx, rx) = sync_channel::<Vec<u8>>(ENGINE_QUEUE);
    let queued = Arc::new(AtomicUsize::new(0));
    let mut stdin = child.stdin.take().expect("engine stdin");
    {
        let queued = queued.clone();
        std::thread::spawn(move || {
            while let Ok(buf) = rx.recv() {
                queued.fetch_sub(1, Ordering::Relaxed);
                if stdin.write_all(&buf).is_err() {
                    break;
                }
            }
            // Dropping stdin tells the engine to stop.
        });
    }
    game.engine_started(EngineHandle { tx, pid: child.id() as i32, queued });
    if game.is_closed() {
        let _ = child.kill();
    }

    // Messages: [length u32][type][...].
    let mut pending: Vec<u8> = Vec::with_capacity(256 * 1024);
    let mut buf = vec![0u8; 256 * 1024];
    'read: loop {
        let n = match output.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        pending.extend_from_slice(&buf[..n]);
        let mut pos = 0;
        while pending.len() - pos >= 4 {
            let len = u32::from_le_bytes([pending[pos], pending[pos + 1], pending[pos + 2], pending[pos + 3]]) as usize;
            if len == 0 || len > MAX_ENGINE_MESSAGE {
                log(&format!("game {}: engine stream out of step; restarting the engine", game.id));
                let _ = child.kill();
                break 'read;
            }
            if pending.len() - pos - 4 < len {
                break;
            }
            if game.engine_message(&pending[pos + 4..pos + 4 + len]) {
                server.hub_broadcast();
            }
            pos += 4 + len;
        }
        pending.drain(..pos);
    }

    let _ = child.kill();
    // Forget the process before reaping it, so that nobody signals a
    // process id that has been handed to something else.
    if game.engine_exited() {
        server.hub_broadcast();
    }
    let status = child.wait();
    let _ = std::fs::remove_file(&engine_config);
    log(&format!(
        "game {}: engine exited ({})",
        game.id,
        status.map(|s| s.to_string()).unwrap_or_else(|e| e.to_string())
    ));
    Ok(())
}
