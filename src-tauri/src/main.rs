//! PC Bang's window. It shows what the guard says, which is a service of its own and keeps to the rules about games
//! whether this window is open or not. And it does what a service cannot: open games the way a double-click does, ask
//! them to close, tell whether somebody uses the PC, and shrink to a strip that stays on top of a game.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod desktop;
mod keyboard;
mod link;
mod start;
mod tray;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use link::Link;
use serde::Deserialize;
use serde_json::Value;
use tauri::webview::{Color, NewWindowResponse};
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State, Theme, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tray::Tray;

/// Chromium slows down pages it believes nobody sees, but the clock has to run behind a game too. And it
/// leaves the graphics card to the game: these pages do not need one, and its driver has one thing less to
/// trip over. The first part and the last are what Tauri sets on its own.
const BROWSER: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion \
    --disable-background-timer-throttling --disable-renderer-backgrounding --disable-gpu --autoplay-policy=no-user-gesture-required";

/// The window opens maximized. This is its size otherwise, and the smallest that still shows everything.
const WINDOW: LogicalSize<f64> = LogicalSize::new(1100.0, 680.0);
const LEAST: LogicalSize<f64> = LogicalSize::new(880.0, 560.0);
const STRIP: LogicalSize<f64> = LogicalSize::new(296.0, 80.0);

/// The guard starts the app like this when somebody signs in, so that no window is in the way.
const HIDDEN: &str = "--hidden";

struct Shell {
    link: Link,
    /// Where the window goes back to, for as long as it is the strip.
    before: Mutex<Option<Place>>,
    /// When somebody last clicked on the X.
    closing: Mutex<Option<Instant>>,
    /// The app started without a window, and nobody has opened it so far.
    unseen: AtomicBool,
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
    Ok(())
}

/// Brings the window up, from the icon next to the clock or from behind a game.
fn show(window: &WebviewWindow) {
    let shell = window.state::<Shell>();
    let _ = window.show();
    let _ = window.unminimize();
    if shell.unseen.swap(false, Ordering::Relaxed) {
        let _ = window.maximize(); // while it is hidden, it would get the wrong size
    }
    if shell.before.lock().unwrap().is_none() {
        // Windows gives a program the keyboard only right after somebody has used it. This works without that.
        let _ = window.set_always_on_top(true);
        let _ = window.set_always_on_top(false);
    }
    let _ = window.set_focus();
}

/// Somebody wants to see PC Bang, and not the strip.
fn open(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        show(&window);
        let _ = window.eval("dispatchEvent(new Event('wanted'))");
    }
}

/// The page explains the first time that PC Bang stays open next to the clock, and then has the window hidden.
/// If it does not answer, a second click on the X hides the window anyway.
fn close(window: &WebviewWindow) {
    let shell = window.state::<Shell>();
    let before = shell.closing.lock().unwrap().replace(Instant::now());
    if before.is_some_and(|at| at.elapsed() < Duration::from_secs(60)) {
        let _ = hide(window.clone(), shell);
    } else {
        let _ = window.eval("dispatchEvent(new Event('closing'))");
    }
}

fn local(url: &Url) -> bool {
    url.as_str().starts_with(if cfg!(windows) { "http://tauri.localhost/" } else { "tauri://localhost/" })
}

// ---- for the page -------------------------------------------------------------------------

/// The page is there, and wants to know what it has missed.
#[tauri::command]
fn hello(shell: State<Shell>) -> Vec<Value> {
    shell.link.page_is_here()
}

/// From the page to the guard, which knows what it wants to hear.
#[tauri::command]
fn say(shell: State<Shell>, words: Value) {
    shell.link.say(words);
}

#[tauri::command]
fn set_mode(window: WebviewWindow, shell: State<Shell>, mode: Mode) -> tauri::Result<()> {
    let mut before = shell.before.lock().unwrap();
    match (mode, before.take()) {
        (Mode::Strip, None) => *before = Some(to_strip(&window)?),
        (Mode::Window, Some(place)) => {
            to_window(&window, place)?;
            window.set_focus()?;
        }
        (_, unchanged) => *before = unchanged,
    }
    Ok(())
}

/// From the strip back to the game, if one is open.
#[tauri::command(async)]
fn back(shell: State<Shell>) {
    shell.link.back();
}

/// Moves the strip along with the mouse until its button is let go.
#[tauri::command]
fn drag(window: WebviewWindow) -> tauri::Result<()> {
    window.start_dragging()
}

/// PC Bang goes on next to the clock.
#[tauri::command]
fn hide(window: WebviewWindow, shell: State<Shell>) -> tauri::Result<()> {
    *shell.closing.lock().unwrap() = None;
    let place = shell.before.lock().unwrap().take();
    place.map_or(Ok(()), |place| to_window(&window, place))?;
    window.hide()
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

#[tauri::command(async)]
fn speak(tray: State<Tray>, korean: bool) -> tauri::Result<()> {
    tray.say(korean)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !args.iter().any(|arg| arg == HIDDEN) {
                open(app); // somebody started the app again
            }
        }))
        .invoke_handler(tauri::generate_handler![hello, say, set_mode, back, drag, hide, quit, speak])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if let Some(window) = window.get_webview_window("main") {
                    close(&window);
                }
            }
        })
        .setup(|app| {
            forget_older_versions();
            let hidden = std::env::args().any(|arg| arg == HIDDEN);
            let (link, words) = Link::new();
            app.manage(Shell { link, before: Mutex::default(), closing: Mutex::default(), unseen: AtomicBool::new(hidden) });
            let icon = app.default_window_icon().cloned().ok_or("no icon")?;
            app.manage(Tray::new(app.handle(), icon, open)?);
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("pc.html".into()))
                .title("PC Bang")
                .theme(Some(Theme::Dark))
                .background_color(Color(0x14, 0x14, 0x15, 0xFF))
                .inner_size(WINDOW.width, WINDOW.height)
                .min_inner_size(LEAST.width, LEAST.height)
                .prevent_overflow()
                .center()
                .maximized(!hidden)
                .visible(!hidden)
                .additional_browser_args(BROWSER)
                .on_navigation(local)
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .build()?;
            no_browser_keys(&window)?;
            link::run(app.handle(), words);
            if !hidden {
                show(&window); // the guard may have started it, and Windows would leave it behind the others
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the app could not start");
}

/// Up to version 0.4, the app started with Windows by itself, and kept a password in its first one. Now the guard
/// starts it.
fn forget_older_versions() {
    #[cfg(windows)]
    if let Ok(run) = windows_registry::CURRENT_USER.options().write().open(r"Software\Microsoft\Windows\CurrentVersion\Run") {
        let _ = run.remove_value("PC Bang");
    }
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
    fn what_the_page_sends_is_understood() {
        assert!(serde_json::from_str::<Mode>("\"window\"").is_ok_and(|m| m == Mode::Window));
        assert!(serde_json::from_str::<Mode>("\"strip\"").is_ok_and(|m| m == Mode::Strip));
    }

    #[test]
    fn only_the_page_of_the_app_opens() {
        let page = if cfg!(windows) { "http://tauri.localhost/pc.html" } else { "tauri://localhost/pc.html" };
        assert!(local(&Url::parse(page).unwrap()));
        for other in ["http://127.0.0.1:8787/", "http://tauri.localhost.example.com/", "https://example.com/"] {
            assert!(!local(&Url::parse(other).unwrap()), "{other}");
        }
    }
}
