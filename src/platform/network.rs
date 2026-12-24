use std::{collections::HashMap, time::Instant};

type Counters = HashMap<u64, (u64, u64)>;

#[derive(Default)]
pub struct NetReader {
    previous: Option<(Instant, Counters)>,
}

impl NetReader {
    pub fn rates(&mut self) -> Option<(f32, f32)> {
        let counters = interface_counters()?;
        self.sample(Instant::now(), counters)
    }

    fn sample(&mut self, now: Instant, counters: Counters) -> Option<(f32, f32)> {
        let previous = self.previous.replace((now, counters));
        let (last_time, last_counters) = previous?;
        let seconds = now.duration_since(last_time).as_secs_f64();
        if seconds == 0.0 {
            return None;
        }
        let mut rx = 0_u64;
        let mut tx = 0_u64;
        for (id, &(new_rx, new_tx)) in &self.previous.as_ref()?.1 {
            if let Some(&(old_rx, old_tx)) = last_counters.get(id) {
                rx = rx.saturating_add(new_rx.saturating_sub(old_rx));
                tx = tx.saturating_add(new_tx.saturating_sub(old_tx));
            }
        }
        let megabytes_per_second = |bytes| (bytes as f64 / seconds / 1_000_000.0) as f32;
        Some((megabytes_per_second(rx), megabytes_per_second(tx)))
    }
}

#[cfg(windows)]
fn interface_counters() -> Option<Counters> {
    use std::{ptr, slice};
    use windows_sys::Win32::NetworkManagement::{
        IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2},
        Ndis::IfOperStatusUp,
    };
    const SOFTWARE_LOOPBACK: u32 = 24;
    let mut table: *mut MIB_IF_TABLE2 = ptr::null_mut();
    unsafe {
        if GetIfTable2(&mut table) != 0 || table.is_null() {
            return None;
        }
        let rows = slice::from_raw_parts(
            ptr::addr_of!((*table).Table).cast::<MIB_IF_ROW2>(),
            (*table).NumEntries as usize,
        );
        let counters = rows
            .iter()
            .filter(|row| row.OperStatus == IfOperStatusUp && row.Type != SOFTWARE_LOOPBACK)
            .map(|row| (row.InterfaceLuid.Value, (row.InOctets, row.OutOctets)))
            .collect();
        FreeMibTable(table.cast());
        Some(counters)
    }
}

#[cfg(target_os = "linux")]
fn interface_counters() -> Option<Counters> {
    use std::os::unix::fs::MetadataExt;
    // Solo adaptadores físicos: una VPN o un contenedor contarían dos veces el mismo tráfico.
    let adapters = std::fs::read_dir("/sys/class/net").ok()?.flatten();
    let counters = adapters.filter(|adapter| adapter.path().join("device").exists());
    Some(
        counters
            .filter_map(|adapter| {
                let path = adapter.path();
                let bytes = |name: &str| {
                    let value = std::fs::read_to_string(path.join("statistics").join(name));
                    value.ok()?.trim().parse().ok()
                };
                let id = path.metadata().ok()?.ino();
                Some((id, (bytes("rx_bytes")?, bytes("tx_bytes")?)))
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn rates_preserve_small_transfers_and_ignore_new_interface_totals() {
        let now = Instant::now();
        let mut reader = NetReader::default();
        let base = u64::from(u32::MAX);
        assert_eq!(reader.sample(now, [(1, (base, base))].into()), None);
        assert_eq!(
            reader.sample(
                now + Duration::from_secs(2),
                [(1, (base + 250_000, base + 500_000)), (2, (base, base))].into()
            ),
            Some((0.125, 0.25))
        );
    }
}
