//! The line to the server. It runs next to the game, so a slow network never freezes the picture.

use server::protocol::{ClientMessage, ServerMessage};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::time::Duration;
use tungstenite::{Error, Message};

pub struct Server { to: Sender<ClientMessage>, from: Receiver<ServerMessage> }

impl Server {
    /// Solo play: a private server on this computer, which nobody else can reach.
    pub fn solo() -> Result<Server, String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("Could not start the solo server: {e}"))?;
        let address = listener.local_addr().map_err(|e| e.to_string())?.to_string();
        std::thread::spawn(|| server::serve(listener, Some("saves/knowledge.json".into())));
        Server::join(&address)
    }

    pub fn join(address: &str) -> Result<Server, String> {
        let problem = |e: &dyn std::fmt::Display| format!("Could not reach {address}: {e}");
        let stream = TcpStream::connect(address).map_err(|e| problem(&e))?;
        let (mut socket, _) = tungstenite::client(format!("ws://{address}/"), stream).map_err(|e| problem(&e))?;
        let quick = |s: &TcpStream| { s.set_nodelay(true)?; s.set_read_timeout(Some(Duration::from_millis(10))) };
        quick(socket.get_ref()).map_err(|e| problem(&e))?;
        let (to, outbox) = channel::<ClientMessage>();
        let (inbox, from) = channel();
        std::thread::spawn(move || loop {
            loop {
                match outbox.try_recv() {
                    Ok(m) => if socket.send(Message::text(serde_json::to_string(&m).expect("plain data"))).is_err() { return },
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return, // the game closed
                }
            }
            match socket.read() {
                Ok(Message::Text(text)) => match serde_json::from_str(&text) {
                    Ok(m) => if inbox.send(m).is_err() { return },
                    Err(e) => { eprintln!("The server speaks another version: {e}"); return }
                },
                Ok(_) => {}
                Err(Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                Err(_) => return,
            }
        });
        Ok(Server { to, from })
    }

    pub fn send(&self, message: ClientMessage) { let _ = self.to.send(message); }

    /// The next message, if there is one. An error means the connection is gone.
    pub fn poll(&self) -> Result<Option<ServerMessage>, String> {
        match self.from.try_recv() {
            Ok(m) => Ok(Some(m)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err("Lost the connection to the server".into()),
        }
    }
}
