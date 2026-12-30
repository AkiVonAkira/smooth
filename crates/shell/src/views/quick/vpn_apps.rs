use crate::state::Act;
use smooth_core::i18n::tr;
use smooth_platform::vpn::{Target, Vpn};

pub(super) fn row(v: &Vpn, dialing: Option<&(Vpn, bool)>) -> (&'static str, Option<Act>) {
    if let Some((active, on)) = dialing {
        if active.name == v.name && active.target == v.target && !active.target.opens_app() {
            return (super::under_way(*on), None);
        }
    }
    let subtitle = match v.target {
        Target::Starting => return (tr("Connecting…"), None),
        Target::Approval => "Device approval needed · Opens Tailscale",
        Target::Proton if v.connected => "Connected · Opens Proton VPN",
        Target::Proton => "Not connected · Opens Proton VPN",
        Target::Login => "Not connected · Open Tailscale to sign in",
        Target::Unavailable => "Status unavailable · Opens Tailscale",
        _ if v.connected => tr("Connected"),
        _ => tr("Not connected"),
    };
    (subtitle, dialing.is_none().then(|| Act::Vpn(v.clone(), !v.connected)))
}
