//! The icon next to the clock. PC Bang stays there when its window is closed.

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Wry};

pub struct Tray {
    open: MenuItem<Wry>,
    exit: MenuItem<Wry>,
}

impl Tray {
    pub fn new(app: &AppHandle, icon: Image, open: fn(&AppHandle)) -> tauri::Result<Self> {
        let tray = Self { open: MenuItem::with_id(app, "open", "", true, None::<&str>)?, exit: MenuItem::with_id(app, "exit", "", true, None::<&str>)? };
        tray.say(false)?;
        TrayIconBuilder::with_id("main")
            .icon(icon)
            .tooltip("PC Bang")
            .menu(&Menu::with_items(app, &[&tray.open, &tray.exit])?)
            .show_menu_on_left_click(false)
            .on_menu_event(move |app, event| match event.id.as_ref() {
                "open" => open(app),
                "exit" => app.exit(0),
                _ => {}
            })
            .on_tray_icon_event(move |icon, event| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                    open(icon.app_handle());
                }
            })
            .build(app)?;
        Ok(tray)
    }

    /// In the language of the page. The rules about games go on without the window, and the menu says so.
    pub fn say(&self, korean: bool) -> tauri::Result<()> {
        let pick = |english, other| if korean { other } else { english };
        self.open.set_text(pick("Open PC Bang", "PC Bang 열기"))?;
        self.exit.set_text(pick("Exit (time for games still counts)", "종료 (게임 시간은 계속 적용됩니다)"))
    }
}
