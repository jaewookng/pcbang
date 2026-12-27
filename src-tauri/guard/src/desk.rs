//! Where PC Bang's window talks to the guard. Only programs on this PC get here, and only with the word that is in a
//! file next to the guard. Whoever has it can do no more than the window can.

use std::collections::HashMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Error, Message, WebSocket};

use crate::brain::{App, Wish};

const TURN: Duration = Duration::from_millis(100);
const PATIENCE: Duration = Duration::from_secs(5);
/// There is one window for each person who is signed in.
const MOST: usize = 16;
const LONGEST: usize = 64 << 10;

/// The file that says where the desk is.
#[derive(Debug, Deserialize, Serialize)]
pub struct Door {
    port: u16,
    word: String,
}

const DOOR: &str = "door.json";

pub enum Visit {
    Here(App, u32),
    Wants(App, Wish),
    Gone(App),
}

pub struct Desk {
    apps: Arc<Mutex<HashMap<App, Sender<Value>>>>,
}

impl Desk {
    /// `pages`: also let in a page in a browser, which only makes sense while developing.
    pub fn open(folder: &Path, pages: bool, visit: impl Fn(Visit) + Clone + Send + 'static) -> io::Result<Self> {
        let desk = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let door = Door { port: desk.local_addr()?.port(), word: random_word() };
        let file = folder.join(DOOR);
        fs::write(file.with_extension("new"), serde_json::to_vec(&door)?)?;
        fs::rename(file.with_extension("new"), file)?;
        let apps: Arc<Mutex<HashMap<App, Sender<Value>>>> = Arc::default();
        let all = apps.clone();
        thread::spawn(move || {
            for (stream, app) in desk.incoming().flatten().zip(1..) {
                if all.lock().unwrap().len() >= MOST {
                    continue;
                }
                let (tell, told) = channel();
                let (all, visit, word) = (all.clone(), visit.clone(), door.word.clone());
                thread::spawn(move || {
                    let Some((socket, session)) = let_in(stream, &word, pages) else { return };
                    all.lock().unwrap().insert(app, tell);
                    visit(Visit::Here(app, session));
                    serve(socket, &told, |wish| visit(Visit::Wants(app, wish)));
                    all.lock().unwrap().remove(&app);
                    visit(Visit::Gone(app));
                });
            }
        });
        Ok(Self { apps })
    }

    /// To one window, or to all of them.
    pub fn tell(&self, app: Option<App>, words: &Value) {
        let apps = self.apps.lock().unwrap();
        for (_, tell) in apps.iter().filter(|(id, _)| app.is_none_or(|app| app == **id)) {
            let _ = tell.send(words.clone());
        }
    }
}

pub fn random_word() -> String {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).expect("every system has random numbers");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn config() -> WebSocketConfig {
    WebSocketConfig::default().max_message_size(Some(LONGEST)).max_frame_size(Some(LONGEST))
}

/// The address is `/WORD/SESSION`.
fn let_in(stream: TcpStream, word: &str, pages: bool) -> Option<(WebSocket<TcpStream>, u32)> {
    stream.set_read_timeout(Some(PATIENCE)).ok()?;
    stream.set_write_timeout(Some(PATIENCE)).ok()?;
    stream.set_nodelay(true).ok()?;
    let mut session = None;
    #[allow(clippy::result_large_err)] // this is how the library wants it
    let look = |request: &Request, response: Response| {
        let (theirs, number) = request.uri().path().trim_start_matches('/').split_once('/').unwrap_or_default();
        session = number.parse().ok().filter(|_| theirs == word && (pages || !request.headers().contains_key("origin")));
        if session.is_some() {
            return Ok(response);
        }
        let mut no = ErrorResponse::new(None);
        *no.status_mut() = tungstenite::http::StatusCode::FORBIDDEN;
        Err(no)
    };
    let socket = tungstenite::accept_hdr_with_config(stream, look, Some(config())).ok()?;
    socket.get_ref().set_read_timeout(Some(TURN)).ok()?;
    Some((socket, session?))
}

/// Until one of them leaves. Words that make no sense are skipped.
fn serve<W: for<'a> Deserialize<'a>>(mut socket: WebSocket<TcpStream>, told: &Receiver<Value>, heard: impl Fn(W)) {
    loop {
        match socket.read() {
            Ok(Message::Text(text)) => {
                if let Ok(words) = serde_json::from_str(&text) {
                    heard(words);
                }
            }
            Ok(_) => {}
            Err(Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => return,
        }
        loop {
            match told.try_recv() {
                Ok(words) => {
                    if socket.send(Message::text(words.to_string())).is_err() {
                        return;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    let _ = socket.close(None);
                    let _ = socket.flush();
                    return;
                }
            }
        }
    }
}

/// The other side, for the window: stays connected to the guard on this PC and says when it is not.
pub fn visit(folder: &Path, session: u32, words: &Receiver<Value>, heard: impl Fn(Value)) {
    loop {
        if let Some(socket) = come_in(folder, session) {
            serve(socket, words, &heard);
        }
        heard(json!({ "type": "nobody" }));
        thread::sleep(Duration::from_secs(1));
        while words.try_recv().is_ok() {} // whatever was wanted in the meantime
    }
}

fn come_in(folder: &Path, session: u32) -> Option<WebSocket<TcpStream>> {
    let door: Door = serde_json::from_slice(&fs::read(folder.join(DOOR)).ok()?).ok()?;
    let stream = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, door.port).into(), PATIENCE).ok()?;
    stream.set_read_timeout(Some(PATIENCE)).ok()?;
    stream.set_write_timeout(Some(PATIENCE)).ok()?;
    stream.set_nodelay(true).ok()?;
    let (socket, _) = tungstenite::client::client_with_config(format!("ws://127.0.0.1:{}/{}/{session}", door.port, door.word), stream, None).ok()?;
    socket.get_ref().set_read_timeout(Some(TURN)).ok()?;
    Some(socket)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pc::tests::Folder;

    fn next<T>(from: &Receiver<T>) -> T {
        from.recv_timeout(Duration::from_secs(10)).unwrap()
    }

    #[test]
    fn a_window_and_the_guard_talk() {
        let folder = Folder::with("desk", &[]);
        let (visits, all) = channel();
        let desk = Desk::open(&folder.0, false, move |visit| _ = visits.send(visit)).unwrap();
        let ((want, wants), (hear, heard)) = (channel(), channel());
        let place = folder.0.clone();
        thread::spawn(move || visit(&place, 3, &wants, |words| _ = hear.send(words)));
        let Visit::Here(app, 3) = next(&all) else { panic!() };
        want.send(json!({ "type": "nonsense" })).unwrap();
        want.send(json!({ "type": "open", "game": "cs2" })).unwrap();
        assert!(matches!(next(&all), Visit::Wants(a, Wish::Open { game }) if a == app && game == "cs2"));
        desk.tell(Some(app + 1), &json!("for somebody else"));
        desk.tell(Some(app), &json!(1));
        desk.tell(None, &json!(2));
        assert_eq!((next(&heard), next(&heard)), (json!(1), json!(2)));
        desk.apps.lock().unwrap().clear();
        assert_eq!(next(&heard), json!({ "type": "nobody" }));
        assert!(matches!(next(&all), Visit::Gone(a) if a == app));
        assert!(matches!(next(&all), Visit::Here(b, 3) if b != app), "it comes back by itself");
    }

    #[test]
    fn nobody_else_gets_in() {
        use tungstenite::client::IntoClientRequest;
        let folder = Folder::with("desk-closed", &[]);
        let try_it = |pages: bool, path: &dyn Fn(&str) -> String, origin: bool| {
            let _desk = Desk::open(&folder.0, pages, |_| {}).unwrap();
            let door: Door = serde_json::from_slice(&fs::read(folder.0.join(DOOR)).unwrap()).unwrap();
            let mut request = format!("ws://127.0.0.1:{}{}", door.port, path(&door.word)).into_client_request().unwrap();
            if origin {
                request.headers_mut().insert("origin", "https://example.com".parse().unwrap());
            }
            tungstenite::connect(request).is_ok()
        };
        let right = |word: &str| format!("/{word}/1");
        assert!(try_it(false, &right, false) && try_it(true, &right, true));
        assert!(!try_it(false, &right, true), "a page in a browser");
        assert!(!try_it(false, &|_| "/".into(), false) && !try_it(false, &|_| "/x/1".into(), false) && !try_it(false, &|word| format!("/{word}/x"), false));
    }
}
