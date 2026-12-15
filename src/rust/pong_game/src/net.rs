use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;

use pong_core::{
    decode_server, encode_client, ClientMsg, GameState, InputState, PlayerSlot, ServerMsg,
    PROTOCOL_VERSION,
};
use tungstenite::{connect, Message};

pub struct NetClient {
    tx: Sender<ClientMsg>,
    rx: Receiver<ServerMsg>,
    _thread: thread::JoinHandle<()>,
}

impl NetClient {
    pub fn connect(endpoint: &str) -> Result<Self, String> {
        let (out_tx, out_rx) = mpsc::channel::<ClientMsg>();
        let (in_tx, in_rx) = mpsc::channel::<ServerMsg>();
        let endpoint = endpoint.to_string();

        let handle = thread::spawn(move || {
            let (mut ws, _resp) = match connect(&endpoint) {
                Ok(v) => v,
                Err(e) => {
                    let _ = in_tx.send(ServerMsg::Error {
                        message: format!("connect failed: {e}"),
                    });
                    return;
                }
            };

            // initial hello/join
            let _ = send_msg(&mut ws, &ClientMsg::Hello {
                name: "web-player".into(),
            });
            let _ = send_msg(&mut ws, &ClientMsg::Join { preferred: None });

            // non-blocking-ish loop: read with short timeout
            match ws.get_ref() {
                tungstenite::stream::MaybeTlsStream::Plain(s) => {
                    let _ = s.set_read_timeout(Some(std::time::Duration::from_millis(16)));
                }
                _ => {}
            }

            loop {
                // outgoing
                loop {
                    match out_rx.try_recv() {
                        Ok(msg) => {
                            if send_msg(&mut ws, &msg).is_err() {
                                return;
                            }
                            if matches!(msg, ClientMsg::Quit) {
                                let _ = ws.close(None);
                                return;
                            }
                        }
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => {
                            let _ = ws.close(None);
                            return;
                        }
                    }
                }

                // incoming
                match ws.read() {
                    Ok(Message::Text(text)) => {
                        if let Ok(v) = decode_server(&text) {
                            if v.version != PROTOCOL_VERSION {
                                let _ = in_tx.send(ServerMsg::Error {
                                    message: format!(
                                        "protocol version mismatch: server={}, client={}",
                                        v.version, PROTOCOL_VERSION
                                    ),
                                });
                                continue;
                            }
                            let _ = in_tx.send(v.payload);
                        }
                    }
                    Ok(Message::Close(_)) => {
                        let _ = in_tx.send(ServerMsg::Error {
                            message: "server closed connection".into(),
                        });
                        return;
                    }
                    Ok(_) => {}
                    Err(tungstenite::Error::Io(ref e))
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            || e.kind() == std::io::ErrorKind::TimedOut => {}
                    Err(e) => {
                        let _ = in_tx.send(ServerMsg::Error {
                            message: format!("socket error: {e}"),
                        });
                        return;
                    }
                }
            }
        });

        Ok(Self {
            tx: out_tx,
            rx: in_rx,
            _thread: handle,
        })
    }

    pub fn send_input(&self, input: InputState) {
        let _ = self.tx.send(ClientMsg::Input { input });
    }

    pub fn poll(&self, state: &mut GameState, my_slot: &mut Option<PlayerSlot>, status: &mut String) {
        loop {
            match self.rx.try_recv() {
                Ok(msg) => match msg {
                    ServerMsg::Welcome { player, mode, state: s } => {
                        *my_slot = Some(player);
                        *state = s;
                        *status = format!("Connected as {:?} ({:?})", player, mode);
                    }
                    ServerMsg::State { state: s } => {
                        *state = s;
                    }
                    ServerMsg::PlayerJoined { player, name } => {
                        *status = format!("Player joined: {} ({:?})", name, player);
                    }
                    ServerMsg::PlayerLeft { player } => {
                        *status = format!("Player left: {:?}", player);
                    }
                    ServerMsg::Error { message } => {
                        *status = format!("Server: {message}");
                    }
                    ServerMsg::Pong => {}
                },
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    *status = "Network thread stopped.".into();
                    break;
                }
            }
        }
    }

    pub fn close(&mut self) {
        let _ = self.tx.send(ClientMsg::Quit);
    }
}

fn send_msg(
    ws: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>,
    msg: &ClientMsg,
) -> Result<(), String> {
    let text = encode_client(msg).map_err(|e| e.to_string())?;
    ws.send(Message::Text(text)).map_err(|e| e.to_string())
}
