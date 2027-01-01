//! The notification centre's list: what has arrived, newest first, with replace-by-id, dismissing and a small log on disk
//! so that the list survives a restart.

use crate::notify::{escape, unescape, Notification};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub id: u32,
    pub app: String,
    pub icon: String,
    pub title: String,
    pub body: String,
    /// Local ("floating") seconds when it arrived.
    pub time: i64,
    /// The sender's own id: a later notification with the same app and key replaces this one.
    pub key: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Notices {
    items: Vec<Notice>,
    next_id: u32,
    cap: usize,
}

impl Default for Notices {
    fn default() -> Self {
        Notices::new(100)
    }
}

impl Notices {
    pub fn new(cap: usize) -> Notices {
        Notices {
            items: Vec::new(),
            next_id: 1,
            cap: cap.max(1),
        }
    }

    /// Adds a notification (or replaces the one with the same app and key); returns its id.
    pub fn add(&mut self, n: &Notification, now: i64) -> u32 {
        let key = n.id.clone();
        if let Some(k) = &key {
            self.items
                .retain(|x| !(x.app == n.app && x.key.as_ref() == Some(k)));
        }
        let id = self.next_id;
        self.next_id += 1;
        self.items.insert(
            0,
            Notice {
                id,
                app: n.app.clone(),
                icon: n.icon.clone(),
                title: n.title.clone(),
                body: n.body.clone(),
                time: now,
                key,
            },
        );
        self.items.truncate(self.cap);
        id
    }

    pub fn dismiss(&mut self, id: u32) -> bool {
        let before = self.items.len();
        self.items.retain(|n| n.id != id);
        self.items.len() != before
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn get(&self, id: u32) -> Option<&Notice> {
        self.items.iter().find(|n| n.id == id)
    }

    /// The newest `limit` and how many older ones are not shown.
    pub fn visible(&self, limit: usize) -> (&[Notice], usize) {
        let n = self.items.len().min(limit);
        (&self.items[..n], self.items.len() - n)
    }

    pub fn all(&self) -> &[Notice] {
        &self.items
    }

    /// One line per notification, oldest first, for the log file.
    pub fn to_log(&self) -> String {
        let mut out = String::new();
        for n in self.items.iter().rev() {
            let f = |s: &str| escape(s).replace('\t', " ");
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\n",
                n.time,
                f(&n.app),
                f(&n.icon),
                f(&n.title),
                f(&n.body),
                f(n.key.as_deref().unwrap_or(""))
            ));
        }
        out
    }

    pub fn from_log(text: &str, cap: usize) -> Notices {
        let mut s = Notices::new(cap);
        for line in text.lines() {
            let p: Vec<&str> = line.split('\t').collect();
            if p.len() < 5 {
                continue;
            }
            let Ok(time) = p[0].parse::<i64>() else {
                continue;
            };
            let key = p.get(5).map(|k| unescape(k)).filter(|k| !k.is_empty());
            let id = s.next_id;
            s.next_id += 1;
            s.items.insert(
                0,
                Notice {
                    id,
                    app: unescape(p[1]),
                    icon: unescape(p[2]),
                    title: unescape(p[3]),
                    body: unescape(p[4]),
                    time,
                    key,
                },
            );
        }
        s.items.truncate(s.cap);
        s
    }
}

/// The kit glyph that stands for a notification: from its icon name, else from the app's name.
pub fn glyph_for(icon: &str, app: &str) -> &'static str {
    let text = format!("{} {}", icon, app).to_lowercase();
    const TABLE: [(&[&str], &str); 14] = [
        (&["mail", "message", "chat", "sms"], "mail"),
        (
            &["calendar", "alarm", "clock", "timer", "reminder"],
            "calendar",
        ),
        (&["download"], "download"),
        (&["upload"], "upload"),
        (&["update", "refresh", "upgrade", "system"], "refresh"),
        (&["battery", "power"], "battery"),
        (&["camera", "photo", "screenshot"], "camera"),
        (&["mic", "voice", "record"], "mic"),
        (&["music", "audio", "player", "volume"], "music"),
        (&["folder", "files", "drive", "usb", "disk"], "folder"),
        (&["terminal", "console"], "terminal"),
        (&["wifi", "network", "bluetooth"], "wifi"),
        (&["error", "warning", "alert", "critical"], "alert"),
        (&["note", "editor", "text"], "notes"),
    ];
    for (words, glyph) in TABLE {
        if words.iter().any(|w| text.contains(w)) {
            return glyph;
        }
    }
    "bell"
}

/// The app's name as the notification centre shows it: capitals, no `malva-` prefix.
pub fn app_label(app: &str) -> String {
    let a = app
        .trim()
        .trim_start_matches("malva-")
        .trim_start_matches("Malva ");
    if a.is_empty() {
        "SYSTEM".into()
    } else {
        a.to_uppercase()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(app: &str, title: &str, id: Option<&str>) -> Notification {
        let mut n = Notification::new(app, title, "body\nline two");
        n.id = id.map(str::to_string);
        n
    }

    #[test]
    fn newest_first_and_dismiss() {
        let mut s = Notices::new(10);
        let a = s.add(&note("Mail", "one", None), 100);
        let b = s.add(&note("Mail", "two", None), 200);
        assert_eq!(s.all()[0].id, b);
        assert!(s.dismiss(a));
        assert!(!s.dismiss(a));
        assert_eq!(s.len(), 1);
        s.clear();
        assert!(s.is_empty());
    }

    #[test]
    fn same_key_replaces_but_only_within_an_app() {
        let mut s = Notices::new(10);
        s.add(&note("Calendar", "Design review in 15", Some("ev1")), 100);
        s.add(&note("Files", "Copying", Some("ev1")), 110);
        s.add(&note("Calendar", "Design review now", Some("ev1")), 120);
        assert_eq!(s.len(), 2);
        assert_eq!(s.all()[0].title, "Design review now");
        assert_eq!(s.all()[1].title, "Copying");
    }

    #[test]
    fn the_cap_drops_the_oldest() {
        let mut s = Notices::new(3);
        for i in 0..5 {
            s.add(&note("A", &format!("n{i}"), None), i);
        }
        assert_eq!(s.len(), 3);
        assert_eq!(s.all()[0].title, "n4");
        assert_eq!(s.all()[2].title, "n2");
        let (shown, older) = s.visible(2);
        assert_eq!((shown.len(), older), (2, 1));
    }

    #[test]
    fn log_round_trip_keeps_order_and_text() {
        let mut s = Notices::new(10);
        s.add(&note("Mail", "first\twith tab", Some("k")), 100);
        s.add(&note("Files", "second", None), 200);
        let back = Notices::from_log(&s.to_log(), 10);
        assert_eq!(back.len(), 2);
        assert_eq!(back.all()[0].title, "second");
        assert_eq!(back.all()[1].title, "first with tab");
        assert_eq!(back.all()[1].body, "body\nline two");
        assert_eq!(back.all()[1].key.as_deref(), Some("k"));
        assert_eq!(back.all()[0].time, 200);
        assert_eq!(Notices::from_log("junk\nx\ty\n", 5).len(), 0);
    }

    #[test]
    fn glyphs_and_labels() {
        assert_eq!(glyph_for("calendar", "Calendar"), "calendar");
        assert_eq!(glyph_for("", "Messages"), "mail");
        assert_eq!(glyph_for("dialog-warning", "x"), "alert");
        assert_eq!(glyph_for("", "Zebra"), "bell");
        assert_eq!(app_label("malva-files"), "FILES");
        assert_eq!(app_label(""), "SYSTEM");
    }
}
