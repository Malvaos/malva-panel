//! The panel's settings: `~/.config/malva-panel/settings.conf`, plain `key = value` lines.

use std::fs;
use std::io;
use std::path::Path;

use crate::power::Overrides;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// 12-hour clock ("9:41 AM") instead of 24-hour.
    pub twelve_hour: bool,
    /// A program that prints today's weather (see README); empty: no weather tile.
    pub weather_command: String,
    pub do_not_disturb: bool,
    pub reduce_motion: bool,
    pub high_contrast: bool,
    pub reduce_transparency: bool,
    pub text_size: f32,
    pub commands: Overrides,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            twelve_hour: false,
            weather_command: String::new(),
            do_not_disturb: false,
            reduce_motion: false,
            high_contrast: false,
            reduce_transparency: true,
            text_size: 0.5,
            commands: Overrides::default(),
        }
    }
}

fn truth(v: &str) -> Option<bool> {
    match v.trim().to_lowercase().as_str() {
        "true" | "yes" | "on" | "1" => Some(true),
        "false" | "no" | "off" | "0" => Some(false),
        _ => None,
    }
}

impl Settings {
    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "clock" => s.twelve_hour = v == "12h" || v == "12",
                "weather-command" => s.weather_command = v.to_string(),
                "do-not-disturb" => s.do_not_disturb = truth(v).unwrap_or(s.do_not_disturb),
                "reduce-motion" => s.reduce_motion = truth(v).unwrap_or(s.reduce_motion),
                "high-contrast" => s.high_contrast = truth(v).unwrap_or(s.high_contrast),
                "reduce-transparency" => {
                    s.reduce_transparency = truth(v).unwrap_or(s.reduce_transparency)
                }
                "text-size" => {
                    s.text_size = v
                        .parse::<f32>()
                        .map(|n| n.clamp(0.0, 1.0))
                        .unwrap_or(s.text_size)
                }
                "command-about" => s.commands.about = v.to_string(),
                "command-settings" => s.commands.settings = v.to_string(),
                "command-store" => s.commands.store = v.to_string(),
                "command-force-quit" => s.commands.force_quit = v.to_string(),
                "command-lock" => s.commands.lock = v.to_string(),
                "command-log-out" => s.commands.log_out = v.to_string(),
                _ => {}
            }
        }
        s
    }

    pub fn format(&self) -> String {
        let b = |v: bool| if v { "true" } else { "false" };
        let mut o = String::from("# Malva panel settings. Lines are `key = value`; the panel rewrites this file when you change a switch in it.\n");
        o.push_str(&format!(
            "clock = {}\n",
            if self.twelve_hour { "12h" } else { "24h" }
        ));
        o.push_str(&format!("do-not-disturb = {}\nreduce-motion = {}\nhigh-contrast = {}\nreduce-transparency = {}\ntext-size = {:.2}\n", b(self.do_not_disturb), b(self.reduce_motion), b(self.high_contrast), b(self.reduce_transparency), self.text_size));
        o.push_str("# A program that prints: place|temperature|condition|high and low|icon   (see the README)\n");
        o.push_str(&format!("weather-command = {}\n", self.weather_command));
        o.push_str("# Programs behind the Malva menu; empty means the default.\n");
        for (k, v) in [
            ("about", &self.commands.about),
            ("settings", &self.commands.settings),
            ("store", &self.commands.store),
            ("force-quit", &self.commands.force_quit),
            ("lock", &self.commands.lock),
            ("log-out", &self.commands.log_out),
        ] {
            o.push_str(&format!("command-{k} = {v}\n"));
        }
        o
    }

    pub fn load(path: &Path) -> Settings {
        fs::read_to_string(path)
            .map(|t| Settings::parse(&t))
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(d) = path.parent() {
            fs::create_dir_all(d)?;
        }
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, self.format())?;
        fs::rename(tmp, path)
    }
}

impl Settings {
    /// What to tell the desktop (GNOME-style settings, which GTK and Qt programs read) after the accessibility switches change.
    pub fn gsettings_commands(&self) -> Vec<Vec<String>> {
        let g = |schema: &str, key: &str, value: String| {
            vec![
                "gsettings".to_string(),
                "set".to_string(),
                schema.to_string(),
                key.to_string(),
                value,
            ]
        };
        vec![
            g(
                "org.gnome.desktop.interface",
                "enable-animations",
                (!self.reduce_motion).to_string(),
            ),
            g(
                "org.gnome.desktop.a11y.interface",
                "high-contrast",
                self.high_contrast.to_string(),
            ),
            g(
                "org.gnome.desktop.interface",
                "text-scaling-factor",
                format!("{:.2}", 0.75 + 0.5 * self.text_size),
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::field_reassign_with_default)] // the test changes one field at a time on purpose
    fn round_trip() {
        let mut s = Settings::default();
        s.twelve_hour = true;
        s.do_not_disturb = true;
        s.text_size = 0.75;
        s.weather_command = "curl -s wttr.in/?format=%l|%t".into();
        s.commands.lock = "swaylock -f".into();
        let back = Settings::parse(&s.format());
        assert_eq!(back, s);
    }

    #[test]
    #[allow(clippy::field_reassign_with_default)] // the test changes one field at a time on purpose
    fn desktop_commands() {
        let mut s = Settings::default();
        s.reduce_motion = true;
        s.text_size = 1.0;
        let c = s.gsettings_commands();
        assert_eq!(
            c[0],
            [
                "gsettings",
                "set",
                "org.gnome.desktop.interface",
                "enable-animations",
                "false"
            ]
        );
        assert_eq!(c[1][4], "false");
        assert_eq!(c[2][4], "1.25");
        assert_eq!(Settings::default().gsettings_commands()[2][4], "1.00");
    }

    #[test]
    fn defaults_and_junk() {
        let s = Settings::parse(
            "# nothing\nfoo\nclock = 24h\ntext-size = banana\nreduce-motion = maybe\nunknown = 1\n",
        );
        assert_eq!(s, Settings::default());
        assert_eq!(Settings::parse("text-size = 7").text_size, 1.0);
    }

    #[test]
    #[allow(clippy::field_reassign_with_default)] // the test changes one field at a time on purpose
    fn save_and_load() {
        let d = std::env::temp_dir().join(format!("malva-panel-settings-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let p = d.join("sub").join("settings.conf");
        assert_eq!(Settings::load(&p), Settings::default());
        let mut s = Settings::default();
        s.high_contrast = true;
        s.save(&p).unwrap();
        assert!(Settings::load(&p).high_contrast);
        let _ = fs::remove_dir_all(&d);
    }
}
