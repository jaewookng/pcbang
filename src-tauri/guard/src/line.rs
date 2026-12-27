//! The connection to the counter. It is this PC that calls, so a router or a firewall at home does not get in the way,
//! and it calls again for as long as it takes.

use std::io::ErrorKind;
use std::net::TcpStream;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

use serde_json::Value;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Error, Message, WebSocket};

use crate::address::{Address, PORT};
use crate::kept::HOME;

/// Of the words that both sides use. The counter says it first.
const PROTOCOL: u64 = 1;
/// The counter says something every ten seconds.
const SILENT: Duration = Duration::from_secs(45);
/// How long the line listens before it looks whether there is something to say.
const TURN: Duration = Duration::from_millis(150);
const PATIENCE: Duration = Duration::from_secs(15);
const LONGEST: usize = 1 << 20;

type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

pub enum Order {
    /// Stay connected to this counter, or to none.
    Go(Option<Target>),
    Say(Value),
    /// The PC was asleep, so the connection is dead even if it does not look like it.
    Again,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub at: String,
    /// What to say first.
    pub first: Value,
    /// Somebody waits in front of the screen, and wants to know after this time that nobody answers.
    pub patience: Option<Duration>,
}

#[derive(Debug, PartialEq)]
pub enum News {
    /// The counter has let this PC in.
    Up,
    Heard(Value),
    /// Why not, or `away` if it is the network. It tries again.
    Down(&'static str),
    /// Nobody answered in time. It does not try again.
    Away,
}

/// Runs until nobody can give orders any more.
pub fn run(orders: &Receiver<Order>, news: impl Fn(News)) {
    let mut target: Option<Target> = None;
    let mut since = Instant::now();
    let mut fails = 0;
    let mut pause = Duration::ZERO;
    loop {
        // Until it is time to call.
        let order = match &target {
            None => orders.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(_) => orders.recv_timeout(pause),
        };
        match order {
            Ok(Order::Go(new)) => {
                (target, since, fails, pause) = (new, Instant::now(), 0, Duration::ZERO);
                continue;
            }
            Ok(Order::Again) => pause = Duration::ZERO,
            Ok(Order::Say(_)) => continue, // it was for the connection that is gone
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let Some(goal) = &mut target else { continue };
        let started = Instant::now();
        match talk(goal, orders, &news) {
            End::Gone => return,
            End::New(new) => {
                (target, since, fails, pause) = (new, Instant::now(), 0, Duration::ZERO);
                continue;
            }
            End::Again => {
                news(News::Down("away"));
                pause = Duration::ZERO;
                continue;
            }
            End::Over(why) => {
                if goal.patience.is_some_and(|patience| why == "away" && since.elapsed() >= patience) {
                    news(News::Away);
                    target = None;
                    continue;
                }
                news(News::Down(why));
                fails = if started.elapsed() > Duration::from_secs(60) { 0 } else { fails + 1 };
                pause = if goal.patience.is_some() { Duration::from_secs(1) } else { wait(fails, why) };
            }
        }
    }
}

/// Longer and longer, up to half a minute, and never the same for many PCs: after a restart, the counter hears of
/// them one after the other.
fn wait(fails: u32, why: &str) -> Duration {
    let seconds = if why == "away" { (1_u64 << fails.min(5)).min(30) } else { 60 };
    let mut random = [0];
    let _ = getrandom::fill(&mut random);
    Duration::from_millis(seconds * 1000 * (70 + u64::from(random[0]) * 60 / 255) / 100)
}

/// How a conversation ended.
enum End {
    Over(&'static str),
    /// There is somebody else to talk to.
    New(Option<Target>),
    Again,
    Gone,
}

fn talk(target: &mut Target, orders: &Receiver<Order>, news: &impl Fn(News)) -> End {
    let mut socket = match call(&target.at) {
        Ok(socket) => socket,
        Err(why) => return End::Over(why),
    };
    let (mut heard, mut greeted, mut up) = (Instant::now(), false, false);
    loop {
        match socket.read() {
            Ok(Message::Text(text)) => {
                heard = Instant::now();
                let Ok(words) = serde_json::from_str::<Value>(&text) else { continue };
                let kind = words["type"].as_str().unwrap_or_default();
                if !greeted {
                    if kind != "door" || words["app"] != "pcbang" {
                        return End::Over("stranger");
                    }
                    if words["protocol"].as_u64() != Some(PROTOCOL) {
                        return End::Over("other_version");
                    }
                    greeted = true;
                    if say(&mut socket, &target.first).is_err() {
                        return End::Over("away");
                    }
                    continue;
                }
                if !up && matches!(kind, "refused" | "let_go") {
                    news(News::Heard(words));
                    return End::Over("refused");
                }
                if !up {
                    up = true;
                    news(News::Up);
                }
                news(News::Heard(words));
            }
            Ok(Message::Close(_)) => {} // and then there is nothing more to read
            Ok(_) => heard = Instant::now(),
            Err(Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => return End::Over("away"),
        }
        if heard.elapsed() > if up { SILENT } else { PATIENCE } {
            return End::Over("away");
        }
        loop {
            match orders.try_recv() {
                Ok(Order::Say(words)) if up => {
                    if say(&mut socket, &words).is_err() {
                        return End::Over("away");
                    }
                }
                Ok(Order::Say(_)) => {}
                // The PC has its key now, and this is what to say the next time.
                Ok(Order::Go(Some(new))) if up && new.at == target.at => *target = new,
                Ok(Order::Go(new)) => {
                    let _ = socket.close(None);
                    let _ = socket.flush();
                    return End::New(new);
                }
                Ok(Order::Again) => return End::Again,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    let _ = socket.close(None);
                    let _ = socket.flush();
                    return End::Gone;
                }
            }
        }
    }
}

fn call(at: &str) -> Result<Socket, &'static str> {
    let address = if at == HOME { Address { secure: false, host: "127.0.0.1".into(), port: home_port() } } else { Address::read(at).ok_or("bad_address")? };
    let stream = address.reach()?;
    let patient = stream.set_read_timeout(Some(PATIENCE)).and_then(|()| stream.set_write_timeout(Some(PATIENCE)));
    patient.map_err(|_| "away")?;
    let config = WebSocketConfig::default().max_message_size(Some(LONGEST)).max_frame_size(Some(LONGEST));
    let (mut socket, _) = tungstenite::client_tls_with_config(address.url(), stream, Some(config), None).map_err(|e| {
        crate::log(&format!("{}: {e}", address.host));
        match e {
            // Something answers there, but it is no counter.
            tungstenite::HandshakeError::Failure(Error::Http(_) | Error::Protocol(_)) => "stranger",
            tungstenite::HandshakeError::Failure(Error::Tls(_)) => "bad_certificate",
            _ => "away",
        }
    })?;
    let stream = match socket.get_mut() {
        MaybeTlsStream::Plain(stream) => &*stream,
        MaybeTlsStream::NativeTls(stream) => stream.get_ref(),
        _ => return Err("away"),
    };
    stream.set_read_timeout(Some(TURN)).map_err(|_| "away")?;
    Ok(socket)
}

/// Only tests have it elsewhere.
fn home_port() -> u16 {
    std::env::var("PCBANG_HOME_PORT").ok().filter(|_| cfg!(not(windows))).and_then(|port| port.parse().ok()).unwrap_or(PORT)
}

fn say(socket: &mut Socket, words: &Value) -> Result<(), Error> {
    socket.send(Message::text(words.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::net::TcpListener;
    use std::sync::mpsc::{channel, Sender};
    use std::thread;

    /// A counter that says these things to each PC that calls, one list for each call, and hands on what it hears.
    fn counter(calls: Vec<Vec<Value>>) -> (String, Receiver<Value>) {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", door.local_addr().unwrap());
        let (tell, heard) = channel();
        thread::spawn(move || {
            for mut words in calls {
                let mut socket = tungstenite::accept(door.accept().unwrap().0).unwrap();
                socket.send(Message::text(words.remove(0).to_string())).unwrap();
                if words.is_empty() {
                    continue;
                }
                let first = socket.read().unwrap().into_text().unwrap();
                tell.send(serde_json::from_str(&first).unwrap()).unwrap();
                for one in words {
                    socket.send(Message::text(one.to_string())).unwrap();
                }
                while let Ok(Message::Text(text)) = socket.read() {
                    tell.send(serde_json::from_str(&text).unwrap()).unwrap();
                    if text.contains("bye") {
                        let _ = socket.close(None);
                    }
                }
            }
        });
        (at, heard)
    }

    fn pc() -> (Sender<Order>, Receiver<News>) {
        let ((order, orders), (tell, news)) = (channel(), channel());
        thread::spawn(move || run(&orders, |n| _ = tell.send(n)));
        (order, news)
    }

    fn door() -> Value {
        json!({ "type": "door", "app": "pcbang", "version": "0.5.0", "protocol": 1 })
    }

    fn target(at: &str, patience: Option<u64>) -> Order {
        Order::Go(Some(Target { at: at.into(), first: json!({ "type": "hello" }), patience: patience.map(Duration::from_secs) }))
    }

    fn next<T>(from: &Receiver<T>) -> T {
        from.recv_timeout(Duration::from_secs(10)).unwrap()
    }

    #[test]
    fn calls_talks_and_calls_again() {
        let plan = json!({ "type": "plan" });
        let (at, heard) = counter(vec![vec![door(), plan.clone()], vec![door(), plan.clone()]]);
        let (order, news) = pc();
        order.send(Order::Say(json!("for nobody"))).unwrap();
        order.send(target(&at, None)).unwrap();
        assert_eq!(next(&heard), json!({ "type": "hello" }));
        assert_eq!((next(&news), next(&news)), (News::Up, News::Heard(plan.clone())));
        order.send(Order::Go(Some(Target { at, first: json!({ "type": "hello", "key": "k" }), patience: None }))).unwrap();
        order.send(Order::Say(json!({ "type": "bye" }))).unwrap();
        assert_eq!(next(&heard), json!({ "type": "bye" }));
        assert_eq!(next(&news), News::Down("away"));
        assert_eq!(next(&heard), json!({ "type": "hello", "key": "k" }), "what it learned in between");
        assert_eq!(next(&news), News::Up);
    }

    #[test]
    fn after_sleep_it_calls_at_once() {
        let (at, _heard) = counter(vec![vec![door(), door()], vec![door(), door()]]);
        let (order, news) = pc();
        order.send(target(&at, None)).unwrap();
        assert_eq!((next(&news), next(&news)), (News::Up, News::Heard(door())));
        order.send(Order::Again).unwrap();
        assert_eq!((next(&news), next(&news)), (News::Down("away"), News::Up));
    }

    #[test]
    fn whoever_is_no_counter_or_another_version() {
        let old = json!({ "type": "door", "app": "pcbang", "version": "9.0.0", "protocol": 9 });
        for (words, why) in [(json!({ "type": "hi" }), "stranger"), (old, "other_version")] {
            let (at, _heard) = counter(vec![vec![words]]);
            let (order, news) = pc();
            order.send(target(&at, None)).unwrap();
            assert_eq!(next(&news), News::Down(why));
        }
    }

    #[test]
    fn a_counter_that_says_no() {
        let no = json!({ "type": "refused", "error": "wrong_code" });
        let (at, _heard) = counter(vec![vec![door(), no.clone()]]);
        let (order, news) = pc();
        order.send(target(&at, Some(5))).unwrap();
        assert_eq!((next(&news), next(&news)), (News::Heard(no), News::Down("refused")));
    }

    #[test]
    fn nobody_answers() {
        let (order, news) = pc();
        order.send(target("127.0.0.1:1", Some(0))).unwrap();
        assert_eq!(next(&news), News::Away);
        order.send(target("http://192.0.2.7:8787", None)).unwrap();
        assert_eq!(next(&news), News::Down("insecure"));
        order.send(target("what is this", None)).unwrap();
        assert_eq!(next(&news), News::Down("bad_address"));
    }

    #[test]
    fn the_pauses_grow() {
        for _ in 0..50 {
            assert!((1400..=2600).contains(&wait(1, "away").as_millis()));
            assert!((21_000..=39_000).contains(&wait(99, "away").as_millis()));
            assert!(wait(1, "refused").as_secs() >= 42);
        }
    }
}
