use eframe::egui::Vec2;
use mogdops_voice_changer::app::VoiceChangerApp;
use mogdops_voice_changer::tray::load_window_icon;

fn main() -> eframe::Result<()> {
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("MogDop's Voice Changer")
        .with_inner_size(Vec2::new(980.0, 640.0))
        .with_min_inner_size(Vec2::new(820.0, 520.0));

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "MogDop's Voice Changer",
        options,
        Box::new(|cc| Ok(Box::new(VoiceChangerApp::new(cc)))),
    )
}
