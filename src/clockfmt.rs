//! The words the bar and the notification centre show for a moment in time. Local ("floating") seconds in, text out.

use crate::civil::{
    date_of_secs, format_time, hms_of_secs, Date, MONTH_SHORT, WEEKDAY_NAMES, WEEKDAY_SHORT,
};

/// "9:41" (24-hour: "09:41"; 12-hour: "9:41 AM" unless `bare`, which leaves the AM / PM off like a menu bar does).
pub fn clock(secs: i64, twelve: bool) -> String {
    let (h, m, _) = hms_of_secs(secs);
    if twelve {
        let hh = if h % 12 == 0 { 12 } else { h % 12 };
        format!("{}:{:02} {}", hh, m, if h < 12 { "AM" } else { "PM" })
    } else {
        format!("{}:{:02}", h, m)
    }
}

/// "Mon 30 Nov".
pub fn date(secs: i64) -> String {
    let d = date_of_secs(secs);
    format!(
        "{} {} {}",
        WEEKDAY_SHORT[d.weekday() as usize],
        d.d,
        MONTH_SHORT[d.m as usize - 1]
    )
}

/// "MONDAY": the weekday in capitals, as the calendar widget shows it.
pub fn weekday_caps(secs: i64) -> String {
    WEEKDAY_NAMES[date_of_secs(secs).weekday() as usize].to_uppercase()
}

/// How long ago a notification came: "now", the time of day for today, "Yesterday", or the date.
pub fn relative(then: i64, now: i64, twelve: bool) -> String {
    if now - then < 60 {
        return "now".into();
    }
    let (dt, dn) = (date_of_secs(then), date_of_secs(now));
    if dt == dn {
        return clock(then, twelve);
    }
    if dt.add_days(1) == dn {
        return "Yesterday".into();
    }
    format!("{} {}", dt.d, MONTH_SHORT[dt.m as usize - 1])
}

/// "just now", "2 min ago", "1 h ago", "Yesterday", or the date: for the clipboard history.
pub fn ago(then: i64, now: i64) -> String {
    let s = (now - then).max(0);
    if s < 30 {
        "just now".into()
    } else if s < 3600 {
        format!("{} min ago", (s / 60).max(1))
    } else if s < 86_400 && date_of_secs(then) == date_of_secs(now) {
        format!("{} h ago", s / 3600)
    } else {
        relative(then, now, false)
    }
}

/// "9:30 - 10:30" for the calendar widget.
pub fn span(start: i64, end: i64, twelve: bool) -> String {
    let f = |s: i64| {
        let (h, m, _) = hms_of_secs(s);
        format_time(h, m, twelve)
    };
    format!("{} - {}", f(start), f(end))
}

pub fn same_day(a: i64, b: i64) -> bool {
    date_of_secs(a) == date_of_secs(b)
}

#[allow(dead_code)]
fn _uses(_: Date) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::civil::to_secs;

    fn at(d: u32, h: u32, m: u32) -> i64 {
        to_secs(Date::new(2026, 11, d), h, m, 0)
    }

    #[test]
    fn clock_and_date() {
        assert_eq!(clock(at(30, 9, 41), false), "9:41");
        assert_eq!(clock(at(30, 0, 5), false), "0:05");
        assert_eq!(clock(at(30, 13, 5), true), "1:05 PM");
        assert_eq!(clock(at(30, 0, 5), true), "12:05 AM");
        assert_eq!(date(at(30, 9, 41)), "Mon 30 Nov");
        assert_eq!(weekday_caps(at(30, 9, 41)), "MONDAY");
    }

    #[test]
    fn relative_times() {
        let now = at(30, 9, 41);
        assert_eq!(relative(now - 20, now, false), "now");
        assert_eq!(relative(at(30, 8, 50), now, false), "8:50");
        assert_eq!(relative(at(29, 23, 0), now, false), "Yesterday");
        assert_eq!(relative(at(27, 12, 0), now, false), "27 Nov");
        assert_eq!(ago(now - 10, now), "just now");
        assert_eq!(ago(now - 125, now), "2 min ago");
        assert_eq!(ago(now - 3 * 3600, now), "3 h ago");
        assert_eq!(ago(at(29, 20, 0), now), "Yesterday");
    }

    #[test]
    fn spans() {
        assert_eq!(span(at(30, 9, 30), at(30, 10, 30), false), "09:30 - 10:30");
        assert_eq!(
            span(at(30, 9, 30), at(30, 22, 0), true),
            "9:30 AM - 10:00 PM"
        );
        assert!(same_day(at(30, 1, 0), at(30, 23, 0)));
    }
}
