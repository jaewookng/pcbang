//! The icon next to the clock. PC Bang stays there when its window is closed, and with it the counter.

use std::sync::Arc;

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Wry};

use crate::autostart::Autostart;

pub struct Tray {
    open: MenuItem<Wry>,
    autostart: CheckMenuItem<Wry>,
    exit: MenuItem<Wry>,
    choice: Arc<Autostart>,
}

impl Tray {
    pub fn new(app: &AppHandle, icon: Image, choice: Autostart, open: fn(&AppHandle), quit: fn(&AppHandle)) -> tauri::Result<Self> {
        let tray = Self {
            open: MenuItem::with_id(app, "open", "", true, None::<&str>)?,
            autostart: CheckMenuItem::with_id(app, "autostart", "", true, choice.is_on(), None::<&str>)?,
            exit: MenuItem::with_id(app, "exit", "", true, None::<&str>)?,
            choice: Arc::new(choice),
        };
        tray.say(false, false)?;
        let (check, choice) = (tray.autostart.clone(), tray.choice.clone());
        TrayIconBuilder::with_id("main")
            .icon(icon)
            .tooltip("PC Bang")
            .menu(&Menu::with_items(app, &[&tray.open, &tray.autostart, &tray.exit])?)
            .show_menu_on_left_click(false)
            .on_menu_event(move |app, event| match event.id.as_ref() {
                "open" => open(app),
                "autostart" => {
                    choice.set(!choice.is_on());
                    let _ = check.set_checked(choice.is_on());
                }
                "exit" => quit(app),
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

    /// In the language of the page. Where the counter runs, closing the app closes the counter too.
    pub fn say(&self, korean: bool, host: bool) -> tauri::Result<()> {
        let pick = |english, other| if korean { other } else { english };
        self.open.set_text(pick("Open PC Bang", "PC Bang 열기"))?;
        self.autostart.set_text(pick("Start with Windows", "Windows와 함께 시작"))?;
        self.exit.set_text(if host { pick("Exit and close the counter", "카운터까지 닫고 종료") } else { pick("Exit", "종료") })
    }

    pub fn starts_with_windows(&self) -> bool {
        self.choice.is_on()
    }

    pub fn start_with_windows(&self, on: bool) -> tauri::Result<()> {
        self.choice.set(on);
        self.autostart.set_checked(self.choice.is_on())
    }
}
