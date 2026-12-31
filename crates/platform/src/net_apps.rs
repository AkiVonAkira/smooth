//! Which programs use the network. Read only while the panel of the network is open.
use smooth_core::stats::{by_traffic, NetApp};
use std::collections::{HashMap, HashSet};
use std::net::{Ipv4Addr, Ipv6Addr};
use std::time::{Duration, Instant};
use windows::Win32::NetworkManagement::IpHelper::*;

type Connection = (u32, u32, u32, u32);

#[derive(Default)]
pub struct Watch {
    was: HashMap<Connection, (u64, u64)>,
    at: Option<Instant>,
    /// Windows counts these because we asked, and goes on until it is told to stop.
    ours: HashSet<Connection>,
}
impl Drop for Watch {
    fn drop(&mut self) {
        for c in &self.ours {
            count(&row(c), false);
        }
    }
}

impl Watch {
    pub fn look(&mut self, most: usize) -> Vec<NetApp> {
        let now = Instant::now();
        if self.at.is_some_and(|t| now - t > Duration::from_secs(5)) {
            *self = Default::default();
        }
        let secs = self.at.replace(now).map(|t| (now - t).as_secs_f64()).filter(|s| *s > 0.05);
        let mut names: HashMap<u32, Option<String>> = HashMap::new();
        let mut name = |pid: u32| names.entry(pid).or_insert_with(|| crate::util::process_path(pid).filter(|_| pid != 0)).clone();
        let mut all: HashMap<String, NetApp> = HashMap::new();
        let mut add = |exe: String, down: f64, up: f64| {
            let a = all.entry(exe.to_lowercase()).or_insert_with(|| NetApp { exe, ..Default::default() });
            a.down += down;
            a.up += up;
            a.connections += 1;
        };
        let mut alive = HashSet::new();
        let mut seen = HashMap::with_capacity(self.was.len());
        for r in table::<MIB_TCPROW_OWNER_PID>(2).into_iter().filter(|r| r.dwState == MIB_TCP_STATE_ESTAB.0 as u32) {
            let to = Ipv4Addr::from(r.dwRemoteAddr.to_ne_bytes());
            if to.is_loopback() || to.is_unspecified() {
                continue;
            }
            let Some(exe) = name(r.dwOwningPid) else { continue };
            let key = (r.dwLocalAddr, r.dwLocalPort, r.dwRemoteAddr, r.dwRemotePort);
            let (mut down, mut up) = (0.0, 0.0);
            alive.insert(key);
            if let Some(count) = bytes(&key, &mut self.ours) {
                if let (Some(s), Some(was)) = (secs, self.was.get(&key)) {
                    (down, up) = (count.0.saturating_sub(was.0) as f64 / s, count.1.saturating_sub(was.1) as f64 / s);
                }
                seen.insert(key, count);
            }
            add(exe, down, up);
        }
        for r in table::<MIB_TCP6ROW_OWNER_PID>(23).into_iter().filter(|r| r.dwState == MIB_TCP_STATE_ESTAB.0 as u32) {
            let to = Ipv6Addr::from(r.ucRemoteAddr);
            if !to.is_loopback() && !to.is_unspecified() {
                if let Some(exe) = name(r.dwOwningPid) {
                    add(exe, 0.0, 0.0);
                }
            }
        }
        self.was = seen;
        self.ours.retain(|c| alive.contains(c));
        let mut out: Vec<_> = all.into_values().collect();
        by_traffic(&mut out);
        out.truncate(most);
        out
    }
}

/// `T` is the row of the table for that address family: 2 for IPv4, 23 for IPv6.
fn table<T: Copy>(family: u32) -> Vec<T> {
    let mut size = 0u32;
    unsafe {
        GetExtendedTcpTable(None, &mut size, false, family, TCP_TABLE_OWNER_PID_CONNECTIONS, 0);
        // More of them may have come meanwhile.
        let mut buf = vec![0u32; size as usize / 4 + 256];
        size = buf.len() as u32 * 4;
        if GetExtendedTcpTable(Some(buf.as_mut_ptr() as _), &mut size, false, family, TCP_TABLE_OWNER_PID_CONNECTIONS, 0) != 0 {
            return vec![];
        }
        let most = (buf.len() - 1) * 4 / size_of::<T>();
        std::slice::from_raw_parts(buf.as_ptr().add(1) as *const T, (buf[0] as usize).min(most)).to_vec()
    }
}

fn row(c: &Connection) -> MIB_TCPROW_LH {
    MIB_TCPROW_LH { Anonymous: MIB_TCPROW_LH_0 { dwState: MIB_TCP_STATE_ESTAB.0 as u32 }, dwLocalAddr: c.0, dwLocalPort: c.1, dwRemoteAddr: c.2, dwRemotePort: c.3 }
}
fn count(row: &MIB_TCPROW_LH, on: bool) -> bool {
    let how = TCP_ESTATS_DATA_RW_v0 { EnableCollection: on };
    unsafe { SetPerTcpConnectionEStats(row, TcpConnectionEstatsData, std::slice::from_raw_parts(&how as *const _ as *const u8, size_of_val(&how)), 0, 0) == 0 }
}
/// Windows counts them for an administrator only, and only from the moment somebody has asked.
fn bytes(of: &Connection, ours: &mut HashSet<Connection>) -> Option<(u64, u64)> {
    let row = &row(of);
    let (mut how, mut count) = (TCP_ESTATS_DATA_RW_v0::default(), TCP_ESTATS_DATA_ROD_v0::default());
    unsafe {
        let a = std::slice::from_raw_parts_mut(&mut how as *mut _ as *mut u8, size_of_val(&how));
        let b = std::slice::from_raw_parts_mut(&mut count as *mut _ as *mut u8, size_of_val(&count));
        if GetPerTcpConnectionEStats(row, TcpConnectionEstatsData, Some(a), 0, None, 0, Some(b), 0) != 0 {
            return None;
        }
        if !how.EnableCollection {
            if self::count(row, true) {
                ours.insert(*of);
            }
            return None;
        }
    }
    Some((count.DataBytesIn, count.DataBytesOut))
}
