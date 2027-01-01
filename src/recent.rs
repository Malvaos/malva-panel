//! Recent Items: the files the person opened lately, from the desktop's `recently-used.xbel`.

use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recent {
    pub path: PathBuf,
    /// The file's name, for the menu.
    pub name: String,
}

pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!("{name}=\"");
    let start = tag.find(&key)? + key.len();
    let end = tag[start..].find('"')? + start;
    Some(&tag[start..end])
}

/// `<bookmark href="file:///home/me/a%20b.txt" ... modified="2026-11-30T09:12:00Z">`: newest first, local files only.
pub fn parse_xbel(text: &str) -> Vec<(PathBuf, String)> {
    let mut v: Vec<(PathBuf, String)> = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("<bookmark ") {
        let tag_end = rest[i..].find('>').map(|e| i + e).unwrap_or(rest.len());
        let tag = &rest[i..tag_end];
        if let Some(href) = attr(tag, "href").and_then(|h| h.strip_prefix("file://")) {
            let modified = attr(tag, "modified")
                .or_else(|| attr(tag, "visited"))
                .unwrap_or("")
                .to_string();
            v.push((PathBuf::from(percent_decode(href)), modified));
        }
        rest = &rest[tag_end.min(rest.len())..];
    }
    v.sort_by(|a, b| b.1.cmp(&a.1));
    v
}

/// The newest `limit` files that still exist.
pub fn read(limit: usize) -> Vec<Recent> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share"));
    let text = fs::read_to_string(base.join("recently-used.xbel")).unwrap_or_default();
    parse_xbel(&text)
        .into_iter()
        .filter(|(p, _)| p.exists())
        .take(limit)
        .map(|(p, _)| Recent {
            name: p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
            path: p,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoding() {
        assert_eq!(percent_decode("a%20b%C3%A9.txt"), "a bé.txt");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz"), "%zz");
    }

    #[test]
    fn xbel_newest_first_and_only_files() {
        let x = r#"<?xml version="1.0"?>
<xbel version="1.0"><bookmark href="file:///home/me/old.txt" added="2026-01-01T00:00:00Z" modified="2026-01-02T00:00:00Z" visited="x"><info/></bookmark>
<bookmark href="file:///home/me/My%20Report.odt" modified="2026-11-30T09:12:00Z"></bookmark>
<bookmark href="https://example.org/page" modified="2026-12-01T00:00:00Z"></bookmark></xbel>"#;
        let v = parse_xbel(x);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].0, PathBuf::from("/home/me/My Report.odt"));
        assert_eq!(v[1].0, PathBuf::from("/home/me/old.txt"));
        assert!(parse_xbel("").is_empty());
    }
}
