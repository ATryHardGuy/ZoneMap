pub mod hud;
pub mod map_canvas;

use crate::model::{RoomZone, TelemetryHistory, TelemetrySnapshot, TrendMetric};
use crate::platform;
use crate::storage;
use crate::telemetry::{spawn_telemetry, TelemetryConfig};
use iced::futures::SinkExt;
use iced::{stream, Element, Subscription, Task, Theme};
use tokio::sync::watch;

#[derive(Debug, Clone)]
pub enum Message {
    SnapshotReceived(TelemetrySnapshot),
    RequestLocationAuth,
    SelectRoom(Option<usize>),
    RoomCreated(RoomZone),
    ToggleAutoRecord(bool),
    ToggleSweep,
    StampNow,
    StartBurst,
    RoomNameInput(String),
    RenameActiveRoom,
    DeleteActiveRoom,
    ResetDefaultRooms,
    SetTrendMetric(TrendMetric),
}

pub struct ZoneMapApp {
    snapshot: TelemetrySnapshot,
    history: TelemetryHistory,
    rooms: Vec<RoomZone>,
    active_room: Option<usize>,
    auto_record: bool,
    sweep_active: bool,
    burst_remaining: u8,
    room_name_draft: String,
    trend_metric: TrendMetric,
    rx: watch::Receiver<TelemetrySnapshot>,
}

fn default_rooms() -> Vec<RoomZone> {
    vec![
        RoomZone::new("Desk / Study", 0.03, 0.06, 0.44, 0.42),
        RoomZone::new("Living Area", 0.50, 0.06, 0.47, 0.42),
        RoomZone::new("Hallway", 0.03, 0.52, 0.44, 0.42),
        RoomZone::new("Bedroom / Far", 0.50, 0.52, 0.47, 0.42),
    ]
}

impl ZoneMapApp {
    pub fn new() -> (Self, Task<Message>) {
        let rx = spawn_telemetry(TelemetryConfig::default());
        let initial = rx.borrow().clone();
        let mut history = TelemetryHistory::default();
        history.push_snapshot(&initial);

        let rooms = match storage::load_rooms() {
            Ok(Some(saved)) if !saved.is_empty() => saved,
            _ => {
                let defaults = default_rooms();
                let _ = storage::save_rooms(&defaults);
                defaults
            }
        };

        let initial_draft = rooms.first().map(|r| r.name.clone()).unwrap_or_default();

        (
            Self {
                snapshot: initial,
                history,
                rooms,
                active_room: Some(0),
                auto_record: false,
                sweep_active: false,
                burst_remaining: 0,
                room_name_draft: initial_draft,
                trend_metric: TrendMetric::Rssi,
                rx,
            },
            Task::none(),
        )
    }

    pub fn title(&self) -> String {
        String::from("ZoneMap — Live Link & Latency HUD")
    }

    fn persist_rooms(&self) {
        if let Err(err) = storage::save_rooms(&self.rooms) {
            eprintln!("ZoneMap storage warning: {err}");
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SnapshotReceived(snap) => {
                self.history.push_snapshot(&snap);

                let should_record =
                    self.auto_record || self.sweep_active || self.burst_remaining > 0;
                let mut mutated_room = false;

                if should_record {
                    if let Some(idx) = self.active_room {
                        if let Some(room) = self.rooms.get_mut(idx) {
                            room.record_snapshot(&snap);
                            mutated_room = true;
                        }
                    }
                }

                if self.burst_remaining > 0 {
                    self.burst_remaining -= 1;
                }

                if mutated_room && (self.sweep_active || self.burst_remaining == 0) {
                    self.persist_rooms();
                }

                self.snapshot = snap;
            }
            Message::RequestLocationAuth => {
                platform::request_location_auth();
            }
            Message::SelectRoom(room_idx) => {
                if self.sweep_active {
                    self.persist_rooms();
                }
                self.sweep_active = false;
                self.active_room = room_idx;
                self.room_name_draft = room_idx
                    .and_then(|i| self.rooms.get(i))
                    .map(|r| r.name.clone())
                    .unwrap_or_default();
            }
            Message::RoomCreated(mut new_room) => {
                new_room.record_snapshot(&self.snapshot);
                self.room_name_draft = new_room.name.clone();
                self.rooms.push(new_room);
                self.active_room = Some(self.rooms.len() - 1);
                self.persist_rooms();
            }
            Message::ToggleAutoRecord(enabled) => {
                self.auto_record = enabled;
                if !enabled {
                    self.persist_rooms();
                }
            }
            Message::ToggleSweep => {
                if self.active_room.is_some() {
                    self.sweep_active = !self.sweep_active;
                    if self.sweep_active {
                        if let Some(idx) = self.active_room {
                            if let Some(room) = self.rooms.get_mut(idx) {
                                room.record_snapshot(&self.snapshot);
                            }
                        }
                    }
                    self.persist_rooms();
                }
            }
            Message::StampNow => {
                if let Some(idx) = self.active_room {
                    if let Some(room) = self.rooms.get_mut(idx) {
                        room.record_snapshot(&self.snapshot);
                        self.persist_rooms();
                    }
                }
            }
            Message::StartBurst => {
                self.burst_remaining = 5;
                if let Some(idx) = self.active_room {
                    if let Some(room) = self.rooms.get_mut(idx) {
                        room.record_snapshot(&self.snapshot);
                        self.persist_rooms();
                    }
                }
            }
            Message::RoomNameInput(name) => {
                self.room_name_draft = name;
            }
            Message::RenameActiveRoom => {
                let trimmed = self.room_name_draft.trim();
                if !trimmed.is_empty() {
                    if let Some(idx) = self.active_room {
                        if let Some(room) = self.rooms.get_mut(idx) {
                            room.name = trimmed.to_string();
                            self.persist_rooms();
                        }
                    }
                }
            }
            Message::DeleteActiveRoom => {
                self.sweep_active = false;
                if let Some(idx) = self.active_room {
                    if idx < self.rooms.len() {
                        self.rooms.remove(idx);
                        if self.rooms.is_empty() {
                            self.active_room = None;
                            self.room_name_draft.clear();
                        } else {
                            let next_idx = idx.min(self.rooms.len() - 1);
                            self.active_room = Some(next_idx);
                            self.room_name_draft = self.rooms[next_idx].name.clone();
                        }
                        self.persist_rooms();
                    }
                }
            }
            Message::ResetDefaultRooms => {
                self.sweep_active = false;
                self.burst_remaining = 0;
                let defaults = default_rooms();
                self.room_name_draft = defaults.first().map(|r| r.name.clone()).unwrap_or_default();
                self.rooms = defaults;
                self.active_room = if self.rooms.is_empty() { None } else { Some(0) };
                self.persist_rooms();
            }
            Message::SetTrendMetric(metric) => {
                self.trend_metric = metric;
            }
        }
        Task::none()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let rx = self.rx.clone();

        Subscription::run_with_id(
            "telemetry-watch-stream",
            stream::channel(16, |mut output| async move {
                let mut rx = rx;
                loop {
                    let snap = rx.borrow().clone();
                    let _ = output.send(Message::SnapshotReceived(snap)).await;

                    if rx.changed().await.is_err() {
                        break;
                    }
                }
            }),
        )
    }

    pub fn view(&self) -> Element<'_, Message> {
        hud::view(hud::HudViewState {
            snapshot: &self.snapshot,
            history: &self.history,
            rooms: &self.rooms,
            active_room: self.active_room,
            auto_record: self.auto_record,
            sweep_active: self.sweep_active,
            burst_remaining: self.burst_remaining,
            room_name_draft: &self.room_name_draft,
            trend_metric: self.trend_metric,
        })
    }

    pub fn theme(&self) -> Theme {
        Theme::Dark
    }
}