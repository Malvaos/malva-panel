//! The calendar store: calendars and events in memory, kept in sync with one `.ics` file per calendar
//! (the shared layout described in the README), with undo and redo, search and alert queries.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::SystemTime;

use crate::civil::{date_of_secs, hms_of_secs};
use crate::ics;
use crate::model::{unique_id, CalendarInfo, Event, Occurrence, COLOR_SLOTS};
use crate::rrule::expand;

/// One occurrence of one event, with what the views need to draw it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Occ {
    pub uid: String,
    pub calendar: String,
    pub color: u8,
    pub title: String,
    pub location: String,
    pub start: i64,
    pub end: i64,
    pub all_day: bool,
    pub recurring: bool,
}

#[derive(Clone)]
struct Snapshot {
    calendars: Vec<CalendarInfo>,
    events: Vec<Event>,
}

pub struct Store {
    pub dir: PathBuf,
    pub calendars: Vec<CalendarInfo>,
    pub events: Vec<Event>,
    pub utc_offset: i32,
    mtimes: HashMap<String, SystemTime>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    dirty: Vec<String>,
}

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A new unique event id: `<unix nanos>-<pid>-<counter>@malva`.
pub fn new_uid() -> String {
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!(
        "{nanos}-{}-{}@malva",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

/// The current time as an iCalendar UTC stamp (`20261202T041500Z`).
pub fn stamp_now() -> String {
    let t = crate::civil::unix_now();
    let d = date_of_secs(t);
    let (h, m, s) = hms_of_secs(t);
    format!("{}T{:02}{:02}{:02}Z", d.compact(), h, m, s)
}

/// The default data directory: `$XDG_DATA_HOME/malva-calendar` or `~/.local/share/malva-calendar`.
pub fn default_dir() -> PathBuf {
    if let Some(x) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(x).join("malva-calendar");
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".local/share/malva-calendar")
}

fn parse_calendars_conf(text: &str) -> Vec<CalendarInfo> {
    let mut out: Vec<CalendarInfo> = Vec::new();
    for line in text.lines() {
        let mut it = line.split('\t');
        let (Some(id), Some(name)) = (it.next(), it.next()) else {
            continue;
        };
        if id.trim().is_empty() || out.iter().any(|c| c.id == id.trim()) {
            continue;
        }
        let color = it
            .next()
            .and_then(|c| c.trim().parse::<u8>().ok())
            .map(|c| c % COLOR_SLOTS)
            .unwrap_or(0);
        let visible = it.next().map(|v| v.trim() != "0").unwrap_or(true);
        out.push(CalendarInfo {
            id: id.trim().to_string(),
            name: name.to_string(),
            color,
            visible,
        });
    }
    out
}

fn format_calendars_conf(cals: &[CalendarInfo]) -> String {
    let mut s = String::new();
    for c in cals {
        s.push_str(&format!(
            "{}\t{}\t{}\t{}\n",
            c.id,
            c.name.replace(['\t', '\n'], " "),
            c.color,
            u8::from(c.visible)
        ));
    }
    s
}

fn write_atomic(path: &Path, contents: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, contents)?;
    fs::rename(&tmp, path)
}

fn mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

impl Store {
    /// An empty in-memory store, for tests and previews. Nothing is read or written until `save_all` is asked for.
    pub fn in_memory() -> Store {
        Store {
            dir: PathBuf::new(),
            calendars: Vec::new(),
            events: Vec::new(),
            utc_offset: 0,
            mtimes: HashMap::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            dirty: Vec::new(),
        }
    }

    /// Opens (and if needed creates) the directory. A calendar file without an entry in `calendars.conf`
    /// is added to the list; a missing file is an empty calendar; a first run gets a "Home" calendar.
    pub fn open(dir: &Path, utc_offset: i32) -> Store {
        Store::open_inner(dir, utc_offset, true)
    }

    /// Like `open`, but never creates or writes anything: for a program that only looks at the calendars (the panel).
    pub fn open_read_only(dir: &Path, utc_offset: i32) -> Store {
        Store::open_inner(dir, utc_offset, false)
    }

    fn open_inner(dir: &Path, utc_offset: i32, write: bool) -> Store {
        let mut st = Store::in_memory();
        st.dir = dir.to_path_buf();
        st.utc_offset = utc_offset;
        if write {
            let _ = fs::create_dir_all(dir);
        }
        st.calendars = fs::read_to_string(dir.join("calendars.conf"))
            .map(|t| parse_calendars_conf(&t))
            .unwrap_or_default();
        if let Ok(rd) = fs::read_dir(dir) {
            let mut found: Vec<String> = rd
                .filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().into_string().ok())
                .filter_map(|n| n.strip_suffix(".ics").map(str::to_string))
                .collect();
            found.sort();
            for id in found {
                if !st.calendars.iter().any(|c| c.id == id) {
                    let name = fs::read_to_string(dir.join(format!("{id}.ics")))
                        .ok()
                        .and_then(|t| ics::calendar_name(&t))
                        .unwrap_or_else(|| id.clone());
                    let color = (st.calendars.len() % usize::from(COLOR_SLOTS)) as u8;
                    st.calendars.push(CalendarInfo {
                        id,
                        name,
                        color,
                        visible: true,
                    });
                }
            }
        }
        if st.calendars.is_empty() {
            st.calendars.push(CalendarInfo {
                id: "home".into(),
                name: "Home".into(),
                color: 0,
                visible: true,
            });
            if write {
                let _ = write_atomic(
                    &dir.join("calendars.conf"),
                    &format_calendars_conf(&st.calendars),
                );
            }
        }
        st.load_events();
        st
    }

    fn load_events(&mut self) {
        self.events.clear();
        self.mtimes.clear();
        for c in self.calendars.clone() {
            let path = self.dir.join(format!("{}.ics", c.id));
            if let Ok(text) = fs::read_to_string(&path) {
                self.events
                    .extend(ics::parse(&text, &c.id, self.utc_offset));
            }
            if let Some(t) = mtime(&path) {
                self.mtimes.insert(c.id.clone(), t);
            }
        }
    }

    /// True (and reloads) when another program changed a calendar file since we last looked. Unsaved edits
    /// of ours are written before this is called, so nothing is lost.
    pub fn reload_if_changed(&mut self) -> bool {
        if self.dir.as_os_str().is_empty() || !self.dirty.is_empty() {
            return false;
        }
        let conf = self.dir.join("calendars.conf");
        let mut changed = false;
        let key = "calendars.conf".to_string();
        match (mtime(&conf), self.mtimes.get(&key)) {
            (Some(t), Some(old)) if t != *old => changed = true,
            (Some(_), None) if !self.mtimes.is_empty() => changed = true,
            _ => {}
        }
        for c in &self.calendars {
            let path = self.dir.join(format!("{}.ics", c.id));
            match (mtime(&path), self.mtimes.get(&c.id)) {
                (Some(t), Some(old)) if t != *old => changed = true,
                (Some(_), None) => changed = true,
                (None, Some(_)) => changed = true,
                _ => {}
            }
        }
        if changed {
            if let Ok(t) = fs::read_to_string(&conf) {
                let cals = parse_calendars_conf(&t);
                if !cals.is_empty() {
                    self.calendars = cals;
                }
            }
            self.load_events();
            if let Some(t) = mtime(&conf) {
                self.mtimes.insert(key, t);
            }
        }
        changed
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            calendars: self.calendars.clone(),
            events: self.events.clone(),
        }
    }

    fn push_undo(&mut self) {
        let s = self.snapshot();
        self.undo.push(s);
        if self.undo.len() > 60 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo.pop() else {
            return false;
        };
        let now = self.snapshot();
        self.redo.push(now);
        self.restore(prev);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        let now = self.snapshot();
        self.undo.push(now);
        self.restore(next);
        true
    }

    fn restore(&mut self, s: Snapshot) {
        for c in self
            .calendars
            .iter()
            .map(|c| c.id.clone())
            .chain(s.calendars.iter().map(|c| c.id.clone()))
        {
            if !self.dirty.contains(&c) {
                self.dirty.push(c);
            }
        }
        self.calendars = s.calendars;
        self.events = s.events;
    }

    fn mark(&mut self, calendar: &str) {
        if !self.dirty.iter().any(|c| c == calendar) {
            self.dirty.push(calendar.to_string());
        }
    }

    pub fn color_of(&self, calendar: &str) -> u8 {
        self.calendars
            .iter()
            .find(|c| c.id == calendar)
            .map(|c| c.color)
            .unwrap_or(0)
    }

    pub fn is_visible(&self, calendar: &str) -> bool {
        self.calendars
            .iter()
            .find(|c| c.id == calendar)
            .is_some_and(|c| c.visible)
    }

    pub fn find(&self, uid: &str) -> Option<&Event> {
        self.events.iter().find(|e| e.uid == uid)
    }

    pub fn add_event(&mut self, mut ev: Event) -> String {
        self.push_undo();
        if ev.uid.is_empty() {
            ev.uid = new_uid();
        }
        if !self.calendars.iter().any(|c| c.id == ev.calendar) {
            if let Some(first) = self.calendars.first() {
                ev.calendar = first.id.clone();
            }
        }
        let uid = ev.uid.clone();
        self.mark(&ev.calendar.clone());
        self.events.push(ev);
        uid
    }

    /// Replaces the event with the same uid (it may move to another calendar).
    pub fn update_event(&mut self, ev: Event) -> bool {
        let Some(pos) = self.events.iter().position(|e| e.uid == ev.uid) else {
            return false;
        };
        self.push_undo();
        let old_cal = self.events[pos].calendar.clone();
        self.mark(&old_cal);
        self.mark(&ev.calendar.clone());
        self.events[pos] = ev;
        true
    }

    pub fn delete_event(&mut self, uid: &str) -> bool {
        let Some(pos) = self.events.iter().position(|e| e.uid == uid) else {
            return false;
        };
        self.push_undo();
        let cal = self.events[pos].calendar.clone();
        self.mark(&cal);
        self.events.remove(pos);
        true
    }

    /// Removes one occurrence of a repeating event (an EXDATE).
    pub fn delete_occurrence(&mut self, uid: &str, occurrence_start: i64) -> bool {
        let Some(pos) = self.events.iter().position(|e| e.uid == uid) else {
            return false;
        };
        self.push_undo();
        let cal = self.events[pos].calendar.clone();
        self.mark(&cal);
        if !self.events[pos].exdates.contains(&occurrence_start) {
            self.events[pos].exdates.push(occurrence_start);
        }
        true
    }

    /// Ends a repeating series just before `occurrence_start` ("this and future events" deleted).
    pub fn truncate_series(&mut self, uid: &str, occurrence_start: i64) -> bool {
        let Some(pos) = self.events.iter().position(|e| e.uid == uid) else {
            return false;
        };
        if occurrence_start <= self.events[pos].start {
            return self.delete_event(uid);
        }
        self.push_undo();
        let cal = self.events[pos].calendar.clone();
        self.mark(&cal);
        if let Some(rule) = self.events[pos].rule.as_mut() {
            rule.until = Some(occurrence_start - 1);
            rule.count = None;
        }
        true
    }

    pub fn add_calendar(&mut self, name: &str, color: u8) -> String {
        self.push_undo();
        let ids: Vec<String> = self.calendars.iter().map(|c| c.id.clone()).collect();
        let id = unique_id(name, &ids);
        self.calendars.push(CalendarInfo {
            id: id.clone(),
            name: name.trim().to_string(),
            color: color % COLOR_SLOTS,
            visible: true,
        });
        self.mark(&id);
        id
    }

    pub fn rename_calendar(&mut self, id: &str, name: &str) {
        if let Some(c) = self.calendars.iter_mut().find(|c| c.id == id) {
            c.name = name.trim().to_string();
            self.mark(id);
        }
    }

    pub fn set_calendar_color(&mut self, id: &str, color: u8) {
        if let Some(c) = self.calendars.iter_mut().find(|c| c.id == id) {
            c.color = color % COLOR_SLOTS;
            self.mark(id);
        }
    }

    pub fn set_visible(&mut self, id: &str, visible: bool) {
        if let Some(c) = self.calendars.iter_mut().find(|c| c.id == id) {
            c.visible = visible;
            self.mark(id);
        }
    }

    /// Deletes a calendar and its events. The last calendar cannot be deleted.
    pub fn remove_calendar(&mut self, id: &str) -> bool {
        if self.calendars.len() <= 1 || !self.calendars.iter().any(|c| c.id == id) {
            return false;
        }
        self.push_undo();
        self.calendars.retain(|c| c.id != id);
        self.events.retain(|e| e.calendar != id);
        self.mark(id);
        true
    }

    /// Writes every changed calendar (and the list) to disk. Returns the first error, if any.
    pub fn save(&mut self) -> std::io::Result<()> {
        if self.dir.as_os_str().is_empty() || self.dirty.is_empty() {
            self.dirty.clear();
            return Ok(());
        }
        fs::create_dir_all(&self.dir)?;
        let dirty = std::mem::take(&mut self.dirty);
        let stamp = stamp_now();
        let mut result = Ok(());
        for id in &dirty {
            let path = self.dir.join(format!("{id}.ics"));
            match self.calendars.iter().find(|c| &c.id == id) {
                Some(c) => {
                    let evs: Vec<Event> = self
                        .events
                        .iter()
                        .filter(|e| &e.calendar == id)
                        .cloned()
                        .collect();
                    if let Err(e) = write_atomic(&path, &ics::write(&evs, &c.name, &stamp)) {
                        result = result.and(Err(e));
                    }
                }
                None => {
                    let _ = fs::remove_file(&path);
                    self.mtimes.remove(id);
                }
            }
            if let Some(t) = mtime(&path) {
                self.mtimes.insert(id.clone(), t);
            }
        }
        let conf = self.dir.join("calendars.conf");
        if let Err(e) = write_atomic(&conf, &format_calendars_conf(&self.calendars)) {
            result = result.and(Err(e));
        }
        if let Some(t) = mtime(&conf) {
            self.mtimes.insert("calendars.conf".to_string(), t);
        }
        result
    }

    /// The occurrences in `[from, to)` of every event in a visible calendar, sorted: all-day first, then by start.
    pub fn occurrences(&self, from: i64, to: i64) -> Vec<Occ> {
        let mut out = Vec::new();
        for e in &self.events {
            if !self.is_visible(&e.calendar) {
                continue;
            }
            for Occurrence { start, end } in expand(e, from, to) {
                out.push(Occ {
                    uid: e.uid.clone(),
                    calendar: e.calendar.clone(),
                    color: self.color_of(&e.calendar),
                    title: e.title.clone(),
                    location: e.location.clone(),
                    start,
                    end,
                    all_day: e.all_day,
                    recurring: e.rule.is_some(),
                });
            }
        }
        out.sort_by(|a, b| {
            (!a.all_day, a.start, &a.title, &a.uid).cmp(&(!b.all_day, b.start, &b.title, &b.uid))
        });
        out
    }

    /// Events whose title, place or notes contain `query` (case-insensitive), each shown at its next
    /// occurrence on or after `from` (or its last one when it is over), soonest first.
    pub fn search(&self, query: &str, from: i64, limit: usize) -> Vec<Occ> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let horizon = from + 400 * 86_400;
        let mut out = Vec::new();
        for e in &self.events {
            if !self.is_visible(&e.calendar) {
                continue;
            }
            let hit = e.title.to_lowercase().contains(&q)
                || e.location.to_lowercase().contains(&q)
                || e.notes.to_lowercase().contains(&q);
            if !hit {
                continue;
            }
            let upcoming = expand(e, from, horizon).into_iter().next();
            let shown = upcoming.unwrap_or(Occurrence {
                start: e.start,
                end: e.end,
            });
            out.push(Occ {
                uid: e.uid.clone(),
                calendar: e.calendar.clone(),
                color: self.color_of(&e.calendar),
                title: e.title.clone(),
                location: e.location.clone(),
                start: shown.start,
                end: shown.end,
                all_day: e.all_day,
                recurring: e.rule.is_some(),
            });
        }
        out.sort_by(|a, b| (a.start, &a.title).cmp(&(b.start, &b.title)));
        out.truncate(limit);
        out
    }
}

/// Alerts that came due in `(from, to]`: (uid, title, occurrence start, alert time).
pub fn due_alerts(store: &Store, from: i64, to: i64) -> Vec<(String, String, i64, i64)> {
    let mut out = Vec::new();
    for e in &store.events {
        let Some(min) = e.alarm_min else { continue };
        if !store.is_visible(&e.calendar) {
            continue;
        }
        let lead = i64::from(min) * 60;
        for o in expand(e, from + lead.min(0), to + lead.max(0) + 1) {
            let at = o.start - lead;
            if at > from && at <= to {
                out.push((e.uid.clone(), e.title.clone(), o.start, at));
            }
        }
    }
    out.sort_by_key(|a| (a.3, a.0.clone()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::civil::{to_secs, Date};
    use crate::model::{Freq, Rule};

    fn at(y: i32, m: u32, d: u32, h: u32, mi: u32) -> i64 {
        to_secs(Date::new(y, m, d), h, mi, 0)
    }
    fn tmp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "malva-cal-test-{}-{}-{}",
            name,
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&p);
        p
    }
    fn mem() -> Store {
        let mut s = Store::in_memory();
        s.calendars.push(CalendarInfo {
            id: "home".into(),
            name: "Home".into(),
            color: 0,
            visible: true,
        });
        s.calendars.push(CalendarInfo {
            id: "work".into(),
            name: "Work".into(),
            color: 2,
            visible: true,
        });
        s
    }

    #[test]
    fn read_only_open_writes_nothing() {
        let d = std::env::temp_dir().join(format!("malva-store-ro-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let st = Store::open_read_only(&d, 0);
        assert_eq!(st.calendars.len(), 1);
        assert!(!d.exists());
    }

    #[test]
    fn first_run_creates_home() {
        let dir = tmp("first");
        let st = Store::open(&dir, 0);
        assert_eq!(st.calendars.len(), 1);
        assert_eq!(st.calendars[0].id, "home");
        assert!(dir.join("calendars.conf").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_and_reopen() {
        let dir = tmp("save");
        let mut st = Store::open(&dir, 0);
        let mut e = Event::new(
            "",
            "home",
            "Dentist",
            at(2026, 12, 3, 9, 0),
            at(2026, 12, 3, 10, 0),
        );
        e.location = "Main St".into();
        e.alarm_min = Some(30);
        let uid = st.add_event(e);
        st.add_calendar("Work & Home", 3);
        st.save().unwrap();
        let again = Store::open(&dir, 0);
        assert_eq!(again.calendars.len(), 2);
        assert_eq!(again.calendars[1].id, "work-home");
        assert_eq!(again.calendars[1].color, 3);
        let ev = again.find(&uid).unwrap();
        assert_eq!(ev.title, "Dentist");
        assert_eq!(ev.alarm_min, Some(30));
        assert_eq!(ev.calendar, "home");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn foreign_ics_files_are_picked_up() {
        let dir = tmp("foreign");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("holidays.ics"),
            "BEGIN:VCALENDAR\nX-WR-CALNAME:Public holidays\nBEGIN:VEVENT\nUID:h1\nDTSTART;VALUE=DATE:20261225\nSUMMARY:Christmas\nEND:VEVENT\nEND:VCALENDAR\n",
        )
        .unwrap();
        let st = Store::open(&dir, 0);
        let c = st.calendars.iter().find(|c| c.id == "holidays").unwrap();
        assert_eq!(c.name, "Public holidays");
        assert_eq!(st.events.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn garbage_calendars_conf_is_survived() {
        let dir = tmp("garbage");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("calendars.conf"),
            "no tabs here\n\n\t\nhome\tHome\tnotanumber\t1\nhome\tDuplicate\t1\t1\n",
        )
        .unwrap();
        let st = Store::open(&dir, 0);
        assert_eq!(st.calendars.len(), 1);
        assert_eq!(st.calendars[0].name, "Home");
        assert_eq!(st.calendars[0].color, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn another_program_changing_a_file_is_noticed() {
        let dir = tmp("watch");
        let mut st = Store::open(&dir, 0);
        st.add_event(Event::new("", "home", "Mine", 1000, 2000));
        st.save().unwrap();
        assert!(!st.reload_if_changed());
        std::thread::sleep(std::time::Duration::from_millis(1100));
        fs::write(
            dir.join("home.ics"),
            "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:x\nDTSTART:20261201T090000\nSUMMARY:From the panel\nEND:VEVENT\nEND:VCALENDAR\n",
        )
        .unwrap();
        assert!(st.reload_if_changed());
        assert_eq!(st.events.len(), 1);
        assert_eq!(st.events[0].title, "From the panel");
        assert!(!st.reload_if_changed());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn undo_and_redo() {
        let mut st = mem();
        let uid = st.add_event(Event::new("", "home", "A", 0, 60));
        assert!(st.can_undo() && !st.can_redo());
        let mut changed = st.find(&uid).unwrap().clone();
        changed.title = "B".into();
        assert!(st.update_event(changed));
        assert_eq!(st.find(&uid).unwrap().title, "B");
        assert!(st.undo());
        assert_eq!(st.find(&uid).unwrap().title, "A");
        assert!(st.undo());
        assert!(st.find(&uid).is_none());
        assert!(!st.undo());
        assert!(st.redo() && st.redo());
        assert_eq!(st.find(&uid).unwrap().title, "B");
        assert!(!st.redo());
        // a new edit clears the redo stack
        st.undo();
        st.delete_event(&uid);
        assert!(!st.can_redo());
    }

    #[test]
    fn undo_is_written_to_disk_too() {
        let dir = tmp("undo");
        let mut st = Store::open(&dir, 0);
        let uid = st.add_event(Event::new("", "home", "A", 0, 60));
        st.save().unwrap();
        st.delete_event(&uid);
        st.save().unwrap();
        assert!(Store::open(&dir, 0).events.is_empty());
        st.undo();
        st.save().unwrap();
        assert_eq!(Store::open(&dir, 0).events.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn moving_an_event_to_another_calendar_updates_both_files() {
        let dir = tmp("move");
        let mut st = Store::open(&dir, 0);
        let work = st.add_calendar("Work", 1);
        let uid = st.add_event(Event::new("", "home", "Report", 0, 60));
        st.save().unwrap();
        let mut e = st.find(&uid).unwrap().clone();
        e.calendar = work.clone();
        st.update_event(e);
        st.save().unwrap();
        let again = Store::open(&dir, 0);
        assert_eq!(again.find(&uid).unwrap().calendar, "work");
        assert_eq!(again.events.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn deleting_a_calendar_removes_its_file_and_keeps_the_last_one() {
        let dir = tmp("delcal");
        let mut st = Store::open(&dir, 0);
        let work = st.add_calendar("Work", 1);
        st.add_event(Event::new("", &work, "x", 0, 60));
        st.save().unwrap();
        assert!(dir.join("work.ics").exists());
        assert!(st.remove_calendar(&work));
        st.save().unwrap();
        assert!(!dir.join("work.ics").exists());
        assert!(st.events.is_empty());
        assert!(!st.remove_calendar("home")); // the last one stays
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn occurrences_hide_hidden_calendars_and_sort() {
        let mut st = mem();
        st.add_event(Event::new(
            "a",
            "home",
            "Late",
            at(2026, 12, 1, 15, 0),
            at(2026, 12, 1, 16, 0),
        ));
        st.add_event(Event::new(
            "b",
            "home",
            "Early",
            at(2026, 12, 1, 8, 0),
            at(2026, 12, 1, 9, 0),
        ));
        st.add_event(Event::all_day(
            "c",
            "work",
            "Offsite",
            at(2026, 12, 1, 0, 0),
            1,
        ));
        let occ = st.occurrences(at(2026, 12, 1, 0, 0), at(2026, 12, 2, 0, 0));
        assert_eq!(
            occ.iter().map(|o| o.title.as_str()).collect::<Vec<_>>(),
            vec!["Offsite", "Early", "Late"]
        );
        assert_eq!(occ[0].color, 2);
        st.set_visible("work", false);
        assert_eq!(
            st.occurrences(at(2026, 12, 1, 0, 0), at(2026, 12, 2, 0, 0))
                .len(),
            2
        );
    }

    #[test]
    fn deleting_one_occurrence_or_the_future() {
        let mut st = mem();
        let mut e = Event::new(
            "s",
            "home",
            "Yoga",
            at(2026, 12, 1, 18, 0),
            at(2026, 12, 1, 19, 0),
        );
        e.rule = Some(Rule::simple(Freq::Daily));
        st.add_event(e);
        let range = (at(2026, 12, 1, 0, 0), at(2026, 12, 8, 0, 0));
        assert_eq!(st.occurrences(range.0, range.1).len(), 7);
        st.delete_occurrence("s", at(2026, 12, 3, 18, 0));
        assert_eq!(st.occurrences(range.0, range.1).len(), 6);
        st.truncate_series("s", at(2026, 12, 5, 18, 0));
        let left = st.occurrences(range.0, range.1);
        assert_eq!(left.len(), 3); // 1, 2, 4
        assert!(left.iter().all(|o| o.start < at(2026, 12, 5, 0, 0)));
        // truncating at the first occurrence deletes the series
        st.truncate_series("s", at(2026, 12, 1, 18, 0));
        assert!(st.find("s").is_none());
    }

    #[test]
    fn search_finds_title_place_and_notes() {
        let mut st = mem();
        let mut a = Event::new(
            "a",
            "home",
            "Team lunch",
            at(2026, 12, 10, 12, 0),
            at(2026, 12, 10, 13, 0),
        );
        a.location = "Cafe Luna".into();
        let mut b = Event::new(
            "b",
            "home",
            "Review",
            at(2026, 12, 2, 12, 0),
            at(2026, 12, 2, 13, 0),
        );
        b.notes = "bring the LUNCH menu".into();
        st.add_event(a);
        st.add_event(b);
        st.add_event(Event::new("c", "home", "Other", 0, 60));
        let r = st.search("lunch", at(2026, 12, 1, 0, 0), 10);
        assert_eq!(
            r.iter().map(|o| o.uid.as_str()).collect::<Vec<_>>(),
            vec!["b", "a"]
        );
        assert_eq!(st.search("luna", 0, 10).len(), 1);
        assert!(st.search("   ", 0, 10).is_empty());
        assert!(st.search("zzz", 0, 10).is_empty());
        assert_eq!(st.search("lunch", 0, 1).len(), 1);
    }

    #[test]
    fn search_shows_the_next_occurrence_of_a_series() {
        let mut st = mem();
        let mut e = Event::new(
            "s",
            "home",
            "Stand-up",
            at(2026, 1, 5, 9, 0),
            at(2026, 1, 5, 9, 15),
        );
        e.rule = Some(Rule::simple(Freq::Daily));
        st.add_event(e);
        let r = st.search("stand", at(2026, 12, 1, 12, 0), 5);
        assert_eq!(r[0].start, at(2026, 12, 2, 9, 0));
    }

    #[test]
    fn alerts_fire_once_in_their_window() {
        let mut st = mem();
        let mut e = Event::new(
            "a",
            "home",
            "Dentist",
            at(2026, 12, 3, 9, 0),
            at(2026, 12, 3, 10, 0),
        );
        e.alarm_min = Some(30);
        st.add_event(e);
        let due = due_alerts(&st, at(2026, 12, 3, 8, 20), at(2026, 12, 3, 8, 30));
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].2, at(2026, 12, 3, 9, 0));
        assert_eq!(due[0].3, at(2026, 12, 3, 8, 30));
        // the window is open at the start and closed at the end: the same alert is never reported twice
        assert!(due_alerts(&st, at(2026, 12, 3, 8, 30), at(2026, 12, 3, 8, 40)).is_empty());
        assert!(due_alerts(&st, at(2026, 12, 3, 8, 0), at(2026, 12, 3, 8, 29)).is_empty());
    }

    #[test]
    fn alerts_for_series_and_at_start() {
        let mut st = mem();
        let mut e = Event::new(
            "a",
            "home",
            "Stand-up",
            at(2026, 12, 1, 9, 0),
            at(2026, 12, 1, 9, 15),
        );
        e.rule = Some(Rule::simple(Freq::Daily));
        e.alarm_min = Some(0);
        st.add_event(e);
        let due = due_alerts(&st, at(2026, 12, 4, 8, 59), at(2026, 12, 4, 9, 0));
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].2, at(2026, 12, 4, 9, 0));
        assert_eq!(
            due_alerts(&st, at(2026, 12, 1, 0, 0), at(2026, 12, 8, 0, 0)).len(),
            7
        );
    }

    #[test]
    fn alert_a_day_before_crosses_midnight() {
        let mut st = mem();
        let mut e = Event::new(
            "a",
            "home",
            "Flight",
            at(2026, 12, 10, 6, 0),
            at(2026, 12, 10, 8, 0),
        );
        e.alarm_min = Some(1440);
        st.add_event(e);
        let due = due_alerts(&st, at(2026, 12, 9, 5, 59), at(2026, 12, 9, 6, 1));
        assert_eq!(due.len(), 1);
    }

    #[test]
    fn hidden_calendars_do_not_alert() {
        let mut st = mem();
        let mut e = Event::new("a", "work", "x", 10_000, 20_000);
        e.alarm_min = Some(0);
        st.add_event(e);
        st.set_visible("work", false);
        assert!(due_alerts(&st, 0, 100_000).is_empty());
    }

    #[test]
    fn events_in_unknown_calendars_go_to_the_first_one() {
        let mut st = mem();
        let uid = st.add_event(Event::new("", "nope", "x", 0, 60));
        assert_eq!(st.find(&uid).unwrap().calendar, "home");
    }

    #[test]
    fn uids_are_unique() {
        let a = new_uid();
        let b = new_uid();
        assert_ne!(a, b);
        assert!(a.ends_with("@malva"));
    }
}
