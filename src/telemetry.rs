use crate::model::TelemetrySnapshot;
use crate::platform;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::sync::{watch, RwLock};
use tokio::time::{interval, timeout};

#[derive(Debug, Clone)]
pub struct TelemetryConfig {
    pub wifi_poll_interval: Duration,
    pub probe_interval: Duration,
    pub probe_timeout: Duration,
    pub probe_target: String,
}

impl Default for TelemetryConfig {
    fn default() -> Self {
        Self {
            wifi_poll_interval: Duration::from_secs(1),
            probe_interval: Duration::from_secs(1),
            probe_timeout: Duration::from_millis(800),
            probe_target: "1.1.1.1:443".to_string(),
        }
    }
}

pub fn spawn_telemetry(config: TelemetryConfig) -> watch::Receiver<TelemetrySnapshot> {
    let initial = TelemetrySnapshot::default();
    let state = Arc::new(RwLock::new(initial.clone()));
    let (tx, rx) = watch::channel(initial);

    // Task 1: Wi-Fi link, neighbor APs & Location authorization poller
    {
        let state = Arc::clone(&state);
        let tx = tx.clone();
        let period = config.wifi_poll_interval;

        tokio::spawn(async move {
            let mut ticker = interval(period);
            let mut ticks: u64 = 0;

            loop {
                ticker.tick().await;
                ticks = ticks.wrapping_add(1);

                let auth = platform::check_location_auth();
                let link = platform::poll_current_link();
                let neighbors = if ticks % 5 == 1 {
                    platform::poll_neighbor_aps()
                } else {
                    let guard = state.read().await;
                    guard.neighbors.clone()
                };

                let snapshot = {
                    let mut guard = state.write().await;
                    guard.auth_status = Some(auth);
                    guard.current_link = link;
                    guard.neighbors = neighbors;
                    guard.last_error = None;
                    guard.clone()
                };

                if tx.send(snapshot).is_err() {
                    break;
                }
            }
        });
    }

    // Task 2: TCP RTT latency & consecutive jitter sampler
    {
        let state = Arc::clone(&state);
        let period = config.probe_interval;
        let probe_timeout = config.probe_timeout;
        let target = config.probe_target;

        tokio::spawn(async move {
            let mut ticker = interval(period);
            let mut prev_rtt_ms: Option<f64> = None;

            loop {
                ticker.tick().await;

                match measure_tcp_rtt_ms(&target, probe_timeout).await {
                    Ok(rtt_ms) => {
                        let jitter_ms = prev_rtt_ms.map(|prev| (rtt_ms - prev).abs());
                        prev_rtt_ms = Some(rtt_ms);

                        let snapshot = {
                            let mut guard = state.write().await;
                            guard.latency_ms = Some(rtt_ms);
                            guard.jitter_ms = jitter_ms;
                            guard.last_error = None;
                            guard.clone()
                        };

                        let _ = tx.send(snapshot);
                    }
                    Err(err) => {
                        let snapshot = {
                            let mut guard = state.write().await;
                            guard.last_error = Some(err);
                            guard.clone()
                        };

                        let _ = tx.send(snapshot);
                    }
                }
            }
        });
    }

    rx
}

async fn measure_tcp_rtt_ms(target: &str, max_wait: Duration) -> Result<f64, String> {
    let start = Instant::now();
    let stream = timeout(max_wait, TcpStream::connect(target))
        .await
        .map_err(|_| format!("probe timed out after {:?}", max_wait))?
        .map_err(|e| format!("tcp connect failed: {e}"))?;

    drop(stream);
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    Ok(elapsed_ms)
}