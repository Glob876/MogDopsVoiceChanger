use crate::i18n::{tr, Language};
use eframe::egui::IconData;
use std::sync::mpsc::{self, Receiver};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIconBuilder};

const WINDOW_ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");
const TRAY_ICON_PNG: &[u8] = include_bytes!("../assets/icon_64.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Show,
    ToggleBypass,
    ToggleMute,
    Quit,
}

/// Загружает встроенную иконку окна (256x256 PNG -> RGBA).
pub fn load_window_icon() -> Option<IconData> {
    let decoded = image::load_from_memory(WINDOW_ICON_PNG).ok()?.to_rgba8();
    let (width, height) = decoded.dimensions();
    Some(IconData {
        rgba: decoded.into_raw(),
        width,
        height,
    })
}

fn load_tray_icon() -> Option<Icon> {
    let decoded = image::load_from_memory(TRAY_ICON_PNG).ok()?.to_rgba8();
    let (width, height) = decoded.dimensions();
    Icon::from_rgba(decoded.into_raw(), width, height).ok()
}

fn build_tray_menu(lang: Language) -> (Menu, MenuItem, MenuItem, MenuItem, MenuItem) {
    let menu = Menu::new();
    let show_item = MenuItem::new(tr(lang, "Показать окно", "Show window"), true, None);
    let bypass_item = MenuItem::new(tr(lang, "Обход (Bypass)", "Toggle Bypass"), true, None);
    let mute_item = MenuItem::new(tr(lang, "Выкл звук (Mute)", "Toggle Mute"), true, None);
    let quit_item = MenuItem::new(tr(lang, "Выход", "Quit"), true, None);

    let _ = menu.append(&show_item);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&bypass_item);
    let _ = menu.append(&mute_item);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&quit_item);

    (menu, show_item, bypass_item, mute_item, quit_item)
}

/// Запускает иконку в системном трее и возвращает канал событий для UI-потока.
/// На Linux запускается в отдельном GTK-потоке (требование `libappindicator`).
#[cfg(target_os = "linux")]
pub fn start_tray_icon(lang: Language) -> Receiver<TrayAction> {
    let (tx, rx) = mpsc::channel();
    let _ = std::thread::Builder::new()
        .name("mogdop-tray".to_string())
        .spawn(move || {
            if gtk::init().is_err() {
                return;
            }
            let Some(icon) = load_tray_icon() else {
                return;
            };
            let (menu, show_item, bypass_item, mute_item, quit_item) = build_tray_menu(lang);
            let show_id = show_item.id().clone();
            let bypass_id = bypass_item.id().clone();
            let mute_id = mute_item.id().clone();
            let quit_id = quit_item.id().clone();

            let _tray = match TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_tooltip("MogDop's Voice Changer")
                .with_icon(icon)
                .build()
            {
                Ok(tray) => tray,
                Err(_) => return,
            };

            let tx_events = tx.clone();
            MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
                let action = if event.id == show_id {
                    Some(TrayAction::Show)
                } else if event.id == bypass_id {
                    Some(TrayAction::ToggleBypass)
                } else if event.id == mute_id {
                    Some(TrayAction::ToggleMute)
                } else if event.id == quit_id {
                    Some(TrayAction::Quit)
                } else {
                    None
                };
                if let Some(act) = action {
                    let _ = tx_events.send(act);
                }
            }));

            gtk::main();
        });
    rx
}

#[cfg(not(target_os = "linux"))]
pub struct TrayHandle {
    _tray: tray_icon::TrayIcon,
    pub receiver: Receiver<TrayAction>,
}

#[cfg(not(target_os = "linux"))]
pub fn start_tray_icon(lang: Language) -> Receiver<TrayAction> {
    let (tx, rx) = mpsc::channel();
    if let Some(icon) = load_tray_icon() {
        let (menu, show_item, bypass_item, mute_item, quit_item) = build_tray_menu(lang);
        let show_id = show_item.id().clone();
        let bypass_id = bypass_item.id().clone();
        let mute_id = mute_item.id().clone();
        let quit_id = quit_item.id().clone();

        if let Ok(tray) = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("MogDop's Voice Changer")
            .with_icon(icon)
            .build()
        {
            // Удерживаем иконку живой до завершения процесса.
            std::mem::forget(tray);
            MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
                let action = if event.id == show_id {
                    Some(TrayAction::Show)
                } else if event.id == bypass_id {
                    Some(TrayAction::ToggleBypass)
                } else if event.id == mute_id {
                    Some(TrayAction::ToggleMute)
                } else if event.id == quit_id {
                    Some(TrayAction::Quit)
                } else {
                    None
                };
                if let Some(act) = action {
                    let _ = tx.send(act);
                }
            }));
        }
    }
    rx
}
