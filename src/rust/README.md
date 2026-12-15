# QuadroPong (Rust)

Rust version of QuadroPong (4-player pong). Workspace is independent from the .NET solution.

## Layout
- `pong_core/` - shared game rules + versioned protocol (unit-tested)
- `pong_server/` - native WebSocket relay/authoritative server (`tokio-tungstenite`)
- `pong_game/` - `macroquad` client (desktop + wasm build for local play)

## Prereqs
- Rust toolchain (`cargo`)
- For web build: `rustup target add wasm32-unknown-unknown`
- For desktop native build on Linux: usual macroquad system deps (X11/GL/audio dev packages) may be required

## Test
```bash
cd src/rust
cargo test
```

## Run server (online)
```bash
cd src/rust
cargo run -p pong_server -- --bind 0.0.0.0:9001 --mode 4p
```
Options/env:
- `--bind` / `PONG_BIND` (default `0.0.0.0:9001`)
- `--mode` / `PONG_MODE` (`4p`, `2p`, `teams`)
- `--tick-hz` / `PONG_TICK_HZ` (default `60`)

## Run desktop client
```bash
cd src/rust
cargo run -p pong_game
```
Optional endpoint env var:
- `PONG_SERVER_URL=ws://127.0.0.1:9001 cargo run -p pong_game`

In-game:
- Menu: `Tab` mode, `1/Enter` local, `2` online, `E` edit endpoint
- Local controls: Bottom `A/D`, Top `J/L`, Left `W/S`, Right `Up/Down`
- AI plays paddles by default in local mode; pressing a paddle's keys takes control of that paddle (persists until reset/`I`)
- `I` gives all paddles back to AI
- `P` pause, `R` reset, `Esc` menu
- Arena uses octagon corner walls (corner shots deflect instead of entering dead corners)

## Web build (local play)
```bash
cd src/rust
rustup target add wasm32-unknown-unknown
cargo build -p pong_game --target wasm32-unknown-unknown --release
```
Serve the wasm with a macroquad-compatible HTML loader (see macroquad web deployment docs). The web build currently supports local mode; native desktop client supports online mode.
