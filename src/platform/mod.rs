use crate::model::{LinkMetrics, LocationAuth, NeighborAp};

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
mod linux;

pub fn check_location_auth() -> LocationAuth {
    #[cfg(target_os = "macos")]
    {
        macos::check_location_auth()
    }
    #[cfg(not(target_os = "macos"))]
    {
        LocationAuth::NotDetermined
    }
}

pub fn request_location_auth() {
    #[cfg(target_os = "macos")]
    {
        macos::request_location_auth()
    }
}

pub fn poll_current_link() -> Option<LinkMetrics> {
    #[cfg(target_os = "macos")]
    {
        macos::poll_current_link()
    }
    #[cfg(target_os = "linux")]
    {
        linux::poll_current_link()
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        None
    }
}

pub fn poll_neighbor_aps() -> Vec<NeighborAp> {
    #[cfg(target_os = "macos")]
    {
        macos::poll_neighbor_aps()
    }
    #[cfg(target_os = "linux")]
    {
        linux::poll_neighbor_aps()
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        Vec::new()
    }
}