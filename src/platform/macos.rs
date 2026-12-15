use crate::model::{LinkMetrics, LocationAuth, WifiBand};
use objc2::rc::Retained;
use objc2_core_location::{CLAuthorizationStatus, CLLocationManager};
use objc2_core_wlan::{CWChannel, CWChannelBand, CWWiFiClient};
use objc2_foundation::NSString;
use crate::model::NeighborAp;

pub fn check_location_auth() -> LocationAuth {
    unsafe {
        let manager = CLLocationManager::new();
        map_auth_status(manager.authorizationStatus())
    }
}

pub fn request_location_auth() {
    unsafe {
        let manager: Retained<CLLocationManager> = CLLocationManager::new();
        // Keep the manager alive long enough for macOS to register the prompt
        // or inspect the current status; wire a delegate if you want live callbacks.
        let status = manager.authorizationStatus();
        if status == CLAuthorizationStatus::NotDetermined {
            manager.requestWhenInUseAuthorization();
        }
        std::mem::forget(manager);
    }
}

pub fn poll_current_link() -> Option<LinkMetrics> {
    unsafe {
        let client = CWWiFiClient::sharedWiFiClient();
        let iface = client.interface()?;

        let rssi_dbm = iface.rssiValue() as i64;
        let noise_dbm = iface.noiseMeasurement() as i64;
        let tx_rate_mbps = iface.transmitRate();

        let (channel, band) = iface
            .wlanChannel()
            .map(|ch| parse_channel(&ch))
            .unwrap_or((0, WifiBand::Unknown));

        let ssid = iface.ssid().map(|s| nsstring_to_rust(&s));
        let bssid = iface.bssid().map(|s| nsstring_to_rust(&s));

        Some(LinkMetrics {
            ssid,
            bssid,
            rssi_dbm,
            noise_dbm,
            channel,
            band,
            tx_rate_mbps,
            timestamp: std::time::Instant::now(),
        })
    }
}

fn map_auth_status(status: CLAuthorizationStatus) -> LocationAuth {
    if status == CLAuthorizationStatus::AuthorizedAlways {
        LocationAuth::Authorized
    } else if status == CLAuthorizationStatus::Denied {
        LocationAuth::Denied
    } else if status == CLAuthorizationStatus::Restricted {
        LocationAuth::Restricted
    } else {
        LocationAuth::NotDetermined
    }
}

unsafe fn parse_channel(ch: &CWChannel) -> (i64, WifiBand) {
    let channel_num = ch.channelNumber() as i64;
    let band = match ch.channelBand() {
        CWChannelBand::Band2GHz => WifiBand::Ghz2_4,
        CWChannelBand::Band5GHz => WifiBand::Ghz5,
        CWChannelBand::Band6GHz => WifiBand::Ghz6,
        _ => WifiBand::Unknown,
    };
    (channel_num, band)
}

fn nsstring_to_rust(ns: &NSString) -> String {
    ns.to_string()
}

pub(super) fn poll_neighbor_aps() -> Vec<NeighborAp> {
    // Wire real CoreWLAN scan results here when available; return empty when unsupported/unauthorized.
    Vec::new()
}