//! Client for Dome's control socket — the nested Wayland compositor at
//! `src/rasat/src/dome` that wraps every app as one process under one window.
//!
//! A child running inside a Dome sees `RASAT_DOME=<absolute socket path>` in its
//! environment (`dome/docs/README.md`, "Control socket (phase 2 contract)"). The
//! protocol is newline-delimited UTF-8 text, one request per connection, the reply
//! then EOF: `list` returns one line per page, creation order,
//! `<id>\t<current|behind>\t<app_id>\t<title>`, nothing when there are none;
//! `show <id>` replies `ok` or `no <reason>`; `ping` replies `ok`.
//!
//! Socket calls block on real I/O, so a caller runs them off the UI thread — the
//! title-bar switcher does this exactly as it already does for the GNOME window
//! query (`app_switcher.rs`), rather than inventing a second worker pattern.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

#[cfg(unix)]
use std::io::{Read, Write};
#[cfg(unix)]
use std::os::unix::net::UnixStream;

/// A dead Dome must never stall a frame: every request bounds both the write and
/// the read side. Local Unix-socket I/O is not network I/O — this is generous, not
/// a real budget.
const TIMEOUT: Duration = Duration::from_millis(500);

/// One page Dome is holding, as `list` reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub id: u64,
    /// The page drawn this frame (`current`), or kept running behind it (`behind`).
    pub current: bool,
    pub app_id: String,
    pub title: String,
}

/// A handle to one Dome's control socket. Takes the socket path directly (rather
/// than reading `RASAT_DOME` itself) so a test can point it at a fake server
/// without touching the process environment.
#[derive(Debug)]
pub struct Dome {
    socket: PathBuf,
}

impl Dome {
    pub fn new(socket: impl Into<PathBuf>) -> Self {
        Self {
            socket: socket.into(),
        }
    }

    /// This Dome's pages, in creation order. A malformed line is skipped, never
    /// treated as the whole reply failing — the same rule the GNOME window query
    /// follows for a broken row.
    pub fn list(&self) -> Result<Vec<Page>, String> {
        let reply = self.request("list")?;
        Ok(reply.lines().filter_map(parse_page).collect())
    }

    /// Ask Dome to draw `id` next frame.
    pub fn show(&self, id: u64) -> Result<(), String> {
        match self.request(&format!("show {id}"))?.trim() {
            "ok" => Ok(()),
            reply if reply.starts_with("no ") => Err(reply["no ".len()..].trim().to_owned()),
            reply => Err(format!("Dome: unexpected reply to show: {reply:?}")),
        }
    }

    /// Ask page `id` to close, the way its own close button would.
    pub fn close(&self, id: u64) -> Result<(), String> {
        match self.request(&format!("close {id}"))?.trim() {
            "ok" => Ok(()),
            reply => Err(format!("Dome refused close {id}: {reply:?}")),
        }
    }

    /// Act on Dome's own window: `minimize`, `maximize` (a toggle) or `close`
    /// (quits Dome). A page's title-bar buttons are Dome's (owner, 2026-09-22).
    pub fn window(&self, op: &str) -> Result<(), String> {
        match self.request(&format!("window {op}"))?.trim() {
            "ok" => Ok(()),
            reply => Err(format!("Dome refused window {op}: {reply:?}")),
        }
    }

    /// One request, newline-terminated, over a fresh connection; the reply is
    /// whatever Dome writes before closing its end.
    #[cfg(unix)]
    fn request(&self, request: &str) -> Result<String, String> {
        let mut stream = UnixStream::connect(&self.socket)
            .map_err(|error| format!("Dome unavailable: {error}"))?;
        stream
            .set_read_timeout(Some(TIMEOUT))
            .and_then(|()| stream.set_write_timeout(Some(TIMEOUT)))
            .map_err(|error| format!("Dome unavailable: {error}"))?;
        stream
            .write_all(request.as_bytes())
            .and_then(|()| stream.write_all(b"\n"))
            .map_err(|error| format!("Dome request failed: {error}"))?;
        let mut reply = String::new();
        stream
            .read_to_string(&mut reply)
            .map_err(|error| format!("Dome did not answer in time: {error}"))?;
        Ok(reply)
    }

    #[cfg(not(unix))]
    fn request(&self, _request: &str) -> Result<String, String> {
        Err("Dome is unavailable on this host".to_owned())
    }
}

fn parse_page(line: &str) -> Option<Page> {
    let mut fields = line.splitn(4, '\t');
    let id = fields.next()?.parse().ok()?;
    let current = match fields.next()? {
        "current" => true,
        "behind" => false,
        _ => return None,
    };
    let app_id = fields.next()?.to_owned();
    let title = fields.next()?.to_owned();
    Some(Page {
        id,
        current,
        app_id,
        title,
    })
}

/// This process's own Dome, if `RASAT_DOME` was set — read once, the way the
/// runner's own `RASAT_*` harness variables are read once into a `Harness`.
static HANDLE: OnceLock<Option<Dome>> = OnceLock::new();

fn handle() -> Option<&'static Dome> {
    HANDLE
        .get_or_init(|| {
            std::env::var_os("RASAT_DOME").map(|socket| Dome::new(PathBuf::from(socket)))
        })
        .as_ref()
}

/// Whether this process is running inside a Dome.
pub fn inside() -> bool {
    handle().is_some()
}

/// This process's Dome's pages. `Err` outside a Dome, the same as a request a live
/// Dome never answered.
pub fn list() -> Result<Vec<Page>, String> {
    handle().ok_or_else(unavailable)?.list()
}

/// Ask this process's Dome to draw `id` next frame.
pub fn show(id: u64) -> Result<(), String> {
    handle().ok_or_else(unavailable)?.show(id)
}

/// Ask this process's Dome to close page `id`.
pub fn close(id: u64) -> Result<(), String> {
    handle().ok_or_else(unavailable)?.close(id)
}

/// Ask this process's Dome to minimize, maximize-toggle or close its own window.
pub fn window(op: &str) -> Result<(), String> {
    handle().ok_or_else(unavailable)?.window(op)
}

fn unavailable() -> String {
    "not running inside a Dome".to_owned()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;
    use std::path::Path;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    /// A path under the crate's own `target/`, never `/tmp`: private to this build,
    /// cleaned by `cargo clean`, and short enough to stay under `sun_path`'s limit.
    fn socket_path(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("dome-test");
        std::fs::create_dir_all(&dir).unwrap();
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        dir.join(format!("{name}-{}-{n}.sock", std::process::id()))
    }

    /// A fake Dome that answers the first connection with `reply`, then closes —
    /// exactly the contract's "reply then EOF".
    fn serve_once(reply: &'static str) -> Dome {
        let path = socket_path("once");
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                use std::io::BufRead;
                let mut request = String::new();
                let _ = std::io::BufReader::new(&mut stream).read_line(&mut request);
                let _ = stream.write_all(reply.as_bytes());
            }
        });
        Dome::new(path)
    }

    /// A fake Dome that accepts a connection and never answers: the shape of a hung
    /// or wedged compositor, not a missing one.
    fn serve_and_hang() -> Dome {
        let path = socket_path("hang");
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        std::thread::spawn(move || {
            if let Ok((stream, _)) = listener.accept() {
                std::thread::sleep(Duration::from_secs(5));
                drop(stream);
            }
        });
        Dome::new(path)
    }

    #[test]
    fn list_parses_one_line_per_page_in_order() {
        let dome = serve_once(
            "1\tcurrent\tio.gitlab.furkanhaney.RasatText\tText\n\
             2\tbehind\tio.gitlab.furkanhaney.RasatMelody\tMelody\n",
        );
        assert_eq!(
            dome.list().unwrap(),
            vec![
                Page {
                    id: 1,
                    current: true,
                    app_id: "io.gitlab.furkanhaney.RasatText".to_owned(),
                    title: "Text".to_owned(),
                },
                Page {
                    id: 2,
                    current: false,
                    app_id: "io.gitlab.furkanhaney.RasatMelody".to_owned(),
                    title: "Melody".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn list_is_empty_when_the_reply_is_empty() {
        assert_eq!(serve_once("").list().unwrap(), Vec::new());
    }

    #[test]
    fn list_skips_a_malformed_line_and_keeps_the_rest() {
        let dome = serve_once(
            "not enough tabs\n\
             1\tcurrent\tio.gitlab.furkanhaney.RasatText\tText\n\
             abc\tcurrent\tapp\ttitle\n\
             3\tsideways\tapp\ttitle\n",
        );
        assert_eq!(
            dome.list().unwrap(),
            vec![Page {
                id: 1,
                current: true,
                app_id: "io.gitlab.furkanhaney.RasatText".to_owned(),
                title: "Text".to_owned(),
            }]
        );
    }

    #[test]
    fn show_ok_succeeds_and_no_reason_becomes_the_error_text() {
        assert!(serve_once("ok\n").show(7).is_ok());
        assert_eq!(
            serve_once("no already showing\n").show(7).unwrap_err(),
            "already showing"
        );
    }

    #[test]
    fn show_rejects_a_reply_the_contract_does_not_define() {
        assert!(serve_once("garbage\n").show(7).is_err());
    }

    #[test]
    fn a_dome_that_never_answers_times_out_instead_of_hanging() {
        let dome = serve_and_hang();
        let started = std::time::Instant::now();
        assert!(dome.list().is_err());
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "a dead Dome must not stall the caller"
        );
    }

    #[test]
    fn asking_a_socket_nobody_is_listening_on_fails_without_blocking() {
        let path = socket_path("nobody");
        let started = std::time::Instant::now();
        assert!(Dome::new(path).list().is_err());
        assert!(started.elapsed() < Duration::from_secs(2));
    }
}
