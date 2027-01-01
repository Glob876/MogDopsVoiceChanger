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
        // На Wayland (в частности, в Hyprland) при включённом vsync вызов
        // eglSwapBuffers блокирует основной поток в ожидании frame callback.
        // На неактивном рабочем столе композитор перестаёт присылать эти
        // коллбэки, из-за чего приложение не отвечает на ping и помечается
        // как зависшее. Частота перерисовки уже ограничена через
        // request_repaint_after в VoiceChangerApp::update.
        vsync: false,
        ..Default::default()
    };

    eframe::run_native(
        "MogDop's Voice Changer",
        options,
        Box::new(|cc| Ok(Box::new(VoiceChangerApp::new(cc)))),
    )
}
