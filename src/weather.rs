//! The weather tile. The panel has no weather source of its own: it runs the program named in `weather-command` and shows
//! what it prints, one line: `place|temperature|condition|high and low|icon` (the icon is optional and defaults to `weather`).

use std::time::Duration;

use crate::sysutil;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Weather {
    pub place: String,
    pub temperature: String,
    pub condition: String,
    pub range: String,
    pub icon: String,
}

pub fn parse(out: &str) -> Option<Weather> {
    let line = out.lines().map(str::trim).find(|l| l.contains('|'))?;
    let p: Vec<&str> = line.split('|').map(str::trim).collect();
    if p.len() < 3 || p[1].is_empty() {
        return None;
    }
    let icon = p
        .get(4)
        .filter(|i| !i.is_empty())
        .map(|i| i.to_string())
        .unwrap_or_else(|| "weather".to_string());
    Some(Weather {
        place: p[0].to_string(),
        temperature: p[1].to_string(),
        condition: p[2].to_string(),
        range: p.get(3).unwrap_or(&"").to_string(),
        icon,
    })
}

pub fn read(command: &str) -> Option<Weather> {
    if command.trim().is_empty() {
        return None;
    }
    parse(&sysutil::run("sh", &["-c", command], Duration::from_secs(12))?.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_line() {
        let w = parse("Home|21°|Mostly clear|H:24°  L:14°|weather-partly\n").unwrap();
        assert_eq!(
            (
                w.place.as_str(),
                w.temperature.as_str(),
                w.condition.as_str(),
                w.range.as_str(),
                w.icon.as_str()
            ),
            (
                "Home",
                "21°",
                "Mostly clear",
                "H:24°  L:14°",
                "weather-partly"
            )
        );
        let short = parse("Oslo|-3°|Snow\n").unwrap();
        assert_eq!((short.range.as_str(), short.icon.as_str()), ("", "weather"));
    }

    #[test]
    fn nonsense_is_ignored() {
        assert_eq!(parse(""), None);
        assert_eq!(parse("no separators here"), None);
        assert_eq!(parse("a||c"), None);
        assert_eq!(read("   "), None);
        assert!(read("echo 'X|1°|Sun'").is_some());
        assert_eq!(read("exit 3"), None);
    }
}
