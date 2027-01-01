# Changelog

## Unreleased (2026-12-08)

* Style only, no change in behaviour: `cargo fmt` applied; every `cargo clippy --all-targets -- -D warnings` finding fixed (the one about `is_multiple_of` is allowed in `src/lib.rs` on purpose).
* Icons: the kit's glyphs are Google Material Symbols, Rounded (weight 400; 190 of the kit's 199 glyph names; the other 8 names are second names for the same drawings and `malva` is the Malva mark, which is Malva's own), the Malva icon system's rule for plain one-colour glyphs, and nothing comes from Font Awesome. The app icons (`ThemeIcon`) are the fixed Malva icon theme's full-colour icons. All 38 screenshots were rendered again (Slint 1.18.1) and replaced: the Malva mark at the left of the bar is the fixed theme's new mark. The glyph set and where each glyph comes from is `vendor/Malva-ui-toolkit/icons/ICONS.md`.

## 0.1.0

First release: the panel design as a working Rust and Slint application.

* The bar with the Malva menu, running applications, date and time, and status items; the control centre, notification
  centre, clipboard history, input language, privacy and accessibility popovers, and the shut down / restart questions.
* Notifications over a Unix datagram socket (`malva-notify/1`), kept in a log, shown as a banner unless Do Not Disturb
  is on; Malva Calendar's next event in the notification centre.
* Readers for battery, network and radios, sound, brightness, media players, camera and microphone use, input layouts,
  recent files, and optionally weather; every one is a tested parser plus a thin call to a program.
* Window placement for Hyprland and X11; `packaging/hyprland.conf`.
* Built only from the Malva UI toolkit (Slint 1.18) with an app icon in the Malva format.
