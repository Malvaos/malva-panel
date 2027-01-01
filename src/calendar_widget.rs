//! The calendar tile in the notification centre: today's date and what is next, from Malva Calendar's files (read only).

use std::path::Path;

use crate::civil::{date_of_secs, to_secs, SECS_PER_DAY};
use crate::clockfmt;
use crate::store::Store;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Widget {
    /// "MONDAY".
    pub weekday: String,
    /// "30".
    pub day: String,
    pub title: String,
    pub detail: String,
}

/// The next event today that is not over, else an all-day event, else a quiet message.
pub fn next_up(store: &Store, now: i64, twelve: bool) -> Widget {
    let today = date_of_secs(now);
    let start = to_secs(today, 0, 0, 0);
    let occ = store.occurrences(start, start + SECS_PER_DAY);
    let timed = occ
        .iter()
        .filter(|o| !o.all_day && o.end > now)
        .min_by_key(|o| o.start);
    let (title, detail) = match timed {
        Some(o) => (o.title.clone(), clockfmt::span(o.start, o.end, twelve)),
        None => match occ.iter().find(|o| o.all_day) {
            Some(o) => (o.title.clone(), "All day".to_string()),
            None => (
                if occ.is_empty() {
                    "Nothing planned".to_string()
                } else {
                    "Nothing more today".to_string()
                },
                String::new(),
            ),
        },
    };
    Widget {
        weekday: clockfmt::weekday_caps(now),
        day: today.d.to_string(),
        title,
        detail,
    }
}

/// Reads the calendars at `dir` (never writing there) and returns the tile.
pub fn read(dir: &Path, now: i64, utc_offset: i32, twelve: bool) -> Widget {
    next_up(&Store::open_read_only(dir, utc_offset), now, twelve)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::civil::Date;
    use crate::model::{CalendarInfo, Event};
    use std::fs;

    fn at(h: u32, m: u32) -> i64 {
        to_secs(Date::new(2026, 11, 30), h, m, 0)
    }

    fn store_with(events: Vec<Event>) -> Store {
        let mut st = Store::in_memory();
        st.calendars.push(CalendarInfo {
            id: "home".into(),
            name: "Home".into(),
            color: 0,
            visible: true,
        });
        for e in events {
            st.events.push(e);
        }
        st
    }

    fn ev(title: &str, start: i64, end: i64, all_day: bool) -> Event {
        let mut e = Event::new(&format!("uid-{title}"), "home", title, start, end);
        e.all_day = all_day;
        e
    }

    #[test]
    fn the_next_timed_event_not_yet_over() {
        let st = store_with(vec![
            ev("Standup", at(9, 0), at(9, 15), false),
            ev("Design review", at(9, 30), at(10, 30), false),
            ev("Lunch", at(12, 30), at(13, 30), false),
        ]);
        let w = next_up(&st, at(9, 20), false);
        assert_eq!(
            (
                w.weekday.as_str(),
                w.day.as_str(),
                w.title.as_str(),
                w.detail.as_str()
            ),
            ("MONDAY", "30", "Design review", "09:30 - 10:30")
        );
        assert_eq!(next_up(&st, at(11, 0), true).title, "Lunch");
        assert_eq!(next_up(&st, at(11, 0), true).detail, "12:30 PM - 1:30 PM");
    }

    #[test]
    fn all_day_and_empty_days() {
        let st = store_with(vec![ev("Holiday", at(0, 0), at(0, 0) + SECS_PER_DAY, true)]);
        let w = next_up(&st, at(15, 0), false);
        assert_eq!(
            (w.title.as_str(), w.detail.as_str()),
            ("Holiday", "All day")
        );
        let over = store_with(vec![ev("Standup", at(9, 0), at(9, 15), false)]);
        assert_eq!(next_up(&over, at(18, 0), false).title, "Nothing more today");
        assert_eq!(
            next_up(&store_with(vec![]), at(18, 0), false).title,
            "Nothing planned"
        );
    }

    #[test]
    fn reading_never_creates_the_folder() {
        let d = std::env::temp_dir().join(format!("malva-panel-cal-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let w = read(&d, at(10, 0), 0, false);
        assert_eq!(w.title, "Nothing planned");
        assert!(!d.exists());
    }
}
