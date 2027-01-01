//! Keyboard layouts ("input languages"): which are configured, their names, and switching between them.

use std::time::Duration;

use crate::sysutil;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    /// The xkb layout code: `us`, `de`, `fr` ...
    pub code: String,
    /// Shown in the bar: `EN`, `DE` ...
    pub short: String,
    /// Shown in the menu: `English`, `Deutsch` ...
    pub name: String,
}

pub fn layout(code: &str) -> Layout {
    let c = code.trim().to_lowercase();
    let (short, name) = match c.as_str() {
        "us" | "gb" | "au" | "ca" | "ie" => ("EN", "English"),
        "de" | "at" => ("DE", "Deutsch"),
        "fr" | "be" => ("FR", "Français"),
        "es" | "latam" => ("ES", "Español"),
        "it" => ("IT", "Italiano"),
        "pt" | "br" => ("PT", "Português"),
        "nl" => ("NL", "Nederlands"),
        "se" => ("SV", "Svenska"),
        "no" => ("NO", "Norsk"),
        "dk" => ("DA", "Dansk"),
        "fi" => ("FI", "Suomi"),
        "pl" => ("PL", "Polski"),
        "cz" => ("CS", "Čeština"),
        "ru" => ("RU", "Русский"),
        "ua" => ("UK", "Українська"),
        "gr" => ("EL", "Ελληνικά"),
        "tr" => ("TR", "Türkçe"),
        "ara" => ("AR", "Arabic"),
        "il" => ("HE", "Hebrew"),
        "jp" => ("JA", "Japanese"),
        "kr" => ("KO", "Korean"),
        "cn" => ("ZH", "Chinese"),
        "in" => ("HI", "Hindi"),
        _ => {
            return Layout {
                code: c.clone(),
                short: c.chars().take(2).collect::<String>().to_uppercase(),
                name: c.to_uppercase(),
            }
        }
    };
    Layout {
        code: c,
        short: short.into(),
        name: name.into(),
    }
}

/// `hyprctl getoption input:kb_layout` prints `str: us,de` among other lines.
pub fn parse_hypr(out: &str) -> Vec<String> {
    out.lines()
        .find_map(|l| l.trim().strip_prefix("str:"))
        .map(split_codes)
        .unwrap_or_default()
}

/// `setxkbmap -query` prints `layout:     us,de`.
pub fn parse_setxkbmap(out: &str) -> Vec<String> {
    out.lines()
        .find_map(|l| l.trim().strip_prefix("layout:"))
        .map(split_codes)
        .unwrap_or_default()
}

fn split_codes(s: &str) -> Vec<String> {
    s.split(',')
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty())
        .collect()
}

pub fn read() -> Vec<Layout> {
    let t = Duration::from_millis(800);
    let mut codes = sysutil::run("hyprctl", &["getoption", "input:kb_layout"], t)
        .map(|o| parse_hypr(&o.stdout))
        .unwrap_or_default();
    if codes.is_empty() {
        codes = sysutil::run("setxkbmap", &["-query"], t)
            .map(|o| parse_setxkbmap(&o.stdout))
            .unwrap_or_default();
    }
    if codes.is_empty() {
        codes.push("us".into());
    }
    codes.iter().map(|c| layout(c)).collect()
}

/// The commands that make layout number `index` (code `code`) the active one, in the order to try them.
pub fn switch_commands(index: usize, code: &str) -> Vec<Vec<String>> {
    vec![
        vec![
            "hyprctl".into(),
            "switchxkblayout".into(),
            "all".into(),
            index.to_string(),
        ],
        vec!["setxkbmap".into(), "-layout".into(), code.into()],
    ]
}

pub fn switch(index: usize, code: &str) {
    for c in switch_commands(index, code) {
        let args: Vec<&str> = c[1..].iter().map(String::as_str).collect();
        if sysutil::run(&c[0], &args, Duration::from_millis(800))
            .map(|o| o.success)
            .unwrap_or(false)
        {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_codes() {
        assert_eq!(layout("us").short, "EN");
        assert_eq!(layout("DE").name, "Deutsch");
        assert_eq!(layout("ara").name, "Arabic");
        let odd = layout("xx");
        assert_eq!((odd.short.as_str(), odd.name.as_str()), ("XX", "XX"));
    }

    #[test]
    fn reads_both_tools() {
        assert_eq!(
            parse_hypr("option input:kb_layout\n\tstr: us,de,fr\n\tset: true\n"),
            ["us", "de", "fr"]
        );
        assert_eq!(parse_hypr("str: \n"), Vec::<String>::new());
        assert_eq!(parse_setxkbmap("rules:      evdev\nmodel:      pc105\nlayout:     us,de\nvariant:    ,nodeadkeys\n"), ["us", "de"]);
    }

    #[test]
    fn switching() {
        let c = switch_commands(1, "de");
        assert_eq!(c[0], ["hyprctl", "switchxkblayout", "all", "1"]);
        assert_eq!(c[1], ["setxkbmap", "-layout", "de"]);
    }
}
