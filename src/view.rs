//! What the popovers list, worked out as plain rows: the Slint glue copies these one-to-one into the window's models.

use crate::clipboard::{self, Kind};
use crate::clockfmt;
use crate::layouts::Layout;
use crate::notices::{app_label, glyph_for, Notices};
use crate::recent::Recent;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoticeRow {
    pub id: u32,
    pub app: String,
    pub glyph: &'static str,
    pub title: String,
    pub body: String,
    pub time: String,
}

/// The newest `limit` notifications as rows, and how many older ones are left out.
pub fn notice_rows(n: &Notices, now: i64, twelve: bool, limit: usize) -> (Vec<NoticeRow>, usize) {
    let (shown, older) = n.visible(limit);
    let rows = shown
        .iter()
        .map(|x| {
            // a notification without a title shows its body as the title
            let (title, body) = if x.title.trim().is_empty() {
                (x.body.clone(), String::new())
            } else {
                (x.title.clone(), x.body.replace('\n', "  "))
            };
            NoticeRow {
                id: x.id,
                app: app_label(&x.app),
                glyph: glyph_for(&x.icon, &x.app),
                title,
                body,
                time: clockfmt::relative(x.time, now, twelve),
            }
        })
        .collect();
    (rows, older)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipRow {
    pub title: String,
    pub detail: String,
    pub kind: Kind,
}

/// The clipboard entries that match `query`, newest first, at most `limit`.
pub fn clip_rows(h: &clipboard::History, query: &str, now: i64, limit: usize) -> Vec<ClipRow> {
    h.matching(query)
        .into_iter()
        .take(limit)
        .map(|c| ClipRow {
            title: clipboard::title(&c.text),
            detail: clockfmt::ago(c.time, now),
            kind: clipboard::kind(&c.text),
        })
        .collect()
}

/// One row of a menu: the same three fields as the kit's `Entry` (kind 0 an item, 1 a separator, 2 an item with a submenu arrow).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryRow {
    pub text: String,
    pub keys: String,
    pub kind: i32,
}

/// The input-language menu: each layout with its code at the right, then a separator and "Keyboard Settings...".
pub fn language_entries(layouts: &[Layout]) -> Vec<EntryRow> {
    let mut v: Vec<EntryRow> = layouts
        .iter()
        .map(|l| EntryRow {
            text: l.name.clone(),
            keys: l.short.clone(),
            kind: 0,
        })
        .collect();
    v.push(EntryRow {
        text: String::new(),
        keys: String::new(),
        kind: 1,
    });
    v.push(EntryRow {
        text: "Keyboard Settings...".into(),
        keys: String::new(),
        kind: 0,
    });
    v
}

/// Which row of the language menu is the "Keyboard Settings..." entry, given the number of layouts.
pub fn settings_row(layouts: usize) -> usize {
    layouts + 1
}

/// The Recent Items menu; one greyed line when there is nothing.
pub fn recent_entries(items: &[Recent]) -> Vec<EntryRow> {
    if items.is_empty() {
        return vec![EntryRow {
            text: "No Recent Items".into(),
            keys: String::new(),
            kind: 4,
        }];
    }
    items
        .iter()
        .map(|r| EntryRow {
            text: r.name.clone(),
            keys: String::new(),
            kind: 0,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::civil::{to_secs, Date};
    use crate::layouts::layout;
    use crate::notify::Notification;
    use std::path::PathBuf;

    fn now() -> i64 {
        to_secs(Date::new(2026, 11, 30), 9, 41, 0)
    }

    #[test]
    fn notice_rows_show_what_the_design_shows() {
        let mut n = Notices::new(50);
        let mut a = Notification::new("Calendar", "Design review", "Starts in 15 minutes\nRoom 4");
        a.icon = "calendar".into();
        n.add(&a, now() - 900);
        n.add(
            &Notification::new("malva-files", "", "Download finished"),
            now() - 10,
        );
        let (rows, older) = notice_rows(&n, now(), false, 5);
        assert_eq!(older, 0);
        assert_eq!(
            (
                rows[0].title.as_str(),
                rows[0].body.as_str(),
                rows[0].time.as_str(),
                rows[0].app.as_str(),
                rows[0].glyph
            ),
            ("Download finished", "", "now", "FILES", "folder")
        );
        assert_eq!(
            (rows[1].body.as_str(), rows[1].time.as_str(), rows[1].glyph),
            ("Starts in 15 minutes  Room 4", "9:26", "calendar")
        );
        let (one, older) = notice_rows(&n, now(), false, 1);
        assert_eq!((one.len(), older), (1, 1));
    }

    #[test]
    fn clipboard_rows_filter() {
        let mut h = clipboard::History::default();
        h.push("https://malvaos.org", now() - 125);
        h.push("cargo build --release", now() - 5);
        let all = clip_rows(&h, "", now(), 10);
        assert_eq!(all.len(), 2);
        assert_eq!(
            (all[0].detail.as_str(), all[0].kind),
            ("just now", Kind::Code)
        );
        assert_eq!(
            (all[1].detail.as_str(), all[1].kind),
            ("2 min ago", Kind::Link)
        );
        assert_eq!(clip_rows(&h, "MALVA", now(), 10).len(), 1);
        assert!(clip_rows(&h, "zzz", now(), 10).is_empty());
        assert_eq!(clip_rows(&h, "", now(), 1).len(), 1);
    }

    #[test]
    fn menus() {
        let l = language_entries(&[layout("us"), layout("de")]);
        assert_eq!(l.len(), 4);
        assert_eq!((l[1].text.as_str(), l[1].keys.as_str()), ("Deutsch", "DE"));
        assert_eq!(l[2].kind, 1);
        assert_eq!(l[settings_row(2)].text, "Keyboard Settings...");
        let r = recent_entries(&[Recent {
            path: PathBuf::from("/a/b.txt"),
            name: "b.txt".into(),
        }]);
        assert_eq!(r.len(), 1);
        assert_eq!(recent_entries(&[])[0].text, "No Recent Items");
    }
}
