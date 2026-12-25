//! The Windows side of the PC bang. The screens come from a Python server, which this app brings
//! along and runs. The app shows them in an ordinary window and adds what a web page cannot do: start
//! games, and shrink to a strip that stays on top of them.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod games;
mod job;
mod pc;
mod server;

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use games::Games;
use serde::Deserialize;
use server::{first_of, Found, Server};
use tauri::webview::{Color, NewWindowResponse};
use tauri::{LogicalSize, Manager, PhysicalPosition, PhysicalSize, State, Theme, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// Chromium slows down pages it believes nobody sees, but the clock has to run behind a game too.
/// The first part and the last are what Tauri sets on its own.
const BROWSER: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion \
    --disable-background-timer-throttling --disable-renderer-backgrounding --autoplay-policy=no-user-gesture-required";

/// The window opens maximized. This is its size otherwise, and the smallest that still shows everything.
const WINDOW: LogicalSize<f64> = LogicalSize::new(1100.0, 680.0);
const LEAST: LogicalSize<f64> = LogicalSize::new(880.0, 560.0);
const STRIP: LogicalSize<f64> = LogicalSize::new(296.0, 80.0);

struct Shell {
    games: Games,
    server: Mutex<Server>,
    /// Where the window goes back to, for as long as it is the strip.
    before: Mutex<Option<Place>>,
}

struct Place {
    maximized: bool,
    position: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    /// One like any other.
    Window,
    /// Small, in the corner and on top of the game.
    Strip,
}

fn to_strip(window: &WebviewWindow) -> tauri::Result<Place> {
    let maximized = window.is_maximized()?;
    if maximized {
        window.unmaximize()?;
    }
    let place = Place { maximized, position: window.outer_position()?, size: window.inner_size()? };
    window.set_min_size(Some(STRIP))?;
    window.set_resizable(false)?;
    window.set_maximizable(false)?; // or Windows does it when the strip is dragged to the top of the screen
    window.set_decorations(false)?;
    window.set_always_on_top(true)?;
    if let Some(monitor) = window.current_monitor()? {
        let (area, scale) = (monitor.work_area(), monitor.scale_factor());
        let size = STRIP.to_physical::<u32>(scale);
        // Below the buttons of a window that fills the screen, and below a browser's toolbar.
        let (right, top) = ((16.0 * scale) as i32, (96.0 * scale) as i32);
        window.set_size(size)?;
        window.set_position(PhysicalPosition::new(area.position.x + area.size.width as i32 - size.width as i32 - right, area.position.y + top))?;
    }
    Ok(place)
}

fn to_window(window: &WebviewWindow, place: Place) -> tauri::Result<()> {
    window.set_always_on_top(false)?;
    window.set_decorations(true)?;
    window.set_maximizable(true)?;
    window.set_resizable(true)?;
    window.set_position(place.position)?; // first, because the strip may be on a screen with another scale by now
    window.set_size(place.size)?;
    window.set_min_size(Some(LEAST))?;
    if place.maximized {
        window.maximize()?;
    }
    window.set_focus()
}

/// The window shows the page inside the app and those of the server, and nothing else.
fn may_open(url: &Url) -> bool {
    let local = if cfg!(windows) { "http://tauri.localhost/" } else { "tauri://localhost/" };
    url.as_str().starts_with(local) || url.origin() == server::url("/").origin()
}

// ---- for the page inside the app ----------------------------------------------------------

/// Opens the server's page if the server is up. The page inside the app keeps asking until then.
#[tauri::command(async)]
fn connect(window: WebviewWindow) -> tauri::Result<Found> {
    let found = server::look();
    if found == Found::Server {
        window.navigate(server::url("/seat"))?;
    }
    Ok(found)
}

// ---- for the server's page ----------------------------------------------------------------

#[tauri::command(async)]
fn installed(shell: State<Shell>) -> Vec<String> {
    shell.games.installed()
}

#[tauri::command(async)]
fn launch(shell: State<Shell>, game: String) -> Result<(), &'static str> {
    shell.games.launch(&game)
}

#[tauri::command]
fn set_mode(window: WebviewWindow, shell: State<Shell>, mode: Mode) -> tauri::Result<()> {
    let mut before = shell.before.lock().unwrap();
    match (mode, before.take()) {
        (Mode::Strip, None) => *before = Some(to_strip(&window)?),
        (Mode::Window, Some(place)) => to_window(&window, place)?,
        (_, unchanged) => *before = unchanged,
    }
    Ok(())
}

/// Moves the strip along with the mouse until its button is let go.
#[tauri::command]
fn drag(window: WebviewWindow) -> tauri::Result<()> {
    window.start_dragging()
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            // Somebody started the app again. They want to see it, and not the strip.
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
                let _ = window.eval("dispatchEvent(new Event('wanted'))");
            }
        }))
        .invoke_handler(tauri::generate_handler![connect, installed, launch, set_mode, drag])
        .setup(|app| {
            let folder = app.path().app_config_dir()?;
            let _ = std::fs::remove_file(folder.join("setup.json")); // the password of version 0.2.0
            // Files of the owner's own survive updates. The ones that ship are a starting point.
            let own = PathBuf::from(std::env::var_os("ProgramData").unwrap_or_default()).join("PC Bang");
            let shipped = std::env::current_exe()?.with_file_name("");
            let venue = first_of([own.join("venue.toml"), shipped.join("server").join("venue.toml")]);
            app.manage(Shell {
                games: Games::load(&[own.join("games.json"), shipped.join("games.json")]),
                server: Mutex::new(Server::new(shipped.join("server").join("python.exe"), venue, folder)),
                before: Mutex::default(),
            });
            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                let _ = handle.state::<Shell>().server.lock().unwrap().keep_running();
                std::thread::sleep(Duration::from_secs(5));
            });

            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("starting.html".into()))
                .title("PC Bang")
                .theme(Some(Theme::Dark))
                .background_color(Color(0x14, 0x14, 0x15, 0xFF))
                .inner_size(WINDOW.width, WINDOW.height)
                .min_inner_size(LEAST.width, LEAST.height)
                .prevent_overflow()
                .center()
                .maximized(true)
                .additional_browser_args(BROWSER)
                .on_navigation(may_open)
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .build()?;
            no_browser_keys(&window)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the app could not start");
}

/// Turns off F5, Ctrl+P and the other browser shortcuts, from the next page on.
#[cfg(windows)]
fn no_browser_keys(window: &WebviewWindow) -> tauri::Result<()> {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3;
    use windows::core::Interface;

    window.with_webview(|webview| {
        // SAFETY: called on the main thread, which owns the web view.
        let done = unsafe {
            (|| webview.controller().CoreWebView2()?.Settings()?.cast::<ICoreWebView2Settings3>()?.SetAreBrowserAcceleratorKeysEnabled(false))()
        };
        if let Err(problem) = done {
            eprintln!("browser shortcuts stay on: {problem}");
        }
    })
}

#[cfg(not(windows))]
fn no_browser_keys(_: &WebviewWindow) -> tauri::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_pages_send_is_understood() {
        assert!(serde_json::from_str::<Mode>("\"window\"").is_ok_and(|m| m == Mode::Window));
        assert!(serde_json::from_str::<Mode>("\"strip\"").is_ok_and(|m| m == Mode::Strip));
        assert_eq!(serde_json::to_string(&Found::Server).unwrap(), "\"server\"");
    }

    #[test]
    fn only_pages_of_the_app_and_its_server_open() {
        let local = if cfg!(windows) { "http://tauri.localhost/starting.html" } else { "tauri://localhost/starting.html" };
        assert!(may_open(&Url::parse(local).unwrap()) && may_open(&server::url("/seat")));
        for other in ["http://192.168.0.10:8787/seat", "http://tauri.localhost:8787/", "https://tauri.localhost/", "http://127.0.0.1/", "https://127.0.0.1:8787/"] {
            assert!(!may_open(&Url::parse(other).unwrap()), "{other}");
        }
    }
}
