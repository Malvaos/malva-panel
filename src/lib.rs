//! The Malva panel's logic, with nothing but the standard library: formatting, the notification list and socket, and the
//! readers and switches for the computer's hardware and desktop. The windows and the Slint glue are in `main.rs`.
// `x % n == 0` is kept as it is: `is_multiple_of` exists only in newer Rust releases and this crate does not require one (clippy's
// `manual_is_multiple_of` would otherwise ask for it).
#![allow(unknown_lints, clippy::manual_is_multiple_of)]

// time, calendar files (read only, for the calendar tile)
pub mod calendar_widget;
pub mod civil;
pub mod clockfmt;
pub mod ics;
pub mod model;
pub mod rrule;
pub mod store;
// notifications
pub mod notices;
pub mod notify;
pub mod server;
// the computer
pub mod audio;
pub mod battery;
pub mod brightness;
pub mod clipboard;
pub mod layouts;
pub mod media;
pub mod network;
pub mod perms;
pub mod recent;
pub mod weather;
pub mod windows;
// the desktop
pub mod placement;
pub mod power;
pub mod settings;
pub mod sysutil;
pub mod theme;
// what the popovers list
pub mod view;
