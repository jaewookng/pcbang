//! The Windows side of the PC bang. The screens come from a Python server, which this app brings along and
//! runs, or from the server on another PC that this one joined. The app shows them in an ordinary window and
//! adds what a web page cannot do: start games, keep to the rule about them, tell the counter how the PC is
//! doing, and shrink to a strip that stays on top of a game.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ask;
mod autostart;
mod crashes;
mod forward;
mod games;
mod gate;
mod home;
mod job;
mod keyboard;
mod others;
mod pc;
mod programs;
mod server;
mod steam;
mod tray;
mod vitals;
mod watch;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use autostart::Autostart;
use games::{Button, Games};
use home::{Home, Role, Step, There};
use others::Other;
use serde::{Deserialize, Serialize};
use server::{first_of, Server};
use tauri::webview::{Color, NewWindowResponse};
use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, RunEvent, State, Theme, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};
use tray::Tray;
use watch::Watch;

/// Chromium slows down pages it believes nobody sees, but the clock has to run behind a game too. And it
/// leaves the graphics card to the game: these pages do not need one, and its driver has one thing less to
/// trip over. The first part and the last are what Tauri sets on its own.
const BROWSER: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion \
    --disable-background-timer-throttling --disable-renderer-backgrounding --disable-gpu --autoplay-policy=no-user-gesture-required";

/// The page that ships inside the app.
const START: &str = "starting.html";
/// Windows starts the app with it, so that no window is in the way.
const HIDDEN: &str = "--hidden";

/// The window opens maximized. This is its size otherwise, and the smallest that still shows everything.
const WINDOW: LogicalSize<f64> = LogicalSize::new(1100.0, 680.0);
const LEAST: LogicalSize<f64> = LogicalSize::new(880.0, 560.0);
const STRIP: LogicalSize<f64> = LogicalSize::new(296.0, 80.0);

struct Shell {
    games: Arc<Games>,
    watch: Arc<Watch>,
    home: Mutex<Home>,
    /// Where the window goes back to, for as long as it is the strip.
    before: Mutex<Option<Place>>,
    /// When somebody last clicked on the X.
    closing: Mutex<Option<Instant>>,
    /// The app started without a window, and nobody has opened it so far.
    unseen: AtomicBool,
    gone: AtomicBool,
}

impl Shell {
    fn role(&self) -> Option<Role> {
        self.home.lock().unwrap().role().cloned()
    }

    fn there(&self) -> Option<There> {
        self.role()?.there()
    }

    fn be(&self, role: Role) -> bool {
        let mut home = self.home.lock().unwrap();
        if home.role() == Some(&Role::Host) && role != Role::Host {
            self.watch.bye(Role::Host.there(), "closed"); // the counter here closes with the server
        }
        let done = home.be(role);
        self.watch.moved();
        done.is_ok()
    }

    /// Tells the server once that this was no crash.
    fn leave(&self, why: &str) {
        if !self.gone.swap(true, Ordering::Relaxed) {
            self.watch.bye(self.there(), why);
        }
    }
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

/// Back from the strip, if it is one.
fn restore(window: &WebviewWindow) -> tauri::Result<()> {
    let place = window.state::<Shell>().before.lock().unwrap().take();
    place.map_or(Ok(()), |place| to_window(window, place))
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

fn exit(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        app.state::<Shell>().leave("closed");
        app.exit(0);
    });
}

fn local(path: &str) -> Url {
    let origin = if cfg!(windows) { "http://tauri.localhost/" } else { "tauri://localhost/" };
    Url::parse(&format!("{origin}{path}")).expect("a constant")
}

/// The window shows the page inside the app and those of the server, and nothing else.
fn may_open(url: &Url) -> bool {
    url.as_str().starts_with(local("").as_str()) || url.origin() == server::url("/").origin()
}

// ---- for the page inside the app ----------------------------------------------------------

/// Opens the seat's page if it is ready. The page inside the app keeps asking until then. `again`: somebody
/// asks the counter on the other PC once more.
#[tauri::command(async)]
fn connect(window: WebviewWindow, shell: State<Shell>, again: bool) -> tauri::Result<Step> {
    let _ = shell.home.lock().unwrap().keep_running();
    let step = shell.role().map_or(Step::Choose, |role| role.step(again));
    if let Step::Open { path } = &step {
        window.navigate(server::url(path))?;
    }
    Ok(step)
}

#[tauri::command(async)]
fn others() -> Vec<Other> {
    others::look()
}

/// This PC runs a PC bang of its own.
#[tauri::command(async)]
fn be_host(shell: State<Shell>) -> bool {
    shell.be(Role::Host)
}

/// It is a seat at another one. `at` is an address or a name, as somebody typed it.
#[tauri::command(async)]
fn join(shell: State<Shell>, at: String, name: String) -> bool {
    let Some(place) = others::place(&at) else { return false };
    let name = if name.is_empty() { place.clone() } else { name };
    Role::guest(place, name).is_ok_and(|role| shell.be(role))
}

// ---- for the server's page ----------------------------------------------------------------

#[tauri::command(async)]
fn installed(shell: State<Shell>) -> Vec<Button> {
    shell.games.buttons()
}

#[tauri::command(async)]
fn launch(shell: State<Shell>, game: String) -> Result<(), &'static str> {
    if shell.games.found().iter().any(|found| found.game && found.id == game) {
        shell.watch.open(&game, shell.there())?;
    }
    shell.games.launch(&game)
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
    shell.watch.back();
}

/// Moves the strip along with the mouse until its button is let go.
#[tauri::command]
fn drag(window: WebviewWindow) -> tauri::Result<()> {
    window.start_dragging()
}

/// What the dialog about this PC shows.
#[derive(Serialize)]
struct About {
    host: bool,
    /// The other PC, for one that joined it.
    at: String,
    autostart: bool,
}

#[tauri::command(async)]
fn about(shell: State<Shell>, tray: State<Tray>) -> About {
    let at = if let Some(Role::Guest { name, .. }) = shell.role() { name } else { String::new() };
    About { host: at.is_empty(), at, autostart: tray.starts_with_windows() }
}

#[tauri::command(async)]
fn start_with_windows(tray: State<Tray>, on: bool) -> tauri::Result<()> {
    tray.start_with_windows(on)
}

/// Back to the page inside the app, to join another PC or to stop doing so.
#[tauri::command(async)]
fn choose(window: WebviewWindow) -> tauri::Result<()> {
    window.navigate(local(&format!("{START}#choose")))
}

// ---- for both -----------------------------------------------------------------------------

/// PC Bang goes on next to the clock.
#[tauri::command]
fn hide(window: WebviewWindow, shell: State<Shell>) -> tauri::Result<()> {
    *shell.closing.lock().unwrap() = None;
    restore(&window)?;
    window.hide()
}

#[tauri::command]
fn quit(app: AppHandle) {
    exit(&app);
}

#[tauri::command(async)]
fn speak(tray: State<Tray>, shell: State<Shell>, korean: bool) -> tauri::Result<()> {
    tray.say(korean, shell.role() == Some(Role::Host))
}

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !args.iter().any(|arg| arg == HIDDEN) {
                open(app); // somebody started the app again
            }
        }))
        .invoke_handler(tauri::generate_handler![
            connect, others, be_host, join, installed, launch, set_mode, back, drag, about, start_with_windows, choose, hide, quit, speak
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if let Some(window) = window.get_webview_window("main") {
                    close(&window);
                }
            }
        })
        .setup(|app| {
            let hidden = std::env::args().any(|arg| arg == HIDDEN);
            let folder = app.path().app_config_dir()?;
            let _ = std::fs::remove_file(folder.join("setup.json")); // the password of version 0.2.0
            // Files of the owner's own survive updates. The ones that ship are a starting point.
            let own = PathBuf::from(std::env::var_os("ProgramData").unwrap_or_default()).join("PC Bang");
            let shipped = std::env::current_exe()?.with_file_name("");
            let venue = first_of([own.join("venue.toml"), shipped.join("server").join("venue.toml")]);
            let games = Arc::new(Games::load(&[own.join("games.json"), shipped.join("games.json")]));
            let server = Server::new(shipped.join("server").join("python.exe"), venue, folder.clone());
            let shell = Shell {
                watch: Arc::new(Watch::new(games.clone())),
                games,
                home: Mutex::new(Home::new(folder.clone(), server)),
                before: Mutex::default(),
                closing: Mutex::default(),
                unseen: AtomicBool::new(hidden),
                gone: AtomicBool::default(),
            };
            if shell.role().is_none() && folder.join("pcbang.db").exists() {
                shell.be(Role::Host); // as in the versions that could be nothing else
            }
            app.manage(shell);
            let icon = app.default_window_icon().cloned().ok_or("no icon")?;
            app.manage(Tray::new(app.handle(), icon, Autostart::new(&folder), open, exit)?);

            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App(START.into()))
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
                .on_navigation(may_open)
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .build()?;
            no_browser_keys(&window)?;
            before_sleep(&window)?;

            let handle = app.handle().clone();
            std::thread::spawn(move || watch_over(&handle));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("the app could not start");
    app.run(|app, event| {
        if let RunEvent::Exit = event {
            app.state::<Shell>().leave("off"); // Windows turns off. Whoever closes the app has said so before
        }
    });
}

/// Keeps the server up and looks after the games, for as long as the app runs.
fn watch_over(app: &AppHandle) {
    let (there, refused, happened) = (app.clone(), app.clone(), app.clone());
    let watch = app.state::<Shell>().watch.clone();
    watch.start(
        move || there.state::<Shell>().there(),
        move || {
            // The counter has let this PC go. The page inside the app knows what to do.
            if let Some(window) = refused.get_webview_window("main") {
                if refused.state::<Shell>().role() != Some(Role::Host) && window.url().is_ok_and(|url| url.origin() == server::url("/").origin()) {
                    let _ = restore(&window);
                    let _ = window.navigate(local(START));
                }
            }
        },
        move |event| {
            if let Some(window) = happened.get_webview_window("main") {
                if event.kind == "stopped" {
                    show(&window);
                }
                let _ = window.eval(format!("dispatchEvent(new CustomEvent('gate', {{ detail: {} }}))", serde_json::json!(event)));
            }
        },
    );
    loop {
        let _ = app.state::<Shell>().home.lock().unwrap().keep_running();
        std::thread::sleep(Duration::from_secs(5));
    }
}

/// Tells the counter that the PC falls asleep, and asks Windows to end this app before the server it needs for
/// saying that Windows turns off.
#[cfg(windows)]
fn before_sleep(window: &WebviewWindow) -> tauri::Result<()> {
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Threading::SetProcessShutdownParameters;
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{PBT_APMSUSPEND, WM_POWERBROADCAST};

    unsafe extern "system" fn listen(window: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, app: usize) -> LRESULT {
        if message == WM_POWERBROADCAST && w.0 == PBT_APMSUSPEND as usize {
            // SAFETY: the handle below, which is never freed.
            let app = unsafe { &*(app as *const AppHandle) };
            let shell = app.state::<Shell>();
            shell.watch.bye(shell.there(), "asleep");
        }
        // SAFETY: passes on what Windows sent.
        unsafe { DefSubclassProc(window, message, w, l) }
    }

    let app: &'static AppHandle = Box::leak(Box::new(window.app_handle().clone()));
    let window = window.hwnd()?;
    // SAFETY: this is the thread of the window, and what it is given lives as long as the app.
    unsafe {
        let _ = SetProcessShutdownParameters(0x3F0, 0); // others have 0x280, and higher ones go first
        let _ = SetWindowSubclass(window, Some(listen), 1, std::ptr::from_ref(app) as usize);
    }
    Ok(())
}

#[cfg(not(windows))]
fn before_sleep(_: &WebviewWindow) -> tauri::Result<()> {
    Ok(())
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
    }

    #[test]
    fn only_pages_of_the_app_and_its_server_open() {
        assert!(may_open(&local("starting.html#choose")) && may_open(&server::url("/seat")));
        for other in ["http://192.168.0.10:8787/seat", "http://tauri.localhost:8787/", "https://tauri.localhost/", "http://127.0.0.1/", "https://127.0.0.1:8787/"] {
            assert!(!may_open(&Url::parse(other).unwrap()), "{other}");
        }
    }
}
