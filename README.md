# Malva Panel

The top bar of **Malva OS**: the Malva menu, the running applications, the date and time, and the status items, with a
control centre, a notification centre, clipboard history and the rest of the menus under them. It is written in Rust
with a [Slint](https://slint.dev) 1.18 interface built only from the Malva design kit, and it keeps the look of the
panel design it was made from.

| Light | Dark |
|---|---|
| ![the bar](docs/screenshots/light-bar.png) | ![the bar, dark](docs/screenshots/dark-bar.png) |
| ![the Malva menu](docs/screenshots/light-system-menu.png) | ![the Malva menu, dark](docs/screenshots/dark-system-menu.png) |
| ![control centre](docs/screenshots/light-control-centre.png) | ![control centre, dark](docs/screenshots/dark-control-centre.png) |
| ![notification centre](docs/screenshots/light-notifications.png) | ![notification centre, dark](docs/screenshots/dark-notifications.png) |
| ![clipboard history](docs/screenshots/light-clipboard.png) | ![a notification arriving, dark](docs/screenshots/dark-banner.png) |

More in [`docs/screenshots/`](docs/screenshots): the Recent Items menu, the shut down and restart questions, a busy bar whose
application names fade out, the control centre on a desktop without a battery, backlight or player, the notification
centre when it is empty and when older ones are folded away, clipboard search and its empty state, the input language
menu, the privacy popover (in use and idle), and accessibility.

## What it does

* **The bar** is a capsule across the top of the screen: the Malva menu and the running applications at the left (the
  focused one in bold, a number when it has several windows; click one to bring it forward), the date and time in the
  middle, the status items at the right. Names that do not fit fade out instead of being cut off.
* **Malva menu**: About This Computer, System Settings, App Store, Recent Items (from `recently-used.xbel`), Force Quit,
  Sleep, Restart and Shut Down (the last two ask first), Lock Screen and Log Out.
* **Control centre**: airplane mode, Wi-Fi, Bluetooth and cellular switches, Focus (do not disturb), Dark mode, display
  brightness, sound volume, what is playing with previous / play-pause / next, and the battery. A part that the computer
  does not have (no battery, no backlight, no player, no modem) is left out instead of shown dead.
* **Notification centre** (click the date): notifications that apps sent, newest first, each dismissible or clickable
  (it brings the app forward), a "Clear all", today's next event from Malva Calendar, optionally the weather, and Do Not
  Disturb. A new notification also appears as a **banner** under the bar for six seconds, unless Do Not Disturb is on
  (critical ones always show).
* **Clipboard history**: the last 50 pieces of text you copied, searchable; choose one to copy it again. Kept in memory
  only and gone when the panel stops.
* **Input language**: the layouts the session has; choose one to switch. Hidden when there is only one.
* **Privacy**: an orange dot and a popover while a program is using the camera or the microphone, and which one.
* **Accessibility**: reduce motion, high contrast, reduce transparency and text size. The panel keeps them and applies
  them through `gsettings`.
* **Light and dark** follow the desktop's colour scheme (checked every 20 seconds); the Dark mode switch changes it.

## Command line

```
malva-panel [--light | --dark] [--no-place] [--version] [--help]
```

`--no-place` stops the panel from moving and sizing its windows (to try it in an ordinary window).

## Settings

`~/.config/malva-panel/settings.conf`, plain `key = value` lines. The panel rewrites the file when you change a switch in it.

```
clock = 24h                    # or 12h
do-not-disturb = false
reduce-motion = false
high-contrast = false
reduce-transparency = true
text-size = 0.50               # 0 .. 1
weather-command = my-weather   # see below; empty: no weather tile
command-about =                # programs behind the Malva menu; empty means the default
command-settings =
command-store =
command-force-quit =
command-lock =
command-log-out =
```

Defaults for the menu: `malva-settings --page about` (then `malva-settings`), `malva-settings`, `malva-store`,
`malva-taskmanager`, `loginctl lock-session` (then `hyprlock`, `swaylock`), and `hyprctl dispatch exit` (then
`loginctl terminate-user $USER`). Sleep, Restart and Shut Down use `systemctl`. A menu entry with no program installed
puts a note in the notification centre.

**Weather.** The panel has no weather service of its own, so it shows the tile only when `weather-command` names a
program. The program prints one line, `place|temperature|condition|high and low|icon`, for example
`Home|21°|Mostly clear|H:24°  L:14°|weather` (the icon is a kit icon name and may be left out). It is run every 15 minutes.

## Sending notifications

The panel listens on a Unix datagram socket, `$XDG_RUNTIME_DIR/malva/notify.sock` (`/tmp/malva-<uid>/malva/notify.sock`
without `XDG_RUNTIME_DIR`). A datagram is the line `malva-notify/1` followed by `key: value` lines; `\n` and `\\` escape a
newline and a backslash:

```
malva-notify/1
app: Calendar
title: Design review
body: Starts in 15 minutes
icon: calendar
urgency: normal
```

`app` (shown as the source), `title`, `body`, `icon` (a kit icon name), `urgency` (`low`, `normal`, `critical`), `id`
and `actions` are understood. Send one from a shell with `printf 'malva-notify/1\ntitle: Hello\nbody: From a shell\n' | socat - UNIX-SENDTO:$XDG_RUNTIME_DIR/malva/notify.sock`.
Malva Calendar and the other Malva apps use it, and fall back to `notify-send` when the panel is not running. The
panel does not (yet) answer the freedesktop D-Bus notification interface: see [`docs/KNOWN_GAPS.md`](docs/KNOWN_GAPS.md).

## Setting it up on Hyprland

Slint cannot create a layer-shell surface, so the bar, the popovers and the banner are three ordinary windows that the
panel places itself (`hyprctl`, or `xprop` and `wmctrl` on X11) and that window rules pin in place.
[`packaging/hyprland.conf`](packaging/hyprland.conf) has the rules and the reserved 44 px at the top of the screen:

```
source = /path/to/malva-panel/packaging/hyprland.conf
```

## What it uses on the computer

Everything is optional: a part whose program is missing is left out. `hyprctl` (or `wmctrl`, `xprop`, `xdotool`,
`xrandr` on X11) for windows, placement and layouts; `wpctl` or `pactl` for sound; `brightnessctl` (or `/sys/class/backlight`)
for brightness; `nmcli`, `bluetoothctl` and `rfkill` for the radios; `playerctl` for media; `wl-paste` / `wl-copy` or
`xclip` / `xsel` for the clipboard; `pactl` and `/proc` for the privacy dot; `gsettings` for the colour scheme and the
accessibility settings; `/sys/class/power_supply` for the battery.

## Build and run

```sh
cargo run --release
cargo test --lib        # 145 tests of the logic: notifications, battery, network, clipboard, windows, placement, menus
```

Linux only. Debian / Ubuntu need `build-essential pkg-config libfontconfig1-dev libxkbcommon-dev`.

> **Built and run for real (2026-12-07).** Rust 1.97, Linux x86-64, Slint 1.19.1 (the version in `Cargo.lock`). `cargo build
> --release` and `cargo test --release` pass (145 tests). `cargo clippy --release --all-targets -- -D warnings` and `cargo fmt --check` are clean. The program was started under a virtual X display (software
> renderer, no window manager) and driven with synthetic mouse and key presses: the bar drew with the right time; clicks
> opened the Malva menu, the Control Centre and the Notifications popover; Dark mode in the Control Centre switched the theme
> live. Not tried: Placement and stacking on a real compositor (`hyprctl`, or `xprop` and `wmctrl`), notifications arriving on
> the `malva-notify/1` socket, the volume, brightness, Wi-Fi and Bluetooth controls (that machine has none, so their tiles
> were dimmed), and a real desktop. Without a compositor the popovers' transparent parts are drawn black; that is the virtual
> display, not the panel. The screenshots are renders of `preview/` (sample data) made with Slint 1.18.1. See
> [`docs/KNOWN_GAPS.md`](docs/KNOWN_GAPS.md).

## Look at the interface without the backend

```sh
tools/render_all.py                          # every scene to docs/screenshots/
tools/render_all.py --only Notifications --scale 1
slint-viewer -L malva=vendor/Malva-ui-toolkit/slint --auto-reload preview/preview.slint --component ControlCentreLight
```

`tools/gen_preview.py` writes `preview/` (the scenes). `tools/gen_window.py` writes `ui/popover-window.slint` from
`ui/components/popover-host.slint`: run it again after changing the host's properties or callbacks.

## Layout

```
ui/panel.slint           the three windows: BarWindow, PopoverWindow (one window, whichever popover is open), BannerWindow
ui/components/           the bar and its clusters, every popover, the notification items
ui/popover-window.slint  generated from popover-host.slint (tools/gen_window.py)
src/main.rs              threads that read the computer, the timer that feeds the windows, every callback
src/notices.rs server.rs notify.rs   the notification log, the socket it arrives on, the wire format
src/windows.rs placement.rs          running applications; where the windows go
src/battery.rs audio.rs brightness.rs network.rs media.rs perms.rs   the computer's state, each a parser and a reader
src/clipboard.rs layouts.rs recent.rs weather.rs power.rs            history, input layouts, recent files, weather, menu actions
src/calendar_widget.rs   today's next event, read from Malva Calendar's files
src/view.rs              rows for the lists, as plain data
src/settings.rs theme.rs sysutil.rs civil.rs clockfmt.rs   settings file, light/dark, running programs, time
vendor/Malva-ui-toolkit/ the Malva kit (a Slint library, `@malva/malva.slint`); copy, do not edit
packaging/               icon, .desktop file, Hyprland rules
```

Settings: `~/.config/malva-panel/settings.conf`. Notifications are kept in `~/.local/share/malva-panel/notices.log`.
