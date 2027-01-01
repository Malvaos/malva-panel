//! The output volume, through `wpctl` (PipeWire) or `pactl` (PulseAudio).

use std::time::Duration;

use crate::sysutil;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volume {
    /// 0.0 to 1.0.
    pub level: f32,
    pub muted: bool,
}

/// `Volume: 0.40` or `Volume: 0.40 [MUTED]`.
pub fn parse_wpctl(out: &str) -> Option<Volume> {
    let rest = out.lines().find_map(|l| l.trim().strip_prefix("Volume:"))?;
    let level: f32 = rest.split_whitespace().next()?.parse().ok()?;
    Some(Volume {
        level: level.clamp(0.0, 1.0),
        muted: rest.contains("[MUTED]"),
    })
}

/// `Volume: front-left: 26214 /  40% / -23.93 dB, front-right: 26214 /  40% / ...` and `Mute: yes`.
pub fn parse_pactl(volume: &str, mute: &str) -> Option<Volume> {
    let line = volume
        .lines()
        .find(|l| l.trim_start().starts_with("Volume:"))?;
    let pct = line.split('/').find_map(|p| {
        p.trim()
            .strip_suffix('%')
            .and_then(|n| n.trim().parse::<f32>().ok())
    })?;
    let muted = mute
        .lines()
        .any(|l| l.trim().eq_ignore_ascii_case("mute: yes"));
    Some(Volume {
        level: (pct / 100.0).clamp(0.0, 1.0),
        muted,
    })
}

pub fn read() -> Option<Volume> {
    let t = Duration::from_millis(800);
    if let Some(o) = sysutil::run("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"], t) {
        if let Some(v) = parse_wpctl(&o.stdout) {
            return Some(v);
        }
    }
    let v = sysutil::run("pactl", &["get-sink-volume", "@DEFAULT_SINK@"], t)?;
    let m = sysutil::run("pactl", &["get-sink-mute", "@DEFAULT_SINK@"], t)
        .map(|o| o.stdout)
        .unwrap_or_default();
    parse_pactl(&v.stdout, &m)
}

/// The commands that set the volume, in the order to try them.
pub fn set_commands(level: f32) -> Vec<Vec<String>> {
    let l = level.clamp(0.0, 1.0);
    vec![
        vec![
            "wpctl".into(),
            "set-volume".into(),
            "@DEFAULT_AUDIO_SINK@".into(),
            format!("{:.2}", l),
        ],
        vec![
            "pactl".into(),
            "set-sink-volume".into(),
            "@DEFAULT_SINK@".into(),
            format!("{}%", (l * 100.0).round() as u32),
        ],
    ]
}

pub fn set(level: f32) {
    let unmute = level > 0.0;
    for c in set_commands(level) {
        let args: Vec<&str> = c[1..].iter().map(String::as_str).collect();
        if sysutil::run(&c[0], &args, Duration::from_millis(800))
            .map(|o| o.success)
            .unwrap_or(false)
        {
            if unmute {
                let _ = sysutil::run(
                    "wpctl",
                    &["set-mute", "@DEFAULT_AUDIO_SINK@", "0"],
                    Duration::from_millis(500),
                );
            }
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wpctl_output() {
        assert_eq!(
            parse_wpctl("Volume: 0.40\n"),
            Some(Volume {
                level: 0.4,
                muted: false
            })
        );
        assert_eq!(
            parse_wpctl("Volume: 0.65 [MUTED]"),
            Some(Volume {
                level: 0.65,
                muted: true
            })
        );
        assert_eq!(
            parse_wpctl("Volume: 1.50"),
            Some(Volume {
                level: 1.0,
                muted: false
            })
        );
        assert_eq!(parse_wpctl("nothing"), None);
    }

    #[test]
    fn pactl_output() {
        let v = "Volume: front-left: 26214 /  40% / -23.93 dB,   front-right: 26214 /  40% / -23.93 dB\n        balance 0.00\n";
        assert_eq!(
            parse_pactl(v, "Mute: no\n"),
            Some(Volume {
                level: 0.4,
                muted: false
            })
        );
        assert!(parse_pactl(v, "Mute: yes\n").unwrap().muted);
        assert_eq!(parse_pactl("", ""), None);
    }

    #[test]
    fn set_commands_are_clamped() {
        let c = set_commands(2.0);
        assert_eq!(c[0][3], "1.00");
        assert_eq!(c[1][3], "100%");
        assert_eq!(set_commands(0.256)[0][3], "0.26");
    }
}
