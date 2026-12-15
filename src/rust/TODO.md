# QuadroPong Rust - TODO

Goal: Rust version of QuadroPong (4-player pong) with local + online multiplayer, web support, and unit-tested core.

## Decisions (confirmed)
- [x] Framework: `macroquad` (desktop + web)
- [x] Networking: Rust-native protocol (WebSocket), not SignalR interop
- [x] Scope: start with 4-player local + online first; expand later
- [x] Platform: desktop + web
- [x] Unit testing is important
- [x] Client endpoint configurable
- [x] Protocol versioned
- [x] Rust workspace is independently buildable under `src/rust/`

## Phase 1 - Playable local + online (in progress)
- [x] Create Rust workspace layout (`pong_core`, `pong_server`, `pong_game`)
- [x] `pong_core`: protocol/types (versioned) + serde
- [x] `pong_core`: game config/constants (arena, paddle/ball sizes, speeds)
- [x] `pong_core`: deterministic simulation (ball, 4 paddles, collisions, scoring/health, reset/serve)
- [x] `pong_core`: player slots/modes (4P free-for-all, 2P, 4P teams) - minimal support first
- [x] `pong_core`: unit tests (collision, scoring, reset, protocol serde/version)
- [x] `pong_server`: WebSocket lobby/server, slot assignment, input relay/state broadcast, configurable bind addr
- [x] `pong_game`: local 4-player mode (keyboard mapping for 4 paddles)
- [x] `pong_game`: AI players (enabled by default; pressing a paddle's keys toggles that paddle to human control; `I` returns all to AI)
- [x] Arena: octagon/stop-sign corner chamfer walls (ball bounces; paddles clamped to reachable area)
- [x] `pong_game`: online mode (configurable endpoint, connect/join, send input, render remote state) - desktop native client
- [x] `pong_game`: HUD (scores/health), pause/reset, mode select
- [x] Web build support (wasm target / macroquad-compatible) - local mode compiles on `wasm32-unknown-unknown`
- [ ] Web online multiplayer (browser WebSocket client) - currently stubbed on wasm; desktop online works
- [x] Docs: run/test commands for desktop/web/server (`src/rust/README.md`)

## Phase 2 - Parity extras
- [x] Powerups (Big/Small Paddle, Big/Small Ball, Fast Paddle/Ball, Stun, Hold) - pickup + timed effects in core
- [ ] Asteroids / boss hooks
- [ ] Save/load game state
- [ ] Menu/settings (volume/fullscreen/game settings)
- [ ] Gamepad support polish
- [ ] Better netcode (prediction/reconciliation or authoritative tick)

## Notes
- Keep game rules shared in `pong_core`; avoid duplicating logic in client/server.
- Protocol messages include a `version` field; reject/mismatch clearly.
- Default endpoint should be configurable (CLI arg/env/UI field), not hardcoded.
- Desktop online is implemented (native WebSocket client). Web build currently supports local play; add `web-sys` WebSocket backend for browser online.
