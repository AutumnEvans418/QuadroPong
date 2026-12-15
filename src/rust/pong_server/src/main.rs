use std::{collections::HashMap, net::SocketAddr, sync::Arc, time::Duration};

use clap::Parser;
use futures_util::{SinkExt, StreamExt};
use pong_core::{
    decode_client, encode_server, ClientMsg, GameConfig, GameMode, GameState, InputState,
    PlayerSlot, ServerMsg, PROTOCOL_VERSION, ALL_SLOTS,
};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::{mpsc, Mutex},
    time::interval,
};
use tokio_tungstenite::{accept_async, tungstenite::Message};

#[derive(Parser, Debug, Clone)]
#[command(name = "pong_server", about = "QuadroPong WebSocket server")]
struct Args {
    /// Bind address (also configurable via PONG_BIND)
    #[arg(long, env = "PONG_BIND", default_value = "0.0.0.0:9001")]
    bind: String,

    /// Game mode: 4p, 2p, teams
    #[arg(long, env = "PONG_MODE", default_value = "4p")]
    mode: String,

    /// Tick rate in Hz
    #[arg(long, env = "PONG_TICK_HZ", default_value_t = 60u32)]
    tick_hz: u32,
}

#[derive(Clone)]
struct OutTx(mpsc::UnboundedSender<String>);

struct ServerState {
    game: GameState,
    inputs: [InputState; 4],
    slots: HashMap<usize, PlayerSlot>, // conn id -> slot
    names: HashMap<PlayerSlot, String>,
    conns: HashMap<usize, OutTx>,
    next_conn_id: usize,
}

impl ServerState {
    fn new(mode: GameMode) -> Self {
        Self {
            game: GameState::new(GameConfig::default(), mode),
            inputs: [InputState::default(); 4],
            slots: HashMap::new(),
            names: HashMap::new(),
            conns: HashMap::new(),
            next_conn_id: 1,
        }
    }

    fn available_slot(&self, preferred: Option<PlayerSlot>) -> Option<PlayerSlot> {
        let taken: Vec<PlayerSlot> = self.slots.values().copied().collect();
        if let Some(p) = preferred {
            if self.game.players[p.index()].active && !taken.contains(&p) {
                return Some(p);
            }
        }
        for slot in ALL_SLOTS {
            if self.game.players[slot.index()].active && !taken.contains(&slot) {
                return Some(slot);
            }
        }
        None
    }

    fn broadcast(&self, msg: &ServerMsg) {
        if let Ok(text) = encode_server(msg) {
            for tx in self.conns.values() {
                let _ = tx.0.send(text.clone());
            }
        }
    }

    fn send_to(&self, conn_id: usize, msg: &ServerMsg) {
        if let Ok(text) = encode_server(msg) {
            if let Some(tx) = self.conns.get(&conn_id) {
                let _ = tx.0.send(text);
            }
        }
    }
}

type Shared = Arc<Mutex<ServerState>>;

#[tokio::main]
async fn main() {
    let args = Args::parse();
    let mode = match args.mode.as_str() {
        "2p" | "2" => GameMode::TwoPlayer,
        "teams" | "4teams" | "4p-teams" => GameMode::FourPlayerTeams,
        _ => GameMode::FourPlayer,
    };

    let state = Arc::new(Mutex::new(ServerState::new(mode)));
    let listener = TcpListener::bind(&args.bind).await.expect("bind failed");
    println!("pong_server listening on {} (mode={:?}, protocol v{})", args.bind, mode, PROTOCOL_VERSION);

    let tick_state = state.clone();
    let tick_hz = args.tick_hz.max(10).min(240);
    tokio::spawn(async move {
        let mut tick = interval(Duration::from_secs_f64(1.0 / tick_hz as f64));
        loop {
            tick.tick().await;
            let mut s = tick_state.lock().await;
            let has_players = !s.slots.is_empty();
            if has_players {
                let inputs = s.inputs;
                s.game.step(&inputs, 1.0 / tick_hz as f32);
            }
            let msg = ServerMsg::State { state: s.game.clone() };
            s.broadcast(&msg);
        }
    });

    loop {
        let (stream, addr) = match listener.accept().await {
            Ok(v) => v,
            Err(e) => {
                eprintln!("accept error: {e}");
                continue;
            }
        };
        let st = state.clone();
        tokio::spawn(async move {
            if let Err(e) = handle_conn(st, stream, addr).await {
                eprintln!("conn {addr} error: {e}");
            }
        });
    }
}

async fn handle_conn(state: Shared, stream: TcpStream, addr: SocketAddr) -> Result<(), String> {
    let ws = accept_async(stream).await.map_err(|e| e.to_string())?;
    let (mut ws_out, mut ws_in) = ws.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();

    let conn_id = {
        let mut s = state.lock().await;
        let id = s.next_conn_id;
        s.next_conn_id += 1;
        s.conns.insert(id, OutTx(tx));
        id
    };
    println!("connected {addr} as conn {conn_id}");

    let writer = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if ws_out.send(Message::Text(msg)).await.is_err() {
                break;
            }
        }
    });

    while let Some(msg) = ws_in.next().await {
        let msg = match msg {
            Ok(Message::Text(t)) => t,
            Ok(Message::Close(_)) => break,
            Ok(_) => continue,
            Err(_) => break,
        };

        let decoded = match decode_client(&msg) {
            Ok(v) => v,
            Err(e) => {
                let s = state.lock().await;
                s.send_to(conn_id, &ServerMsg::Error { message: format!("bad message: {e}") });
                continue;
            }
        };
        if decoded.version != PROTOCOL_VERSION {
            let s = state.lock().await;
            s.send_to(
                conn_id,
                &ServerMsg::Error {
                    message: format!("protocol version mismatch: got {}, expected {}", decoded.version, PROTOCOL_VERSION),
                },
            );
            continue;
        }

        match decoded.payload {
            ClientMsg::Hello { name } => {
                let mut s = state.lock().await;
                if let Some(slot) = s.slots.get(&conn_id).copied() {
                    s.game.set_player_name(slot, name.clone());
                    s.names.insert(slot, name);
                }
            }
            ClientMsg::Join { preferred } => {
                let mut s = state.lock().await;
                if s.slots.contains_key(&conn_id) {
                    let slot = s.slots[&conn_id];
                    s.send_to(conn_id, &ServerMsg::Welcome { player: slot, mode: s.game.mode, state: s.game.clone() });
                    continue;
                }
                match s.available_slot(preferred) {
                    Some(slot) => {
                        s.slots.insert(conn_id, slot);
                        let name = s.names.get(&slot).cloned().unwrap_or_else(|| format!("{:?}", slot));
                        s.game.set_player_name(slot, name.clone());
                        s.send_to(conn_id, &ServerMsg::Welcome { player: slot, mode: s.game.mode, state: s.game.clone() });
                        s.broadcast(&ServerMsg::PlayerJoined { player: slot, name });
                    }
                    None => {
                        s.send_to(conn_id, &ServerMsg::Error { message: "no player slots available".into() });
                    }
                }
            }
            ClientMsg::Input { input } => {
                let mut s = state.lock().await;
                if let Some(slot) = s.slots.get(&conn_id).copied() {
                    s.inputs[slot.index()] = InputState { axis: input.axis.clamp(-1.0, 1.0) };
                }
            }
            ClientMsg::Ping => {
                let s = state.lock().await;
                s.send_to(conn_id, &ServerMsg::Pong);
            }
            ClientMsg::Quit => break,
        }
    }

    // cleanup
    let mut s = state.lock().await;
    s.conns.remove(&conn_id);
    if let Some(slot) = s.slots.remove(&conn_id) {
        s.inputs[slot.index()] = InputState::default();
        s.broadcast(&ServerMsg::PlayerLeft { player: slot });
        println!("disconnected {addr} ({:?})", slot);
    } else {
        println!("disconnected {addr}");
    }
    drop(s);
    writer.abort();
    Ok(())
}
