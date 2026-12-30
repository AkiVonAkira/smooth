use crate::net::Net;
use crate::util::{open, reg_text, text};
use crate::vpn::Vpn;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_ROW2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Target {
    #[default]
    Windows,
    Tailscale,
    Starting,
    Login,
    Approval,
    Unavailable,
    Proton,
}

#[derive(Debug, PartialEq)]
enum Action {
    Profile,
    Cli(&'static str),
    Tray,
    Launcher,
    Wait,
}

impl Target {
    fn action(self, on: bool) -> Action {
        match self {
            Self::Windows => Action::Profile,
            Self::Tailscale => Action::Cli(if on { "up" } else { "down" }),
            Self::Starting => Action::Wait,
            Self::Login | Self::Approval | Self::Unavailable => Action::Tray,
            Self::Proton => Action::Launcher,
        }
    }

    pub fn opens_app(self) -> bool {
        matches!(self.action(true), Action::Launcher | Action::Tray)
    }
}

impl Vpn {
    pub fn app(target: Target, connected: bool) -> Self {
        let name = if target == Target::Proton { "Proton VPN" } else { "Tailscale" };
        Self { name: name.into(), target, connected }
    }

    pub(crate) fn switch(&self, on: bool) -> bool {
        match self.target.action(on) {
            Action::Profile => crate::vpn::switch(&self.name, on),
            Action::Wait => false,
            Action::Launcher => open(&proton().to_string_lossy()),
            Action::Tray => open_tray(),
            Action::Cli(arg) => {
                let done = tailscale(&[arg], 10).is_some();
                if !done {
                    open_tray();
                }
                done
            }
        }
    }
}

impl Net {
    pub(crate) fn begin_vpn(&mut self, row: &Vpn, on: bool) -> bool {
        if self.dialing.is_some() || row.target == Target::Starting || !self.vpns.contains(row) {
            return false;
        }
        self.dialing = Some((row.clone(), on));
        true
    }
}

fn program_files() -> PathBuf {
    std::env::var_os("ProgramFiles").map(PathBuf::from).filter(|path| path.is_absolute()).unwrap_or_else(|| PathBuf::from(r"C:\Program Files"))
}

fn proton() -> PathBuf {
    program_files().join(r"Proton\VPN\ProtonVPN.Launcher.exe")
}

fn cli() -> PathBuf {
    reg_text(HKEY_LOCAL_MACHINE, r"SOFTWARE\Tailscale IPN", "")
        .map(|dir| PathBuf::from(dir).join("tailscale.exe"))
        .filter(|path| path.is_absolute() && path.is_file())
        .unwrap_or_else(|| program_files().join(r"Tailscale\tailscale.exe"))
}

fn open_tray() -> bool {
    open(&cli().with_file_name("tailscale-ipn.exe").to_string_lossy())
}

fn tailscale(args: &[&str], seconds: u64) -> Option<Vec<u8>> {
    crate::ask::output(&cli(), args, Duration::from_secs(seconds), 1 << 20)
}

fn status() -> Option<Vec<u8>> {
    tailscale(&["status", "--json", "--peers=false"], 3)
}

#[derive(serde::Deserialize)]
struct Status {
    #[serde(rename = "BackendState")]
    state: String,
}

fn parse(json: &[u8]) -> Vpn {
    let state = serde_json::from_slice::<Status>(json).ok().map(|s| s.state);
    let target = match state.as_deref() {
        Some("NeedsLogin") => Target::Login,
        Some("NeedsMachineAuth") => Target::Approval,
        Some("Starting") => Target::Starting,
        Some("Running" | "Stopped") => Target::Tailscale,
        _ => Target::Unavailable,
    };
    Vpn::app(target, state.as_deref() == Some("Running"))
}

fn is_proton(up: bool, name: &str, description: &str) -> bool {
    up && [name, description].iter().any(|s| s.to_ascii_lowercase().replace([' ', '-', '_'], "").contains("protonvpn"))
}

fn proton_connected() -> bool {
    let mut table = std::ptr::null_mut();
    unsafe {
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return false;
        }
        let rows = std::slice::from_raw_parts((&raw const (*table).Table).cast::<MIB_IF_ROW2>(), (*table).NumEntries as usize);
        let connected = rows.iter().any(|row| is_proton(row.OperStatus == IfOperStatusUp, &text(&row.Alias), &text(&row.Description)));
        FreeMibTable(table.cast());
        connected
    }
}

#[derive(Default)]
pub struct Apps {
    next: Option<Instant>,
    rows: Vec<Vpn>,
}

impl Apps {
    pub(crate) fn append(&mut self, rows: &mut Vec<Vpn>) {
        if self.next.is_none_or(|next| Instant::now() >= next) {
            self.rows.clear();
            if cli().is_file() {
                self.rows.push(parse(&status().unwrap_or_default()));
            }
            if proton().is_file() {
                self.rows.push(Vpn::app(Target::Proton, proton_connected()));
            }
            self.next = Some(Instant::now() + Duration::from_secs(15));
        }
        rows.extend_from_slice(&self.rows);
    }

    pub(crate) fn deadline(&self, watching: bool) -> Option<Instant> {
        self.next.filter(|_| watching && !self.rows.is_empty())
    }

    pub(crate) fn finish(&mut self, dialing: Option<(Vpn, bool)>, done: bool) {
        let Some((row, on)) = dialing else { return };
        if row.target == Target::Windows && !done {
            open(crate::vpn::PAGE);
        } else if row.target == Target::Tailscale && done {
            if let Some(cached) = self.rows.iter_mut().find(|r| r.target == Target::Tailscale) {
                cached.connected = on;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tailscale_status() {
        assert_eq!(parse(br#"{"BackendState":"Running"}"#), Vpn::app(Target::Tailscale, true));
        assert_eq!(parse(br#"{"BackendState":"Stopped"}"#), Vpn::app(Target::Tailscale, false));
        assert_eq!(parse(br#"{"BackendState":"NeedsLogin"}"#), Vpn::app(Target::Login, false));
        assert_eq!(parse(b"garbage"), Vpn::app(Target::Unavailable, false));
    }

    #[test]
    fn starting_waits_and_approval_opens_the_tray() {
        let row = parse(br#"{"BackendState":"Starting"}"#);
        let mut net = Net { vpns: vec![row.clone()], ..Net::default() };
        assert!(!net.begin_vpn(&row, true));
        assert_eq!(row.target.action(true), Action::Wait);
        let approval = parse(br#"{"BackendState":"NeedsMachineAuth"}"#);
        assert_eq!(approval.target, Target::Approval);
        assert_eq!(approval.target.action(true), Action::Tray);
    }

    #[test]
    fn proton_requires_an_up_adapter_with_its_name() {
        assert!(is_proton(true, "ProtonVPN", "WireGuard Tunnel"));
        assert!(is_proton(true, "Ethernet", "Proton VPN TUN"));
        assert!(!is_proton(false, "ProtonVPN", "WireGuard Tunnel"));
        assert!(!is_proton(true, "Tailscale", "Tailscale Tunnel"));
        assert!(!is_proton(true, "VPN", "WireGuard Tunnel"));
    }

    #[test]
    fn vpn_clicks_follow_the_provider() {
        assert_eq!(Target::Tailscale.action(true), Action::Cli("up"));
        assert_eq!(Target::Tailscale.action(false), Action::Cli("down"));
        assert_eq!(Target::Login.action(true), Action::Tray);
        for on in [true, false] {
            assert_eq!(Target::Proton.action(on), Action::Launcher);
            let profile = Vpn { name: "Tailscale".into(), ..Vpn::default() };
            assert_eq!(profile.target.action(on), Action::Profile);
        }
    }

    #[test]
    fn only_one_switch_can_run_at_a_time() {
        let row = Vpn::app(Target::Tailscale, false);
        let other = Vpn { name: "Home".into(), ..Vpn::default() };
        let mut net = Net { vpns: vec![row.clone(), other.clone()], ..Net::default() };
        assert!(net.begin_vpn(&row, true));
        assert!(!net.begin_vpn(&row, false));
        assert!(!net.begin_vpn(&other, true));
        assert_eq!(net.dialing.take(), Some((row.clone(), true)));
        net.vpns[0].connected = true;
        assert!(!net.begin_vpn(&row, true));
        assert!(net.begin_vpn(&other, true));
    }

    #[test]
    fn an_early_wake_keeps_the_same_deadline() {
        let next = Instant::now() + Duration::from_secs(15);
        let mut apps = Apps { next: Some(next), rows: vec![Vpn::app(Target::Tailscale, false)] };
        apps.append(&mut vec![]);
        assert_eq!(apps.deadline(true), Some(next));
        assert_eq!(apps.deadline(false), None);
    }

    #[test]
    fn a_switch_updates_the_row_without_another_status_process() {
        let mut apps = Apps { next: Some(Instant::now() + Duration::from_secs(15)), rows: vec![Vpn::app(Target::Tailscale, false)] };
        apps.finish(Some((apps.rows[0].clone(), true)), true);
        let mut rows = vec![Vpn { name: "Tailscale".into(), ..Vpn::default() }];
        apps.append(&mut rows);
        assert!(!rows[0].connected);
        assert_eq!(rows[1], Vpn::app(Target::Tailscale, true));
    }

    #[test]
    #[ignore = "requires an installed Tailscale client"]
    fn probe_backend() {
        let json = status().unwrap();
        println!("{}", serde_json::from_slice::<Status>(&json).unwrap().state);
    }
}
