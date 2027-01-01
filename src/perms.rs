//! Which programs are using the camera or the microphone right now: the orange dot in the bar.
//!
//! The camera: a program that holds `/dev/video*` open (found in `/proc/<pid>/fd`). The microphone: the capture streams that
//! PulseAudio / PipeWire list (`pactl list source-outputs`) and that are not paused. A camera used through the desktop portal is
//! opened by PipeWire on the program's behalf and is not seen.

use std::fs;
use std::path::Path;
use std::time::Duration;

use crate::sysutil;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Use {
    /// A kit glyph: `camera` or `mic`.
    pub glyph: &'static str,
    pub label: &'static str,
    /// The programs, comma separated.
    pub app: String,
}

/// Programs that open the camera only to look at it or to share it with others: not the user.
const SYSTEM_PROGRAMS: [&str; 6] = [
    "pipewire",
    "wireplumber",
    "pipewire-media-",
    "systemd",
    "udevd",
    "v4l2-compliance",
];

/// The names of the programs below `proc_root` (normally `/proc`) that have a `/dev/video*` open.
pub fn camera_users(proc_root: &Path) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let Ok(rd) = fs::read_dir(proc_root) else {
        return names;
    };
    for e in rd.filter_map(|e| e.ok()) {
        let fname = e.file_name().to_string_lossy().to_string();
        if !fname.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let Ok(fds) = fs::read_dir(e.path().join("fd")) else {
            continue;
        };
        let uses_camera = fds.filter_map(|f| f.ok()).any(|f| {
            fs::read_link(f.path())
                .map(|t| t.to_string_lossy().starts_with("/dev/video"))
                .unwrap_or(false)
        });
        if !uses_camera {
            continue;
        }
        let comm = fs::read_to_string(e.path().join("comm"))
            .unwrap_or_default()
            .trim()
            .to_string();
        if comm.is_empty() || SYSTEM_PROGRAMS.iter().any(|s| comm.starts_with(s)) {
            continue;
        }
        if !names.contains(&comm) {
            names.push(comm);
        }
    }
    names.sort();
    names
}

/// `pactl list source-outputs`: the application of every stream that is not corked.
pub fn parse_source_outputs(out: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut corked = false;
    let mut name: Option<String> = None;
    let mut binary: Option<String> = None;
    let mut open = false;
    let mut finish =
        |corked: bool, name: &mut Option<String>, binary: &mut Option<String>, open: bool| {
            if open && !corked {
                if let Some(n) = name.take().or_else(|| binary.take()) {
                    if !names.contains(&n) {
                        names.push(n);
                    }
                }
            }
            *name = None;
            *binary = None;
        };
    for l in out.lines() {
        let t = l.trim();
        if t.starts_with("Source Output #") {
            finish(corked, &mut name, &mut binary, open);
            open = true;
            corked = false;
        } else if let Some(v) = t.strip_prefix("Corked:") {
            corked = v.trim() == "yes";
        } else if let Some(v) = t.strip_prefix("application.name = ") {
            name = Some(v.trim_matches('"').to_string());
        } else if let Some(v) = t.strip_prefix("application.process.binary = ") {
            binary = Some(v.trim_matches('"').to_string());
        }
    }
    finish(corked, &mut name, &mut binary, open);
    // a volume-control window and the like only listen to levels
    names.retain(|n| {
        !n.to_lowercase().contains("volume control") && !n.to_lowercase().contains("pavucontrol")
    });
    names
}

pub fn read() -> Vec<Use> {
    let mut v = Vec::new();
    let cams = camera_users(Path::new("/proc"));
    if !cams.is_empty() {
        v.push(Use {
            glyph: "camera",
            label: "Camera",
            app: cams.join(", "),
        });
    }
    if let Some(o) = sysutil::run(
        "pactl",
        &["list", "source-outputs"],
        Duration::from_millis(900),
    ) {
        let mics = parse_source_outputs(&o.stdout);
        if !mics.is_empty() {
            v.push(Use {
                glyph: "mic",
                label: "Microphone",
                app: mics.join(", "),
            });
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_outputs() {
        let out = "Source Output #41\n\tDriver: PipeWire\n\tCorked: no\n\tProperties:\n\t\tapplication.name = \"Notes\"\n\t\tapplication.process.binary = \"malva-notes\"\n\
Source Output #42\n\tCorked: yes\n\tProperties:\n\t\tapplication.name = \"Firefox\"\n\
Source Output #43\n\tCorked: no\n\tProperties:\n\t\tapplication.process.binary = \"obs\"\n\
Source Output #44\n\tCorked: no\n\tProperties:\n\t\tapplication.name = \"PulseAudio Volume Control\"\n";
        assert_eq!(parse_source_outputs(out), ["Notes", "obs"]);
        assert!(parse_source_outputs("").is_empty());
    }

    #[test]
    fn camera_users_from_a_fake_proc() {
        let root = std::env::temp_dir().join(format!("malva-proc-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let mk = |pid: &str, comm: &str, target: &str| {
            let fd = root.join(pid).join("fd");
            fs::create_dir_all(&fd).unwrap();
            fs::write(root.join(pid).join("comm"), format!("{comm}\n")).unwrap();
            std::os::unix::fs::symlink(target, fd.join("5")).unwrap();
        };
        mk("100", "videocall", "/dev/video0");
        mk("101", "editor", "/home/me/file.txt");
        mk("102", "wireplumber", "/dev/video0");
        mk("103", "obs", "/dev/video2");
        fs::create_dir_all(root.join("self")).unwrap();
        assert_eq!(camera_users(&root), ["obs", "videocall"]);
        assert!(camera_users(&root.join("missing")).is_empty());
        let _ = fs::remove_dir_all(&root);
    }
}
