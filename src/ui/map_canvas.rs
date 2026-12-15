use crate::model::{
    NeighborAp, RoomZone, SignalGrade, TelemetryHistory, TelemetrySnapshot, TrendMetric, WifiBand,
};
use crate::ui::Message;
use iced::mouse::{self, Button, Event as MouseEvent};
use iced::widget::canvas::{self, Canvas, Event, Geometry, Path, Stroke, Text};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

const GRID_STEP_PX: f32 = 32.0;
const DRAG_THRESHOLD_PX: f32 = 8.0;

#[derive(Debug, Clone, Copy, Default)]
pub struct DragState {
    pub origin: Option<Point>,
    pub current: Option<Point>,
}

pub struct TacticalMap<'a> {
    pub snapshot: &'a TelemetrySnapshot,
    pub history: &'a TelemetryHistory,
    pub rooms: &'a [RoomZone],
    pub active_room: Option<usize>,
    pub trend_metric: TrendMetric,
    pub sweep_active: bool,
}

fn snap_to_grid(val: f32, max: f32) -> f32 {
    ((val / GRID_STEP_PX).round() * GRID_STEP_PX).clamp(0.0, max)
}

impl<'a> canvas::Program<Message> for TacticalMap<'a> {
    type State = DragState;

    fn update(
        &self,
        state: &mut Self::State,
        event: Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Message>) {
        let map_h = bounds.height * 0.68;

        match event {
            Event::Mouse(MouseEvent::ButtonPressed(Button::Left)) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    if pos.y <= map_h {
                        state.origin = Some(pos);
                        state.current = Some(pos);
                        return (canvas::event::Status::Captured, None);
                    }
                }
            }
            Event::Mouse(MouseEvent::CursorMoved { .. }) => {
                if state.origin.is_some() {
                    if let Some(pos) = cursor.position_in(bounds) {
                        state.current = Some(Point::new(
                            pos.x.clamp(0.0, bounds.width),
                            pos.y.clamp(0.0, map_h),
                        ));
                        return (canvas::event::Status::Captured, None);
                    }
                }
            }
            Event::Mouse(MouseEvent::ButtonReleased(Button::Left)) => {
                if let Some(start) = state.origin.take() {
                    let end = state
                        .current
                        .take()
                        .or_else(|| cursor.position_in(bounds))
                        .unwrap_or(start);

                    let dx = (end.x - start.x).abs();
                    let dy = (end.y - start.y).abs();

                    if dx >= DRAG_THRESHOLD_PX
                        && dy >= DRAG_THRESHOLD_PX
                        && bounds.width > 1.0
                        && map_h > 1.0
                    {
                        let x0 = snap_to_grid(start.x.min(end.x), bounds.width);
                        let y0 = snap_to_grid(start.y.min(end.y), map_h);
                        let mut x1 = snap_to_grid(start.x.max(end.x), bounds.width);
                        let mut y1 = snap_to_grid(start.y.max(end.y), map_h);

                        if (x1 - x0) < GRID_STEP_PX {
                            x1 = (x0 + GRID_STEP_PX).min(bounds.width);
                        }
                        if (y1 - y0) < GRID_STEP_PX {
                            y1 = (y0 + GRID_STEP_PX).min(map_h);
                        }

                        let norm_x = x0 / bounds.width;
                        let norm_y = y0 / map_h;
                        let norm_w = ((x1 - x0) / bounds.width).max(0.04);
                        let norm_h = ((y1 - y0) / map_h).max(0.04);

                        let room_name = format!("Zone {}", self.rooms.len() + 1);
                        let created = RoomZone::new(room_name, norm_x, norm_y, norm_w, norm_h);
                        return (
                            canvas::event::Status::Captured,
                            Some(Message::RoomCreated(created)),
                        );
                    }

                    let hit = hit_test_room(self.rooms, end, bounds.width, map_h);
                    return (
                        canvas::event::Status::Captured,
                        Some(Message::SelectRoom(hit)),
                    );
                }
            }
            _ => {}
        }

        (canvas::event::Status::Ignored, None)
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let map_h = bounds.height * 0.68;

        // 1. Tactical dark background & coordinate grid
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), Color::from_rgb8(11, 15, 21));

        let grid_color = Color::from_rgba8(70, 105, 130, 0.20);
        let mut gx = GRID_STEP_PX;
        while gx < bounds.width {
            frame.stroke(
                &Path::line(Point::new(gx, 0.0), Point::new(gx, bounds.height)),
                Stroke::default().with_color(grid_color).with_width(1.0),
            );
            gx += GRID_STEP_PX;
        }
        let mut gy = GRID_STEP_PX;
        while gy < bounds.height {
            frame.stroke(
                &Path::line(Point::new(0.0, gy), Point::new(bounds.width, gy)),
                Stroke::default().with_color(grid_color).with_width(1.0),
            );
            gy += GRID_STEP_PX;
        }

        // Subtle tactical range rings centered in the floorplan
        let center = Point::new(bounds.width * 0.5, map_h * 0.5);
        let max_r = bounds.width.min(map_h) * 0.42;
        for frac in [0.35_f32, 0.68_f32, 1.0_f32] {
            let ring_col = if self.sweep_active {
                Color::from_rgba8(56, 189, 248, 0.16)
            } else {
                Color::from_rgba8(100, 130, 155, 0.10)
            };
            frame.stroke(
                &Path::circle(center, max_r * frac),
                Stroke::default().with_color(ring_col).with_width(1.0),
            );
        }

        // 2. Room zones
        for (idx, room) in self.rooms.iter().enumerate() {
            let is_active = Some(idx) == self.active_room;
            let rx = room.x * bounds.width;
            let ry = room.y * map_h;
            let rw = room.w * bounds.width;
            let rh = room.h * map_h;

            let grade = if is_active {
                Some(self.snapshot.signal_grade())
            } else {
                room.last_grade
            };

            let (fill, border) = grade_colors(grade, is_active);
            frame.fill_rectangle(Point::new(rx, ry), Size::new(rw, rh), fill);
            frame.stroke(
                &Path::rectangle(Point::new(rx, ry), Size::new(rw, rh)),
                Stroke::default()
                    .with_color(border)
                    .with_width(if is_active { 2.5 } else { 1.5 }),
            );

            if rw >= 68.0 && rh >= 24.0 {
                let max_chars = ((rw - 16.0) / 7.2).floor() as usize;
                let sweep_tag = if is_active && self.sweep_active {
                    " [SWEEP]"
                } else if is_active {
                    " [ACTIVE]"
                } else {
                    ""
                };
                let rssi_part = room
                    .avg_rssi_dbm
                    .map(|r| format!(" ({r} dBm)"))
                    .unwrap_or_default();

                frame.fill_text(Text {
                    content: truncate_chars(&format!("{}{sweep_tag}{rssi_part}", room.name), max_chars.max(3)),
                    position: Point::new(rx + 8.0, ry + 7.0),
                    color: Color::WHITE,
                    size: 12.5.into(),
                    ..Text::default()
                });

                if rh >= 46.0 && rw >= 110.0 {
                    let range_str = match (room.min_rssi_dbm, room.max_rssi_dbm, room.avg_rtt_ms) {
                        (Some(min_r), Some(max_r), Some(rtt)) => format!(
                            "{min_r}..{max_r} dBm · {rtt:.0}ms · n={}",
                            room.sample_count
                        ),
                        (_, _, Some(rtt)) => format!("RTT {rtt:.0} ms · n={}", room.sample_count),
                        _ => String::new(),
                    };
                    if !range_str.is_empty() {
                        frame.fill_text(Text {
                            content: truncate_chars(&range_str, max_chars.max(4)),
                            position: Point::new(rx + 8.0, ry + 27.0),
                            color: Color::from_rgba8(220, 230, 240, 0.85),
                            size: 11.0.into(),
                            ..Text::default()
                        });
                    }
                }
            }
        }

        // 3. Drag-to-create preview box
        if let (Some(start), Some(cur)) = (state.origin, state.current) {
            let dx = (cur.x - start.x).abs();
            let dy = (cur.y - start.y).abs();
            if dx >= DRAG_THRESHOLD_PX || dy >= DRAG_THRESHOLD_PX {
                let x0 = snap_to_grid(start.x.min(cur.x), bounds.width);
                let y0 = snap_to_grid(start.y.min(cur.y), map_h);
                let x1 = snap_to_grid(start.x.max(cur.x), bounds.width).max(x0 + GRID_STEP_PX);
                let y1 = snap_to_grid(start.y.max(cur.y), map_h).max(y0 + GRID_STEP_PX);

                frame.fill_rectangle(
                    Point::new(x0, y0),
                    Size::new(x1 - x0, y1 - y0),
                    Color::from_rgba8(56, 189, 248, 0.18),
                );
                frame.stroke(
                    &Path::rectangle(Point::new(x0, y0), Size::new(x1 - x0, y1 - y0)),
                    Stroke::default()
                        .with_color(Color::from_rgb8(56, 189, 248))
                        .with_width(2.0),
                );
            }
        }

        // 4. Lower strip: Trend Plot + Neighbor AP Radar
        let divider_y = bounds.height * 0.70;
        let radar_x = bounds.width * 0.63;

        frame.stroke(
            &Path::line(Point::new(0.0, divider_y), Point::new(bounds.width, divider_y)),
            Stroke::default()
                .with_color(Color::from_rgba8(120, 140, 160, 0.35))
                .with_width(1.0),
        );
        frame.stroke(
            &Path::line(Point::new(radar_x, divider_y), Point::new(radar_x, bounds.height)),
            Stroke::default()
                .with_color(Color::from_rgba8(120, 140, 160, 0.35))
                .with_width(1.0),
        );

        draw_trend_panel(
            &mut frame,
            self.snapshot,
            self.history,
            self.trend_metric,
            12.0,
            divider_y + 4.0,
            (radar_x - 24.0).max(40.0),
            (bounds.height - divider_y - 12.0).max(24.0),
        );

        draw_neighbor_radar(
            &mut frame,
            self.snapshot.current_link.as_ref().map(|l| l.channel),
            &self.snapshot.neighbors,
            radar_x + 12.0,
            divider_y + 4.0,
            (bounds.width - radar_x - 24.0).max(40.0),
            (bounds.height - divider_y - 12.0).max(24.0),
        );

        vec![frame.into_geometry()]
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_trend_panel(
    frame: &mut canvas::Frame,
    snapshot: &TelemetrySnapshot,
    history: &TelemetryHistory,
    metric: TrendMetric,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    let plot_top = y + 18.0;
    let plot_h = (h - 22.0).max(16.0);

    match metric {
        TrendMetric::Rssi => {
            frame.fill_text(Text {
                content: "RSSI (-90..-30 dBm) · -60 Good / -72 Fair".to_string(),
                position: Point::new(x, y),
                color: Color::from_rgba8(180, 195, 210, 0.8),
                size: 11.0.into(),
                ..Text::default()
            });

            for (dbm, col) in [
                (-60i64, Color::from_rgba8(46, 204, 113, 0.38)),
                (-72i64, Color::from_rgba8(243, 156, 18, 0.38)),
            ] {
                let norm = ((dbm.clamp(-90, -30) + 90) as f32) / 60.0;
                let ty = plot_top + plot_h * (1.0 - norm);
                frame.stroke(
                    &Path::line(Point::new(x, ty), Point::new(x + w, ty)),
                    Stroke::default().with_color(col).with_width(1.0),
                );
            }

            if history.rssi_dbm.len() >= 2 {
                let count = history.rssi_dbm.len();
                let dx = w / (count.saturating_sub(1).max(1) as f32);
                let line_col = grade_border_color(Some(snapshot.signal_grade()));

                let spark = Path::new(|builder| {
                    for (i, &rssi) in history.rssi_dbm.iter().enumerate() {
                        let norm = ((rssi.clamp(-90, -30) + 90) as f32) / 60.0;
                        let px = x + (i as f32) * dx;
                        let py = plot_top + plot_h * (1.0 - norm);
                        if i == 0 {
                            builder.move_to(Point::new(px, py));
                        } else {
                            builder.line_to(Point::new(px, py));
                        }
                    }
                });
                frame.stroke(&spark, Stroke::default().with_color(line_col).with_width(2.0));
            }
        }
        TrendMetric::RttJitter => {
            frame.fill_text(Text {
                content: "RTT (cyan) & JITTER (amber) · 0..120 ms".to_string(),
                position: Point::new(x, y),
                color: Color::from_rgba8(180, 195, 210, 0.8),
                size: 11.0.into(),
                ..Text::default()
            });

            if history.latency_ms.len() >= 2 {
                let count = history.latency_ms.len();
                let dx = w / (count.saturating_sub(1).max(1) as f32);
                let rtt_path = Path::new(|builder| {
                    for (i, &rtt) in history.latency_ms.iter().enumerate() {
                        let norm = (rtt.clamp(0.0, 120.0) / 120.0) as f32;
                        let px = x + (i as f32) * dx;
                        let py = plot_top + plot_h * (1.0 - norm);
                        if i == 0 {
                            builder.move_to(Point::new(px, py));
                        } else {
                            builder.line_to(Point::new(px, py));
                        }
                    }
                });
                frame.stroke(
                    &rtt_path,
                    Stroke::default()
                        .with_color(Color::from_rgb8(56, 189, 248))
                        .with_width(2.0),
                );
            }

            if history.jitter_ms.len() >= 2 {
                let count = history.jitter_ms.len();
                let dx = w / (count.saturating_sub(1).max(1) as f32);
                let jitter_path = Path::new(|builder| {
                    for (i, &j) in history.jitter_ms.iter().enumerate() {
                        let norm = (j.clamp(0.0, 120.0) / 120.0) as f32;
                        let px = x + (i as f32) * dx;
                        let py = plot_top + plot_h * (1.0 - norm);
                        if i == 0 {
                            builder.move_to(Point::new(px, py));
                        } else {
                            builder.line_to(Point::new(px, py));
                        }
                    }
                });
                frame.stroke(
                    &jitter_path,
                    Stroke::default()
                        .with_color(Color::from_rgb8(243, 156, 18))
                        .with_width(1.6),
                );
            }
        }
    }
}

fn draw_neighbor_radar(
    frame: &mut canvas::Frame,
    current_ch: Option<i64>,
    neighbors: &[NeighborAp],
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    frame.fill_text(Text {
        content: format!("NEIGHBOR APs ({})", neighbors.len()),
        position: Point::new(x, y),
        color: Color::from_rgba8(180, 195, 210, 0.8),
        size: 11.0.into(),
        ..Text::default()
    });

    let plot_top = y + 18.0;
    let plot_h = (h - 22.0).max(16.0);
    let count = neighbors.len().max(1);
    let col_w = (w / (count as f32)).max(12.0);

    for (i, ap) in neighbors.iter().enumerate() {
        let norm_sig = ((ap.rssi_dbm.clamp(-95, -35) + 95) as f32) / 60.0;
        let bar_h = (plot_h * norm_sig).max(4.0);
        let bx = x + (i as f32) * col_w + 4.0;
        let by = plot_top + (plot_h - bar_h);
        let bw = (col_w - 8.0).max(6.0);

        let same_ch = current_ch == Some(ap.channel);
        let color = if same_ch {
            Color::from_rgb8(231, 76, 60)
        } else {
            match ap.band {
                WifiBand::Ghz6 => Color::from_rgb8(168, 85, 247),
                WifiBand::Ghz5 => Color::from_rgb8(56, 189, 248),
                WifiBand::Ghz2_4 => Color::from_rgb8(243, 156, 18),
                WifiBand::Unknown => Color::from_rgb8(148, 163, 184),
            }
        };

        let short_id = ap
            .ssid
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| ap.bssid.split(':').next_back().unwrap_or(&ap.bssid));

        frame.fill_rectangle(Point::new(bx, by), Size::new(bw, bar_h), color);
        frame.fill_text(Text {
            content: format!("ch{} {short_id} {}", ap.channel, ap.rssi_dbm),
            position: Point::new(bx, plot_top + 2.0),
            color: Color::WHITE,
            size: 10.0.into(),
            ..Text::default()
        });
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    let keep = max_chars.saturating_sub(1);
    let mut out: String = s.chars().take(keep).collect();
    out.push('…');
    out
}

fn hit_test_room(rooms: &[RoomZone], pt: Point, width: f32, map_h: f32) -> Option<usize> {
    for (idx, room) in rooms.iter().enumerate().rev() {
        let rx = room.x * width;
        let ry = room.y * map_h;
        let rw = room.w * width;
        let rh = room.h * map_h;

        if pt.x >= rx && pt.x <= rx + rw && pt.y >= ry && pt.y <= ry + rh {
            return Some(idx);
        }
    }
    None
}

pub fn grade_border_color(grade: Option<SignalGrade>) -> Color {
    match grade {
        Some(SignalGrade::Good) => Color::from_rgb8(46, 204, 113),
        Some(SignalGrade::Fair) => Color::from_rgb8(243, 156, 18),
        Some(SignalGrade::Poor) => Color::from_rgb8(231, 76, 60),
        None => Color::from_rgb8(110, 125, 140),
    }
}

fn grade_colors(grade: Option<SignalGrade>, is_active: bool) -> (Color, Color) {
    let border = grade_border_color(grade);
    let alpha = if is_active { 0.34 } else { 0.16 };
    let fill = Color { a: alpha, ..border };
    (fill, border)
}

pub fn view<'a>(
    snapshot: &'a TelemetrySnapshot,
    history: &'a TelemetryHistory,
    rooms: &'a [RoomZone],
    active_room: Option<usize>,
    trend_metric: TrendMetric,
    sweep_active: bool,
) -> Element<'a, Message> {
    Canvas::new(TacticalMap {
        snapshot,
        history,
        rooms,
        active_room,
        trend_metric,
        sweep_active,
    })
    .width(Length::Fill)
    .height(Length::Fixed(300.0))
    .into()
}