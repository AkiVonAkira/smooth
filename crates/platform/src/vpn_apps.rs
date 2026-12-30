use crate::util::{open, reg_text, text};
use crate::vpn::Vpn;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_ROW2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Windows(String),
    Tailscale,
    Login,
    Unavailable,
    Proton,
}

#[derive(Debug, PartialEq)]
enum Action<'a> {
    Profile(&'a str, bool),
    Cli(&'a str),
    Tray,
    Launcher,
}

impl Target {
    pub fn name(&self) -> &str {
        match self {
            Self::Windows(name) => name,
            Self::Proton => "Proton VPN",
            _ => "Tailscale",
        }
    }

    fn action(&self, on: bool) -> Action<'_> {
        match self {
            Self::Windows(name) => Action::Profile(name, on),
            Self::Tailscale => Action::Cli(if on { "up" } else { "down" }),
            Self::Login | Self::Unavailable => Action::Tray,
            Self::Proton => Action::Launcher,
        }
    }

    pub fn opens_app(&self) -> bool {
        matches!(self.action(true), Action::Launcher | Action::Tray)
    }

    pub(crate) fn switch(&self, on: bool, profile: impl FnOnce(&str, bool) -> bool) -> bool {
        match self.action(on) {
            Action::Profile(name, on) => profile(name, on),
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

fn program_files() -> PathBuf {
    std::env::var_os("ProgramFiles").map_or_else(|| PathBuf::from(r"C:\Program Files"), PathBuf::from)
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
    let mut child = Command::new(cli()).args(args).creation_flags(CREATE_NO_WINDOW.0).stdin(Stdio::null()).stderr(Stdio::null()).stdout(Stdio::piped()).spawn().ok()?;
    let mut pipe = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut bytes = vec![];
        pipe.read_to_end(&mut bytes).ok()?;
        Some(bytes)
    });
    let until = Instant::now() + Duration::from_secs(seconds);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return reader.join().ok()?,
            Ok(Some(_)) => return None,
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(25)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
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
        Some("Running" | "Stopped" | "Starting") => Target::Tailscale,
        _ => Target::Unavailable,
    };
    Vpn { target, connected: state.as_deref() == Some("Running") }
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
    pub(crate) fn append(&mut self, rows: &mut Vec<Vpn>, refresh: impl FnOnce(u64)) {
        const INTERVAL_MS: u64 = 15_000;
        if self.next.is_none_or(|next| Instant::now() >= next) {
            self.rows.clear();
            if cli().is_file() {
                self.rows.push(parse(&tailscale(&["status", "--json"], 3).unwrap_or_default()));
            }
            if proton().is_file() {
                self.rows.push(Vpn { target: Target::Proton, connected: proton_connected() });
            }
            self.next = Some(Instant::now() + Duration::from_millis(INTERVAL_MS));
            if !self.rows.is_empty() {
                refresh(INTERVAL_MS);
            }
        }
        rows.extend_from_slice(&self.rows);
    }

    pub(crate) fn switched(&mut self, on: bool) {
        if let Some(row) = self.rows.iter_mut().find(|r| r.target == Target::Tailscale) {
            row.connected = on;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tailscale_status() {
        assert_eq!(parse(br#"{"BackendState":"Running"}"#), Vpn { target: Target::Tailscale, connected: true });
        assert_eq!(parse(br#"{"BackendState":"Stopped"}"#), Vpn { target: Target::Tailscale, connected: false });
        assert_eq!(parse(br#"{"BackendState":"NeedsLogin"}"#), Vpn { target: Target::Login, connected: false });
        assert_eq!(parse(b"garbage"), Vpn { target: Target::Unavailable, connected: false });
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
            assert!(Target::Windows("Tailscale".into()).switch(on, |name, connect| name == "Tailscale" && connect == on));
        }
    }

    #[test]
    fn a_switch_updates_the_row_without_another_status_process() {
        let mut apps = Apps { next: Some(Instant::now() + Duration::from_secs(15)), rows: vec![Vpn { target: Target::Tailscale, connected: false }] };
        apps.switched(true);
        let mut rows = vec![Vpn { target: Target::Windows("Tailscale".into()), connected: false }];
        apps.append(&mut rows, |_| panic!("unexpected refresh"));
        assert!(!rows[0].connected);
        assert_eq!(rows[1], Vpn { target: Target::Tailscale, connected: true });
    }

    #[test]
    #[ignore = "requires an installed Tailscale client"]
    fn probe_backend() {
        let json = tailscale(&["status", "--json"], 3).unwrap();
        println!("{}", serde_json::from_slice::<Status>(&json).unwrap().state);
    }
}
