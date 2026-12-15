use macroquad::prelude::*;
use pong_core::{GameConfig, GameMode, GameState, InputState, PlayerSlot, ALL_SLOTS};

#[cfg(not(target_arch = "wasm32"))]
mod net;
#[cfg(target_arch = "wasm32")]
mod net_web;
#[cfg(target_arch = "wasm32")]
use net_web as net;

#[derive(Clone, Copy, PartialEq, Eq)]
enum AppScreen {
    Menu,
    Local,
    Online,
}

fn window_conf() -> Conf {
    Conf {
        window_title: "QuadroPong (Rust)".to_owned(),
        window_width: 1100,
        window_height: 900,
        high_dpi: true,
        ..Default::default()
    }
}

fn mode_label(mode: GameMode) -> &'static str {
    match mode {
        GameMode::TwoPlayer => "2 Players",
        GameMode::FourPlayer => "4 Players",
        GameMode::FourPlayerTeams => "4 Players (Teams)",
    }
}

fn next_mode(mode: GameMode) -> GameMode {
    match mode {
        GameMode::TwoPlayer => GameMode::FourPlayer,
        GameMode::FourPlayer => GameMode::FourPlayerTeams,
        GameMode::FourPlayerTeams => GameMode::TwoPlayer,
    }
}

fn default_endpoint() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::env::var("PONG_SERVER_URL").unwrap_or_else(|_| "ws://127.0.0.1:9001".to_string())
    }
    #[cfg(target_arch = "wasm32")]
    {
        "ws://127.0.0.1:9001".to_string()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut screen = AppScreen::Menu;
    let mut mode = GameMode::FourPlayer;
    let mut endpoint = default_endpoint();
    let mut endpoint_edit = false;
    let mut state = GameState::new(GameConfig::default(), mode);
    let mut online: Option<net::NetClient> = None;
    let mut my_slot: Option<PlayerSlot> = None;
    let mut ai_enabled = true;
    let mut human_controlled = [false; 4]; // toggled on by player input, not per-frame
    let mut status = String::from("Local 4-player pong. Press Enter to start.");

    loop {
        clear_background(Color::from_rgba(18, 18, 24, 255));
        let dt = get_frame_time().min(0.05);

        match screen {
            AppScreen::Menu => {
                draw_menu(mode, &endpoint, endpoint_edit, &status);
                handle_menu_input(
                    &mut screen,
                    &mut mode,
                    &mut state,
                    &mut endpoint,
                    &mut endpoint_edit,
                    &mut online,
                    &mut my_slot,
                    &mut human_controlled,
                    &mut status,
                );
            }
            AppScreen::Local => {
                if is_key_pressed(KeyCode::Escape) {
                    screen = AppScreen::Menu;
                    status = "Back to menu.".into();
                }
                if is_key_pressed(KeyCode::P) {
                    state.paused = !state.paused;
                }
                if is_key_pressed(KeyCode::I) {
                    ai_enabled = !ai_enabled;
                    if ai_enabled {
                        human_controlled = [false; 4];
                        status = "AI re-enabled for all paddles (press keys to take control).".into();
                    } else {
                        status = "AI disabled.".into();
                    }
                }
                if is_key_pressed(KeyCode::R) {
                    state = GameState::new(GameConfig::default(), mode);
                    human_controlled = [false; 4];
                }

                let human = gather_local_inputs(mode);
                for i in 0..4 {
                    if human[i].axis.abs() > 0.0001 {
                        human_controlled[i] = true;
                    }
                }
                let ai = pong_core::ai_inputs(&state);
                let mut inputs = [InputState::default(); 4];
                for i in 0..4 {
                    inputs[i] = if ai_enabled && !human_controlled[i] {
                        ai[i]
                    } else {
                        human[i]
                    };
                }
                state.step(&inputs, dt);
                let ai_label = if ai_enabled { "AI:on" } else { "AI:off" };
                draw_game(&state, my_slot, &format!("Local - {} ({}) P pause, R reset, I AI reset, Esc menu", mode_label(mode), ai_label));
                draw_status_line(&status);
            }
            AppScreen::Online => {
                if is_key_pressed(KeyCode::Escape) {
                    if let Some(mut c) = online.take() {
                        c.close();
                    }
                    my_slot = None;
                    screen = AppScreen::Menu;
                    status = "Disconnected.".into();
                    next_frame().await;
                    continue;
                }
                if is_key_pressed(KeyCode::R) {
                    // local view reset request is not sent; server is authoritative in v1.
                    status = "Online mode is server-authoritative (R local reset disabled).".into();
                }

                if let Some(client) = online.as_mut() {
                    client.poll(&mut state, &mut my_slot, &mut status);
                    // send our input
                    let local_input = my_slot.map(|s| input_for_slot(s)).unwrap_or_default();
                    client.send_input(local_input);
                } else {
                    status = "Not connected.".into();
                    screen = AppScreen::Menu;
                }

                draw_game(&state, my_slot, &format!("Online - {} ({}) Esc menu", mode_label(state.mode), endpoint));
                draw_status_line(&status);
            }
        }

        next_frame().await;
    }
}

fn handle_menu_input(
    screen: &mut AppScreen,
    mode: &mut GameMode,
    state: &mut GameState,
    endpoint: &mut String,
    endpoint_edit: &mut bool,
    online: &mut Option<net::NetClient>,
    my_slot: &mut Option<PlayerSlot>,
    human_controlled: &mut [bool; 4],
    status: &mut String,
) {
    if *endpoint_edit {
        handle_endpoint_text(endpoint, endpoint_edit);
        if is_key_pressed(KeyCode::Enter) {
            *endpoint_edit = false;
        }
        return;
    }

    if is_key_pressed(KeyCode::Tab) {
        *mode = next_mode(*mode);
    }
    if is_key_pressed(KeyCode::E) {
        *endpoint_edit = true;
    }
    if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Key1) {
        *state = GameState::new(GameConfig::default(), *mode);
        *my_slot = None;
        *human_controlled = [false; 4];
        *screen = AppScreen::Local;
        *status = "Local game started. AI controls paddles until you press their keys.".into();
    }
    if is_key_pressed(KeyCode::Key2) {
        *state = GameState::new(GameConfig::default(), *mode);
        *my_slot = None;
        match net::NetClient::connect(endpoint) {
            Ok(c) => {
                *online = Some(c);
                *screen = AppScreen::Online;
                *status = format!("Connecting to {endpoint}...");
            }
            Err(e) => {
                *status = format!("Connect failed: {e}");
            }
        }
    }
    if is_key_pressed(KeyCode::R) {
        *state = GameState::new(GameConfig::default(), *mode);
        *status = "State reset.".into();
    }
}

fn handle_endpoint_text(endpoint: &mut String, endpoint_edit: &mut bool) {
    if is_key_pressed(KeyCode::Escape) {
        *endpoint_edit = false;
        return;
    }
    if is_key_pressed(KeyCode::Backspace) {
        endpoint.pop();
        return;
    }
    // Basic text entry (characters + punctuation common in URLs)
    while let Some(ch) = get_char_pressed() {
        if ch.is_control() {
            continue;
        }
        if endpoint.len() < 200 {
            endpoint.push(ch);
        }
    }
}

fn gather_local_inputs(mode: GameMode) -> [InputState; 4] {
    let mut inputs = [InputState::default(); 4];
    // Bottom: A/D
    inputs[PlayerSlot::Bottom.index()] = axis_from_keys(KeyCode::A, KeyCode::D);
    // Top: J/L
    inputs[PlayerSlot::Top.index()] = axis_from_keys(KeyCode::J, KeyCode::L);
    // Left: W/S
    inputs[PlayerSlot::Left.index()] = axis_from_keys(KeyCode::W, KeyCode::S);
    // Right: Up/Down
    inputs[PlayerSlot::Right.index()] = axis_from_keys(KeyCode::Up, KeyCode::Down);

    // In 2P mode ignore top/bottom for clarity
    if mode == GameMode::TwoPlayer {
        inputs[PlayerSlot::Top.index()] = InputState::default();
        inputs[PlayerSlot::Bottom.index()] = InputState::default();
    }
    inputs
}

fn input_for_slot(slot: PlayerSlot) -> InputState {
    match slot {
        PlayerSlot::Bottom => axis_from_keys(KeyCode::A, KeyCode::D).or_arrows_horizontal(),
        PlayerSlot::Top => axis_from_keys(KeyCode::J, KeyCode::L).or_arrows_horizontal(),
        PlayerSlot::Left => axis_from_keys(KeyCode::W, KeyCode::S).or_arrows_vertical(),
        PlayerSlot::Right => axis_from_keys(KeyCode::Up, KeyCode::Down).or_arrows_vertical(),
    }
}

fn axis_from_keys(neg: KeyCode, pos: KeyCode) -> InputState {
    let mut axis = 0.0;
    if is_key_down(neg) {
        axis -= 1.0;
    }
    if is_key_down(pos) {
        axis += 1.0;
    }
    InputState { axis }
}

trait InputFallback {
    fn or_arrows_horizontal(self) -> Self;
    fn or_arrows_vertical(self) -> Self;
}

impl InputFallback for InputState {
    fn or_arrows_horizontal(self) -> Self {
        if self.axis != 0.0 {
            return self;
        }
        axis_from_keys(KeyCode::Left, KeyCode::Right)
    }
    fn or_arrows_vertical(self) -> Self {
        if self.axis != 0.0 {
            return self;
        }
        axis_from_keys(KeyCode::Up, KeyCode::Down)
    }
}

fn draw_menu(mode: GameMode, endpoint: &str, endpoint_edit: bool, status: &str) {
    let title = "QUADROPONG (Rust)";
    draw_text(title, 40.0, 80.0, 56.0, WHITE);
    draw_text("4-player pong - local + online", 40.0, 120.0, 28.0, LIGHTGRAY);

    draw_text(&format!("Mode: {} (Tab to change)", mode_label(mode)), 40.0, 200.0, 32.0, YELLOW);
    draw_text("1 / Enter: Start local", 40.0, 250.0, 30.0, GREEN);
    draw_text("2: Connect online", 40.0, 290.0, 30.0, SKYBLUE);
    draw_text(&format!("Server endpoint: {}{}", endpoint, if endpoint_edit { "_" } else { "" }), 40.0, 340.0, 26.0, if endpoint_edit { ORANGE } else { WHITE });
    draw_text("E: edit endpoint (Enter/Esc to finish)", 40.0, 370.0, 22.0, GRAY);
    draw_text("R: reset local state | I: give all paddles back to AI", 40.0, 400.0, 22.0, GRAY);

    draw_text("Controls (local):", 40.0, 470.0, 30.0, WHITE);
    draw_text("Bottom: A / D", 60.0, 510.0, 24.0, LIGHTGRAY);
    draw_text("Top:    J / L", 60.0, 540.0, 24.0, LIGHTGRAY);
    draw_text("Left:   W / S", 60.0, 570.0, 24.0, LIGHTGRAY);
    draw_text("Right:  Up / Down", 60.0, 600.0, 24.0, LIGHTGRAY);
    draw_text("AI plays paddles until you press that paddle's keys (then you keep control).", 40.0, 640.0, 22.0, LIGHTGRAY);
    draw_text("Online: you control your assigned paddle (arrows/WASD fallback).", 40.0, 670.0, 22.0, LIGHTGRAY);

    draw_status_line(status);
}

fn draw_status_line(status: &str) {
    draw_text(status, 40.0, screen_height() - 30.0, 22.0, Color::from_rgba(200, 200, 220, 255));
}

fn draw_arena_octagon(ox: f32, oy: f32, sx: f32, sy: f32, c: &GameConfig) {
    let w = c.width;
    let h = c.height;
    let cut = c.corner_cut.max(0.0);
    // Octagon points in world coords, clockwise
    let pts = [
        (cut, 0.0),
        (w - cut, 0.0),
        (w, cut),
        (w, h - cut),
        (w - cut, h),
        (cut, h),
        (0.0, h - cut),
        (0.0, cut),
    ];
    let color = WHITE;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        draw_line(ox + a.0 * sx, oy + a.1 * sy, ox + b.0 * sx, oy + b.1 * sy, 3.0, color);
    }
    // Highlight corner chamfers (the "stop sign" cut walls)
    let chamfer_color = Color::from_rgba(255, 120, 120, 255);
    let chamfers = [((cut, 0.0), (0.0, cut)), ((w - cut, 0.0), (w, cut)), ((w, h - cut), (w - cut, h)), ((0.0, h - cut), (cut, h))];
    for (a, b) in chamfers {
        draw_line(ox + a.0 * sx, oy + a.1 * sy, ox + b.0 * sx, oy + b.1 * sy, 4.0, chamfer_color);
    }
}

fn draw_game(state: &GameState, my_slot: Option<PlayerSlot>, title: &str) {
    let area_size = screen_width().min(screen_height() - 120.0) - 40.0;
    let area_size = area_size.max(200.0);
    let offset_x = (screen_width() - area_size) / 2.0;
    let offset_y = 80.0 + ((screen_height() - 120.0 - area_size) / 2.0).max(0.0);
    let sx = area_size / state.config.width;
    let sy = area_size / state.config.height;

    draw_text(title, 20.0, 40.0, 28.0, WHITE);
    if let Some(slot) = my_slot {
        draw_text(&format!("You are: {:?}", slot), 20.0, 68.0, 24.0, YELLOW);
    }

    // arena (octagon / stop-sign shape)
    draw_arena_octagon(offset_x, offset_y, sx, sy, &state.config);
    let mid_x = offset_x + area_size / 2.0;
    let mid_y = offset_y + area_size / 2.0;
    draw_line(mid_x, offset_y + state.config.corner_cut * sy, mid_x, offset_y + area_size - state.config.corner_cut * sy, 1.0, Color::from_rgba(80, 80, 90, 255));
    draw_line(offset_x + state.config.corner_cut * sx, mid_y, offset_x + area_size - state.config.corner_cut * sx, mid_y, 1.0, Color::from_rgba(80, 80, 90, 255));

    // paddles
    for p in &state.paddles {
        if !state.players[p.slot.index()].active {
            continue;
        }
        let (min_x, min_y, max_x, max_y) = paddle_rect_for_draw(p, &state.config);
        let color = slot_color(p.slot, my_slot);
        draw_rectangle(
            offset_x + min_x * sx,
            offset_y + min_y * sy,
            (max_x - min_x) * sx,
            (max_y - min_y) * sy,
            color,
        );
    }

    // powerups
    for p in &state.powerups.pickups {
        if !p.active { continue; }
        let (r,g,b) = p.kind.color_rgb();
        let color = Color::from_rgba(r,g,b,255);
        let x = offset_x + p.pos.x * sx;
        let y = offset_y + p.pos.y * sy;
        draw_circle(x, y, p.radius * sx, color);
        draw_circle_lines(x, y, p.radius * sx, 2.0, WHITE);
        let label = p.kind.label();
        let dims = measure_text(label, None, 14, 1.0);
        draw_text(label, x - dims.width / 2.0, y + 4.0, 14.0, BLACK);
    }

    // ball
    draw_circle(
        offset_x + state.ball.pos.x * sx,
        offset_y + state.ball.pos.y * sy,
        state.ball.radius * sx,
        WHITE,
    );

    // HUD
    draw_hud(state, offset_x, offset_y, area_size);

    if state.paused {
        draw_center_text("PAUSED", offset_x, offset_y, area_size, 48.0, YELLOW);
    }
    if state.game_over {
        let msg = match state.winner() {
            Some(w) => format!("GAME OVER - {:?} wins! (R reset / Esc menu)", w),
            None => "GAME OVER (R reset / Esc menu)".to_string(),
        };
        draw_center_text(&msg, offset_x, offset_y, area_size, 36.0, GREEN);
    } else if state.serve_countdown > 0 {
        draw_center_text("Get ready...", offset_x, offset_y, area_size, 30.0, LIGHTGRAY);
    }
}

fn paddle_rect_for_draw(p: &pong_core::Paddle, c: &GameConfig) -> (f32, f32, f32, f32) {
    match p.slot {
        PlayerSlot::Bottom | PlayerSlot::Top => {
            let half_len = c.paddle_len / 2.0;
            let half_t = c.paddle_thickness / 2.0;
            (p.pos.x - half_len, p.pos.y - half_t, p.pos.x + half_len, p.pos.y + half_t)
        }
        PlayerSlot::Left | PlayerSlot::Right => {
            let half_t = c.paddle_thickness / 2.0;
            let half_len = c.paddle_len / 2.0;
            (p.pos.x - half_t, p.pos.y - half_len, p.pos.x + half_t, p.pos.y + half_len)
        }
    }
}

fn slot_color(slot: PlayerSlot, mine: Option<PlayerSlot>) -> Color {
    let base = match slot {
        PlayerSlot::Bottom => SKYBLUE,
        PlayerSlot::Top => ORANGE,
        PlayerSlot::Left => LIME,
        PlayerSlot::Right => PINK,
    };
    if mine == Some(slot) { YELLOW } else { base }
}

fn draw_hud(state: &GameState, ox: f32, oy: f32, area: f32) {
    let font = 22.0;
    for slot in ALL_SLOTS {
        let p = &state.players[slot.index()];
        if !p.active && p.health <= 0 && state.mode != GameMode::FourPlayer {
            // in 2P inactive sides are expected; skip
        }
        let label = format!("{:?}  S:{}  H:{}", slot, p.score, p.health);
        let (x, y) = match slot {
            PlayerSlot::Bottom => (ox + 10.0, oy + area - 10.0),
            PlayerSlot::Top => (ox + 10.0, oy + 24.0),
            PlayerSlot::Left => (ox + 10.0, oy + area / 2.0 - 10.0),
            PlayerSlot::Right => (ox + area - 190.0, oy + area / 2.0 - 10.0),
        };
        let color = slot_color(slot, None);
        draw_text(&label, x, y, font, color);
    }

    // Active powerup effects summary
    if !state.powerups.effects.is_empty() {
        let mut lines: Vec<String> = Vec::new();
        for e in &state.powerups.effects {
            let target = match e.target {
                pong_core::EffectTarget::Ball => "Ball".to_string(),
                pong_core::EffectTarget::Slot(s) => format!("{:?}", s),
            };
            lines.push(format!("{}: {} ({:.1}s)", target, e.kind.label(), e.remaining_ticks as f32 / 60.0));
        }
        let text = lines.join("  |  ");
        draw_text(&text, ox + 10.0, oy + area + 28.0, 18.0, Color::from_rgba(220, 220, 180, 255));
    }
}

fn draw_center_text(text: &str, ox: f32, oy: f32, area: f32, size: f32, color: Color) {
    let dims = measure_text(text, None, size as u16, 1.0);
    draw_text(text, ox + (area - dims.width) / 2.0, oy + area / 2.0, size, color);
}
