//! The music or video that is playing, through `playerctl` (any MPRIS player).

use std::time::Duration;

use crate::sysutil;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Media {
    pub player: String,
    pub playing: bool,
    pub title: String,
    pub artist: String,
}

/// The format we ask `playerctl metadata` for: player, status, artist, title, separated by tabs.
pub const FORMAT: &str = "{{playerName}}\t{{status}}\t{{artist}}\t{{title}}";

/// One player per line. A playing one is preferred over a paused one; stopped players are not shown.
pub fn parse(out: &str) -> Option<Media> {
    let mut best: Option<Media> = None;
    for l in out.lines() {
        let p: Vec<&str> = l.split('\t').collect();
        if p.len() < 4 {
            continue;
        }
        let playing = match p[1].trim() {
            "Playing" => true,
            "Paused" => false,
            _ => continue,
        };
        let m = Media {
            player: p[0].trim().into(),
            playing,
            artist: p[2].trim().into(),
            title: if p[3].trim().is_empty() {
                p[0].trim().into()
            } else {
                p[3].trim().into()
            },
        };
        if best
            .as_ref()
            .map(|b| !b.playing && m.playing)
            .unwrap_or(true)
        {
            best = Some(m);
        }
    }
    best
}

pub fn read() -> Option<Media> {
    let o = sysutil::run(
        "playerctl",
        &["-a", "metadata", "--format", FORMAT],
        Duration::from_millis(900),
    )?;
    parse(&o.stdout)
}

/// `play-pause`, `next` or `previous`, sent to the player that is shown.
pub fn command(player: &str, action: &str) -> Option<Vec<String>> {
    match action {
        "play-pause" | "next" | "previous" => Some(vec![
            "playerctl".into(),
            "-p".into(),
            player.into(),
            action.into(),
        ]),
        _ => None,
    }
}

pub fn control(player: &str, action: &str) {
    if let Some(c) = command(player, action) {
        let args: Vec<&str> = c[1..].iter().map(String::as_str).collect();
        let _ = sysutil::run(&c[0], &args, Duration::from_millis(900));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_the_player_that_is_playing() {
        let out = "firefox\tPaused\tSomeone\tA video\nspotify\tPlaying\tMalva Ensemble\tDusk Garden\nmpv\tStopped\t\t\n";
        let m = parse(out).unwrap();
        assert_eq!(
            (
                m.player.as_str(),
                m.playing,
                m.title.as_str(),
                m.artist.as_str()
            ),
            ("spotify", true, "Dusk Garden", "Malva Ensemble")
        );
        let only_paused = parse("firefox\tPaused\t\tA video\n").unwrap();
        assert!(!only_paused.playing);
        assert_eq!(parse("mpv\tStopped\t\t\n"), None);
        assert_eq!(parse(""), None);
    }

    #[test]
    fn a_missing_title_shows_the_player() {
        assert_eq!(parse("vlc\tPlaying\t\t\n").unwrap().title, "vlc");
    }

    #[test]
    fn commands_are_checked() {
        assert_eq!(
            command("spotify", "next").unwrap(),
            ["playerctl", "-p", "spotify", "next"]
        );
        assert_eq!(command("spotify", "rm -rf"), None);
    }
}
