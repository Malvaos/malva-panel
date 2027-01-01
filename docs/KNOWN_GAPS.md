# Known gaps

What the panel does not do yet, so nobody has to find out by trying.

* **What was run, and what was not (2026-12-07).** Rust 1.97, Linux x86-64, Slint 1.19.1 (the version in `Cargo.lock`).
  `cargo build --release` and `cargo test --release` pass (145 tests). The program was started under a virtual X display
  (software renderer, no window manager) and driven with synthetic mouse and key presses: the bar drew with the right time;
  clicks opened the Malva menu, the Control Centre and the Notifications popover; Dark mode in the Control Centre switched
  the theme live. Not tried: Placement and stacking on a real compositor (`hyprctl`, or `xprop` and `wmctrl`), notifications
  arriving on the `malva-notify/1` socket, the volume, brightness, Wi-Fi and Bluetooth controls (that machine has none, so
  their tiles were dimmed), and a real desktop. Without a compositor the popovers' transparent parts are drawn black; that
  is the virtual display, not the panel. Screenshots are renders of `preview/` with sample data.
* **No layer-shell.** Slint cannot create a Wayland layer-shell surface, so the bar is a normal window placed with
  `hyprctl` (Hyprland) or `xprop` and `wmctrl` (X11) and kept in place by window rules (`packaging/hyprland.conf`). On
  other Wayland compositors it is a plain window that no rule keeps at the top.
* **No D-Bus notification server.** Apps that use `libnotify` or `notify-send` are not shown; only programs that write to
  the `malva-notify/1` socket are. Answering `org.freedesktop.Notifications` would need a D-Bus library the panel does not use.
  Notification actions are carried over the wire but the panel shows none as buttons.
* **Weather needs a program.** There is no built-in weather source; the tile appears only when `weather-command` is set.
* **Camera use through portals is not seen.** The privacy dot finds programs that hold `/dev/video*` open and
  microphone streams that PulseAudio or PipeWire-Pulse lists; a camera opened through a PipeWire portal is missed.
* **Clipboard history is text only, in memory only.** Images and files are ignored; the last 50 items of at most 20 000
  bytes are kept until the panel stops. On Wayland it needs a compositor that lets `wl-paste` read the clipboard without
  a focused window (those with the data-control protocol, such as Hyprland and Sway).
* **Closing a popover.** Clicking another window closes it where the panel can ask which window has the focus
  (`hyprctl`, `xdotool`). Esc closes the menus and the confirm sheet; for the other popovers use the bar button again.
* **The current input language is assumed.** The panel starts with the first layout selected and does not notice a layout
  changed by a shortcut or another program.
* **Accessibility settings are kept and mirrored, not enforced.** Reduce motion, high contrast, reduce transparency and
  text size are written to the settings file and, where they exist, to `gsettings`; the Malva apps do not read them yet.
* **Running applications come from the window list.** There is no foreign-toplevel protocol in use, so with neither
  Hyprland nor an X11 session the application list is empty. Applications are grouped by window class.
* **Menu programs are guesses.** `malva-settings`, `malva-store` and `malva-taskmanager` are the names the Malva apps are
  expected to have; change them in `settings.conf` if yours differ.
