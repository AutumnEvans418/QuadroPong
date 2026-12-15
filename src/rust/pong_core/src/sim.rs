use serde::{Deserialize, Serialize};

use crate::powerups::{self, PowerUpManager};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum PlayerSlot {
    Bottom,
    Top,
    Left,
    Right,
}

pub const ALL_SLOTS: [PlayerSlot; 4] = [
    PlayerSlot::Bottom,
    PlayerSlot::Top,
    PlayerSlot::Left,
    PlayerSlot::Right,
];

impl PlayerSlot {
    pub fn index(self) -> usize {
        match self {
            PlayerSlot::Bottom => 0,
            PlayerSlot::Top => 1,
            PlayerSlot::Left => 2,
            PlayerSlot::Right => 3,
        }
    }

    pub fn from_index(i: usize) -> Option<Self> {
        match i {
            0 => Some(PlayerSlot::Bottom),
            1 => Some(PlayerSlot::Top),
            2 => Some(PlayerSlot::Left),
            3 => Some(PlayerSlot::Right),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum GameMode {
    FourPlayer,
    TwoPlayer,
    FourPlayerTeams,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct InputState {
    /// -1.0..1.0. For Bottom/Top this is horizontal movement; for Left/Right vertical.
    pub axis: f32,
}

impl Default for InputState {
    fn default() -> Self {
        Self { axis: 0.0 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Paddle {
    pub slot: PlayerSlot,
    pub pos: Vec2, // center
    pub len: f32,
    pub thickness: f32,
    pub alive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Ball {
    pub pos: Vec2,
    pub vel: Vec2,
    pub radius: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlayerState {
    pub slot: PlayerSlot,
    pub score: u32,
    pub health: i32,
    pub active: bool,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GameConfig {
    pub width: f32,
    pub height: f32,
    pub paddle_len: f32,
    pub paddle_thickness: f32,
    pub paddle_speed: f32,
    pub paddle_margin: f32,
    pub ball_radius: f32,
    pub ball_speed: f32,
    pub max_health: i32,
    pub serve_delay_ticks: u32,
    /// Corner chamfer size (octagon/stop-sign corners). 0 disables.
    pub corner_cut: f32,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            width: 1000.0,
            height: 1000.0,
            paddle_len: 180.0,
            paddle_thickness: 18.0,
            paddle_speed: 700.0,
            paddle_margin: 28.0,
            ball_radius: 12.0,
            ball_speed: 420.0,
            max_health: 5,
            serve_delay_ticks: 60,
            corner_cut: 120.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GameState {
    pub config: GameConfig,
    pub mode: GameMode,
    pub paddles: [Paddle; 4],
    pub players: [PlayerState; 4],
    pub ball: Ball,
    pub tick: u64,
    pub serve_countdown: u32,
    pub last_scorer: Option<PlayerSlot>,
    pub last_loser: Option<PlayerSlot>,
    pub paused: bool,
    pub game_over: bool,
    pub powerups: PowerUpManager,
    pub ball_last_hit_by: Option<PlayerSlot>,
}

impl GameState {
    pub fn new(config: GameConfig, mode: GameMode) -> Self {
        let mut powerups = PowerUpManager::new();
        powerups.spawn_defaults(&config);
        let mut state = Self {
            paddles: [
                make_paddle(PlayerSlot::Bottom, &config),
                make_paddle(PlayerSlot::Top, &config),
                make_paddle(PlayerSlot::Left, &config),
                make_paddle(PlayerSlot::Right, &config),
            ],
            players: [
                make_player(PlayerSlot::Bottom, &config, mode),
                make_player(PlayerSlot::Top, &config, mode),
                make_player(PlayerSlot::Left, &config, mode),
                make_player(PlayerSlot::Right, &config, mode),
            ],
            ball: Ball {
                pos: Vec2::new(config.width / 2.0, config.height / 2.0),
                vel: Vec2::new(0.0, 0.0),
                radius: config.ball_radius,
            },
            mode,
            config,
            tick: 0,
            serve_countdown: 60,
            last_scorer: None,
            last_loser: None,
            paused: false,
            game_over: false,
            powerups,
            ball_last_hit_by: None,
        };
        state.reset_ball(None);
        state
    }

    pub fn slot_active(&self, slot: PlayerSlot) -> bool {
        self.players[slot.index()].active
    }

    pub fn set_player_name(&mut self, slot: PlayerSlot, name: String) {
        self.players[slot.index()].name = name;
    }

    pub fn reset_ball(&mut self, toward: Option<PlayerSlot>) {
        let c = &self.config;
        self.ball.pos = Vec2::new(c.width / 2.0, c.height / 2.0);
        self.serve_countdown = c.serve_delay_ticks;
        // Deterministic serve direction based on tick + last scorer.
        let seed = self.tick as i32
            + self.last_scorer.map(|s| s.index() as i32 * 17).unwrap_or(0)
            + self.last_loser.map(|s| s.index() as i32 * 31).unwrap_or(0);
        let dir = match toward {
            Some(PlayerSlot::Left) => Vec2::new(-1.0, angle_from_seed(seed)),
            Some(PlayerSlot::Right) => Vec2::new(1.0, angle_from_seed(seed)),
            Some(PlayerSlot::Top) => Vec2::new(angle_from_seed(seed), -1.0),
            Some(PlayerSlot::Bottom) => Vec2::new(angle_from_seed(seed), 1.0),
            None => {
                // pick an active side direction
                let options = active_serve_dirs(self);
                let pick = (seed.unsigned_abs() as usize) % options.len().max(1);
                options.get(pick).copied().unwrap_or(Vec2::new(1.0, 0.4))
            }
        };
        let norm = (dir.x * dir.x + dir.y * dir.y).sqrt().max(0.0001);
        self.ball.vel = Vec2::new(dir.x / norm * c.ball_speed, dir.y / norm * c.ball_speed);
    }

    pub fn step(&mut self, inputs: &[InputState; 4], dt: f32) {
        if self.paused || self.game_over {
            return;
        }
        self.tick += 1;

        // Tick powerup effects
        let expired = self.powerups.tick_effects();
        for e in expired {
            powerups::revert_ball_effect(e.kind, &mut self.ball, &self.config, &self.powerups);
        }

        // Move paddles
        for slot in ALL_SLOTS {
            let i = slot.index();
            if !self.players[i].active {
                continue;
            }
            let axis = inputs[i].axis.clamp(-1.0, 1.0);
            let speed = powerups::effective_paddle_speed(self.config.paddle_speed, slot, &self.powerups);
            let len = powerups::effective_paddle_len(self.config.paddle_len, slot, &self.powerups);
            move_paddle(&mut self.paddles[i], axis, &self.config, speed, len, dt);
        }

        if self.serve_countdown > 0 {
            self.serve_countdown -= 1;
            // Keep ball centered during serve countdown
            self.ball.pos = Vec2::new(self.config.width / 2.0, self.config.height / 2.0);
            return;
        }

        // Move ball
        self.ball.pos.x += self.ball.vel.x * dt;
        self.ball.pos.y += self.ball.vel.y * dt;

        self.resolve_collisions();

        // Powerup pickups
        self.powerups.update(&mut self.ball, self.ball_last_hit_by, &self.config);

        self.check_goals();
    }

    fn resolve_collisions(&mut self) {
        let c = &self.config.clone();
        // Paddle collisions
        for slot in ALL_SLOTS {
            let i = slot.index();
            if !self.players[i].active {
                continue;
            }
            if collide_ball_paddle(&mut self.ball, &self.paddles[i], slot, c) {
                self.ball_last_hit_by = Some(slot);
                // Preserve fast-ball effect speed if active
                if self.powerups.has_effect(powerups::EffectTarget::Ball, powerups::PowerUpType::FastBall) {
                    let speed = (self.ball.vel.x * self.ball.vel.x + self.ball.vel.y * self.ball.vel.y).sqrt().max(0.0001);
                    let target = c.ball_speed * 1.5;
                    self.ball.vel.x = self.ball.vel.x / speed * target;
                    self.ball.vel.y = self.ball.vel.y / speed * target;
                }
            }
        }

        // Walls on inactive sides only (active sides are goals)
        if !self.players[PlayerSlot::Top.index()].active {
            if self.ball.pos.y - self.ball.radius < 0.0 {
                self.ball.pos.y = self.ball.radius;
                self.ball.vel.y = self.ball.vel.y.abs();
            }
        }
        if !self.players[PlayerSlot::Bottom.index()].active {
            if self.ball.pos.y + self.ball.radius > c.height {
                self.ball.pos.y = c.height - self.ball.radius;
                self.ball.vel.y = -self.ball.vel.y.abs();
            }
        }
        if !self.players[PlayerSlot::Left.index()].active {
            if self.ball.pos.x - self.ball.radius < 0.0 {
                self.ball.pos.x = self.ball.radius;
                self.ball.vel.x = self.ball.vel.x.abs();
            }
        }
        if !self.players[PlayerSlot::Right.index()].active {
            if self.ball.pos.x + self.ball.radius > c.width {
                self.ball.pos.x = c.width - self.ball.radius;
                self.ball.vel.x = -self.ball.vel.x.abs();
            }
        }

        // Octagon corner chamfers (deflect corner shots)
        collide_ball_corners(&mut self.ball, c);
    }

    fn check_goals(&mut self) {
        let c = &self.config;
        let mut scored_on: Option<PlayerSlot> = None;

        if self.players[PlayerSlot::Left.index()].active && self.ball.pos.x < -self.ball.radius {
            scored_on = Some(PlayerSlot::Left);
        } else if self.players[PlayerSlot::Right.index()].active
            && self.ball.pos.x > c.width + self.ball.radius
        {
            scored_on = Some(PlayerSlot::Right);
        } else if self.players[PlayerSlot::Top.index()].active && self.ball.pos.y < -self.ball.radius
        {
            scored_on = Some(PlayerSlot::Top);
        } else if self.players[PlayerSlot::Bottom.index()].active
            && self.ball.pos.y > c.height + self.ball.radius
        {
            scored_on = Some(PlayerSlot::Bottom);
        }

        if let Some(loser) = scored_on {
            self.players[loser.index()].health -= 1;
            self.last_loser = Some(loser);
            // Credit scorer: opposite side when available, else last hitter unknown -> no-op.
            let scorer = opposite(loser).filter(|s| self.players[s.index()].active);
            if let Some(s) = scorer {
                self.players[s.index()].score += 1;
                self.last_scorer = Some(s);
                // Teams: mirror score to teammate
                if self.mode == GameMode::FourPlayerTeams {
                    if let Some(teammate) = teammate(s) {
                        if teammate != s && self.players[teammate.index()].active {
                            // keep team score aligned (simple model)
                            self.players[teammate.index()].score = self.players[s.index()].score;
                        }
                    }
                }
            }
            // Teams: mirror health to teammate so team shares fate
            if self.mode == GameMode::FourPlayerTeams {
                if let Some(tm) = teammate(loser) {
                    self.players[tm.index()].health = self.players[loser.index()].health;
                }
            }

            self.check_game_over();
            if !self.game_over {
                let toward = scorer.or(Some(loser));
                self.reset_ball(toward);
            } else {
                self.ball.vel = Vec2::new(0.0, 0.0);
            }
        }
    }

    fn check_game_over(&mut self) {
        match self.mode {
            GameMode::TwoPlayer => {
                let left_alive = self.players[PlayerSlot::Left.index()].health > 0;
                let right_alive = self.players[PlayerSlot::Right.index()].health > 0;
                self.game_over = !(left_alive && right_alive);
            }
            GameMode::FourPlayer => {
                let alive_count = self.players.iter().filter(|p| p.active && p.health > 0).count();
                self.game_over = alive_count <= 1;
                // mark dead paddles inactive for physics/rendering
                for p in &mut self.players {
                    if p.active && p.health <= 0 {
                        p.active = false;
                    }
                }
                for (i, p) in self.players.iter().enumerate() {
                    self.paddles[i].alive = p.active;
                }
            }
            GameMode::FourPlayerTeams => {
                let lr_alive = self.players[PlayerSlot::Left.index()].health > 0
                    && self.players[PlayerSlot::Right.index()].health > 0;
                let tb_alive = self.players[PlayerSlot::Top.index()].health > 0
                    && self.players[PlayerSlot::Bottom.index()].health > 0;
                self.game_over = !(lr_alive && tb_alive);
                if self.game_over {
                    for p in &mut self.players {
                        if p.health <= 0 {
                            p.active = false;
                        }
                    }
                    for (i, p) in self.players.iter().enumerate() {
                        self.paddles[i].alive = p.active;
                    }
                }
            }
        }
    }

    pub fn winner(&self) -> Option<PlayerSlot> {
        if !self.game_over {
            return None;
        }
        match self.mode {
            GameMode::FourPlayer => self
                .players
                .iter()
                .find(|p| p.health > 0)
                .map(|p| p.slot),
            GameMode::TwoPlayer => self.players.iter().find(|p| p.active && p.health > 0).map(|p| p.slot),
            GameMode::FourPlayerTeams => {
                let lr_alive = self.players[PlayerSlot::Left.index()].health > 0;
                if lr_alive { Some(PlayerSlot::Left) } else { Some(PlayerSlot::Top) }
            }
        }
    }
}

fn make_player(slot: PlayerSlot, config: &GameConfig, mode: GameMode) -> PlayerState {
    let active = match mode {
        GameMode::FourPlayer | GameMode::FourPlayerTeams => true,
        GameMode::TwoPlayer => matches!(slot, PlayerSlot::Left | PlayerSlot::Right),
    };
    PlayerState {
        slot,
        score: 0,
        health: config.max_health,
        active,
        name: format!("{:?}", slot),
    }
}

fn make_paddle(slot: PlayerSlot, c: &GameConfig) -> Paddle {
    let (pos, len, thickness) = match slot {
        PlayerSlot::Bottom => (
            Vec2::new(c.width / 2.0, c.height - c.paddle_margin),
            c.paddle_len,
            c.paddle_thickness,
        ),
        PlayerSlot::Top => (
            Vec2::new(c.width / 2.0, c.paddle_margin),
            c.paddle_len,
            c.paddle_thickness,
        ),
        PlayerSlot::Left => (
            Vec2::new(c.paddle_margin, c.height / 2.0),
            c.paddle_thickness,
            c.paddle_len,
        ),
        PlayerSlot::Right => (
            Vec2::new(c.width - c.paddle_margin, c.height / 2.0),
            c.paddle_thickness,
            c.paddle_len,
        ),
    };
    // Note: for left/right we store len/thickness swapped in rect terms; use helper functions.
    Paddle {
        slot,
        pos,
        len,
        thickness,
        alive: true,
    }
}

fn paddle_axis_limits(c: &GameConfig, paddle_len: f32) -> (f32, f32) {
    let half_len = paddle_len / 2.0;
    // Paddle's inner edge is at paddle_margin + thickness/2 from the side.
    // Corner chamfer x + y >= corner_cut means at y_inner, x >= corner_cut - y_inner.
    let y_inner = c.paddle_margin + c.paddle_thickness / 2.0;
    let corner_limit = (c.corner_cut - y_inner).max(0.0);
    let min = half_len + corner_limit;
    let max = c.width - half_len - corner_limit;
    (min.min(max), max.max(min))
}

fn move_paddle(p: &mut Paddle, axis: f32, c: &GameConfig, speed: f32, paddle_len: f32, dt: f32) {
    let delta = axis * speed * dt;
    p.len = paddle_len;
    let (min, max) = paddle_axis_limits(c, paddle_len);
    match p.slot {
        PlayerSlot::Bottom | PlayerSlot::Top => {
            p.pos.x += delta;
            p.pos.x = p.pos.x.clamp(min, max);
        }
        PlayerSlot::Left | PlayerSlot::Right => {
            p.pos.y += delta;
            let y_inner = c.paddle_margin + c.paddle_thickness / 2.0;
            let corner_limit = (c.corner_cut - y_inner).max(0.0);
            let half_len = paddle_len / 2.0;
            let min_y = half_len + corner_limit;
            let max_y = c.height - half_len - corner_limit;
            p.pos.y = p.pos.y.clamp(min_y.min(max_y), max_y.max(min_y));
        }
    }
}

fn paddle_rect(p: &Paddle, c: &GameConfig) -> (f32, f32, f32, f32) {
    // returns min_x, min_y, max_x, max_y
    match p.slot {
        PlayerSlot::Bottom | PlayerSlot::Top => {
            let half_len = p.len / 2.0;
            let half_t = c.paddle_thickness / 2.0;
            (
                p.pos.x - half_len,
                p.pos.y - half_t,
                p.pos.x + half_len,
                p.pos.y + half_t,
            )
        }
        PlayerSlot::Left | PlayerSlot::Right => {
            let half_t = c.paddle_thickness / 2.0;
            let half_len = p.len / 2.0;
            (
                p.pos.x - half_t,
                p.pos.y - half_len,
                p.pos.x + half_t,
                p.pos.y + half_len,
            )
        }
    }
}

fn collide_ball_corners(ball: &mut Ball, c: &GameConfig) {
    let cut = c.corner_cut;
    if cut <= 0.0 {
        return;
    }
    let s = std::f32::consts::FRAC_1_SQRT_2;
    let r = ball.radius;
    // (dist from chamfer line inward, inward normal nx, ny)
    let checks = [
        ((ball.pos.x + ball.pos.y - cut) * s, s, s), // TL
        (((c.width - ball.pos.x) + ball.pos.y - cut) * s, -s, s), // TR
        ((ball.pos.x + (c.height - ball.pos.y) - cut) * s, s, -s), // BL
        (((c.width - ball.pos.x) + (c.height - ball.pos.y) - cut) * s, -s, -s), // BR
    ];
    for (dist, nx, ny) in checks {
        if dist < r {
            let penetration = r - dist;
            ball.pos.x += nx * penetration;
            ball.pos.y += ny * penetration;
            let vn = ball.vel.x * nx + ball.vel.y * ny;
            if vn < 0.0 {
                ball.vel.x -= 2.0 * vn * nx;
                ball.vel.y -= 2.0 * vn * ny;
            }
        }
    }
}

fn collide_ball_paddle(ball: &mut Ball, paddle: &Paddle, slot: PlayerSlot, c: &GameConfig) -> bool {
    if !paddle.alive {
        return false;
    }
    let (min_x, min_y, max_x, max_y) = paddle_rect(paddle, c);
    let closest_x = ball.pos.x.clamp(min_x, max_x);
    let closest_y = ball.pos.y.clamp(min_y, max_y);
    let dx = ball.pos.x - closest_x;
    let dy = ball.pos.y - closest_y;
    if dx * dx + dy * dy > ball.radius * ball.radius {
        return false;
    }

    // reflect based on side and add "english" based on hit offset
    match slot {
        PlayerSlot::Bottom => {
            ball.pos.y = min_y - ball.radius - 0.5;
            ball.vel.y = -ball.vel.y.abs();
            let offset = ((ball.pos.x - paddle.pos.x) / (paddle.len / 2.0)).clamp(-1.0, 1.0);
            ball.vel.x = c.ball_speed * offset * 0.8 + ball.vel.x * 0.2;
        }
        PlayerSlot::Top => {
            ball.pos.y = max_y + ball.radius + 0.5;
            ball.vel.y = ball.vel.y.abs();
            let offset = ((ball.pos.x - paddle.pos.x) / (paddle.len / 2.0)).clamp(-1.0, 1.0);
            ball.vel.x = c.ball_speed * offset * 0.8 + ball.vel.x * 0.2;
        }
        PlayerSlot::Left => {
            ball.pos.x = max_x + ball.radius + 0.5;
            ball.vel.x = ball.vel.x.abs();
            let offset = ((ball.pos.y - paddle.pos.y) / (paddle.len / 2.0)).clamp(-1.0, 1.0);
            ball.vel.y = c.ball_speed * offset * 0.8 + ball.vel.y * 0.2;
        }
        PlayerSlot::Right => {
            ball.pos.x = min_x - ball.radius - 0.5;
            ball.vel.x = -ball.vel.x.abs();
            let offset = ((ball.pos.y - paddle.pos.y) / (paddle.len / 2.0)).clamp(-1.0, 1.0);
            ball.vel.y = c.ball_speed * offset * 0.8 + ball.vel.y * 0.2;
        }
    }
    // normalize to configured speed (powerup may have changed speed; keep current magnitude direction)
    let speed = (ball.vel.x * ball.vel.x + ball.vel.y * ball.vel.y).sqrt().max(0.0001);
    let target = c.ball_speed;
    ball.vel.x = ball.vel.x / speed * target;
    ball.vel.y = ball.vel.y / speed * target;
    true
}

fn opposite(slot: PlayerSlot) -> Option<PlayerSlot> {
    match slot {
        PlayerSlot::Left => Some(PlayerSlot::Right),
        PlayerSlot::Right => Some(PlayerSlot::Left),
        PlayerSlot::Top => Some(PlayerSlot::Bottom),
        PlayerSlot::Bottom => Some(PlayerSlot::Top),
    }
}

fn teammate(slot: PlayerSlot) -> Option<PlayerSlot> {
    match slot {
        PlayerSlot::Left => Some(PlayerSlot::Right),
        PlayerSlot::Right => Some(PlayerSlot::Left),
        PlayerSlot::Top => Some(PlayerSlot::Bottom),
        PlayerSlot::Bottom => Some(PlayerSlot::Top),
    }
}

fn angle_from_seed(seed: i32) -> f32 {
    // small deterministic offset in [-0.5, 0.5]
    let v = ((seed % 1000) as f32) / 1000.0;
    (v - 0.5) * 0.8
}

fn active_serve_dirs(state: &GameState) -> Vec<Vec2> {
    let mut dirs = Vec::new();
    if state.players[PlayerSlot::Left.index()].active {
        dirs.push(Vec2::new(-1.0, 0.25));
        dirs.push(Vec2::new(1.0, 0.25));
    }
    if state.players[PlayerSlot::Top.index()].active {
        dirs.push(Vec2::new(0.25, -1.0));
        dirs.push(Vec2::new(0.25, 1.0));
    }
    // fallback for 2P
    if dirs.is_empty() {
        dirs.push(Vec2::new(1.0, 0.3));
        dirs.push(Vec2::new(-1.0, -0.3));
    }
    dirs
}

/// Simple AI: tracks the ball along the paddle's movement axis.
/// Returns an axis in [-1.0, 1.0]. Intended to be overridden by human input.
pub fn ai_input_for_slot(state: &GameState, slot: PlayerSlot) -> InputState {
    if !state.players[slot.index()].active || state.game_over || state.paused {
        return InputState::default();
    }
    let paddle = &state.paddles[slot.index()];
    let (paddle_center, ball_center) = match slot {
        PlayerSlot::Bottom | PlayerSlot::Top => (paddle.pos.x, state.ball.pos.x),
        PlayerSlot::Left | PlayerSlot::Right => (paddle.pos.y, state.ball.pos.y),
    };
    let diff = ball_center - paddle_center;
    let deadzone = state.config.paddle_len * 0.12;
    let axis = if diff.abs() <= deadzone {
        0.0
    } else {
        (diff / (state.config.paddle_len * 0.35)).clamp(-1.0, 1.0)
    };
    InputState { axis }
}

pub fn ai_inputs(state: &GameState) -> [InputState; 4] {
    [
        ai_input_for_slot(state, PlayerSlot::Bottom),
        ai_input_for_slot(state, PlayerSlot::Top),
        ai_input_for_slot(state, PlayerSlot::Left),
        ai_input_for_slot(state, PlayerSlot::Right),
    ]
}

/// Merge human input over AI input. Non-zero human axis overrides AI.
pub fn merge_inputs(ai: [InputState; 4], human: [InputState; 4]) -> [InputState; 4] {
    std::array::from_fn(|i| {
        if human[i].axis.abs() > 0.0001 {
            human[i]
        } else {
            ai[i]
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> GameConfig {
        GameConfig {
            serve_delay_ticks: 0,
            ..GameConfig::default()
        }
    }

    #[test]
    fn two_player_mode_activates_only_left_right() {
        let state = GameState::new(GameConfig::default(), GameMode::TwoPlayer);
        assert!(state.players[PlayerSlot::Left.index()].active);
        assert!(state.players[PlayerSlot::Right.index()].active);
        assert!(!state.players[PlayerSlot::Top.index()].active);
        assert!(!state.players[PlayerSlot::Bottom.index()].active);
    }

    #[test]
    fn paddle_moves_and_clamps() {
        let mut state = GameState::new(cfg(), GameMode::FourPlayer);
        let start = state.paddles[PlayerSlot::Bottom.index()].pos.x;
        let inputs = [
            InputState { axis: 1.0 },
            InputState::default(),
            InputState::default(),
            InputState::default(),
        ];
        state.step(&inputs, 0.1);
        assert!(state.paddles[PlayerSlot::Bottom.index()].pos.x > start);

        // clamp to right edge
        let inputs = [InputState { axis: 1.0 }; 4];
        for _ in 0..1000 {
            state.step(&inputs, 0.1);
        }
        let (min, max) = paddle_axis_limits(&state.config, state.config.paddle_len);
        let x = state.paddles[PlayerSlot::Bottom.index()].pos.x;
        assert!(x >= min - 0.001 && x <= max + 0.001, "paddle x {x} not clamped to [{min},{max}]");
    }

    #[test]
    fn ball_bounces_off_top_paddle() {
        let mut state = GameState::new(cfg(), GameMode::FourPlayer);
        state.ball.pos = Vec2::new(state.paddles[PlayerSlot::Top.index()].pos.x, 50.0);
        state.ball.vel = Vec2::new(0.0, -300.0);
        let inputs = [InputState::default(); 4];
        state.step(&inputs, 0.016);
        assert!(state.ball.vel.y > 0.0, "ball should bounce downward");
    }

    #[test]
    fn goal_scores_and_resets_ball() {
        let mut state = GameState::new(cfg(), GameMode::TwoPlayer);
        state.ball.pos = Vec2::new(-20.0, state.config.height / 2.0);
        state.ball.vel = Vec2::new(-200.0, 0.0);
        let inputs = [InputState::default(); 4];
        state.step(&inputs, 0.016);
        assert_eq!(state.players[PlayerSlot::Left.index()].health, state.config.max_health - 1);
        assert_eq!(state.players[PlayerSlot::Right.index()].score, 1);
        assert_eq!(state.serve_countdown, state.config.serve_delay_ticks);
    }

    #[test]
    fn game_over_when_health_depleted_two_player() {
        let mut c = cfg();
        c.max_health = 1;
        let mut state = GameState::new(c, GameMode::TwoPlayer);
        state.ball.pos = Vec2::new(state.config.width + 20.0, state.config.height / 2.0);
        state.ball.vel = Vec2::new(200.0, 0.0);
        let inputs = [InputState::default(); 4];
        state.step(&inputs, 0.016);
        assert!(state.game_over);
        assert_eq!(state.winner(), Some(PlayerSlot::Left));
    }

    #[test]
    fn ai_tracks_ball_horizontally_for_bottom_paddle() {
        let mut state = GameState::new(cfg(), GameMode::FourPlayer);
        state.ball.pos.x = state.paddles[PlayerSlot::Bottom.index()].pos.x + 200.0;
        let input = ai_input_for_slot(&state, PlayerSlot::Bottom);
        assert!(input.axis > 0.0);
    }

    #[test]
    fn ai_tracks_ball_vertically_for_left_paddle() {
        let mut state = GameState::new(cfg(), GameMode::FourPlayer);
        state.ball.pos.y = state.paddles[PlayerSlot::Left.index()].pos.y - 200.0;
        let input = ai_input_for_slot(&state, PlayerSlot::Left);
        assert!(input.axis < 0.0);
    }

    #[test]
    fn human_input_overrides_ai() {
        let ai = [InputState { axis: 1.0 }; 4];
        let mut human = [InputState::default(); 4];
        human[PlayerSlot::Left.index()] = InputState { axis: -1.0 };
        let merged = merge_inputs(ai, human);
        assert_eq!(merged[PlayerSlot::Left.index()].axis, -1.0);
        assert_eq!(merged[PlayerSlot::Bottom.index()].axis, 1.0);
    }

    #[test]
    fn ball_bounces_off_corner_chamfer() {
        let mut state = GameState::new(cfg(), GameMode::FourPlayer);
        // Put ball near top-left corner, moving into the corner.
        state.ball.pos = Vec2::new(20.0, 20.0);
        state.ball.vel = Vec2::new(-200.0, -200.0);
        let inputs = [InputState::default(); 4];
        state.step(&inputs, 0.016);
        // Should be pushed back into playable area and velocity reflected away from corner.
        assert!(state.ball.pos.x + state.ball.pos.y >= state.config.corner_cut - 1.0);
        assert!(state.ball.vel.x > 0.0 || state.ball.vel.y > 0.0);
    }

    #[test]
    fn paddle_cannot_enter_corner_chamfer_zone() {
        let mut state = GameState::new(cfg(), GameMode::FourPlayer);
        let inputs_left = [InputState { axis: -1.0 }; 4];
        for _ in 0..2000 {
            state.step(&inputs_left, 0.016);
        }
        let (min, _max) = paddle_axis_limits(&state.config, state.config.paddle_len);
        let x = state.paddles[PlayerSlot::Bottom.index()].pos.x;
        assert!(x >= min - 0.01);
    }
}
