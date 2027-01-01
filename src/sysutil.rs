//! Small helpers for talking to the system with nothing but the standard library: run a helper program with a time limit,
//! find the per-user runtime and config directories.

use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// What a helper program printed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Out {
    pub success: bool,
    pub stdout: String,
}

/// Runs `cmd` and waits at most `timeout` for it. `None` when it is missing, fails to start or runs too long (it is killed).
pub fn run(cmd: &str, args: &[&str], timeout: Duration) -> Option<Out> {
    let mut child = Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut text = String::new();
        let mut bytes = Vec::new();
        let _ = stdout.read_to_end(&mut bytes);
        text.push_str(&String::from_utf8_lossy(&bytes));
        let _ = tx.send(text);
    });
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let text = rx
                    .recv_timeout(Duration::from_millis(300))
                    .unwrap_or_default();
                return Some(Out {
                    success: status.success(),
                    stdout: text,
                });
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                thread::sleep(Duration::from_millis(4));
            }
            Err(_) => return None,
        }
    }
}

/// Starts a program and does not wait for it. True when it started.
pub fn spawn_detached(cmd: &str, args: &[&str]) -> bool {
    match Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(mut child) => {
            // reap it in the background so it does not stay a zombie
            thread::spawn(move || {
                let _ = child.wait();
            });
            true
        }
        Err(_) => false,
    }
}

/// Runs `cmd`, feeds it `input` on stdin and waits at most `timeout` (a clipboard tool, for instance). True when it exited well.
pub fn run_with_input(cmd: &str, args: &[&str], input: &str, timeout: Duration) -> bool {
    use std::io::Write;
    let Ok(mut child) = Command::new(cmd)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(4)),
            _ => {
                // wl-copy and xclip stay running to serve the clipboard: that is success, not a timeout
                return true;
            }
        }
    }
}

/// True when `cmd` is an executable in `$PATH`.
pub fn which(cmd: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    if cmd.contains('/') {
        return std::fs::metadata(cmd)
            .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false);
    }
    std::env::var_os("PATH")
        .map(|p| {
            std::env::split_paths(&p).any(|d| {
                std::fs::metadata(d.join(cmd))
                    .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

/// The user's id, read from the owner of `/proc/self`.
pub fn uid() -> u32 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self")
        .map(|m| m.uid())
        .unwrap_or(0)
}

/// `$XDG_RUNTIME_DIR`, or `/tmp/malva-<uid>` when the session sets none.
pub fn runtime_dir() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) {
        Some(d) => PathBuf::from(d),
        None => PathBuf::from(format!("/tmp/malva-{}", uid())),
    }
}

/// `$XDG_CONFIG_HOME/<app>` or `~/.config/<app>`.
pub fn config_dir(app: &str) -> PathBuf {
    if let Some(x) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(x).join(app);
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".config").join(app)
}

/// `$XDG_DATA_HOME/<app>` or `~/.local/share/<app>`.
pub fn data_dir(app: &str) -> PathBuf {
    if let Some(x) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(x).join(app);
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".local/share").join(app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_a_helper_and_reads_its_output() {
        let o = run("echo", &["hello"], Duration::from_secs(2)).unwrap();
        assert!(o.success);
        assert_eq!(o.stdout.trim(), "hello");
        let o = run("sh", &["-c", "echo no; exit 3"], Duration::from_secs(2)).unwrap();
        assert!(!o.success);
        assert_eq!(o.stdout.trim(), "no");
    }

    #[test]
    fn a_slow_or_missing_helper_gives_none() {
        let t = Instant::now();
        assert!(run("sleep", &["5"], Duration::from_millis(150)).is_none());
        assert!(t.elapsed() < Duration::from_secs(2));
        assert!(run("definitely-not-a-program-xyz", &[], Duration::from_secs(1)).is_none());
    }

    #[test]
    fn finds_programs() {
        assert!(which("sh"));
        assert!(which("/bin/sh") || which("/usr/bin/sh"));
        assert!(!which("definitely-not-a-program-xyz"));
    }

    #[test]
    fn input_reaches_the_helper() {
        assert!(run_with_input("cat", &[], "text", Duration::from_secs(2)));
        assert!(!run_with_input(
            "definitely-not-a-program-xyz",
            &[],
            "",
            Duration::from_millis(100)
        ));
    }

    #[test]
    fn directories_follow_the_xdg_variables() {
        // only reads: the variables are not changed here, the paths just have to end the right way
        assert!(config_dir("malva-x").ends_with("malva-x"));
        assert!(data_dir("malva-x").ends_with("malva-x"));
        assert!(runtime_dir().is_absolute());
    }
}
