use crate::model::{LinkMetrics, NeighborAp, WifiBand};
use std::fs;
use std::process::Command;
use std::time::Instant;

fn freq_to_channel_and_band(freq_mhz: f64) -> (i64, WifiBand) {
    let f = freq_mhz.round() as i64;
    if (2412..=2472).contains(&f) {
        let ch = (f - 2407) / 5;
        (ch, WifiBand::Ghz2_4)
    } else if f == 2484 {
        (14, WifiBand::Ghz2_4)
    } else if (5160..=5885).contains(&f) {
        let ch = (f - 5000) / 5;
        (ch, WifiBand::Ghz5)
    } else if (5955..=7115).contains(&f) {
        let ch = (f - 5950) / 5;
        (ch, WifiBand::Ghz6)
    } else {
        (0, WifiBand::Unknown)
    }
}

fn detect_wireless_iface() -> String {
    if let Ok(content) = fs::read_to_string("/proc/net/wireless") {
        for line in content.lines().skip(2) {
            if let Some((iface, _)) = line.trim().split_once(':') {
                let name = iface.trim();
                if !name.is_empty() {
                    return name.to_string();
                }
            }
        }
    }
    "wlan0".to_string()
}

fn proc_wireless_signal_noise(iface: &str) -> (Option<i64>, Option<i64>) {
    let Ok(content) = fs::read_to_string("/proc/net/wireless") else {
        return (None, None);
    };

    for line in content.lines().skip(2) {
        let Some((name, rest)) = line.trim().split_once(':') else {
            continue;
        };
        if name.trim() != iface {
            continue;
        }

        // Typical columns: status | link | level | noise | ...
        let cols: Vec<&str> = rest.split_whitespace().collect();
        let level = cols
            .get(2)
            .and_then(|s| s.trim_end_matches('.').parse::<f64>().ok())
            .map(|v| {
                if v > 0.0 && v <= 100.0 {
                    // Some drivers report percentage/offset; keep negative dBm as-is
                    (v as i64) - 100
                } else {
                    v.round() as i64
                }
            });
        let noise = cols
            .get(3)
            .and_then(|s| s.trim_end_matches('.').parse::<f64>().ok())
            .map(|v| {
                if v > 0.0 && v <= 100.0 {
                    (v as i64) - 100
                } else {
                    v.round() as i64
                }
            });
        return (level, noise);
    }

    (None, None)
}

pub fn poll_current_link() -> Option<LinkMetrics> {
    let iface = detect_wireless_iface();
    let (proc_rssi, proc_noise) = proc_wireless_signal_noise(&iface);

    let output = Command::new("iw")
        .args(["dev", &iface, "link"])
        .output()
        .ok()?;

    if !output.status.success() {
        let rssi = proc_rssi?;
        return Some(LinkMetrics {
            ssid: None,
            bssid: None,
            rssi_dbm: rssi,
            noise_dbm: proc_noise.unwrap_or(-95),
            channel: 0,
            band: WifiBand::Unknown,
            tx_rate_mbps: 0.0,
            timestamp: Instant::now(),
        });
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    if stdout.contains("Not connected") {
        return None;
    }

    let mut ssid: Option<String> = None;
    let mut bssid: Option<String> = None;
    let mut rssi_dbm: Option<i64> = proc_rssi;
    let mut channel: i64 = 0;
    let mut band = WifiBand::Unknown;
    let mut tx_rate_mbps: f64 = 0.0;

    for line in stdout.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Connected to ") {
            if let Some(mac) = rest.split_whitespace().next() {
                bssid = Some(mac.to_string());
            }
        } else if let Some(rest) = trimmed.strip_prefix("SSID:") {
            let val = rest.trim();
            if !val.is_empty() {
                ssid = Some(val.to_string());
            }
        } else if let Some(rest) = trimmed.strip_prefix("freq:") {
            if let Ok(mhz) = rest.trim().split_whitespace().next().unwrap_or("").parse::<f64>() {
                let (ch, b) = freq_to_channel_and_band(mhz);
                channel = ch;
                band = b;
            }
        } else if let Some(rest) = trimmed.strip_prefix("signal:") {
            if let Ok(val) = rest
                .trim()
                .split_whitespace()
                .next()
                .unwrap_or("")
                .parse::<f64>()
            {
                rssi_dbm = Some(val.round() as i64);
            }
        } else if let Some(rest) = trimmed.strip_prefix("tx bitrate:") {
            if let Ok(rate) = rest
                .trim()
                .split_whitespace()
                .next()
                .unwrap_or("")
                .parse::<f64>()
            {
                tx_rate_mbps = rate;
            }
        }
    }

    let rssi = rssi_dbm?;
    Some(LinkMetrics {
        ssid,
        bssid,
        rssi_dbm: rssi,
        noise_dbm: proc_noise.unwrap_or(-95),
        channel,
        band,
        tx_rate_mbps,
        timestamp: Instant::now(),
    })
}

fn parse_iw_scan(raw: &str) -> Vec<NeighborAp> {
    let mut results = Vec::new();
    let mut current_bssid: Option<String> = None;
    let mut current_ssid: Option<String> = None;
    let mut current_rssi: Option<i64> = None;
    let mut current_ch: i64 = 0;
    let mut current_band = WifiBand::Unknown;

    let flush = |bssid: &mut Option<String>,
                 ssid: &mut Option<String>,
                 rssi: &mut Option<i64>,
                 ch: &mut i64,
                 band: &mut WifiBand,
                 out: &mut Vec<NeighborAp>| {
        if let (Some(mac), Some(sig)) = (bssid.take(), rssi.take()) {
            out.push(NeighborAp {
                ssid: ssid.take(),
                bssid: mac,
                rssi_dbm: sig,
                channel: *ch,
                band: *band,
            });
        } else {
            *bssid = None;
            *ssid = None;
            *rssi = None;
        }
        *ch = 0;
        *band = WifiBand::Unknown;
    };

    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("BSS ") {
            flush(
                &mut current_bssid,
                &mut current_ssid,
                &mut current_rssi,
                &mut current_ch,
                &mut current_band,
                &mut results,
            );
            if let Some(mac) = rest.split([' ', '(']).next() {
                if !mac.trim().is_empty() {
                    current_bssid = Some(mac.trim().to_string());
                }
            }
        } else if let Some(rest) = trimmed.strip_prefix("freq:") {
            if let Ok(mhz) = rest.trim().split_whitespace().next().unwrap_or("").parse::<f64>() {
                let (ch, b) = freq_to_channel_and_band(mhz);
                current_ch = ch;
                current_band = b;
            }
        } else if let Some(rest) = trimmed.strip_prefix("signal:") {
            if let Ok(val) = rest
                .trim()
                .split_whitespace()
                .next()
                .unwrap_or("")
                .parse::<f64>()
            {
                current_rssi = Some(val.round() as i64);
            }
        } else if let Some(rest) = trimmed.strip_prefix("SSID:") {
            let val = rest.trim();
            if !val.is_empty() {
                current_ssid = Some(val.to_string());
            }
        }
    }

    flush(
        &mut current_bssid,
        &mut current_ssid,
        &mut current_rssi,
        &mut current_ch,
        &mut current_band,
        &mut results,
    );

    results
}

pub fn poll_neighbor_aps() -> Vec<NeighborAp> {
    let iface = detect_wireless_iface();

    if let Ok(out) = Command::new("iw").args(["dev", &iface, "scan", "dump"]).output() {
        if out.status.success() {
            let parsed = parse_iw_scan(&String::from_utf8_lossy(&out.stdout));
            if !parsed.is_empty() {
                return parsed;
            }
        }
    }

    if let Ok(out) = Command::new("iw").args(["dev", &iface, "scan"]).output() {
        if out.status.success() {
            return parse_iw_scan(&String::from_utf8_lossy(&out.stdout));
        }
    }

    Vec::new()
}