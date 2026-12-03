//! Native process boundary for a user-requested independent window.
use std::ffi::OsString;
use std::io;
use std::path::Path;
use std::process::{Command, Stdio};

const AUTOMATION_ENV: &[&str] = &[
    "RASAT_FIXTURE",
    "RASAT_SHOT",
    "RASAT_SHOT_AT",
    "RASAT_RECORD",
    "RASAT_RECORD_FROM",
    "RASAT_RECORD_TO",
    "RASAT_RECORD_FPS",
];

/// Open an independent native window using this executable and explicit argv.
///
/// The caller chooses arguments and a valid working directory. Standard streams
/// and Kit fixture/capture automation are disconnected; the display and session
/// environment remain inherited. The child survives its parent's normal exit.
/// Success reports a spawned process, not proof that its window has rendered.
///
/// # Errors
/// Returns executable discovery, invalid directory or process creation errors.
pub fn spawn_window(args: &[OsString], cwd: &Path) -> io::Result<u32> {
    spawn(command(&std::env::current_exe()?, args, cwd)?)
}

fn command(executable: &Path, args: &[OsString], cwd: &Path) -> io::Result<Command> {
    if !cwd.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "New window working directory is unavailable",
        ));
    }
    let mut command = Command::new(executable);
    command
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for name in AUTOMATION_ENV {
        command.env_remove(name);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    Ok(command)
}

fn spawn(mut command: Command) -> io::Result<u32> {
    let mut child = command.spawn()?;
    let pid = child.id();
    // Reap while this process lives; deliberately no kill-on-drop owner.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_command_preserves_args_and_removes_only_automation() {
        let cwd = std::env::current_dir().unwrap();
        let exe = std::env::current_exe().unwrap();
        let args = [OsString::from("雪 $HOME ; $(touch nope)"), OsString::new()];
        let command = command(&exe, &args, &cwd).unwrap();
        assert_eq!(command.get_program(), exe.as_os_str());
        assert_eq!(command.get_args().collect::<Vec<_>>(), args);
        assert_eq!(command.get_current_dir(), Some(cwd.as_path()));
        let changes = command.get_envs().collect::<Vec<_>>();
        assert_eq!(changes.len(), AUTOMATION_ENV.len());
        assert!(changes
            .iter()
            .all(|(key, value)| value.is_none() && AUTOMATION_ENV.iter().any(|name| key == name)));
        assert!(spawn_window(&[], &cwd.join("missing-window-directory")).is_err());
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn real_child_receives_literal_arguments_and_cwd() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("build")
            .join(format!("native-window-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let marker = root.join("result");
        let _ = std::fs::remove_file(&marker);
        let text = "雪 $HOME ; $(touch nope)";
        let args = [
            OsString::from("-c"),
            OsString::from("import os,sys;open('result','w').write(sys.argv[1]+'\\n'+os.getcwd())"),
            OsString::from(text),
        ];
        let pid = spawn(command(Path::new("/usr/bin/python3"), &args, &root).unwrap()).unwrap();
        let start = std::time::Instant::now();
        while !marker.exists() || Path::new(&format!("/proc/{pid}")).exists() {
            assert!(start.elapsed() < std::time::Duration::from_secs(5));
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(
            std::fs::read_to_string(marker).unwrap(),
            format!("{text}\n{}", root.display())
        );
        assert!(!root.join("nope").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}
