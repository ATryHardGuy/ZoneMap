pub mod model;
pub mod platform;
pub mod storage;
pub mod telemetry;
pub mod ui;

use ui::ZoneMapApp;

fn main() -> iced::Result {
    iced::application(ZoneMapApp::title, ZoneMapApp::update, ZoneMapApp::view)
        .subscription(ZoneMapApp::subscription)
        .theme(ZoneMapApp::theme)
        .run_with(ZoneMapApp::new)
}