use crate::model::{
    RoomZone, SignalGrade, TelemetryHistory, TelemetrySnapshot, TrendMetric, WifiBand,
};
use crate::ui::map_canvas;
use iced::widget::{button, checkbox, column, container, row, text, text_input, Space};
use iced::{Element, Length};

pub struct HudViewState<'a> {
    pub snapshot: &'a TelemetrySnapshot,
    pub history: &'a TelemetryHistory,
    pub rooms: &'a [RoomZone],
    pub active_room: Option<usize>,
    pub auto_record: bool,
    pub sweep_active: bool,
    pub burst_remaining: u8,
    pub room_name_draft: &'a str,
    pub trend_metric: TrendMetric,
}

pub fn view<'a>(state: HudViewState<'a>) -> Element<'a, super::Message> {
    let snap = state.snapshot;
    let grade = snap.signal_grade();
    let grade_label = match grade {
        SignalGrade::Good => "GOOD (Green)",
        SignalGrade::Fair => "FAIR (Amber)",
        SignalGrade::Poor => "POOR (Red)",
    };
    let grade_color = map_canvas::grade_border_color(Some(grade));

    let auth_label = snap
        .auth_status
        .map(|a| format!("{a:?}"))
        .unwrap_or_else(|| "Unknown".to_string());

    let (rssi_str, noise_str, snr_str, ch_str, band_str, rate_str, ssid_str, bssid_str, age_str) =
        match &snap.current_link {
            Some(link) => {
                let snr_db = link.rssi_dbm - link.noise_dbm;
                let band_label = match link.band {
                    WifiBand::Ghz2_4 => "2.4 GHz",
                    WifiBand::Ghz5 => "5 GHz",
                    WifiBand::Ghz6 => "6 GHz",
                    WifiBand::Unknown => "Unknown",
                };
                let age_ms = link.timestamp.elapsed().as_millis();
                (
                    format!("{} dBm", link.rssi_dbm),
                    format!("{} dBm", link.noise_dbm),
                    format!("{snr_db} dB"),
                    format!("{}", link.channel),
                    band_label.to_string(),
                    format!("{:.1} Mbps", link.tx_rate_mbps),
                    link.ssid.clone().unwrap_or_else(|| "<redacted>".to_string()),
                    link.bssid.clone().unwrap_or_else(|| "<redacted>".to_string()),
                    format!("{age_ms} ms ago"),
                )
            }
            None => (
                "-- dBm".to_string(),
                "-- dBm".to_string(),
                "-- dB".to_string(),
                "--".to_string(),
                "--".to_string(),
                "-- Mbps".to_string(),
                "--".to_string(),
                "--".to_string(),
                "--".to_string(),
            ),
        };

    let rtt_str = snap
        .latency_ms
        .map(|v| format!("{v:.1} ms"))
        .unwrap_or_else(|| "-- ms".to_string());

    let jitter_str = snap
        .jitter_ms
        .map(|v| format!("{v:.1} ms"))
        .unwrap_or_else(|| "-- ms".to_string());

    let header = row![
        text("ZONEMAP").size(22),
        Space::with_width(12),
        text(format!("Signal: {grade_label}"))
            .size(15)
            .color(grade_color),
        Space::with_width(Length::Fill),
        text(format!("Location Auth: {auth_label}")).size(14),
        Space::with_width(12),
        button("Request Auth").on_press(super::Message::RequestLocationAuth),
    ]
    .align_y(iced::Alignment::Center);

    let mut room_bar = row![text("Zone:").size(13)]
        .spacing(6)
        .align_y(iced::Alignment::Center);
    for (idx, room) in state.rooms.iter().enumerate() {
        let label = if Some(idx) == state.active_room {
            format!("* {}", room.name)
        } else {
            room.name.clone()
        };
        room_bar =
            room_bar.push(button(text(label).size(12)).on_press(super::Message::SelectRoom(Some(idx))));
    }
    room_bar = room_bar.push(button(text("None").size(12)).on_press(super::Message::SelectRoom(None)));

    let burst_label = if state.burst_remaining > 0 {
        format!("Burst ({}s)", state.burst_remaining)
    } else {
        "5s Burst".to_string()
    };

    let sweep_label = if state.sweep_active {
        "Stop Sweep"
    } else {
        "Walkthrough Sweep"
    };

    let capture_row = row![
        checkbox("Auto-Record", state.auto_record)
            .on_toggle(super::Message::ToggleAutoRecord)
            .text_size(12),
        button(text(sweep_label).size(12)).on_press(super::Message::ToggleSweep),
        button(text("Stamp Now").size(12)).on_press(super::Message::StampNow),
        button(text(burst_label).size(12)).on_press(super::Message::StartBurst),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);

    let edit_row = row![
        text_input("Zone name...", state.room_name_draft)
            .on_input(super::Message::RoomNameInput)
            .on_submit(super::Message::RenameActiveRoom)
            .size(12)
            .width(Length::Fixed(140.0)),
        button(text("Rename").size(12)).on_press(super::Message::RenameActiveRoom),
        button(text("Delete").size(12)).on_press(super::Message::DeleteActiveRoom),
        button(text("Reset Defaults").size(12)).on_press(super::Message::ResetDefaultRooms),
        Space::with_width(Length::Fill),
        button(text(if state.trend_metric == TrendMetric::Rssi {
            "* RSSI Plot"
        } else {
            "RSSI Plot"
        })
        .size(12))
        .on_press(super::Message::SetTrendMetric(TrendMetric::Rssi)),
        button(text(if state.trend_metric == TrendMetric::RttJitter {
            "* RTT/Jitter"
        } else {
            "RTT/Jitter"
        })
        .size(12))
        .on_press(super::Message::SetTrendMetric(TrendMetric::RttJitter)),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);

    let rf_card = container(
        column![
            text("RF LINK").size(16),
            Space::with_height(6),
            text(format!("SSID: {ssid_str}")),
            text(format!("BSSID: {bssid_str}")),
            text(format!("RSSI: {rssi_str}"))
                .size(20)
                .color(grade_color),
            text(format!("Noise Floor: {noise_str}")),
            text(format!("Est. SNR: {snr_str}")),
            text(format!("Channel / Band: {ch_str} ({band_str})")),
            text(format!("TX Rate: {rate_str}")),
            text(format!("Sample Age: {age_str}")),
            text(format!("RSSI Samples: {}", state.history.rssi_dbm.len())),
        ]
        .spacing(3),
    )
    .padding(14)
    .width(Length::FillPortion(1));

    let net_card = container(
        column![
            text("LATENCY & JITTER").size(16),
            Space::with_height(6),
            text(format!("TCP RTT: {rtt_str}")).size(20),
            text(format!("Jitter (|ΔRTT|): {jitter_str}")),
            text(format!("RTT Samples: {}", state.history.latency_ms.len())),
            text(format!(
                "Status: {}",
                snap.last_error.as_deref().unwrap_or("Healthy")
            )),
        ]
        .spacing(3),
    )
    .padding(14)
    .width(Length::FillPortion(1));

    let cards = row![rf_card, net_card].spacing(16);
    let map_panel = map_canvas::view(
        snap,
        state.history,
        state.rooms,
        state.active_room,
        state.trend_metric,
        state.sweep_active,
    );

    container(
        column![
            header,
            Space::with_height(8),
            room_bar,
            Space::with_height(8),
            capture_row,
            Space::with_height(6),
            edit_row,
            Space::with_height(10),
            map_panel,
            Space::with_height(12),
            cards,
        ]
        .padding(16),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}