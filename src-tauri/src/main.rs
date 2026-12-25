//! The Windows side of the PC bang. The screens come from the Python server at the counter; this
//! app shows them and adds what a web page cannot do: lock the PC, start games, stay on top of them.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod games;
mod lock;
mod server;
mod setup;

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use games::Games;
use lock::Lock;
use serde::{Deserialize, Serialize};
use setup::{Role, Saved, Setup};
use tauri::ipc::CapabilityBuilder;
use tauri::path::BaseDirectory;
use tauri::webview::{Color, NewWindowResponse};
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, State, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::ManagerExt;

/// What the server's page may ask of this PC. Nothing here takes a path or a command line.
const GRANTED: [&str; 8] =
    ["allow-alive", "allow-shell-info", "allow-set-mode", "allow-drag", "allow-launch", "allow-close-games", "allow-power", "allow-leave-kiosk"];
/// Chromium slows down pages it believes nobody sees, but the clock has to run behind a game too.
/// The first part and the last are what Tauri sets on its own.
const BROWSER: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion \
    --disable-background-timer-throttling --disable-renderer-backgrounding --autoplay-policy=no-user-gesture-required";
/// Only Windows PCs are taken over. On the machine of whoever develops this, the seat screens are
/// an ordinary window.
const KIOSK: bool = cfg!(windows);
/// Pages report in every few seconds. One that has been silent this long has crashed.
const SILENCE: Duration = Duration::from_secs(90);

/// Fits the smallest screens still in use, 1366x768 with a taskbar.
const WINDOW: LogicalSize<f64> = LogicalSize::new(1024.0, 640.0);
const STRIP: LogicalSize<f64> = LogicalSize::new(296.0, 80.0);

struct Shell {
    file: PathBuf,
    saved: Mutex<Option<Saved>>,
    /// Settings can be changed on first start, at the counter, or once the PIN was entered.
    open: Mutex<bool>,
    lock: Mutex<Option<Lock>>,
    games: Mutex<Games>,
    heard: Mutex<Instant>,
    granted: Mutex<HashSet<String>>,
}

impl Shell {
    fn setup(&self) -> Option<Setup> {
        self.saved.lock().unwrap().as_ref().map(|s| s.setup.clone())
    }

    fn is_seat(&self) -> bool {
        self.setup().is_some_and(|s| s.role == Role::Seat)
    }
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    /// In front of everything, with no way out by keyboard.
    Locked,
    /// Fills the screen like any other program.
    Home,
    /// A strip in the corner, on top of the game.
    Dock,
    /// An ordinary window, for the counter and the settings.
    #[serde(skip)]
    Window,
}

fn show(window: &WebviewWindow, mode: Mode) -> tauri::Result<()> {
    let shell = window.state::<Shell>();
    if mode != Mode::Locked {
        shell.lock.lock().unwrap().take();
    }
    if KIOSK {
        let on_top = matches!(mode, Mode::Locked | Mode::Dock);
        window.set_decorations(mode == Mode::Window)?;
        window.set_resizable(mode == Mode::Window)?;
        window.set_skip_taskbar(on_top)?;
        window.set_always_on_top(on_top)?;
        window.set_fullscreen(matches!(mode, Mode::Locked | Mode::Home))?;
    }
    if mode == Mode::Dock {
        if let Some(monitor) = window.primary_monitor()? {
            let (area, scale) = (monitor.work_area(), monitor.scale_factor());
            let size = STRIP.to_physical::<u32>(scale);
            // Below the buttons of a window that fills the screen, and below a browser's toolbar.
            let (right, top) = ((16.0 * scale) as i32, (96.0 * scale) as i32);
            window.set_size(size)?;
            window.set_position(PhysicalPosition::new(area.position.x + area.size.width as i32 - size.width as i32 - right, area.position.y + top))?;
        }
    } else if mode == Mode::Window || !KIOSK {
        window.set_size(WINDOW)?; // it may have been the strip before
        window.center()?;
    }
    window.show()?;
    if mode != Mode::Dock {
        window.unminimize()?;
        window.set_focus()?;
    }
    if KIOSK && mode == Mode::Locked && shell.lock.lock().unwrap().is_none() {
        // Asks the main thread about monitors, so the mutex must not be held meanwhile.
        let lock = Lock::engage(window)?;
        *shell.lock.lock().unwrap() = Some(lock);
    }
    Ok(())
}

fn local_page() -> Url {
    let origin = if cfg!(windows) { "http://tauri.localhost" } else { "tauri://localhost" };
    Url::parse(&format!("{origin}/setup.html")).expect("a constant")
}

fn is_local(url: &Url) -> bool {
    let local = local_page();
    url.scheme() == local.scheme() && url.host() == local.host() && url.port() == local.port()
}

/// The window shows the page inside the app and the server from the setup, and nothing else.
fn may_open(app: &AppHandle, url: &Url) -> bool {
    is_local(url) || app.state::<Shell>().setup().is_some_and(|s| s.url("/").origin() == url.origin())
}

// ---- for the page inside the app ----------------------------------------------------------

#[tauri::command]
fn read_setup(shell: State<Shell>) -> Option<Setup> {
    shell.setup()
}

#[derive(Deserialize)]
struct NewSetup {
    #[serde(flatten)]
    setup: Setup,
    pin: String,
}

#[tauri::command(async)]
fn save_setup(app: AppHandle, shell: State<Shell>, setup: NewSetup) -> Result<(), &'static str> {
    if !*shell.open.lock().unwrap() {
        return Err("wrong_pin");
    }
    let saved = Saved::new(setup.setup, &setup.pin)?;
    saved.store(&shell.file).map_err(|_| "bad_request")?;
    let starter = app.autolaunch();
    let done = if saved.setup.autostart { starter.enable() } else { starter.disable() };
    if let Err(problem) = done {
        eprintln!("start with Windows: {problem}"); // also reported when there was nothing to disable
    }
    *shell.saved.lock().unwrap() = Some(saved);
    Ok(())
}

/// Opens the server's page if the server answers. The page inside the app keeps asking until then.
#[tauri::command(async)]
fn connect(window: WebviewWindow, shell: State<Shell>) -> Result<bool, String> {
    let Some(setup) = shell.setup() else { return Ok(false) };
    if !server::answers(&setup.server) {
        return Ok(false);
    }
    let origin = setup.url("/");
    if shell.granted.lock().unwrap().insert(origin.to_string()) {
        let grant = CapabilityBuilder::new(format!("server-{}", setup.server)).local(false).remote(origin.to_string()).window("main");
        let grant = GRANTED.iter().fold(grant, |g, permission| g.permission(*permission));
        window.add_capability(grant).map_err(|e| e.to_string())?;
    }
    *shell.open.lock().unwrap() = setup.role == Role::Counter;
    let (mode, page) = if setup.role == Role::Seat { (Mode::Locked, "/seat") } else { (Mode::Window, "/counter") };
    show(&window, mode).map_err(|e| e.to_string())?;
    if setup.role == Role::Counter {
        window.maximize().map_err(|e| e.to_string())?;
    }
    window.navigate(setup.url(page)).map_err(|e| e.to_string())?;
    Ok(true)
}

/// The server's page has already checked the counter password with the server. Without a server,
/// the PIN on this PC decides, and leads to the settings.
#[tauri::command(async)]
fn leave_kiosk(window: WebviewWindow, shell: State<Shell>, pin: Option<String>) -> Result<(), String> {
    if !is_local(&window.url().map_err(|e| e.to_string())?) {
        shell.lock.lock().unwrap().take(); // restores what the lock changed in Windows
        window.app_handle().exit(0);
        return Ok(());
    }
    if !shell.saved.lock().unwrap().as_ref().is_some_and(|s| s.opens_with(&pin.unwrap_or_default())) {
        std::thread::sleep(Duration::from_secs(1));
        return Err("wrong_pin".into());
    }
    *shell.open.lock().unwrap() = true;
    show(&window, Mode::Window).map_err(|e| e.to_string())
}

// ---- for the server's page ----------------------------------------------------------------

#[tauri::command]
fn alive(shell: State<Shell>) {
    *shell.heard.lock().unwrap() = Instant::now();
}

#[derive(Serialize)]
struct Info {
    version: &'static str,
    hostname: String,
    mac: String,
    games: Vec<String>,
}

#[tauri::command(async)]
fn shell_info(shell: State<Shell>) -> Info {
    Info {
        version: env!("CARGO_PKG_VERSION"),
        hostname: std::env::var("COMPUTERNAME").unwrap_or_default(),
        mac: shell.setup().map(|s| server::mac(&s.server)).unwrap_or_default(),
        games: shell.games.lock().unwrap().installed(),
    }
}

#[tauri::command]
fn set_mode(window: WebviewWindow, shell: State<Shell>, mode: Mode) -> Result<(), String> {
    if !shell.is_seat() {
        return Ok(());
    }
    show(&window, mode).map_err(|e| e.to_string())
}

/// Moves the strip along with the mouse until its button is let go. The other screens stay put.
#[tauri::command]
fn drag(window: WebviewWindow) -> tauri::Result<()> {
    if window.is_fullscreen()? {
        return Ok(());
    }
    window.start_dragging()
}

#[tauri::command(async)]
fn launch(shell: State<Shell>, game: String) -> Result<(), &'static str> {
    shell.games.lock().unwrap().launch(&game)
}

#[tauri::command(async)]
fn close_games(shell: State<Shell>) {
    shell.games.lock().unwrap().close();
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Power {
    Restart,
    Shutdown,
}

#[tauri::command]
fn power(action: Power) -> Result<(), &'static str> {
    if !KIOSK {
        return Err("bad_request");
    }
    let what = match action {
        Power::Restart => "/r",
        Power::Shutdown => "/s",
    };
    let mut command = Command::new("shutdown");
    command.args([what, "/f", "/t", "0"]);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // no console window
    command.spawn().map(|_| ()).map_err(|_| "bad_request")
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_autostart::Builder::new().build())
        // Windows skips the key hook of a program that reads raw input whenever that program is in
        // front. That is always so on the lock screen, and nothing here needs raw input.
        .device_event_filter(tauri::DeviceEventFilter::Always)
        .invoke_handler(tauri::generate_handler![
            alive, read_setup, save_setup, connect, leave_kiosk, shell_info, set_mode, drag, launch, close_games, power
        ])
        .setup(|app| {
            let file = app.path().app_config_dir()?.join("setup.json");
            let saved = Saved::load(&file);
            let is_seat = saved.as_ref().is_some_and(|s| s.setup.role == Role::Seat);
            // The owner's own list survives updates. The one that ships is a starting point.
            let own = PathBuf::from(std::env::var_os("ProgramData").unwrap_or_default()).join("PC Bang").join("games.json");
            let shipped = app.path().resolve("games.json", BaseDirectory::Resource)?;
            app.manage(Shell {
                file,
                saved: Mutex::new(saved),
                open: Mutex::new(!is_seat),
                lock: Mutex::default(),
                games: Mutex::new(Games::load(&[own, shipped])),
                heard: Mutex::new(Instant::now()),
                granted: Mutex::default(),
            });

            let handle = app.handle().clone();
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("setup.html".into()))
                .title("PC Bang")
                .inner_size(WINDOW.width, WINDOW.height)
                .min_inner_size(STRIP.width, STRIP.height)
                .center()
                .visible(false)
                .background_color(Color(0x14, 0x14, 0x15, 0xFF))
                .additional_browser_args(BROWSER)
                .on_navigation(move |url| may_open(&handle, url))
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .build()?;
            no_browser_keys(&window)?;
            show(&window, if is_seat { Mode::Locked } else { Mode::Window })?;

            let app = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(5));
                let shell = app.state::<Shell>();
                if shell.heard.lock().unwrap().elapsed() > SILENCE {
                    *shell.heard.lock().unwrap() = Instant::now();
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.navigate(local_page());
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            // A seat is only left through the staff door.
            if let WindowEvent::CloseRequested { api, .. } = event {
                let shell = window.state::<Shell>();
                if shell.is_seat() && !*shell.open.lock().unwrap() {
                    api.prevent_close();
                }
            }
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
        let sent = r#"{"role":"seat","server":"192.168.0.10","autostart":true,"pin":"4821"}"#;
        let new: NewSetup = serde_json::from_str(sent).unwrap();
        assert_eq!((new.setup.role, new.setup.autostart, new.pin.as_str()), (Role::Seat, true, "4821"));
        assert!(serde_json::from_str::<Mode>("\"locked\"").is_ok_and(|m| m == Mode::Locked));
        assert!(serde_json::from_str::<Mode>("\"window\"").is_err(), "only the app itself may open the lock like that");
        assert!(serde_json::from_str::<Power>("\"shutdown\"").is_ok());
    }

    #[test]
    fn the_page_inside_the_app_is_told_apart_from_the_server() {
        assert!(is_local(&local_page()));
        for other in ["http://192.168.0.10:8787/setup.html", "http://tauri.localhost:8787/", "https://tauri.localhost/", "http://localhost/"] {
            assert!(!is_local(&Url::parse(other).unwrap()), "{other}");
        }
    }
}
