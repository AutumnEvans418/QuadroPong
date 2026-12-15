use serde::{Deserialize, Serialize};

use crate::sim::{GameMode, GameState, InputState, PlayerSlot};

pub const PROTOCOL_VERSION: u16 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Versioned<T> {
    pub version: u16,
    pub payload: T,
}

impl<T> Versioned<T> {
    pub fn new(payload: T) -> Self {
        Self {
            version: PROTOCOL_VERSION,
            payload,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "data")]
pub enum ClientMsg {
    Hello { name: String },
    Join { preferred: Option<PlayerSlot> },
    Input { input: InputState },
    Ping,
    Quit,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "data")]
pub enum ServerMsg {
    Welcome {
        player: PlayerSlot,
        mode: GameMode,
        state: GameState,
    },
    State {
        state: GameState,
    },
    PlayerJoined {
        player: PlayerSlot,
        name: String,
    },
    PlayerLeft {
        player: PlayerSlot,
    },
    Error {
        message: String,
    },
    Pong,
}

pub fn encode_client(msg: &ClientMsg) -> Result<String, serde_json::Error> {
    serde_json::to_string(&Versioned::new(msg.clone()))
}

pub fn decode_client(text: &str) -> Result<Versioned<ClientMsg>, serde_json::Error> {
    serde_json::from_str(text)
}

pub fn encode_server(msg: &ServerMsg) -> Result<String, serde_json::Error> {
    serde_json::to_string(&Versioned::new(msg.clone()))
}

pub fn decode_server(text: &str) -> Result<Versioned<ServerMsg>, serde_json::Error> {
    serde_json::from_str(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{GameConfig, GameState};

    #[test]
    fn client_round_trip() {
        let msg = ClientMsg::Join {
            preferred: Some(PlayerSlot::Left),
        };
        let s = encode_client(&msg).unwrap();
        let decoded = decode_client(&s).unwrap();
        assert_eq!(decoded.version, PROTOCOL_VERSION);
        assert_eq!(decoded.payload, msg);
    }

    #[test]
    fn server_round_trip() {
        let state = GameState::new(GameConfig::default(), GameMode::FourPlayer);
        let msg = ServerMsg::Welcome {
            player: PlayerSlot::Top,
            mode: GameMode::FourPlayer,
            state,
        };
        let s = encode_server(&msg).unwrap();
        let decoded = decode_server(&s).unwrap();
        assert_eq!(decoded.version, PROTOCOL_VERSION);
        assert_eq!(decoded.payload, msg);
    }

    #[test]
    fn rejects_missing_version() {
        let bad = r#"{"payload":{"type":"Ping"}}"#;
        assert!(decode_client(bad).is_err());
    }
}
