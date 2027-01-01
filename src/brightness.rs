//! The screen's backlight, through `brightnessctl` or, to read it, sysfs. A desktop monitor has none: `None`.

use std::fs;
use std::path::Path;
use std::time::Duration;

use crate::sysutil;

/// `intel_backlight,backlight,12000,50%,24000` (brightnessctl -m): the fourth field.
pub fn parse_brightnessctl(out: &str) -> Option<f32> {
    let line = out.lines().find(|l| l.contains(",backlight,"))?;
    let pct = line.split(',').nth(3)?.trim().strip_suffix('%')?;
    Some((pct.parse::<f32>().ok()? / 100.0).clamp(0.0, 1.0))
}

/// The first backlight below `root` (normally `/sys/class/backlight`).
pub fn read_sysfs(root: &Path) -> Option<f32> {
    let mut dirs: Vec<_> = fs::read_dir(root)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .collect();
    dirs.sort();
    for d in dirs {
        let cur: f32 = fs::read_to_string(d.join("brightness"))
            .ok()?
            .trim()
            .parse()
            .ok()?;
        let max: f32 = fs::read_to_string(d.join("max_brightness"))
            .ok()?
            .trim()
            .parse()
            .ok()?;
        if max > 0.0 {
            return Some((cur / max).clamp(0.0, 1.0));
        }
    }
    None
}

pub fn read() -> Option<f32> {
    if let Some(o) = sysutil::run("brightnessctl", &["-m"], Duration::from_millis(800)) {
        if let Some(v) = parse_brightnessctl(&o.stdout) {
            return Some(v);
        }
    }
    read_sysfs(Path::new("/sys/class/backlight"))
}

/// The percentage to ask for: never 0, which would leave a black screen.
pub fn percent_for(level: f32) -> u32 {
    ((level.clamp(0.0, 1.0) * 100.0).round() as u32).max(1)
}

pub fn set(level: f32) -> bool {
    let arg = format!("{}%", percent_for(level));
    sysutil::run("brightnessctl", &["set", &arg], Duration::from_millis(800))
        .map(|o| o.success)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightnessctl_machine_output() {
        assert_eq!(
            parse_brightnessctl("intel_backlight,backlight,12000,50%,24000\n"),
            Some(0.5)
        );
        assert_eq!(
            parse_brightnessctl("tpacpi::kbd_backlight,leds,1,50%,2\n"),
            None
        );
        assert_eq!(parse_brightnessctl(""), None);
    }

    #[test]
    fn sysfs_and_floor() {
        let d = std::env::temp_dir().join(format!("malva-bl-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let bl = d.join("intel_backlight");
        fs::create_dir_all(&bl).unwrap();
        fs::write(bl.join("brightness"), "6000\n").unwrap();
        fs::write(bl.join("max_brightness"), "24000\n").unwrap();
        assert_eq!(read_sysfs(&d), Some(0.25));
        assert_eq!(read_sysfs(&d.join("none")), None);
        assert_eq!(percent_for(0.0), 1);
        assert_eq!(percent_for(0.456), 46);
        assert_eq!(percent_for(7.0), 100);
        let _ = fs::remove_dir_all(&d);
    }
}
