//! Tells the game what happened to a clip, so Astra Visuals can show it in-game.
//! A TCP listener on 127.0.0.1 (random port, passed to the game as `-Dastra.clips.port`);
//! the mod connects and reads one line per event:
//! `saving`, `saved\t<seconds>\t<HH:MM>`, `failed\t<text>`, `ready\t<seconds>\t<hotkey>`.

use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

pub struct Notifier {
    port: u16,
    clients: Arc<Mutex<Vec<TcpStream>>>,
}

impl Notifier {
    pub fn start() -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let port = listener.local_addr()?.port();
        let clients = Arc::new(Mutex::new(Vec::new()));
        let c = clients.clone();
        std::thread::Builder::new()
            .name("astra-clips-notify".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    // Only the Notifier itself holds `c` besides this thread: once it is
                    // dropped (game ended), the wake-up connection from Drop ends the loop.
                    if Arc::strong_count(&c) == 1 {
                        return;
                    }
                    let _ = stream.set_nodelay(true);
                    if let Ok(mut list) = c.lock() {
                        list.push(stream);
                    }
                }
            })?;
        Ok(Self { port, clients })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Sends one line to every connected game; returns whether anyone received it.
    pub fn send(&self, line: &str) -> bool {
        let line = format!("{}\n", line.replace('\n', " "));
        let Ok(mut list) = self.clients.lock() else {
            return false;
        };
        list.retain_mut(|s| s.write_all(line.as_bytes()).is_ok());
        !list.is_empty()
    }
}

impl Drop for Notifier {
    fn drop(&mut self) {
        let port = self.port;
        self.clients = Arc::new(Mutex::new(Vec::new())); // releases the shared list first
        let _ = TcpStream::connect(("127.0.0.1", port)); // wakes the listener so it can end
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};

    #[test]
    fn lines_reach_a_connected_game() {
        let n = Notifier::start().unwrap();
        assert!(!n.send("saving"), "nobody connected yet");
        let game = TcpStream::connect(("127.0.0.1", n.port())).unwrap();
        for _ in 0..50 {
            if n.send("saving") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(n.send("saved\t30\t18:42"));
        let mut r = BufReader::new(game);
        let mut l = String::new();
        r.read_line(&mut l).unwrap();
        assert_eq!(l, "saving\n");
        l.clear();
        r.read_line(&mut l).unwrap();
        assert_eq!(l, "saved\t30\t18:42\n");
    }
}
