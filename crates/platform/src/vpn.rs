pub use crate::vpn_apps::{Apps, Target};
use windows::core::{Interface, Result};
use windows::Networking::Vpn::*;

pub const PAGE: &str = "ms-settings:network-vpn";

#[derive(Clone, Debug, PartialEq)]
pub struct Vpn {
    pub target: Target,
    pub connected: bool,
}

fn profiles() -> Result<(VpnManagementAgent, Vec<IVpnProfile>)> {
    let a = VpnManagementAgent::new()?;
    let all = a.GetProfilesAsync()?.join()?.into_iter().collect();
    Ok((a, all))
}
pub fn list(apps: &mut Apps, refresh: impl FnOnce(u64)) -> Vec<Vpn> {
    let one = |p: &IVpnProfile| {
        // Those of apps from the Store have a type of their own.
        let state = p.cast::<VpnNativeProfile>().and_then(|p| p.ConnectionStatus()).or_else(|_| p.cast::<VpnPlugInProfile>()?.ConnectionStatus());
        Some(Vpn { target: Target::Windows(p.ProfileName().ok()?.to_string()), connected: state == Ok(VpnManagementConnectionStatus::Connected) })
    };
    let mut rows = profiles().map_or(vec![], |(_, all)| all.iter().filter_map(one).collect());
    apps.append(&mut rows, refresh);
    rows
}
/// Whether that worked. It can take long, and somebody may have to approve it on a phone.
pub fn switch(target: &Target, on: bool) -> bool {
    target.switch(on, switch_profile)
}

fn switch_profile(name: &str, on: bool) -> bool {
    let done = || {
        let (a, all) = profiles().ok()?;
        let p = all.into_iter().find(|p| p.ProfileName().is_ok_and(|n| n == name))?;
        let a = if on { a.ConnectProfileAsync(&p) } else { a.DisconnectProfileAsync(&p) };
        a.ok()?.join().ok()
    };
    done() == Some(VpnManagementErrorStatus::Ok)
}
