use pong_core::{GameState, InputState, PlayerSlot};

/// Web (wasm) networking stub for v1.
/// Local mode works on web. Online multiplayer currently uses the native desktop client.
/// TODO: implement WebSocket client via web-sys for browser online play.
pub struct NetClient;

impl NetClient {
    pub fn connect(_endpoint: &str) -> Result<Self, String> {
        Err("Online multiplayer is not implemented in the web build yet. Use desktop build or local mode.".into())
    }

    pub fn send_input(&self, _input: InputState) {}

    pub fn poll(&self, _state: &mut GameState, _my_slot: &mut Option<PlayerSlot>, _status: &mut String) {}

    pub fn close(&mut self) {}
}
