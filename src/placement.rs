//! Where the bar and its popovers go. Slint cannot ask a Wayland compositor for a layer-shell surface, so the panel puts its
//! two windows in place from outside: `hyprctl` on Hyprland, `wmctrl` and `xprop` on X11. Everything here is arithmetic and
//! command lines; `main.rs` runs them.

use std::time::Duration;

use crate::sysutil;

/// The height of the bar window: 6 px above the capsule, the capsule's 30 px, 8 px below.
pub const BAR_HEIGHT: i32 = 44;
/// The bar's window title, and the popover window's (also what the compositor rules in packaging/hyprland.conf match).
pub const BAR_TITLE: &str = "Malva Panel";
pub const POPOVER_TITLE: &str = "Malva Panel Popover";
/// The gap between the screen's edge and a popover; the top of a popover is at this height.
pub const EDGE: i32 = 8;
pub const POPOVER_TOP: i32 = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Left,
    Right,
}

/// Which side a popover hangs from: the Malva menu at the left, the status items at the right.
pub fn anchor_of(open: &str) -> Anchor {
    match open {
        "system" | "recent" | "confirm" => Anchor::Left,
        _ => Anchor::Right,
    }
}

/// The top-left corner of the popover window, whose size `win_w` x `win_h` includes `pad` of shadow room all round.
pub fn popover_origin(anchor: Anchor, screen_w: i32, win_w: i32, pad: i32) -> (i32, i32) {
    let x = match anchor {
        Anchor::Left => EDGE - pad,
        Anchor::Right => screen_w - EDGE - win_w + pad,
    };
    (x, POPOVER_TOP - pad)
}

/// `(width, height)` in logical pixels of the focused monitor: `hyprctl monitors` lists `2560x1440@165.00 at 0x0`, `scale: 1.50`.
pub fn parse_hypr_monitors(out: &str) -> Option<(i32, i32)> {
    let mut best: Option<(i32, i32, bool)> = None;
    let mut cur: Option<(i32, i32, f32, bool)> = None;
    let push = |cur: &mut Option<(i32, i32, f32, bool)>, best: &mut Option<(i32, i32, bool)>| {
        if let Some((w, h, s, focused)) = cur.take() {
            let (lw, lh) = (
                ((w as f32) / s).round() as i32,
                ((h as f32) / s).round() as i32,
            );
            if best.map(|b| !b.2 && focused).unwrap_or(true) {
                *best = Some((lw, lh, focused));
            }
        }
    };
    for l in out.lines() {
        if l.starts_with("Monitor ") {
            push(&mut cur, &mut best);
            cur = Some((0, 0, 1.0, false));
            continue;
        }
        let Some(c) = cur.as_mut() else { continue };
        let t = l.trim();
        if let Some((res, _)) = t.split_once('@') {
            if let Some((w, h)) = res.split_once('x') {
                if let (Ok(w), Ok(h)) = (w.parse(), h.parse()) {
                    c.0 = w;
                    c.1 = h;
                }
            }
        } else if let Some(s) = t.strip_prefix("scale:") {
            c.2 = s.trim().parse().unwrap_or(1.0f32).max(0.1);
        } else if let Some(f) = t.strip_prefix("focused:") {
            c.3 = f.trim() == "yes";
        }
    }
    push(&mut cur, &mut best);
    best.filter(|b| b.0 > 0).map(|b| (b.0, b.1))
}

/// `xrandr`'s `Screen 0: minimum 320 x 200, current 2560 x 1440, maximum 16384 x 16384`.
pub fn parse_xrandr(out: &str) -> Option<(i32, i32)> {
    let l = out.lines().find(|l| l.contains("current "))?;
    let rest = l.split("current ").nth(1)?;
    let mut it = rest
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty());
    let w = it.next()?.parse().ok()?;
    it.next()?; // "x"
    let h = it.next()?.parse().ok()?;
    Some((w, h))
}

pub fn screen_size() -> Option<(i32, i32)> {
    let t = Duration::from_millis(800);
    sysutil::run("hyprctl", &["monitors"], t)
        .and_then(|o| parse_hypr_monitors(&o.stdout))
        .or_else(|| sysutil::run("xrandr", &["--current"], t).and_then(|o| parse_xrandr(&o.stdout)))
}

fn exact(title: &str) -> String {
    format!("title:^({})$", title)
}

/// Hyprland: put the window at (x, y) and make it w x h.
pub fn hypr_place(title: &str, x: i32, y: i32, w: i32, h: i32) -> Vec<Vec<String>> {
    let c = |a: Vec<String>| a;
    vec![
        c(vec![
            "hyprctl".into(),
            "dispatch".into(),
            "resizewindowpixel".into(),
            format!("exact {w} {h},{}", exact(title)),
        ]),
        c(vec![
            "hyprctl".into(),
            "dispatch".into(),
            "movewindowpixel".into(),
            format!("exact {x} {y},{}", exact(title)),
        ]),
    ]
}

/// X11: move and size by name (`-e gravity,x,y,w,h`).
pub fn x11_place(title: &str, x: i32, y: i32, w: i32, h: i32) -> Vec<String> {
    vec![
        "wmctrl".into(),
        "-r".into(),
        title.into(),
        "-e".into(),
        format!("0,{x},{y},{w},{h}"),
    ]
}

/// X11: mark the bar as a dock that reserves its height at the top of the screen.
pub fn x11_dock(title: &str, screen_w: i32) -> Vec<Vec<String>> {
    let s = |a: &[&str]| a.iter().map(|x| x.to_string()).collect::<Vec<String>>();
    vec![
        s(&[
            "xprop",
            "-name",
            title,
            "-f",
            "_NET_WM_WINDOW_TYPE",
            "32a",
            "-set",
            "_NET_WM_WINDOW_TYPE",
            "_NET_WM_WINDOW_TYPE_DOCK",
        ]),
        vec![
            "xprop".into(),
            "-name".into(),
            title.into(),
            "-f".into(),
            "_NET_WM_STRUT_PARTIAL".into(),
            "32c".into(),
            "-set".into(),
            "_NET_WM_STRUT_PARTIAL".into(),
            format!(
                "0,0,{},0,0,0,0,0,0,{},0,0",
                BAR_HEIGHT,
                (screen_w - 1).max(0)
            ),
        ],
        s(&["wmctrl", "-r", title, "-b", "add,above,sticky"]),
    ]
}

fn run_all(cmds: &[Vec<String>]) {
    for c in cmds {
        let args: Vec<&str> = c[1..].iter().map(String::as_str).collect();
        let _ = sysutil::run(&c[0], &args, Duration::from_millis(800));
    }
}

/// True under Hyprland.
pub fn on_hyprland() -> bool {
    std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")
        .map(|v| !v.is_empty())
        .unwrap_or(false)
}

/// Puts a window where it belongs, on whichever system this is.
pub fn place(title: &str, x: i32, y: i32, w: i32, h: i32) {
    if on_hyprland() {
        run_all(&hypr_place(title, x, y, w, h));
    } else {
        run_all(&[x11_place(title, x, y, w, h)]);
    }
}

/// Makes the bar a bar: full width at the top, reserving its space (X11; on Hyprland the rules in packaging/hyprland.conf do that).
pub fn dock_bar(screen_w: i32) {
    if on_hyprland() {
        run_all(&hypr_place(BAR_TITLE, 0, 0, screen_w, BAR_HEIGHT));
    } else {
        run_all(&x11_dock(BAR_TITLE, screen_w));
        run_all(&[x11_place(BAR_TITLE, 0, 0, screen_w, BAR_HEIGHT)]);
    }
}

/// The class and title of the window that has the focus, to notice a click outside a popover.
pub fn parse_active_title(out: &str) -> Option<String> {
    out.lines()
        .find_map(|l| l.trim().strip_prefix("title:"))
        .map(|t| t.trim().to_string())
}

pub fn active_title() -> Option<String> {
    let t = Duration::from_millis(500);
    if on_hyprland() {
        return sysutil::run("hyprctl", &["activewindow"], t)
            .and_then(|o| parse_active_title(&o.stdout));
    }
    sysutil::run("xdotool", &["getactivewindow", "getwindowname"], t)
        .map(|o| o.stdout.trim().to_string())
        .filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origins() {
        assert_eq!(popover_origin(Anchor::Left, 1920, 316, 28), (-20, 12));
        // right-aligned: the card (win_w - 2 pad wide) ends EDGE from the right of the screen
        let (x, y) = popover_origin(Anchor::Right, 1920, 396, 28);
        assert_eq!((x, y), (1920 - 8 - 396 + 28, 12));
        assert_eq!(x + 28 + (396 - 56), 1920 - 8);
        assert_eq!(anchor_of("system"), Anchor::Left);
        assert_eq!(anchor_of("confirm"), Anchor::Left);
        assert_eq!(anchor_of("cc"), Anchor::Right);
        assert_eq!(anchor_of("notif"), Anchor::Right);
    }

    #[test]
    fn monitors() {
        let out = "Monitor eDP-1 (ID 0):\n\t2560x1440@165.00000 at 0x0\n\tscale: 1.60\n\tfocused: no\n\nMonitor HDMI-A-1 (ID 1):\n\t1920x1080@60.00000 at 2560x0\n\tscale: 1.00\n\tfocused: yes\n";
        assert_eq!(parse_hypr_monitors(out), Some((1920, 1080)));
        let one =
            "Monitor eDP-1 (ID 0):\n\t2560x1440@165.00000 at 0x0\n\tscale: 2.00\n\tfocused: yes\n";
        assert_eq!(parse_hypr_monitors(one), Some((1280, 720)));
        assert_eq!(parse_hypr_monitors("nothing"), None);
        assert_eq!(parse_xrandr("Screen 0: minimum 320 x 200, current 2560 x 1440, maximum 16384 x 16384\nHDMI-1 connected"), Some((2560, 1440)));
        assert_eq!(parse_xrandr(""), None);
    }

    #[test]
    fn command_lines() {
        let c = hypr_place("Malva Panel", 0, 0, 1920, 44);
        assert_eq!(c[0][3], "exact 1920 44,title:^(Malva Panel)$");
        assert_eq!(c[1][2], "movewindowpixel");
        assert_eq!(x11_place("Malva Panel", 0, 0, 1920, 44)[4], "0,0,0,1920,44");
        let d = x11_dock("Malva Panel", 1920);
        assert!(d[0].contains(&"_NET_WM_WINDOW_TYPE_DOCK".to_string()));
        assert_eq!(d[1][8], "0,0,44,0,0,0,0,0,0,1919,0,0");
    }

    #[test]
    fn active_title_is_read() {
        assert_eq!(
            parse_active_title("Window 1 -> x:\n\tclass: foot\n\ttitle: Malva Panel Popover\n"),
            Some("Malva Panel Popover".to_string())
        );
        assert_eq!(parse_active_title("Invalid"), None);
    }
}
