//! The notification socket: apps send one datagram per notification (see `notify`); a thread receives them and hands them on.

use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixDatagram;
use std::path::Path;
use std::sync::mpsc::Sender;
use std::thread::{self, JoinHandle};

use crate::notify::{Notification, MAX_WIRE};

/// Creates the socket (replacing a stale file from a previous run) with the directory private to this user.
pub fn bind(path: &Path) -> io::Result<UnixDatagram> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
        let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
    }
    if path.exists() {
        // another panel may be running: if it answers, leave its socket alone
        let probe = UnixDatagram::unbound()?;
        if probe.connect(path).is_ok() {
            return Err(io::Error::new(
                io::ErrorKind::AddrInUse,
                "another panel is listening",
            ));
        }
        fs::remove_file(path)?;
    }
    let sock = UnixDatagram::bind(path)?;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    Ok(sock)
}

/// Receives until the channel is closed. Datagrams that are not notifications are ignored.
pub fn spawn(sock: UnixDatagram, tx: Sender<Notification>) -> JoinHandle<()> {
    thread::spawn(move || {
        let mut buf = vec![0u8; MAX_WIRE + 4096];
        while let Ok(n) = sock.recv(&mut buf) {
            let text = String::from_utf8_lossy(&buf[..n]);
            if let Some(note) = Notification::from_wire(&text) {
                if tx.send(note).is_err() {
                    break;
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    fn temp_path(name: &str) -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("malva-panel-test-{}-{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&d);
        d.join("malva").join("notify.sock")
    }

    #[test]
    fn a_datagram_becomes_a_notification() {
        let path = temp_path("recv");
        let sock = bind(&path).unwrap();
        let (tx, rx) = mpsc::channel();
        let _h = spawn(sock, tx);
        let mut n = Notification::new("Calendar", "Design review", "in 15 minutes");
        n.id = Some("e1".into());
        let c = UnixDatagram::unbound().unwrap();
        c.send_to(n.to_wire().as_bytes(), &path).unwrap();
        c.send_to(b"hello, not a notification", &path).unwrap();
        c.send_to(
            Notification::new("Files", "Done", "").to_wire().as_bytes(),
            &path,
        )
        .unwrap();
        let first = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(first, n);
        let second = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(second.title, "Done");
        assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
        let _ = fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn a_stale_socket_file_is_replaced() {
        let path = temp_path("stale");
        drop(bind(&path).unwrap()); // the file stays behind
        assert!(path.exists());
        let again = bind(&path);
        assert!(again.is_ok());
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let _ = fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }
}
