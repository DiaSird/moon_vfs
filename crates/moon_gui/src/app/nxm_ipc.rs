//! Handing `nxm://` links to the running window. The browser starts a new process for each
//! link; when a window of the same home is open, that process passes the link on and exits,
//! so downloads land in the open instance instead of a second window.
//!
//! The open window listens on a loopback port written to `<home>/nxm.port` with a random
//! token: a stale file (the window crashed) only makes the connection fail, and another program
//! that took the port cannot answer with the token, so the link is then handled here.

use std::{
    io::{BufRead as _, BufReader, Write as _},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    time::Duration,
};

use crossbeam_channel::{Receiver, Sender};

const PORT_FILE: &str = "nxm.port";
/// A link is a few hundred bytes; anything longer is not one.
const MAX_LINE: u64 = 4096;

/// Links passed on by other processes, for the frame loop.
#[derive(Debug)]
pub(crate) struct Inbox {
    rx: Receiver<String>,
    file: PathBuf,
}

impl Inbox {
    /// Start listening for `home`, in the background. `None` when the port cannot be opened
    /// (the window then just does not receive links from other processes).
    pub(crate) fn listen(home: &Path, ctx: egui::Context) -> Option<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok()?;
        let port = listener.local_addr().ok()?.port();
        let token = token();
        let file = home.join(PORT_FILE);
        std::fs::write(&file, format!("{port} {token}")).ok()?;
        let (tx, rx) = crossbeam_channel::unbounded();
        std::thread::Builder::new()
            .name("nxm-inbox".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    serve(stream, &token, &tx, &ctx);
                }
            })
            .ok()?;
        Some(Self { rx, file })
    }

    /// The links received since the last call.
    pub(crate) fn take(&self) -> Vec<String> {
        self.rx.try_iter().collect()
    }
}

impl Drop for Inbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.file);
    }
}

/// One connection: `<token> <link>\n`, answered `ok\n`.
fn serve(stream: TcpStream, token: &str, tx: &Sender<String>, ctx: &egui::Context) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut line = String::new();
    let Ok(mut writer) = stream.try_clone() else { return };
    let mut reader = BufReader::new(std::io::Read::take(stream, MAX_LINE));
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let Some((given, link)) = line.trim().split_once(' ') else { return };
    if given != token || !link.get(..6).is_some_and(|s| s.eq_ignore_ascii_case("nxm://")) {
        return;
    }
    if tx.send(link.to_owned()).is_ok() {
        let _ = writer.write_all(b"ok\n");
        // Show the window the user just sent a download to.
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }
}

/// Pass `link` to the open window of `home`. `false`: none answered; handle it here.
pub(crate) fn forward(home: &Path, link: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(home.join(PORT_FILE)) else { return false };
    let Some((port, token)) = text.trim().split_once(' ') else { return false };
    let Ok(port) = port.parse::<u16>() else { return false };
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let Ok(mut stream) = TcpStream::connect_timeout(&address, Duration::from_secs(1)) else { return false };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    if stream.write_all(format!("{token} {link}\n").as_bytes()).is_err() {
        return false;
    }
    let mut answer = String::new();
    BufReader::new(stream).read_line(&mut answer).is_ok() && answer.trim() == "ok"
}

/// Unguessable enough for a file only the user can read: time, process and address entropy.
fn token() -> String {
    use std::hash::{BuildHasher as _, Hasher as _};
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
    hasher.write_u32(std::process::id());
    let a = hasher.finish();
    let b = std::collections::hash_map::RandomState::new().build_hasher().finish();
    format!("{a:016x}{b:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_reaches_the_open_window() {
        let home = tempfile::tempdir().unwrap();
        let link = "nxm://skyrimspecialedition/mods/1/files/2?key=k&expires=1";
        assert!(!forward(home.path(), link), "no window yet");
        let inbox = Inbox::listen(home.path(), egui::Context::default()).unwrap();
        assert!(forward(home.path(), link));
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let mut got = Vec::new();
        while got.is_empty() && std::time::Instant::now() < deadline {
            got = inbox.take();
            std::thread::yield_now();
        }
        assert_eq!(got, [link]);
        drop(inbox);
        assert!(!home.path().join(PORT_FILE).exists());
    }

    #[test]
    fn a_wrong_token_is_ignored() {
        let home = tempfile::tempdir().unwrap();
        let inbox = Inbox::listen(home.path(), egui::Context::default()).unwrap();
        let text = std::fs::read_to_string(home.path().join(PORT_FILE)).unwrap();
        let port = text.split_once(' ').unwrap().0;
        std::fs::write(home.path().join(PORT_FILE), format!("{port} wrong")).unwrap();
        assert!(!forward(home.path(), "nxm://a/mods/1/files/2"));
        assert!(inbox.take().is_empty());
    }
}
