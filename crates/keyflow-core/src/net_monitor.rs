use std::time::Instant;
use tokio::net::TcpStream;

/// Zero-overhead native Windows network throughput monitor using Win32 `GetIfTable2`.
pub struct SystemNetMonitor {
    last_rx: u64,
    last_tx: u64,
    last_time: Instant,
    initialized: bool,
}

impl Default for SystemNetMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemNetMonitor {
    pub fn new() -> Self {
        let mut mon = Self {
            last_rx: 0,
            last_tx: 0,
            last_time: Instant::now(),
            initialized: false,
        };
        if let Some((rx, tx)) = read_system_interface_bytes() {
            mon.last_rx = rx;
            mon.last_tx = tx;
            mon.initialized = true;
        }
        mon
    }

    /// Returns `(download_bytes_per_sec, upload_bytes_per_sec)` across active non-loopback NICs.
    pub fn sample_bps(&mut self) -> (u64, u64) {
        let now = Instant::now();
        let Some((rx, tx)) = read_system_interface_bytes() else {
            return (0, 0);
        };

        if !self.initialized {
            self.last_rx = rx;
            self.last_tx = tx;
            self.last_time = now;
            self.initialized = true;
            return (0, 0);
        }

        let dt = now.duration_since(self.last_time).as_secs_f64();
        if dt < 0.05 {
            return (0, 0);
        }

        let drx = rx.saturating_sub(self.last_rx);
        let dtx = tx.saturating_sub(self.last_tx);
        self.last_rx = rx;
        self.last_tx = tx;
        self.last_time = now;

        let dl_bps = ((drx as f64) / dt).round() as u64;
        let ul_bps = ((dtx as f64) / dt).round() as u64;
        (dl_bps, ul_bps)
    }
}

#[cfg(windows)]
fn read_system_interface_bytes() -> Option<(u64, u64)> {
    use windows::Win32::Foundation::NO_ERROR;
    use windows::Win32::NetworkManagement::IpHelper::{
        FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2,
    };
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;

    const IF_TYPE_ETHERNET_CSMACD: u32 = 6;
    const IF_TYPE_IEEE80211: u32 = 71;
    const IF_TYPE_PPP: u32 = 23;
    const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
    const IF_TYPE_TUNNEL: u32 = 131;

    unsafe {
        let mut table_ptr: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table_ptr) != NO_ERROR || table_ptr.is_null() {
            return None;
        }

        let num_entries = (*table_ptr).NumEntries as usize;
        let rows: &[MIB_IF_ROW2] =
            std::slice::from_raw_parts((*table_ptr).Table.as_ptr(), num_entries);

        // Pass 1: Hardware non-filter NICs (Bit 0 = HardwareInterface, Bit 1 = FilterInterface == 0)
        let mut hw_rx: u64 = 0;
        let mut hw_tx: u64 = 0;

        for row in rows {
            if row.OperStatus != IfOperStatusUp {
                continue;
            }
            if row.Type == IF_TYPE_SOFTWARE_LOOPBACK || row.Type == IF_TYPE_TUNNEL {
                continue;
            }
            let flags = row.InterfaceAndOperStatusFlags._bitfield;
            let is_hardware = (flags & 0x01) != 0;
            let is_filter = (flags & 0x02) != 0;
            if is_hardware && !is_filter {
                hw_rx = hw_rx.saturating_add(row.InOctets);
                hw_tx = hw_tx.saturating_add(row.OutOctets);
            }
        }

        // Pass 2: If hardware pass yielded 0 (e.g. Hyper-V vSwitch, VPN, USB tethering),
        // take the highest-traffic non-filter Ethernet/Wi-Fi/PPP interface
        if hw_rx == 0 && hw_tx == 0 {
            let mut best_rx: u64 = 0;
            let mut best_tx: u64 = 0;
            for row in rows {
                if row.OperStatus != IfOperStatusUp {
                    continue;
                }
                let flags = row.InterfaceAndOperStatusFlags._bitfield;
                let is_filter = (flags & 0x02) != 0;
                if is_filter {
                    continue;
                }
                if matches!(
                    row.Type,
                    IF_TYPE_ETHERNET_CSMACD | IF_TYPE_IEEE80211 | IF_TYPE_PPP
                ) && (row.InOctets + row.OutOctets > best_rx + best_tx)
                {
                    best_rx = row.InOctets;
                    best_tx = row.OutOctets;
                }
            }
            hw_rx = best_rx;
            hw_tx = best_tx;
        }

        FreeMibTable(table_ptr as *const std::ffi::c_void);
        Some((hw_rx, hw_tx))
    }
}

#[cfg(not(windows))]
fn read_system_interface_bytes() -> Option<(u64, u64)> {
    None
}

/// Fast, non-blocking TCP RTT probe (no ICMP admin privileges required, zero console windows).
pub async fn measure_tcp_ping_ms() -> Option<u32> {
    let start = Instant::now();
    let res = tokio::time::timeout(
        std::time::Duration::from_millis(1200),
        TcpStream::connect("1.1.1.1:443"),
    )
    .await;
    match res {
        Ok(Ok(_stream)) => Some(start.elapsed().as_millis().max(1) as u32),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_system_net_monitor_initializes() {
        let mut mon = SystemNetMonitor::new();
        let (dl, ul) = mon.sample_bps();
        let _ = (dl, ul);
    }
}
