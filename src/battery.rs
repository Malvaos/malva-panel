//! The battery, from `/sys/class/power_supply/BAT*`. A computer without one (a desktop) gives `None`.

use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Charging,
    Discharging,
    Full,
    /// Plugged in but not charging.
    Idle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub status: Status,
    /// Until empty (discharging) or full (charging).
    pub minutes: Option<u32>,
}

/// What the kernel reports, summed over all batteries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Raw {
    pub capacity: Option<u32>,
    pub status: String,
    pub now: u64,
    pub full: u64,
    pub rate: u64,
}

pub fn compute(raw: &Raw) -> Option<Battery> {
    let percent = match raw.capacity {
        Some(c) => c.min(100) as u8,
        None if raw.full > 0 => ((raw.now * 100 + raw.full / 2) / raw.full).min(100) as u8,
        None => return None,
    };
    let status = match raw.status.trim().to_lowercase().as_str() {
        "charging" => Status::Charging,
        "discharging" => Status::Discharging,
        "full" => Status::Full,
        _ if percent >= 100 => Status::Full,
        _ => Status::Idle,
    };
    let minutes = if raw.rate == 0 || raw.full == 0 {
        None
    } else {
        let m = match status {
            Status::Discharging => raw.now * 60 / raw.rate,
            Status::Charging => raw.full.saturating_sub(raw.now) * 60 / raw.rate,
            _ => {
                return Some(Battery {
                    percent,
                    status,
                    minutes: None,
                })
            }
        };
        (m < 100 * 60).then_some(m as u32)
    };
    Some(Battery {
        percent,
        status,
        minutes,
    })
}

fn number(dir: &Path, file: &str) -> Option<u64> {
    fs::read_to_string(dir.join(file)).ok()?.trim().parse().ok()
}

/// Reads every `BAT*` below `root` (normally `/sys/class/power_supply`).
pub fn read_from(root: &Path) -> Option<Battery> {
    let mut raw = Raw::default();
    let mut found = 0;
    let mut caps = Vec::new();
    let mut names: Vec<_> = fs::read_dir(root)
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with("BAT"))
        .collect();
    names.sort_by_key(|e| e.file_name());
    for e in names {
        let d = e.path();
        found += 1;
        if let Some(c) = number(&d, "capacity") {
            caps.push(c as u32);
        }
        let status = fs::read_to_string(d.join("status")).unwrap_or_default();
        // the worst status wins when there are two batteries
        if raw.status.is_empty()
            || status.trim().eq_ignore_ascii_case("discharging")
            || status.trim().eq_ignore_ascii_case("charging")
        {
            raw.status = status.trim().to_string();
        }
        let (now, full, rate) = if d.join("energy_full").exists() {
            (
                number(&d, "energy_now"),
                number(&d, "energy_full"),
                number(&d, "power_now"),
            )
        } else {
            (
                number(&d, "charge_now"),
                number(&d, "charge_full"),
                number(&d, "current_now"),
            )
        };
        raw.now += now.unwrap_or(0);
        raw.full += full.unwrap_or(0);
        raw.rate += rate.unwrap_or(0);
    }
    if found == 0 {
        return None;
    }
    if !caps.is_empty() {
        raw.capacity = Some(caps.iter().sum::<u32>() / caps.len() as u32);
    }
    compute(&raw)
}

pub fn read() -> Option<Battery> {
    read_from(Path::new("/sys/class/power_supply"))
}

/// "5 h 40 min", "40 min", "2 h".
pub fn duration(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// The bar's text: "86%".
pub fn bar_text(b: &Battery) -> String {
    format!("{}%", b.percent)
}

/// The line in the control centre: "86%  -  5 h 40 min left".
pub fn detail(b: &Battery) -> String {
    match (b.status, b.minutes) {
        (Status::Full, _) => "Fully charged".into(),
        (Status::Idle, _) => format!("{}%  -  Plugged in", b.percent),
        (Status::Charging, Some(m)) => format!("{}%  -  {} to full", b.percent, duration(m)),
        (Status::Charging, None) => format!("{}%  -  Charging", b.percent),
        (Status::Discharging, Some(m)) => format!("{}%  -  {} left", b.percent, duration(m)),
        (Status::Discharging, None) => format!("{}%", b.percent),
    }
}

/// Which kit glyph the bar shows: a plug while charging, a half battery when low.
pub fn glyph(b: &Battery) -> &'static str {
    match b.status {
        Status::Charging => "plug",
        _ if b.percent <= 30 => "battery-half",
        _ => "battery",
    }
}

pub fn is_low(b: &Battery) -> bool {
    b.status == Status::Discharging && b.percent <= 15
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(status: &str, now: u64, full: u64, rate: u64) -> Raw {
        Raw {
            capacity: None,
            status: status.into(),
            now,
            full,
            rate,
        }
    }

    #[test]
    fn time_left_and_to_full() {
        let b = compute(&raw("Discharging", 40_000_000, 50_000_000, 7_000_000)).unwrap();
        assert_eq!(
            (b.percent, b.status, b.minutes),
            (80, Status::Discharging, Some(342))
        );
        assert_eq!(detail(&b), "80%  -  5 h 42 min left");
        let c = compute(&raw("Charging", 40_000_000, 50_000_000, 10_000_000)).unwrap();
        assert_eq!(c.minutes, Some(60));
        assert_eq!(detail(&c), "80%  -  1 h to full");
        assert_eq!(glyph(&c), "plug");
    }

    #[test]
    fn full_idle_and_unknown_rate() {
        let f = compute(&Raw {
            capacity: Some(100),
            status: "Full".into(),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(detail(&f), "Fully charged");
        let i = compute(&Raw {
            capacity: Some(80),
            status: "Not charging".into(),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(detail(&i), "80%  -  Plugged in");
        let d = compute(&Raw {
            capacity: Some(50),
            status: "Discharging".into(),
            ..Default::default()
        })
        .unwrap();
        assert_eq!((d.minutes, detail(&d)), (None, "50%".to_string()));
        assert_eq!(compute(&Raw::default()), None);
    }

    #[test]
    fn glyph_and_low() {
        let low = Battery {
            percent: 12,
            status: Status::Discharging,
            minutes: Some(20),
        };
        assert!(is_low(&low));
        assert_eq!(glyph(&low), "battery-half");
        let ok = Battery {
            percent: 86,
            status: Status::Discharging,
            minutes: None,
        };
        assert!(!is_low(&ok));
        assert_eq!((glyph(&ok), bar_text(&ok).as_str()), ("battery", "86%"));
        assert_eq!(duration(40), "40 min");
        assert_eq!(duration(120), "2 h");
    }

    #[test]
    fn reads_a_fake_sysfs() {
        let d = std::env::temp_dir().join(format!("malva-bat-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let b0 = d.join("BAT0");
        fs::create_dir_all(&b0).unwrap();
        fs::create_dir_all(d.join("AC")).unwrap();
        for (f, v) in [
            ("capacity", "86"),
            ("status", "Discharging"),
            ("energy_now", "43000000"),
            ("energy_full", "50000000"),
            ("power_now", "8000000"),
        ] {
            fs::write(b0.join(f), format!("{v}\n")).unwrap();
        }
        let b = read_from(&d).unwrap();
        assert_eq!(
            (b.percent, b.status, b.minutes),
            (86, Status::Discharging, Some(322))
        );
        let none = std::env::temp_dir().join(format!("malva-nobat-{}", std::process::id()));
        fs::create_dir_all(none.join("AC")).unwrap();
        assert_eq!(read_from(&none), None);
        assert_eq!(read_from(&none.join("missing")), None);
        let _ = fs::remove_dir_all(&d);
        let _ = fs::remove_dir_all(&none);
    }
}
