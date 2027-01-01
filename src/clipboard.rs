//! The clipboard history. A thread polls the clipboard (`wl-paste` on Wayland, `xclip` on X11); this module holds the list.
//! Copied text can be a password: the history stays in memory and is never written to disk.

use std::time::Duration;

use crate::sysutil;

pub const MAX_ITEMS: usize = 50;
/// Anything longer is not kept (a copied file's contents, say).
pub const MAX_BYTES: usize = 20_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clip {
    pub text: String,
    /// Local seconds when it was copied.
    pub time: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Code,
    Link,
    Text,
}

#[derive(Clone, Debug, Default)]
pub struct History {
    items: Vec<Clip>,
}

impl History {
    /// Remembers `text` as the newest entry (an older identical one moves up). False when it is empty, blank or too long.
    pub fn push(&mut self, text: &str, now: i64) -> bool {
        if text.trim().is_empty() || text.len() > MAX_BYTES {
            return false;
        }
        self.items.retain(|c| c.text != text);
        self.items.insert(
            0,
            Clip {
                text: text.to_string(),
                time: now,
            },
        );
        self.items.truncate(MAX_ITEMS);
        true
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

    /// The entries whose text contains `query` (case-insensitive), newest first.
    pub fn matching(&self, query: &str) -> Vec<&Clip> {
        let q = query.trim().to_lowercase();
        self.items
            .iter()
            .filter(|c| q.is_empty() || c.text.to_lowercase().contains(&q))
            .collect()
    }
}

/// What the row's icon is: a link, a bit of code, or plain text.
pub fn kind(text: &str) -> Kind {
    let t = text.trim();
    if (t.starts_with("http://") || t.starts_with("https://") || t.starts_with("www."))
        && !t.contains(char::is_whitespace)
    {
        return Kind::Link;
    }
    let code_marks = [
        "fn ", "let ", "();", "=>", "{", "};", "#include", "def ", "import ", "$ ", "sudo ",
        "cargo ", "git ", "&&", "--",
    ];
    if code_marks.iter().any(|m| t.contains(m)) {
        return Kind::Code;
    }
    Kind::Text
}

/// One line for the list: whitespace folded, newlines shown as spaces, cut at 80 characters.
pub fn title(text: &str) -> String {
    let one: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > 80 {
        format!("{}...", one.chars().take(80).collect::<String>().trim_end())
    } else {
        one
    }
}

/// Reads the clipboard's text, or `None` when it holds none (an image, say) or no tool is there.
pub fn read_text() -> Option<String> {
    let t = Duration::from_millis(700);
    let wayland = std::env::var_os("WAYLAND_DISPLAY")
        .map(|v| !v.is_empty())
        .unwrap_or(false);
    let out = if wayland {
        sysutil::run("wl-paste", &["--no-newline", "--type", "text/plain"], t)
    } else {
        sysutil::run("xclip", &["-o", "-selection", "clipboard"], t)
            .or_else(|| sysutil::run("xsel", &["-ob"], t))
    }?;
    out.success.then_some(out.stdout)
}

/// Puts `text` on the clipboard.
pub fn write_text(text: &str) -> bool {
    let t = Duration::from_millis(1500);
    let wayland = std::env::var_os("WAYLAND_DISPLAY")
        .map(|v| !v.is_empty())
        .unwrap_or(false);
    if wayland {
        sysutil::run_with_input("wl-copy", &[], text, t)
    } else {
        sysutil::run_with_input("xclip", &["-selection", "clipboard"], text, t)
            || sysutil::run_with_input("xsel", &["-ib"], text, t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_order_and_dedupe() {
        let mut h = History::default();
        assert!(h.push("one", 1));
        assert!(h.push("two", 2));
        assert!(h.push("one", 3));
        let all = h.matching("");
        assert_eq!(
            all.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(),
            ["one", "two"]
        );
        assert_eq!(all[0].time, 3);
        assert!(!h.push("   \n", 4));
        assert!(!h.push(&"x".repeat(MAX_BYTES + 1), 4));
        assert_eq!(h.len(), 2);
        h.clear();
        assert!(h.is_empty());
    }

    #[test]
    fn capped_and_searchable() {
        let mut h = History::default();
        for i in 0..(MAX_ITEMS + 5) {
            h.push(&format!("item {i}"), i as i64);
        }
        assert_eq!(h.len(), MAX_ITEMS);
        assert_eq!(h.matching("ITEM 54").len(), 1);
    }

    #[test]
    fn kinds_and_titles() {
        assert_eq!(kind("https://malvaos.org"), Kind::Link);
        assert_eq!(kind("see https://malvaos.org now"), Kind::Text);
        assert_eq!(kind("cargo build --release"), Kind::Code);
        assert_eq!(kind("fn main() { }"), Kind::Code);
        assert_eq!(kind("Meeting notes"), Kind::Text);
        assert_eq!(title("a\n  b\tc"), "a b c");
        assert!(title(&"word ".repeat(40)).ends_with("..."));
    }
}
