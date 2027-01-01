//! The Malva menu: which entry is which action, what to ask before doing it, and the commands behind it.

use crate::sysutil;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    About,
    Settings,
    AppStore,
    Recent,
    ForceQuit,
    Sleep,
    Restart,
    ShutDown,
    Lock,
    LogOut,
}

/// The entries of the system menu (ui/components/system-menu.slint) by position; separators count as entries.
pub fn action_of_index(i: i32) -> Option<Action> {
    Some(match i {
        0 => Action::About,
        2 => Action::Settings,
        3 => Action::AppStore,
        5 => Action::Recent,
        6 => Action::ForceQuit,
        8 => Action::Sleep,
        9 => Action::Restart,
        10 => Action::ShutDown,
        12 => Action::Lock,
        13 => Action::LogOut,
        _ => return None,
    })
}

/// Actions that end the session or the computer ask first: (title, what happens, the button).
pub fn confirmation(a: Action) -> Option<(&'static str, &'static str, &'static str)> {
    match a {
        Action::Restart => Some((
            "Restart",
            "Everything that is open will be closed and the computer starts again.",
            "Restart",
        )),
        Action::ShutDown => Some((
            "Shut Down",
            "Everything that is open will be closed. Unsaved changes are lost.",
            "Shut Down",
        )),
        Action::LogOut => Some((
            "Log Out",
            "Everything that is open will be closed and you return to the sign-in screen.",
            "Log Out",
        )),
        _ => None,
    }
}

/// The commands the panel runs for the menu entries; each can be replaced in `settings.conf` (see `Settings`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Overrides {
    pub about: String,
    pub settings: String,
    pub store: String,
    pub force_quit: String,
    pub lock: String,
    pub log_out: String,
}

/// "malva-settings --page 'About'" -> ["malva-settings", "--page", "About"]: words, with '...' and "..." quoting.
pub fn split_words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut any = false;
    for c in line.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '\'') | (None, '"') => {
                quote = Some(c);
                any = true;
            }
            (None, c) if c.is_whitespace() => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            (None, c) => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn c(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

/// The commands for an action, in the order to try them: the first whose program exists is run.
pub fn commands(a: Action, o: &Overrides, user: &str) -> Vec<Vec<String>> {
    let custom = |s: &str| -> Option<Vec<Vec<String>>> {
        let w = split_words(s);
        (!w.is_empty()).then(|| vec![w])
    };
    match a {
        Action::About => custom(&o.about).unwrap_or_else(|| {
            vec![
                c(&["malva-settings", "--page", "about"]),
                c(&["malva-settings"]),
            ]
        }),
        Action::Settings => custom(&o.settings).unwrap_or_else(|| vec![c(&["malva-settings"])]),
        Action::AppStore => custom(&o.store).unwrap_or_else(|| vec![c(&["malva-store"])]),
        Action::ForceQuit => {
            custom(&o.force_quit).unwrap_or_else(|| vec![c(&["malva-taskmanager"])])
        }
        Action::Sleep => vec![c(&["systemctl", "suspend"])],
        Action::Restart => vec![c(&["systemctl", "reboot"])],
        Action::ShutDown => vec![c(&["systemctl", "poweroff"])],
        Action::Lock => custom(&o.lock).unwrap_or_else(|| {
            vec![
                c(&["loginctl", "lock-session"]),
                c(&["hyprlock"]),
                c(&["swaylock"]),
            ]
        }),
        Action::LogOut => custom(&o.log_out).unwrap_or_else(|| {
            vec![
                c(&["hyprctl", "dispatch", "exit"]),
                c(&["loginctl", "terminate-user", user]),
            ]
        }),
        Action::Recent => Vec::new(),
    }
}

/// Runs the first command whose program is installed; false when none is.
pub fn run(a: Action, o: &Overrides) -> bool {
    let user = std::env::var("USER").unwrap_or_default();
    for cmd in commands(a, o, &user) {
        if sysutil::which(&cmd[0]) {
            let args: Vec<&str> = cmd[1..].iter().map(String::as_str).collect();
            return sysutil::spawn_detached(&cmd[0], &args);
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_positions() {
        assert_eq!(action_of_index(0), Some(Action::About));
        assert_eq!(action_of_index(1), None);
        assert_eq!(action_of_index(5), Some(Action::Recent));
        assert_eq!(action_of_index(10), Some(Action::ShutDown));
        assert_eq!(action_of_index(13), Some(Action::LogOut));
        assert_eq!(action_of_index(14), None);
        assert_eq!(action_of_index(-1), None);
    }

    #[test]
    fn only_the_serious_ones_ask() {
        assert!(confirmation(Action::ShutDown).is_some());
        assert!(confirmation(Action::Restart).is_some());
        assert!(confirmation(Action::LogOut).is_some());
        assert!(confirmation(Action::Sleep).is_none());
        assert!(confirmation(Action::Lock).is_none());
    }

    #[test]
    fn words_and_overrides() {
        assert_eq!(
            split_words("foo  bar 'baz qux' \"a b\""),
            ["foo", "bar", "baz qux", "a b"]
        );
        assert_eq!(split_words("''"), [""]);
        assert!(split_words("   ").is_empty());
        let o = Overrides {
            lock: "swaylock -f".into(),
            ..Default::default()
        };
        assert_eq!(commands(Action::Lock, &o, "me"), [["swaylock", "-f"]]);
        assert_eq!(
            commands(Action::Lock, &Overrides::default(), "me")[0],
            ["loginctl", "lock-session"]
        );
        assert_eq!(
            commands(Action::LogOut, &Overrides::default(), "me")[1],
            ["loginctl", "terminate-user", "me"]
        );
        assert_eq!(
            commands(Action::ShutDown, &o, "me"),
            [["systemctl", "poweroff"]]
        );
        assert!(commands(Action::Recent, &o, "me").is_empty());
    }
}
