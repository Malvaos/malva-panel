//! Is the desktop in dark mode? The settings portal answers first (`org.freedesktop.appearance` / `color-scheme`: 1 dark,
//! 2 light), then GNOME's own key, then `GTK_THEME`. Each answer is read by a pure function so it can be tested.

use std::time::Duration;

use crate::sysutil;

const HELPER_TIMEOUT: Duration = Duration::from_millis(500);

/// `gdbus call` prints `(<<uint32 1>>,)`: the last number is the value, 1 = dark, 2 = light, anything else = no preference.
pub fn parse_portal(output: &str) -> Option<bool> {
    let digits: String = output
        .trim()
        .chars()
        .rev()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    match digits.parse::<u32>().ok()? {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

/// `gsettings get org.gnome.desktop.interface color-scheme` prints `'prefer-dark'`, `'prefer-light'` or `'default'`.
pub fn parse_gsettings(output: &str) -> Option<bool> {
    match output.trim().trim_matches('\'').trim_matches('"') {
        "prefer-dark" => Some(true),
        "prefer-light" => Some(false),
        _ => None,
    }
}

/// `Adwaita:dark` and `Breeze-Dark` are dark; any other name somebody chose is light.
pub fn gtk_theme_is_dark(name: &str) -> Option<bool> {
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_ascii_lowercase().contains("dark"))
}

/// Asks the desktop. `None` when nobody answered or nobody has a preference.
pub fn system_prefers_dark() -> Option<bool> {
    let portal = sysutil::run(
        "gdbus",
        &[
            "call",
            "--session",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
            "--method",
            "org.freedesktop.portal.Settings.Read",
            "org.freedesktop.appearance",
            "color-scheme",
        ],
        HELPER_TIMEOUT,
    );
    if let Some(v) = portal
        .filter(|o| o.success)
        .and_then(|o| parse_portal(&o.stdout))
    {
        return Some(v);
    }
    let gs = sysutil::run(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "color-scheme"],
        HELPER_TIMEOUT,
    );
    if let Some(v) = gs
        .filter(|o| o.success)
        .and_then(|o| parse_gsettings(&o.stdout))
    {
        return Some(v);
    }
    std::env::var("GTK_THEME")
        .ok()
        .and_then(|n| gtk_theme_is_dark(&n))
}

/// What to draw: a forced choice wins, then the desktop, then light.
pub fn resolve(forced: Option<bool>, system: Option<bool>) -> bool {
    forced.or(system).unwrap_or(false)
}

/// The command that makes the desktop prefer dark (or light) for every program that follows it.
pub fn set_command(dark: bool) -> Vec<String> {
    vec![
        "gsettings".into(),
        "set".into(),
        "org.gnome.desktop.interface".into(),
        "color-scheme".into(),
        if dark { "prefer-dark" } else { "default" }.into(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_portal_answer() {
        assert_eq!(parse_portal("(<<uint32 1>>,)\n"), Some(true));
        assert_eq!(parse_portal("(<<uint32 2>>,)"), Some(false));
        assert_eq!(parse_portal("(<<uint32 0>>,)"), None);
        assert_eq!(parse_portal(""), None);
        assert_eq!(parse_portal("error"), None);
    }

    #[test]
    fn reads_gsettings_and_gtk() {
        assert_eq!(parse_gsettings("'prefer-dark'\n"), Some(true));
        assert_eq!(parse_gsettings("'prefer-light'"), Some(false));
        assert_eq!(parse_gsettings("'default'"), None);
        assert_eq!(gtk_theme_is_dark("Adwaita:dark"), Some(true));
        assert_eq!(gtk_theme_is_dark("Breeze"), Some(false));
        assert_eq!(gtk_theme_is_dark(" "), None);
    }

    #[test]
    fn a_forced_choice_wins() {
        assert!(resolve(Some(true), Some(false)));
        assert!(!resolve(Some(false), Some(true)));
        assert!(resolve(None, Some(true)));
        assert!(!resolve(None, None));
    }

    #[test]
    fn the_switch_command() {
        assert_eq!(set_command(true)[4], "prefer-dark");
        assert_eq!(set_command(false)[4], "default");
    }
}
