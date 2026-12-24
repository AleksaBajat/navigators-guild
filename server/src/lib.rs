//! The server decides every fact. Clients send wishes and get back what happened.

pub mod arena;
pub mod protocol;
pub mod session;

use protocol::{ClientMessage, ServerMessage};
use session::Session;
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use tungstenite::{error::{Error, ProtocolError}, protocol::WebSocketConfig, Message};

/// Serves clients forever. Each one gets its own fight for now.
/// `save` is where discoveries are kept; only a solo server on the player's own computer has one.
pub fn serve(listener: TcpListener, save: Option<PathBuf>) {
    for stream in listener.incoming().flatten() {
        let save = save.clone();
        std::thread::spawn(move || { if let Err(e) = talk(stream, save) { eprintln!("client left: {e}"); } });
    }
}

fn talk(stream: TcpStream, save: Option<PathBuf>) -> Result<(), Box<dyn std::error::Error>> {
    stream.set_nodelay(true)?;
    let limits = WebSocketConfig::default().max_message_size(Some(16 * 1024)).max_frame_size(Some(16 * 1024));
    let mut socket = tungstenite::accept_with_config(stream, Some(limits)).map_err(|e| e.to_string())?;
    let mut session = Session::new(save);
    socket.send(encode(&session.welcome()))?;
    loop {
        let answers = match socket.read() {
            Ok(Message::Text(text)) => match serde_json::from_str::<ClientMessage>(&text) {
                Ok(message) => session.handle(message),
                Err(e) => vec![ServerMessage::Refused { reason: format!("I don't understand: {e}") }],
            },
            Ok(Message::Close(_)) | Err(Error::ConnectionClosed | Error::AlreadyClosed | Error::Protocol(ProtocolError::ResetWithoutClosingHandshake)) => return Ok(()),
            Ok(_) => continue,
            Err(e) => return Err(e.into()),
        };
        for answer in answers { socket.send(encode(&answer))?; }
    }
}

fn encode(message: &ServerMessage) -> Message { Message::text(serde_json::to_string(message).expect("plain data")) }
