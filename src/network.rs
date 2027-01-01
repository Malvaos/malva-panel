//! Wi-Fi, Bluetooth and the mobile modem: what is there, what is on, and the commands that switch them.
//! `nmcli` (NetworkManager) and `bluetoothctl` (BlueZ) do the work; a missing program means that radio is absent.

use std::time::Duration;

use crate::sysutil;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Network {
    pub wifi_present: bool,
    pub wifi_on: bool,
    pub ssid: Option<String>,
    pub bluetooth_present: bool,
    pub bluetooth_on: bool,
    pub cellular_present: bool,
    pub cellular_on: bool,
}

impl Network {
    /// Airplane mode is on when there is at least one radio and every radio there is, is off.
    pub fn airplane(&self) -> bool {
        let any = self.wifi_present || self.bluetooth_present || self.cellular_present;
        any && !(self.wifi_present && self.wifi_on)
            && !(self.bluetooth_present && self.bluetooth_on)
            && !(self.cellular_present && self.cellular_on)
    }

    /// The bar's glyph: the Wi-Fi symbol, crossed out when the radio is off.
    pub fn wifi_glyph(&self) -> &'static str {
        if self.wifi_present && !self.wifi_on {
            "wifi-off"
        } else {
            "wifi"
        }
    }

    /// The accessible name of the Wi-Fi item.
    pub fn wifi_label(&self) -> String {
        match (&self.ssid, self.wifi_on) {
            (Some(s), true) => format!("Wi-Fi: {s}"),
            (None, true) => "Wi-Fi: not connected".into(),
            _ => "Wi-Fi is off".into(),
        }
    }
}

/// `nmcli -t -f WIFI,WWAN radio`: `enabled:disabled`.
pub fn parse_radio(out: &str) -> Option<(bool, bool)> {
    let line = out.lines().find(|l| l.contains(':'))?;
    let (w, m) = line.split_once(':')?;
    let state = |s: &str| match s.trim() {
        "enabled" => Some(true),
        "disabled" => Some(false),
        _ => None,
    };
    Some((state(w)?, state(m)?))
}

/// `nmcli -t -f TYPE device`: which kinds of device there are, as (wifi, modem).
pub fn parse_devices(out: &str) -> (bool, bool) {
    let mut wifi = false;
    let mut modem = false;
    for l in out.lines() {
        match l.trim() {
            "wifi" => wifi = true,
            "gsm" | "cdma" => modem = true,
            _ => {}
        }
    }
    (wifi, modem)
}

/// `nmcli -t -f ACTIVE,SSID dev wifi`: `yes:Home\:Net` (colons in names are escaped).
pub fn parse_ssid(out: &str) -> Option<String> {
    for l in out.lines() {
        if let Some(rest) = l.strip_prefix("yes:") {
            let s = rest.replace("\\:", ":").replace("\\\\", "\\");
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    None
}

/// `bluetoothctl show`: `Some(powered)`, or `None` when there is no controller.
pub fn parse_bluetooth(out: &str) -> Option<bool> {
    if out.contains("No default controller") || !out.contains("Controller") {
        return None;
    }
    let p = out
        .lines()
        .find_map(|l| l.trim().strip_prefix("Powered:"))?;
    Some(p.trim() == "yes")
}

pub fn read() -> Network {
    let t = Duration::from_millis(1500);
    let mut n = Network::default();
    if let Some(o) = sysutil::run("nmcli", &["-t", "-f", "TYPE", "device"], t) {
        let (w, m) = parse_devices(&o.stdout);
        n.wifi_present = w;
        n.cellular_present = m;
    }
    if let Some((w, m)) = sysutil::run("nmcli", &["-t", "-f", "WIFI,WWAN", "radio"], t)
        .and_then(|o| parse_radio(&o.stdout))
    {
        n.wifi_on = w;
        n.cellular_on = m;
    }
    if n.wifi_present && n.wifi_on {
        n.ssid = sysutil::run("nmcli", &["-t", "-f", "ACTIVE,SSID", "dev", "wifi"], t)
            .and_then(|o| parse_ssid(&o.stdout));
    }
    if let Some(on) =
        sysutil::run("bluetoothctl", &["show"], t).and_then(|o| parse_bluetooth(&o.stdout))
    {
        n.bluetooth_present = true;
        n.bluetooth_on = on;
    }
    n
}

/// What to run to switch a radio: groups of commands, each group tried in order until one succeeds.
/// `radio` is `wifi`, `bluetooth`, `cellular` or `airplane`.
pub fn set_commands(radio: &str, on: bool) -> Vec<Vec<Vec<String>>> {
    let c = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    let word = if on { "on" } else { "off" };
    match radio {
        "wifi" => vec![vec![c(&["nmcli", "radio", "wifi", word])]],
        "cellular" => vec![vec![c(&["nmcli", "radio", "wwan", word])]],
        "bluetooth" => vec![vec![c(&["bluetoothctl", "power", word])]],
        // "airplane on" switches the radios OFF
        "airplane" => {
            let radios_on = if on { "off" } else { "on" };
            vec![
                vec![
                    c(&["nmcli", "radio", "all", radios_on]),
                    c(&["rfkill", if on { "block" } else { "unblock" }, "all"]),
                ],
                vec![c(&["bluetoothctl", "power", radios_on])],
            ]
        }
        _ => Vec::new(),
    }
}

pub fn set(radio: &str, on: bool) {
    for group in set_commands(radio, on) {
        for cmd in group {
            let args: Vec<&str> = cmd[1..].iter().map(String::as_str).collect();
            if sysutil::run(&cmd[0], &args, Duration::from_millis(2500))
                .map(|o| o.success)
                .unwrap_or(false)
            {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nmcli_output() {
        assert_eq!(parse_radio("enabled:disabled\n"), Some((true, false)));
        assert_eq!(parse_radio("Error: NetworkManager is not running."), None);
        assert_eq!(
            parse_devices("wifi\nethernet\nloopback\ngsm\n"),
            (true, true)
        );
        assert_eq!(parse_devices("ethernet\n"), (false, false));
        assert_eq!(
            parse_ssid("no:Neighbour\nyes:Home\\:Net\n"),
            Some("Home:Net".to_string())
        );
        assert_eq!(parse_ssid("no:Neighbour\n"), None);
    }

    #[test]
    fn bluetoothctl_output() {
        assert_eq!(
            parse_bluetooth(
                "Controller AA:BB:CC:DD:EE:FF (public)\n\tPowered: yes\n\tDiscoverable: no\n"
            ),
            Some(true)
        );
        assert_eq!(
            parse_bluetooth("Controller AA:BB (public)\n\tPowered: no\n"),
            Some(false)
        );
        assert_eq!(parse_bluetooth("No default controller available\n"), None);
        assert_eq!(parse_bluetooth(""), None);
    }

    #[test]
    fn airplane_mode() {
        let mut n = Network {
            wifi_present: true,
            wifi_on: true,
            bluetooth_present: true,
            bluetooth_on: true,
            ..Default::default()
        };
        assert!(!n.airplane());
        assert_eq!(n.wifi_glyph(), "wifi");
        n.wifi_on = false;
        assert!(!n.airplane());
        assert_eq!(n.wifi_glyph(), "wifi-off");
        n.bluetooth_on = false;
        assert!(n.airplane());
        assert!(!Network::default().airplane());
        assert_eq!(n.wifi_label(), "Wi-Fi is off");
        n.wifi_on = true;
        n.ssid = Some("Home".into());
        assert_eq!(n.wifi_label(), "Wi-Fi: Home");
    }

    #[test]
    fn commands() {
        assert_eq!(
            set_commands("wifi", false)[0][0],
            ["nmcli", "radio", "wifi", "off"]
        );
        assert_eq!(set_commands("cellular", true)[0][0][2], "wwan");
        let on = set_commands("airplane", true);
        assert_eq!(on[0][0], ["nmcli", "radio", "all", "off"]);
        assert_eq!(on[0][1], ["rfkill", "block", "all"]);
        assert_eq!(on[1][0], ["bluetoothctl", "power", "off"]);
        let off = set_commands("airplane", false);
        assert_eq!(off[0][1], ["rfkill", "unblock", "all"]);
        assert!(set_commands("nonsense", true).is_empty());
    }
}
