use std::collections::VecDeque;
use std::time::Instant;

pub const HISTORY_CAPACITY: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocationAuth {
    NotDetermined,
    Authorized,
    Denied,
    Restricted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiBand {
    Ghz2_4,
    Ghz5,
    Ghz6,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalGrade {
    Good,
    Fair,
    Poor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrendMetric {
    Rssi,
    RttJitter,
}

#[derive(Debug, Clone)]
pub struct LinkMetrics {
    pub ssid: Option<String>,
    pub bssid: Option<String>,
    pub rssi_dbm: i64,
    pub noise_dbm: i64,
    pub channel: i64,
    pub band: WifiBand,
    pub tx_rate_mbps: f64,
    pub timestamp: Instant,
}

#[derive(Debug, Clone)]
pub struct NeighborAp {
    pub ssid: Option<String>,
    pub bssid: String,
    pub rssi_dbm: i64,
    pub channel: i64,
    pub band: WifiBand,
}

#[derive(Debug, Clone, Default)]
pub struct TelemetrySnapshot {
    pub auth_status: Option<LocationAuth>,
    pub current_link: Option<LinkMetrics>,
    pub latency_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub neighbors: Vec<NeighborAp>,
    pub last_error: Option<String>,
}

impl TelemetrySnapshot {
    pub fn signal_grade(&self) -> SignalGrade {
        if self.last_error.is_some() {
            return SignalGrade::Poor;
        }

        let Some(link) = &self.current_link else {
            return SignalGrade::Poor;
        };

        let snr = link.rssi_dbm - link.noise_dbm;
        let jitter = self.jitter_ms.unwrap_or(0.0);

        if link.rssi_dbm >= -60 && snr >= 30 && jitter < 20.0 {
            SignalGrade::Good
        } else if link.rssi_dbm >= -72 && snr >= 18 && jitter < 45.0 {
            SignalGrade::Fair
        } else {
            SignalGrade::Poor
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct TelemetryHistory {
    pub rssi_dbm: VecDeque<i64>,
    pub snr_db: VecDeque<i64>,
    pub latency_ms: VecDeque<f64>,
    pub jitter_ms: VecDeque<f64>,
}

impl TelemetryHistory {
    pub fn push_snapshot(&mut self, snap: &TelemetrySnapshot) {
        if let Some(link) = &snap.current_link {
            push_capped(&mut self.rssi_dbm, link.rssi_dbm, HISTORY_CAPACITY);
            push_capped(
                &mut self.snr_db,
                link.rssi_dbm - link.noise_dbm,
                HISTORY_CAPACITY,
            );
        }
        if let Some(rtt) = snap.latency_ms {
            push_capped(&mut self.latency_ms, rtt, HISTORY_CAPACITY);
        }
        if let Some(jitter) = snap.jitter_ms {
            push_capped(&mut self.jitter_ms, jitter, HISTORY_CAPACITY);
        }
    }
}

fn push_capped<T>(buf: &mut VecDeque<T>, value: T, max_len: usize) {
    if buf.len() == max_len {
        buf.pop_front();
    }
    buf.push_back(value);
}

#[derive(Debug, Clone)]
pub struct RoomZone {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub sample_count: u32,
    pub avg_rssi_dbm: Option<i64>,
    pub min_rssi_dbm: Option<i64>,
    pub max_rssi_dbm: Option<i64>,
    pub avg_rtt_ms: Option<f64>,
    pub poor_samples: u32,
    pub last_grade: Option<SignalGrade>,
}

impl RoomZone {
    pub fn new(name: impl Into<String>, x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            name: name.into(),
            x,
            y,
            w,
            h,
            sample_count: 0,
            avg_rssi_dbm: None,
            min_rssi_dbm: None,
            max_rssi_dbm: None,
            avg_rtt_ms: None,
            poor_samples: 0,
            last_grade: None,
        }
    }

    pub fn record_snapshot(&mut self, snap: &TelemetrySnapshot) {
        let grade = snap.signal_grade();
        self.last_grade = Some(grade);
        if grade == SignalGrade::Poor {
            self.poor_samples = self.poor_samples.saturating_add(1);
        }

        if let Some(link) = &snap.current_link {
            let n = self.sample_count as f64;
            let prev_rssi = self.avg_rssi_dbm.unwrap_or(link.rssi_dbm) as f64;
            let next_rssi = ((prev_rssi * n) + (link.rssi_dbm as f64)) / (n + 1.0);
            self.avg_rssi_dbm = Some(next_rssi.round() as i64);

            self.min_rssi_dbm = Some(
                self.min_rssi_dbm
                    .map(|m| m.min(link.rssi_dbm))
                    .unwrap_or(link.rssi_dbm),
            );
            self.max_rssi_dbm = Some(
                self.max_rssi_dbm
                    .map(|m| m.max(link.rssi_dbm))
                    .unwrap_or(link.rssi_dbm),
            );
        }

        if let Some(rtt) = snap.latency_ms {
            let n = self.sample_count as f64;
            let prev_rtt = self.avg_rtt_ms.unwrap_or(rtt);
            let next_rtt = ((prev_rtt * n) + rtt) / (n + 1.0);
            self.avg_rtt_ms = Some(next_rtt);
        }

        self.sample_count = self.sample_count.saturating_add(1);
    }
}