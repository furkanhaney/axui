#![allow(
    clippy::disallowed_methods,
    reason = "tests plant stale socket files under a temp dir; nothing here is persisted state"
)]

use super::*;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rasat-verbs-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Drive a frame with the given focus, running `act` over the arrived verbs.
#[cfg(feature = "egui")]
fn frame(ctx: &egui::Context, verbs: &Verbs, focused: bool, act: &mut dyn FnMut(&str) -> bool) {
    let input = egui::RawInput {
        focused,
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| handle(verbs, ctx, |verb| act(verb)));
}

/// The sender blocks until a frame answers, so it runs on its own thread and
/// the test pumps frames until it returns.
#[cfg(feature = "egui")]
fn send_async(dir: &Path, app: &str, verb: &str) -> std::sync::mpsc::Receiver<bool> {
    let (tx, rx) = channel();
    let dir = dir.to_path_buf();
    let (app, verb) = (app.to_string(), verb.to_string());
    std::thread::spawn(move || {
        let _ = tx.send(send_in(&dir, &app, &verb));
    });
    rx
}

#[cfg(feature = "egui")]
fn pump(
    ctx: &egui::Context,
    verbs: &Verbs,
    focused: bool,
    act: &mut dyn FnMut(&str) -> bool,
    done: &std::sync::mpsc::Receiver<bool>,
) -> bool {
    for _ in 0..200 {
        frame(ctx, verbs, focused, act);
        if let Ok(answer) = done.recv_timeout(Duration::from_millis(10)) {
            return answer;
        }
    }
    panic!("no reply within 2s");
}

#[cfg(feature = "egui")]
#[test]
fn focused_instance_acts_and_says_ok() {
    let dir = temp_dir("ok");
    let ctx = egui::Context::default();
    let verbs = Verbs::listen_in(&dir, "app", &ctx).expect("bind");
    let mut seen = Vec::new();
    let done = send_async(&dir, "app", NEXT_TAB);
    let ok = pump(
        &ctx,
        &verbs,
        true,
        &mut |v| {
            seen.push(v.to_string());
            true
        },
        &done,
    );
    assert!(ok);
    assert_eq!(seen, vec![NEXT_TAB]);
}

#[cfg(feature = "egui")]
#[test]
fn unfocused_instance_never_sees_the_verb_and_says_no() {
    let dir = temp_dir("unfocused");
    let ctx = egui::Context::default();
    let verbs = Verbs::listen_in(&dir, "app", &ctx).expect("bind");
    let mut seen = 0;
    let done = send_async(&dir, "app", NEXT_TAB);
    let ok = pump(
        &ctx,
        &verbs,
        false,
        &mut |_| {
            seen += 1;
            true
        },
        &done,
    );
    assert!(!ok);
    assert_eq!(seen, 0);
}

#[cfg(feature = "egui")]
#[test]
fn an_unspoken_verb_says_no() {
    let dir = temp_dir("unspoken");
    let ctx = egui::Context::default();
    let verbs = Verbs::listen_in(&dir, "app", &ctx).expect("bind");
    let done = send_async(&dir, "app", "fly-away");
    let ok = pump(&ctx, &verbs, true, &mut |v| v == NEXT_TAB, &done);
    assert!(!ok);
}

#[test]
fn nobody_listening_is_false_not_a_hang() {
    let dir = temp_dir("nobody");
    assert!(!send_in(&dir, "app", NEXT_TAB));
    std::fs::create_dir_all(&dir).unwrap();
    // A stale socket file from a crashed instance: connect fails, skipped.
    std::fs::write(dir.join("app.1.sock"), b"").unwrap();
    assert!(!send_in(&dir, "app", NEXT_TAB));
}

#[cfg(feature = "egui")]
#[test]
fn only_the_named_app_is_addressed() {
    let dir = temp_dir("named");
    let ctx = egui::Context::default();
    let verbs = Verbs::listen_in(&dir, "files", &ctx).expect("bind");
    let done = send_async(&dir, "reader", NEXT_TAB);
    // No reader is listening: the sender returns at once, no frame needed.
    assert!(!done.recv_timeout(Duration::from_secs(2)).expect("reply"));
    assert!(verbs.poll().is_empty());
}

#[cfg(feature = "egui")]
#[test]
fn the_socket_file_leaves_with_the_listener() {
    let dir = temp_dir("drop");
    let ctx = egui::Context::default();
    let path = {
        let verbs = Verbs::listen_in(&dir, "app", &ctx).expect("bind");
        let path = verbs.path().to_path_buf();
        assert!(path.exists());
        path
    };
    assert!(!path.exists());
}

// --- socket_dir / listen / send: the sending half, driven through the environment --------

/// Marks a re-exec'd child in the tests below. The child prints one line and exits
/// before libtest can report anything, so the parent reads exactly one line of stdout.
const PROBE: &str = "KIT_VERBS_SEAM_PROBE";

/// Build a `Command` that re-runs this same test binary, filtered to exactly one test
/// by its full module path — built from `module_path!()` so a rename of this module
/// cannot silently turn the child into a zero-test run that "passes" empty.
fn reexec_self(test_name: &str) -> std::process::Command {
    let exe = std::env::current_exe().expect("a test binary knows its own path");
    let module = module_path!()
        .split_once("::")
        .map_or(module_path!(), |(_crate, rest)| rest);
    let mut cmd = std::process::Command::new(&exe);
    cmd.arg(format!("{module}::{test_name}"))
        .arg("--exact")
        .arg("--nocapture")
        .env(PROBE, "1");
    cmd
}

/// Run `cmd`, and return the payload after `PROBE=` on whichever stdout line carries it.
/// libtest writes its own lines around the child's; the marker picks ours out.
fn read_probe_line(cmd: &mut std::process::Command) -> String {
    let out = cmd.output().expect("the probe child must run");
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .find_map(|line| line.trim().strip_prefix(&format!("{PROBE}=")))
        .unwrap_or_else(|| panic!("the child printed no probe line; stdout was {text:?}"))
        .to_string()
}

#[test]
fn socket_dir_reads_rasat_verbs_dir_then_xdg_runtime_dir_from_the_environment() {
    // Child half: print exactly what socket_dir() computed for the environment the
    // parent gave this process, then exit before libtest reports anything.
    if std::env::var_os(PROBE).is_some() {
        let printed =
            socket_dir().map_or_else(|| "none".to_string(), |dir| dir.display().to_string());
        println!("{PROBE}={printed}");
        std::io::Write::flush(&mut std::io::stdout()).ok();
        std::process::exit(0);
    }

    let ask = |vars: &[(&str, &str)]| -> String {
        let mut cmd = reexec_self(
            "socket_dir_reads_rasat_verbs_dir_then_xdg_runtime_dir_from_the_environment",
        );
        // Clear both, then set only what this case is about, so the machine running the
        // suite (which may have a real XDG_RUNTIME_DIR) cannot change the answer.
        cmd.env_remove("RASAT_VERBS_DIR")
            .env_remove("XDG_RUNTIME_DIR");
        for (key, value) in vars {
            cmd.env(key, value);
        }
        read_probe_line(&mut cmd)
    };

    assert_eq!(
        ask(&[
            ("RASAT_VERBS_DIR", "/env/verbs"),
            ("XDG_RUNTIME_DIR", "/xdg/run"),
        ]),
        "/env/verbs",
        "RASAT_VERBS_DIR must win over XDG_RUNTIME_DIR"
    );
    assert_eq!(
        ask(&[("XDG_RUNTIME_DIR", "/xdg/run")]),
        "/xdg/run/rasat-verbs",
        "XDG_RUNTIME_DIR must be joined with rasat-verbs when RASAT_VERBS_DIR is absent"
    );
    assert_eq!(
        ask(&[]),
        "none",
        "neither variable set must mean nowhere to bind, not a made-up default directory"
    );
}

#[cfg(feature = "egui")]
#[test]
fn listen_and_send_travel_the_full_seam_through_socket_dir_from_the_environment() {
    // Child half: bind through the PUBLIC `Verbs::listen` (which must resolve its
    // directory from the environment via `socket_dir`), answer one verb through the
    // PUBLIC `send`, and also prove a second, unlistened app gets a prompt `false`
    // rather than a stubbed-out `true`.
    if std::env::var_os(PROBE).is_some() {
        let ctx = egui::Context::default();
        let verbs = Verbs::listen("seam-app", &ctx)
            .expect("RASAT_VERBS_DIR is set; listen() must find it through socket_dir()");

        let dir = PathBuf::from(std::env::var_os("RASAT_VERBS_DIR").expect("set by parent"));
        assert!(
            verbs.path().starts_with(&dir),
            "listen() must bind under the directory socket_dir() resolves, got {:?}",
            verbs.path()
        );
        let expected_name = format!("seam-app.{}.sock", std::process::id());
        assert_eq!(
            verbs.path().file_name().and_then(|n| n.to_str()),
            Some(expected_name.as_str()),
            "the bound file must be named <app_id>.<pid>.sock"
        );

        let done = {
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let _ = tx.send(send("seam-app", NEXT_TAB));
            });
            rx
        };
        let heard_back = pump(&ctx, &verbs, true, &mut |v| v == NEXT_TAB, &done);

        // No instance of "ghost-app" is listening in this same directory: `send` must
        // say so promptly, not report success unconditionally.
        let unheard = send("ghost-app", NEXT_TAB);

        println!("{PROBE}={heard_back} {unheard}");
        std::io::Write::flush(&mut std::io::stdout()).ok();
        std::process::exit(0);
    }

    let dir = temp_dir("seam-env");
    let mut cmd =
        reexec_self("listen_and_send_travel_the_full_seam_through_socket_dir_from_the_environment");
    cmd.env("RASAT_VERBS_DIR", &dir)
        .env_remove("XDG_RUNTIME_DIR");
    let line = read_probe_line(&mut cmd);

    let mut parts = line.split_whitespace();
    let heard_back: bool = parts
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| panic!("malformed probe line: {line:?}"));
    let unheard: bool = parts
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| panic!("malformed probe line: {line:?}"));
    assert!(
        heard_back,
        "send() must reach the instance listen() bound via RASAT_VERBS_DIR"
    );
    assert!(
        !unheard,
        "send() must not report ok for an app nobody is listening for"
    );
}

// --- send_in: fan-out to every instance, not just the first or the loudest -----------------

/// A hand-rolled instance for fan-out tests: bind at `<dir>/<filename>`, accept exactly
/// one connection, record that it was reached, and answer with a fixed line. Deliberately
/// not a [`Verbs`] (whose file always ends `.<pid>.sock`, colliding with a same-process
/// sibling) so two or three fakes can coexist under one app's prefix.
fn fake_instance(dir: &Path, filename: &str, answer: &str) -> Receiver<()> {
    let listener = UnixListener::bind(dir.join(filename)).expect("bind fake instance");
    let (tx, rx) = channel();
    let answer = answer.to_string();
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let _ = tx.send(());
            let mut reader = BufReader::new(&stream);
            let mut line = String::new();
            let _ = reader.read_line(&mut line);
            let _ = stream.write_all(format!("{answer}\n").as_bytes());
        }
    });
    rx
}

#[test]
fn send_reaches_every_matching_instance_not_just_the_first_seen() {
    let dir = temp_dir("fanout");
    std::fs::create_dir_all(&dir).unwrap();
    let seen_a = fake_instance(&dir, "app.111.sock", "no");
    let seen_b = fake_instance(&dir, "app.222.sock", "no");

    let ok = send_in(&dir, "app", NEXT_TAB);

    assert!(!ok, "neither fake instance answers ok");
    seen_a
        .recv_timeout(Duration::from_secs(2))
        .expect("one socket must be tried");
    seen_b
        .recv_timeout(Duration::from_secs(2))
        .expect("the other socket must be tried too, not skipped once one answer is in hand");
}

// `std::fs::read_dir` order is filesystem-defined, not creation order — a "last entry
// wins" aggregation bug (`any = send_to(..)` instead of accumulating) would still make
// this pass by luck if the `ok` answer happened to land in whichever slot the directory
// visits last. So this runs BOTH placements of `ok` across the same two filenames: since
// a directory's iteration order is a function of the filenames present, not of which
// answer each one gives, at least one of the two placements puts `ok` somewhere other
// than the last-visited slot, and only accumulation (not overwriting) passes both.
#[test]
fn send_returns_true_when_any_instance_among_several_answers_ok() {
    for (tag, first, second) in [("ok-then-no", "ok", "no"), ("no-then-ok", "no", "ok")] {
        let dir = temp_dir(&format!("any-ok-{tag}"));
        std::fs::create_dir_all(&dir).unwrap();
        let _a = fake_instance(&dir, "app.aaa.sock", first);
        let _b = fake_instance(&dir, "app.bbb.sock", second);

        assert!(
            send_in(&dir, "app", NEXT_TAB),
            "one instance answering ok ({tag}) must make the whole fan-out ok, \
             regardless of directory order or the other instance's answer"
        );
    }
}
