use serde::{Deserialize, Serialize};

use crate::sim::{Ball, GameConfig, PlayerSlot, Vec2};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum PowerUpType {
    BiggerPaddle,
    SmallerPaddle,
    BiggerBall,
    SmallerBall,
    StunPaddle,
    HoldPaddle,
    FastPaddle,
    FastBall,
}

pub const ALL_POWERUPS: [PowerUpType; 8] = [
    PowerUpType::BiggerPaddle,
    PowerUpType::SmallerPaddle,
    PowerUpType::BiggerBall,
    PowerUpType::SmallerBall,
    PowerUpType::StunPaddle,
    PowerUpType::HoldPaddle,
    PowerUpType::FastPaddle,
    PowerUpType::FastBall,
];

impl PowerUpType {
    pub fn color_rgb(self) -> (u8, u8, u8) {
        match self {
            PowerUpType::BiggerPaddle => (80, 220, 100),
            PowerUpType::FastBall => (80, 140, 255),
            PowerUpType::FastPaddle => (120, 220, 255),
            PowerUpType::SmallerPaddle => (255, 90, 90),
            PowerUpType::BiggerBall => (190, 90, 255),
            PowerUpType::SmallerBall => (200, 140, 255),
            PowerUpType::StunPaddle => (255, 230, 80),
            PowerUpType::HoldPaddle => (255, 160, 60),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PowerUpType::BiggerPaddle => "Big Paddle",
            PowerUpType::SmallerPaddle => "Small Paddle",
            PowerUpType::BiggerBall => "Big Ball",
            PowerUpType::SmallerBall => "Small Ball",
            PowerUpType::StunPaddle => "Stun",
            PowerUpType::HoldPaddle => "Hold",
            PowerUpType::FastPaddle => "Fast Paddle",
            PowerUpType::FastBall => "Fast Ball",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PowerUpPickup {
    pub pos: Vec2,
    pub kind: PowerUpType,
    pub active: bool,
    pub respawn_ticks: u32,
    pub radius: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum EffectTarget {
    Slot(PlayerSlot),
    Ball,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ActiveEffect {
    pub kind: PowerUpType,
    pub target: EffectTarget,
    pub remaining_ticks: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PowerUpManager {
    pub pickups: Vec<PowerUpPickup>,
    pub effects: Vec<ActiveEffect>,
    pub rng_state: u32,
}

impl PowerUpManager {
    pub fn new() -> Self {
        Self {
            pickups: Vec::new(),
            effects: Vec::new(),
            rng_state: 12345,
        }
    }

    pub fn spawn_defaults(&mut self, config: &GameConfig) {
        self.pickups.clear();
        // Spawn 4 pickups in inner quadrants
        let positions = [
            Vec2::new(config.width * 0.35, config.height * 0.35),
            Vec2::new(config.width * 0.65, config.height * 0.35),
            Vec2::new(config.width * 0.35, config.height * 0.65),
            Vec2::new(config.width * 0.65, config.height * 0.65),
        ];
        for (i, pos) in positions.into_iter().enumerate() {
            let kind = ALL_POWERUPS[i % ALL_POWERUPS.len()];
            self.pickups.push(PowerUpPickup {
                pos,
                kind,
                active: true,
                respawn_ticks: 0,
                radius: 14.0,
            });
        }
    }

    fn next_rand(&mut self) -> u32 {
        // simple LCG, deterministic
        self.rng_state = self.rng_state.wrapping_mul(1664525).wrapping_add(1013904223);
        self.rng_state
    }

    fn random_kind(&mut self) -> PowerUpType {
        ALL_POWERUPS[(self.next_rand() as usize) % ALL_POWERUPS.len()]
    }

    fn random_respawn_pos(&mut self, config: &GameConfig) -> Vec2 {
        let margin = config.corner_cut + 80.0;
        let w = (config.width - margin * 2.0).max(100.0);
        let h = (config.height - margin * 2.0).max(100.0);
        let rx = (self.next_rand() % 10000) as f32 / 10000.0;
        let ry = (self.next_rand() % 10000) as f32 / 10000.0;
        Vec2::new(margin + rx * w, margin + ry * h)
    }

    pub fn has_effect(&self, target: EffectTarget, kind: PowerUpType) -> bool {
        self.effects.iter().any(|e| e.target == target && e.kind == kind)
    }

    pub fn add_or_refresh_effect(&mut self, target: EffectTarget, kind: PowerUpType, duration_ticks: u32) {
        if let Some(e) = self.effects.iter_mut().find(|e| e.target == target && e.kind == kind) {
            e.remaining_ticks += duration_ticks;
        } else {
            self.effects.push(ActiveEffect { kind, target, remaining_ticks: duration_ticks });
        }
    }

    /// Apply pickup effects. Returns list of (target slot or None for ball, kind) applied.
    pub fn update(
        &mut self,
        ball: &mut Ball,
        last_hit_by: Option<PlayerSlot>,
        config: &GameConfig,
    ) -> Vec<(Option<PlayerSlot>, PowerUpType)> {
        let mut applied = Vec::new();
        let mut to_apply: Vec<(usize, PowerUpType)> = Vec::new();

        // pickup collisions
        for i in 0..self.pickups.len() {
            if !self.pickups[i].active {
                continue;
            }
            let dx = ball.pos.x - self.pickups[i].pos.x;
            let dy = ball.pos.y - self.pickups[i].pos.y;
            let r = ball.radius + self.pickups[i].radius;
            if dx * dx + dy * dy <= r * r {
                to_apply.push((i, self.pickups[i].kind));
            }
        }

        for (i, kind) in to_apply {
            if apply_pickup_effect(kind, ball, last_hit_by, config, &mut self.effects) {
                applied.push((last_hit_by, kind));
                self.pickups[i].active = false;
                self.pickups[i].respawn_ticks = 60 * 8; // ~8 seconds
                self.pickups[i].kind = self.random_kind();
                self.pickups[i].pos = self.random_respawn_pos(config);
            }
        }

        // respawn
        for p in &mut self.pickups {
            if !p.active {
                if p.respawn_ticks > 0 {
                    p.respawn_ticks -= 1;
                } else {
                    p.active = true;
                }
            }
        }

        applied
    }

    /// Tick down effects and return expired effects.
    pub fn tick_effects(&mut self) -> Vec<ActiveEffect> {
        let mut expired = Vec::new();
        for e in &mut self.effects {
            if e.remaining_ticks > 0 {
                e.remaining_ticks -= 1;
            }
        }
        let mut i = 0;
        while i < self.effects.len() {
            if self.effects[i].remaining_ticks == 0 {
                expired.push(self.effects.remove(i));
            } else {
                i += 1;
            }
        }
        expired
    }

    pub fn clear(&mut self) {
        self.effects.clear();
        for p in &mut self.pickups {
            p.active = true;
            p.respawn_ticks = 0;
        }
    }
}

fn apply_pickup_effect(
    kind: PowerUpType,
    ball: &mut Ball,
    last_hit_by: Option<PlayerSlot>,
    config: &GameConfig,
    effects: &mut Vec<ActiveEffect>,
) -> bool {
    let duration = 60 * 10; // 10s at 60hz
    let mut add_or_refresh = |target: EffectTarget, kind: PowerUpType, duration_ticks: u32| {
        if let Some(e) = effects.iter_mut().find(|e| e.target == target && e.kind == kind) {
            e.remaining_ticks += duration_ticks;
        } else {
            effects.push(ActiveEffect { kind, target, remaining_ticks: duration_ticks });
        }
    };

    match kind {
        PowerUpType::BiggerBall => {
            ball.radius = (config.ball_radius * 1.8).min(30.0);
            add_or_refresh(EffectTarget::Ball, kind, duration);
            true
        }
        PowerUpType::SmallerBall => {
            ball.radius = (config.ball_radius * 0.6).max(6.0);
            add_or_refresh(EffectTarget::Ball, kind, duration);
            true
        }
        PowerUpType::FastBall => {
            let speed = (ball.vel.x * ball.vel.x + ball.vel.y * ball.vel.y).sqrt().max(1.0);
            let new_speed = speed * 1.5;
            ball.vel.x = ball.vel.x / speed * new_speed;
            ball.vel.y = ball.vel.y / speed * new_speed;
            add_or_refresh(EffectTarget::Ball, kind, duration);
            true
        }
        PowerUpType::BiggerPaddle | PowerUpType::SmallerPaddle | PowerUpType::FastPaddle | PowerUpType::StunPaddle | PowerUpType::HoldPaddle => {
            let Some(slot) = last_hit_by else { return false; };
            let dur = if matches!(kind, PowerUpType::StunPaddle) { 60 * 3 } else { duration };
            add_or_refresh(EffectTarget::Slot(slot), kind, dur);
            // HoldPaddle gives immediate small benefit too: slow ball slightly
            if kind == PowerUpType::HoldPaddle {
                let speed = (ball.vel.x * ball.vel.x + ball.vel.y * ball.vel.y).sqrt().max(1.0);
                let new_speed = (speed * 0.85).max(config.ball_speed * 0.6);
                ball.vel.x = ball.vel.x / speed * new_speed;
                ball.vel.y = ball.vel.y / speed * new_speed;
            }
            true
        }
    }
}

/// Compute effective paddle length for a slot given active effects.
pub fn effective_paddle_len(base: f32, slot: PlayerSlot, mgr: &PowerUpManager) -> f32 {
    let mut len = base;
    if mgr.has_effect(EffectTarget::Slot(slot), PowerUpType::BiggerPaddle) {
        len *= 1.6;
    }
    if mgr.has_effect(EffectTarget::Slot(slot), PowerUpType::SmallerPaddle) {
        len *= 0.55;
    }
    len.clamp(40.0, 420.0)
}

pub fn effective_paddle_speed(base: f32, slot: PlayerSlot, mgr: &PowerUpManager) -> f32 {
    let mut speed = base;
    if mgr.has_effect(EffectTarget::Slot(slot), PowerUpType::FastPaddle) {
        speed *= 1.6;
    }
    if mgr.has_effect(EffectTarget::Slot(slot), PowerUpType::StunPaddle) {
        speed = 0.0;
    }
    speed
}

pub fn is_stunned(slot: PlayerSlot, mgr: &PowerUpManager) -> bool {
    mgr.has_effect(EffectTarget::Slot(slot), PowerUpType::StunPaddle)
}

pub fn has_hold(slot: PlayerSlot, mgr: &PowerUpManager) -> bool {
    mgr.has_effect(EffectTarget::Slot(slot), PowerUpType::HoldPaddle)
}

/// Revert temporary ball changes when ball effects expire.
pub fn revert_ball_effect(kind: PowerUpType, ball: &mut Ball, config: &GameConfig, mgr: &PowerUpManager) {
    match kind {
        PowerUpType::BiggerBall | PowerUpType::SmallerBall => {
            // only reset if no other ball size effect remains
            let big = mgr.has_effect(EffectTarget::Ball, PowerUpType::BiggerBall);
            let small = mgr.has_effect(EffectTarget::Ball, PowerUpType::SmallerBall);
            ball.radius = if big {
                (config.ball_radius * 1.8).min(30.0)
            } else if small {
                (config.ball_radius * 0.6).max(6.0)
            } else {
                config.ball_radius
            };
        }
        PowerUpType::FastBall => {
            if !mgr.has_effect(EffectTarget::Ball, PowerUpType::FastBall) {
                let speed = (ball.vel.x * ball.vel.x + ball.vel.y * ball.vel.y).sqrt().max(1.0);
                let target = config.ball_speed;
                ball.vel.x = ball.vel.x / speed * target;
                ball.vel.y = ball.vel.y / speed * target;
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> GameConfig {
        GameConfig::default()
    }

    #[test]
    fn spawn_defaults_creates_pickups() {
        let mut mgr = PowerUpManager::new();
        mgr.spawn_defaults(&cfg());
        assert_eq!(mgr.pickups.len(), 4);
        assert!(mgr.pickups.iter().all(|p| p.active));
    }

    #[test]
    fn bigger_ball_pickup_applies_and_expires() {
        let config = cfg();
        let mut mgr = PowerUpManager::new();
        mgr.spawn_defaults(&config);
        mgr.pickups[0].kind = PowerUpType::BiggerBall;
        mgr.pickups[0].pos = Vec2::new(500.0, 500.0);
        let mut ball = Ball { pos: Vec2::new(500.0, 500.0), vel: Vec2::new(100.0, 0.0), radius: config.ball_radius };
        let applied = mgr.update(&mut ball, Some(PlayerSlot::Bottom), &config);
        assert!(!applied.is_empty());
        assert!(ball.radius > config.ball_radius);
        // expire
        for _ in 0..(60 * 10 + 5) {
            let expired = mgr.tick_effects();
            for e in expired {
                revert_ball_effect(e.kind, &mut ball, &config, &mgr);
            }
        }
        assert_eq!(ball.radius, config.ball_radius);
    }

    #[test]
    fn paddle_effect_requires_last_hitter() {
        let config = cfg();
        let mut mgr = PowerUpManager::new();
        mgr.spawn_defaults(&config);
        mgr.pickups[0].kind = PowerUpType::BiggerPaddle;
        mgr.pickups[0].pos = Vec2::new(500.0, 500.0);
        let mut ball = Ball { pos: Vec2::new(500.0, 500.0), vel: Vec2::new(100.0, 0.0), radius: config.ball_radius };
        let applied = mgr.update(&mut ball, None, &config);
        assert!(applied.is_empty());
    }

    #[test]
    fn stun_makes_speed_zero() {
        let config = cfg();
        let mut mgr = PowerUpManager::new();
        mgr.add_or_refresh_effect(EffectTarget::Slot(PlayerSlot::Left), PowerUpType::StunPaddle, 60);
        assert_eq!(effective_paddle_speed(config.paddle_speed, PlayerSlot::Left, &mgr), 0.0);
    }
}
