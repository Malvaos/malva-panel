//! The running applications: the open windows (from `hyprctl`, or `wmctrl` on X11), grouped by application, and focusing one.

use std::time::Duration;

use crate::sysutil;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Win {
    pub class: String,
    pub title: String,
    pub workspace: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub windows: Vec<Win>,
    /// The class of the window that has the keyboard focus.
    pub active: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub class: String,
    pub name: String,
    pub windows: usize,
}

/// Classes that are part of the desktop itself and not an application.
pub const HIDDEN_CLASSES: [&str; 4] = ["malva-panel", "malva-dock", "malva-launcher", "malva-osk"];

/// `hyprctl clients`: blocks that start with `Window <address> -> <title>:` and continue with indented `key: value` lines.
pub fn parse_hypr_clients(out: &str) -> Vec<Win> {
    let mut wins = Vec::new();
    let mut cur: Option<(bool, bool, Win)> = None; // mapped, hidden
    let flush = |cur: &mut Option<(bool, bool, Win)>, wins: &mut Vec<Win>| {
        if let Some((mapped, hidden, w)) = cur.take() {
            if mapped && !hidden && !w.class.is_empty() {
                wins.push(w);
            }
        }
    };
    for line in out.lines() {
        if line.starts_with("Window ") {
            flush(&mut cur, &mut wins);
            cur = Some((
                true,
                false,
                Win {
                    class: String::new(),
                    title: String::new(),
                    workspace: 0,
                },
            ));
            continue;
        }
        let Some((mapped, hidden, w)) = cur.as_mut() else {
            continue;
        };
        let Some((k, v)) = line.trim().split_once(':') else {
            continue;
        };
        let v = v.trim();
        match k {
            "mapped" => *mapped = v == "1",
            "hidden" => *hidden = v == "1",
            "class" => w.class = v.to_string(),
            "title" => w.title = v.to_string(),
            "workspace" => {
                w.workspace = v
                    .split_whitespace()
                    .next()
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(0)
            }
            _ => {}
        }
    }
    flush(&mut cur, &mut wins);
    wins
}

/// `hyprctl activewindow`: the same block for one window, or `Invalid` when nothing has focus.
pub fn parse_hypr_active(out: &str) -> Option<String> {
    parse_hypr_clients(out).into_iter().next().map(|w| w.class)
}

/// `wmctrl -lx`: `0x04200003  0 navigator.Firefox  host  Page title`. Desktop -1 windows (panels) are skipped.
pub fn parse_wmctrl(out: &str) -> Vec<(String, Win)> {
    let mut v = Vec::new();
    for l in out.lines() {
        let mut it = l.split_whitespace();
        let (Some(id), Some(desk), Some(class)) = (it.next(), it.next(), it.next()) else {
            continue;
        };
        if desk == "-1" {
            continue;
        }
        let _host = it.next();
        let title = it.collect::<Vec<_>>().join(" ");
        let class = class.rsplit_once('.').map(|(_, c)| c).unwrap_or(class);
        v.push((
            id.to_lowercase(),
            Win {
                class: class.to_string(),
                title,
                workspace: desk.parse().unwrap_or(0),
            },
        ));
    }
    v
}

/// `xprop -root _NET_ACTIVE_WINDOW`: `_NET_ACTIVE_WINDOW(WINDOW): window id # 0x4200003`.
pub fn parse_active_id(out: &str) -> Option<String> {
    let id = out.split('#').nth(1)?.trim();
    let n = u64::from_str_radix(id.trim_start_matches("0x"), 16).ok()?;
    (n != 0).then(|| format!("0x{:08x}", n))
}

pub fn snapshot() -> Snapshot {
    let t = Duration::from_millis(800);
    if let Some(o) = sysutil::run("hyprctl", &["clients"], t)
        .filter(|o| o.success && o.stdout.contains("Window "))
    {
        let active = sysutil::run("hyprctl", &["activewindow"], t)
            .and_then(|a| parse_hypr_active(&a.stdout));
        return Snapshot {
            windows: parse_hypr_clients(&o.stdout),
            active,
        };
    }
    if let Some(o) = sysutil::run("wmctrl", &["-lx"], t).filter(|o| o.success) {
        let list = parse_wmctrl(&o.stdout);
        let active_id = sysutil::run("xprop", &["-root", "_NET_ACTIVE_WINDOW"], t)
            .and_then(|x| parse_active_id(&x.stdout));
        let active = active_id.and_then(|id| {
            list.iter()
                .find(|(i, _)| *i == id)
                .map(|(_, w)| w.class.clone())
        });
        return Snapshot {
            windows: list.into_iter().map(|(_, w)| w).collect(),
            active,
        };
    }
    Snapshot::default()
}

/// "org.gnome.Nautilus" -> "Nautilus", "malva-files" -> "Files", "firefox" -> "Firefox".
pub fn display_name(class: &str) -> String {
    let c = class.rsplit('.').next().unwrap_or(class);
    let c = c
        .strip_prefix("malva-")
        .or_else(|| c.strip_prefix("Malva-"))
        .unwrap_or(c);
    let words: Vec<String> = c
        .split(['-', '_', ' '])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut ch = w.chars();
            match ch.next() {
                Some(f) => f.to_uppercase().collect::<String>() + ch.as_str(),
                None => String::new(),
            }
        })
        .collect();
    if words.is_empty() {
        class.to_string()
    } else {
        words.join(" ")
    }
}

/// The applications, one per class, left out when they are part of the desktop. Applications that were listed before keep
/// their place (`order`, the classes as last shown); new ones go to the end.
pub fn apps(snap: &Snapshot, order: &[String]) -> Vec<App> {
    let mut found: Vec<App> = Vec::new();
    for w in &snap.windows {
        if HIDDEN_CLASSES
            .iter()
            .any(|h| h.eq_ignore_ascii_case(&w.class))
        {
            continue;
        }
        match found.iter_mut().find(|a| a.class == w.class) {
            Some(a) => a.windows += 1,
            None => found.push(App {
                class: w.class.clone(),
                name: display_name(&w.class),
                windows: 1,
            }),
        }
    }
    let mut out: Vec<App> = Vec::new();
    for c in order {
        if let Some(i) = found.iter().position(|a| &a.class == c) {
            out.push(found.remove(i));
        }
    }
    out.extend(found);
    out
}

/// Escapes a window class for hyprctl's regular-expression selector.
pub fn escape_regex(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        if "\\.^$*+?()[]{}|,".contains(c) {
            o.push('\\');
        }
        o.push(c);
    }
    o
}

pub fn focus_commands(class: &str) -> Vec<Vec<String>> {
    vec![
        vec![
            "hyprctl".into(),
            "dispatch".into(),
            "focuswindow".into(),
            format!("class:^({})$", escape_regex(class)),
        ],
        vec!["wmctrl".into(), "-x".into(), "-a".into(), class.to_string()],
    ]
}

pub fn focus(class: &str) {
    for c in focus_commands(class) {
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

    const HYPR: &str = "Window 55d0c0d3e0 -> Terminal:\n\tmapped: 1\n\thidden: 0\n\tat: 10,10\n\tworkspace: 1 (1)\n\tclass: foot\n\ttitle: Terminal\n\tpid: 12\n\n\
Window 55d0c0d4f0 -> Files:\n\tmapped: 1\n\thidden: 0\n\tworkspace: 2 (2)\n\tclass: malva-files\n\ttitle: Files\n\n\
Window 1 -> Terminal two:\n\tmapped: 1\n\thidden: 0\n\tworkspace: 1 (1)\n\tclass: foot\n\ttitle: build: cargo\n\n\
Window 2 -> hidden one:\n\tmapped: 1\n\thidden: 1\n\tclass: ghost\n\ttitle: x\n\n\
Window 3 -> bar:\n\tmapped: 1\n\thidden: 0\n\tclass: malva-panel\n\ttitle: Malva Panel\n";

    #[test]
    fn hypr_clients() {
        let w = parse_hypr_clients(HYPR);
        assert_eq!(w.len(), 4);
        assert_eq!((w[0].class.as_str(), w[0].workspace), ("foot", 1));
        assert_eq!(w[2].title, "build: cargo");
        assert_eq!(
            parse_hypr_active("Window 1 -> x:\n\tmapped: 1\n\tclass: foot\n"),
            Some("foot".to_string())
        );
        assert_eq!(parse_hypr_active("Invalid\n"), None);
    }

    #[test]
    fn apps_group_by_class_and_hide_the_desktop() {
        let snap = Snapshot {
            windows: parse_hypr_clients(HYPR),
            active: Some("foot".into()),
        };
        let a = apps(&snap, &[]);
        assert_eq!(
            a.iter()
                .map(|x| (x.name.as_str(), x.windows))
                .collect::<Vec<_>>(),
            [("Foot", 2), ("Files", 1)]
        );
        // the order the person has seen is kept when windows come and go
        let kept = apps(
            &snap,
            &[
                "malva-files".to_string(),
                "gone".to_string(),
                "foot".to_string(),
            ],
        );
        assert_eq!(kept[0].class, "malva-files");
        assert_eq!(kept[1].class, "foot");
    }

    #[test]
    fn wmctrl_and_active_id() {
        let out = "0x04200003  0 navigator.Firefox  host  Page - Mozilla\n0x00400003 -1 xfce4-panel.Xfce4-panel host Panel\n";
        let l = parse_wmctrl(out);
        assert_eq!(l.len(), 1);
        assert_eq!(
            (
                l[0].0.as_str(),
                l[0].1.class.as_str(),
                l[0].1.title.as_str()
            ),
            ("0x04200003", "Firefox", "Page - Mozilla")
        );
        assert_eq!(
            parse_active_id("_NET_ACTIVE_WINDOW(WINDOW): window id # 0x4200003\n"),
            Some("0x04200003".to_string())
        );
        assert_eq!(
            parse_active_id("_NET_ACTIVE_WINDOW(WINDOW): window id # 0x0\n"),
            None
        );
    }

    #[test]
    fn names() {
        assert_eq!(display_name("org.gnome.Nautilus"), "Nautilus");
        assert_eq!(display_name("malva-text-editor"), "Text Editor");
        assert_eq!(display_name("firefox"), "Firefox");
        assert_eq!(display_name(""), "");
    }

    #[test]
    fn focus_selector_is_escaped() {
        let c = focus_commands("a.b(c)");
        assert_eq!(c[0][3], "class:^(a\\.b\\(c\\))$");
        assert_eq!(c[1][3], "a.b(c)");
    }
}
