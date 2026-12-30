use smooth_core::i18n::tr;
use smooth_platform::vpn::{Target, Vpn};

pub(super) fn subtitle(v: &Vpn) -> &'static str {
    match v.target {
        Target::Proton if v.connected => "Connected · Opens Proton VPN",
        Target::Proton => "Not connected · Opens Proton VPN",
        Target::Login => "Not connected · Open Tailscale to sign in",
        Target::Unavailable => "Status unavailable · Opens Tailscale",
        _ if v.connected => tr("Connected"),
        _ => tr("Not connected"),
    }
}
