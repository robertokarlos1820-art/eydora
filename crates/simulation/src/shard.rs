//! Headless, deterministic Divine Shard + Dungeon Mini-Boss simulation for EYDORA Prototype E.
//! Enforces the canonical invariant from 02_WORLD/DIVINE_SHARDS.md:
//! A unique Divine Shard can never exist as multiple independent copies simultaneously.

use eydora_core::EntityId;
use serde::{Deserialize, Serialize};

use crate::combat::{ActionKind, CombatEvent, Fighter, FighterInput};

pub const DUNGEON_HALF_X: f32 = 10.0;
pub const DUNGEON_HALF_Z: f32 = 13.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShardApplication {
    AbsorbIntoHero,
    ForgeIntoWeapon,
    BindToArmy,
    EnshrineInSolhaven,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShardLocation {
    SealedInDungeon,
    CarriedByPlayer,
    AbsorbedByHero,
    ForgedIntoWeapon,
    BoundToArmy,
    EnshrinedInCity { settlement_idx: usize },
}

impl ShardLocation {
    pub const fn label(self) -> &'static str {
        match self {
            Self::SealedInDungeon => "Sealed in Sunken Sanctum",
            Self::CarriedByPlayer => "Carried by Hero (Unbound)",
            Self::AbsorbedByHero => "Absorbed by Hero (Storm Call)",
            Self::ForgedIntoWeapon => "Forged into Stormblade (+14 DMG)",
            Self::BoundToArmy => "Bound to Army (+30% ATK, +25% SPD)",
            Self::EnshrinedInCity { .. } => "Enshrined in Solhaven (Storm Spire)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldClimateState {
    Calm,
    StormAwakened,
    SolisStormBlessed,
}

impl WorldClimateState {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Calm => "Calm Skies",
            Self::StormAwakened => "STORM ANOMALY (Hunters Active!)",
            Self::SolisStormBlessed => "Storm-Blessed Solis (Spire Active)",
        }
    }
}

/// Unique simulation object representing the Shard of the Storm God.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DivineShard {
    pub id: EntityId,
    pub name: String,
    pub deity: String,
    pub location: ShardLocation,
    pub awakening: f32,
    pub history: Vec<String>,
}

impl DivineShard {
    pub fn storm_shard() -> Self {
        Self {
            id: EntityId(777),
            name: "Shard of the Storm God".to_string(),
            deity: "Vaelor, Dead God of Storms".to_string(),
            location: ShardLocation::SealedInDungeon,
            awakening: 15.0,
            history: vec!["Sealed inside the Sunken Sanctum".to_string()],
        }
    }

    pub fn claim_from_dungeon(&mut self) -> bool {
        if self.location != ShardLocation::SealedInDungeon {
            return false;
        }
        self.location = ShardLocation::CarriedByPlayer;
        self.awakening = 40.0;
        self.history
            .push("Claimed from the Storm Warden".to_string());
        true
    }

    /// Applies the unique shard in one of four canonical ways.
    /// Enforces uniqueness: once bound, the shard cannot be duplicated into another form.
    pub fn apply(&mut self, choice: ShardApplication) -> bool {
        if self.location != ShardLocation::CarriedByPlayer {
            return false;
        }
        match choice {
            ShardApplication::AbsorbIntoHero => {
                self.location = ShardLocation::AbsorbedByHero;
                self.awakening = 100.0;
                self.history
                    .push("Absorbed by Hero -> Storm Call".to_string());
            }
            ShardApplication::ForgeIntoWeapon => {
                self.location = ShardLocation::ForgedIntoWeapon;
                self.awakening = 85.0;
                self.history
                    .push("Forged into Hero's Sword -> Stormblade".to_string());
            }
            ShardApplication::BindToArmy => {
                self.location = ShardLocation::BoundToArmy;
                self.awakening = 90.0;
                self.history
                    .push("Bound to Hero's Army -> Storm Charge".to_string());
            }
            ShardApplication::EnshrineInSolhaven => {
                self.location = ShardLocation::EnshrinedInCity { settlement_idx: 0 };
                self.awakening = 80.0;
                self.history
                    .push("Enshrined in Solhaven -> Storm Spire".to_string());
            }
        }
        true
    }

    /// Combat modifiers derived cleanly from the shard's single current state.
    pub fn hero_sword_bonus_damage(&self) -> f32 {
        if self.location == ShardLocation::ForgedIntoWeapon {
            14.0
        } else {
            0.0
        }
    }

    pub fn hero_pulse_bonus_damage(&self) -> f32 {
        if self.location == ShardLocation::AbsorbedByHero {
            28.0
        } else {
            0.0
        }
    }

    pub fn hero_pulse_radius(&self) -> f32 {
        if self.location == ShardLocation::AbsorbedByHero {
            7.2
        } else {
            5.0
        }
    }

    pub fn hero_pulse_cooldown(&self) -> f32 {
        if self.location == ShardLocation::AbsorbedByHero {
            2.4
        } else {
            4.0
        }
    }

    pub fn ally_army_damage_mult(&self) -> f32 {
        if self.location == ShardLocation::BoundToArmy {
            1.30
        } else {
            1.0
        }
    }

    pub fn ally_army_speed_mult(&self) -> f32 {
        if self.location == ShardLocation::BoundToArmy {
            1.25
        } else {
            1.0
        }
    }

    pub fn triggers_storm_hunters(&self) -> bool {
        matches!(
            self.location,
            ShardLocation::AbsorbedByHero
                | ShardLocation::ForgedIntoWeapon
                | ShardLocation::BoundToArmy
        )
    }

    pub fn climate_state(&self) -> WorldClimateState {
        match self.location {
            ShardLocation::SealedInDungeon | ShardLocation::CarriedByPlayer => {
                WorldClimateState::Calm
            }
            ShardLocation::EnshrinedInCity { .. } => WorldClimateState::SolisStormBlessed,
            _ => WorldClimateState::StormAwakened,
        }
    }
}

/// Small Sanctum Dungeon with 2 Sentinels and the Storm Warden Mini-Boss.
#[derive(Debug, Clone)]
pub struct DungeonSim {
    pub hero: Fighter,
    pub enemies: Vec<Fighter>, // index 0 = Storm Warden Mini-Boss, 1..2 = Sanctum Sentinels
    pub boss_nova_cooldown: f32,
    pub boss_nova_telegraph: f32,
    pub boss_nova_vfx: f32,
    pub boss_nova_origin: [f32; 2],
    pub pulse_vfx_timer: f32,
    pub pulse_origin: [f32; 2],
    pub hitstop_timer: f32,
    pub shard_claimed: bool,
    pub events: Vec<CombatEvent>,
}

impl DungeonSim {
    pub fn new(hero_hp: f32) -> Self {
        let mut hero = Fighter::new_hero(EntityId(1));
        hero.pos = [0.0, -9.5];
        hero.yaw = 0.0;
        hero.max_hp = 140.0;
        hero.hp = hero_hp.clamp(35.0, hero.max_hp);

        // Mini-Boss: Storm Warden
        let mut boss = Fighter::new_enemy(EntityId(500), [0.0, 6.0], 1.0);
        boss.hp = 210.0;
        boss.max_hp = 210.0;
        boss.ai_attack_cooldown = 1.0;

        // 2 Sanctum Sentinels
        let mut s1 = Fighter::new_enemy(EntityId(501), [-3.6, 1.0], 1.0);
        s1.hp = 65.0;
        s1.max_hp = 65.0;
        let mut s2 = Fighter::new_enemy(EntityId(502), [3.6, 1.0], -1.0);
        s2.hp = 65.0;
        s2.max_hp = 65.0;

        Self {
            hero,
            enemies: vec![boss, s1, s2],
            boss_nova_cooldown: 4.5,
            boss_nova_telegraph: 0.0,
            boss_nova_vfx: 0.0,
            boss_nova_origin: [0.0, 6.0],
            pulse_vfx_timer: 0.0,
            pulse_origin: [0.0, 0.0],
            hitstop_timer: 0.0,
            shard_claimed: false,
            events: Vec::new(),
        }
    }

    pub fn is_boss_defeated(&self) -> bool {
        !self.enemies[0].is_alive()
    }

    pub fn alive_enemy_count(&self) -> usize {
        self.enemies.iter().filter(|e| e.is_alive()).count()
    }

    pub fn is_cleared(&self) -> bool {
        self.hero.is_alive() && self.is_boss_defeated()
    }

    pub fn is_defeat(&self) -> bool {
        !self.hero.is_alive()
    }

    pub fn step(&mut self, dt: f32, input: FighterInput) {
        self.events.clear();
        if self.pulse_vfx_timer > 0.0 {
            self.pulse_vfx_timer = (self.pulse_vfx_timer - dt).max(0.0);
        }
        if self.boss_nova_vfx > 0.0 {
            self.boss_nova_vfx = (self.boss_nova_vfx - dt).max(0.0);
        }
        if self.hitstop_timer > 0.0 {
            self.hitstop_timer = (self.hitstop_timer - dt).max(0.0);
            return;
        }

        self.update_hero(dt, input);
        self.update_enemies_and_boss(dt);
        self.resolve_melee_hits();
        self.resolve_separation();

        if self.is_boss_defeated() && !self.shard_claimed {
            self.shard_claimed = true;
        }
    }

    fn update_hero(&mut self, dt: f32, input: FighterInput) {
        let hero = &mut self.hero;
        hero.hit_flash_timer = (hero.hit_flash_timer - dt).max(0.0);
        hero.ability_cooldown = (hero.ability_cooldown - dt).max(0.0);
        if !hero.is_alive() {
            hero.blocking = false;
            return;
        }

        if hero.action != ActionKind::Idle {
            hero.action_timer += dt;
            if hero.action_timer >= hero.action_duration {
                match hero.action {
                    ActionKind::AttackWindup => {
                        hero.action = ActionKind::AttackActive;
                        hero.action_timer = 0.0;
                        hero.action_duration = 0.14;
                        hero.attack_has_hit = false;
                    }
                    ActionKind::AttackActive => {
                        hero.action = ActionKind::AttackRecovery;
                        hero.action_timer = 0.0;
                        hero.action_duration = 0.18;
                    }
                    _ => {
                        hero.action = ActionKind::Idle;
                        hero.action_timer = 0.0;
                        hero.action_duration = 0.0;
                    }
                }
            }
        }

        let regen_mult = if hero.blocking { 0.4 } else { 1.0 };
        if hero.action == ActionKind::Idle {
            hero.stamina = (hero.stamina + 28.0 * regen_mult * dt).min(hero.max_stamina);
        }
        hero.energy = (hero.energy + 10.0 * dt).min(hero.max_energy);

        if hero.action == ActionKind::Idle && input.block_held && hero.stamina >= 4.0 {
            hero.blocking = true;
            hero.block_held_time += dt;
        } else {
            hero.blocking = false;
            hero.block_held_time = 0.0;
        }

        let mut mx = input.move_x;
        let mut mz = input.move_z;
        let mlen = mx.hypot(mz);
        if mlen > 0.001 {
            mx /= mlen;
            mz /= mlen;
        }

        if hero.action == ActionKind::Idle {
            if input.dodge_pressed && hero.stamina >= 22.0 {
                hero.stamina -= 22.0;
                hero.blocking = false;
                let (dx, dz) = if mlen > 0.001 {
                    (mx, mz)
                } else {
                    (hero.yaw.sin(), hero.yaw.cos())
                };
                hero.yaw = dx.atan2(dz);
                hero.vel = [dx * 11.5, dz * 11.5];
                hero.action = ActionKind::Dodge;
                hero.action_timer = 0.0;
                hero.action_duration = 0.34;
            } else if input.ability_pressed
                && hero.ability_cooldown <= 0.0
                && hero.energy >= 35.0
            {
                hero.energy -= 35.0;
                hero.ability_cooldown = 3.8;
                hero.blocking = false;
                hero.vel = [0.0, 0.0];
                hero.action = ActionKind::AbilityCast;
                hero.action_timer = 0.0;
                hero.action_duration = 0.30;
                self.trigger_hero_pulse();
                return;
            } else if input.attack_pressed && hero.stamina >= 14.0 {
                hero.stamina -= 14.0;
                hero.blocking = false;
                if let Some(yaw) = input.desired_yaw {
                    hero.yaw = yaw;
                } else if mlen > 0.001 {
                    hero.yaw = mx.atan2(mz);
                }
                hero.vel = [hero.yaw.sin() * 2.2, hero.yaw.cos() * 2.2];
                hero.action = ActionKind::AttackWindup;
                hero.action_timer = 0.0;
                hero.action_duration = 0.14;
                hero.attack_has_hit = false;
            } else {
                let speed = if hero.blocking { 2.9 } else { 5.8 };
                hero.vel = [mx * speed, mz * speed];
                if let Some(yaw) = input.desired_yaw {
                    hero.yaw = yaw;
                } else if mlen > 0.001 {
                    hero.yaw = mx.atan2(mz);
                }
            }
        } else if hero.action == ActionKind::Dodge {
            hero.vel[0] *= (1.0 - 2.6 * dt).max(0.0);
            hero.vel[1] *= (1.0 - 2.6 * dt).max(0.0);
        } else {
            hero.vel[0] *= (1.0 - 8.0 * dt).max(0.0);
            hero.vel[1] *= (1.0 - 8.0 * dt).max(0.0);
        }

        hero.pos[0] += hero.vel[0] * dt;
        hero.pos[1] += hero.vel[1] * dt;
        clamp_dungeon(&mut hero.pos);
    }

    fn trigger_hero_pulse(&mut self) {
        let origin = self.hero.pos;
        self.pulse_origin = origin;
        self.pulse_vfx_timer = 0.45;
        self.events.push(CombatEvent::ShardPulseCast);

        for enemy in &mut self.enemies {
            if !enemy.is_alive() {
                continue;
            }
            let dx = enemy.pos[0] - origin[0];
            let dz = enemy.pos[1] - origin[1];
            let dist = dx.hypot(dz);
            if dist <= 4.8 {
                let dmg: f32 = 30.0;
                enemy.hp = (enemy.hp - dmg).max(0.0);
                enemy.hit_flash_timer = 0.20;
                let nx = if dist > 0.001 { dx / dist } else { 0.0 };
                let nz = if dist > 0.001 { dz / dist } else { 1.0 };
                enemy.vel = [nx * 8.5, nz * 8.5];
                self.events.push(CombatEvent::HeroHitEnemy {
                    damage: dmg as i32,
                    from_ability: true,
                });
                if enemy.hp <= 0.0 {
                    enemy.action = ActionKind::Dead;
                    self.events
                        .push(CombatEvent::EnemyDefeated { enemy_id: enemy.id });
                } else {
                    enemy.action = ActionKind::Staggered;
                    enemy.action_timer = 0.0;
                    enemy.action_duration = 0.65;
                }
            }
        }
    }

    fn update_enemies_and_boss(&mut self, dt: f32) {
        let hero_pos = self.hero.pos;
        let hero_alive = self.hero.is_alive();

        // Boss Lightning Nova telegraph & detonation
        if self.enemies[0].is_alive() && hero_alive {
            if self.boss_nova_telegraph > 0.0 {
                self.boss_nova_telegraph -= dt;
                if self.boss_nova_telegraph <= 0.0 {
                    self.boss_nova_telegraph = 0.0;
                    self.boss_nova_vfx = 0.50;
                    self.boss_nova_origin = self.enemies[0].pos;
                    let dist = (hero_pos[0] - self.boss_nova_origin[0])
                        .hypot(hero_pos[1] - self.boss_nova_origin[1]);
                    if dist <= 4.4 {
                        if self.hero.is_invulnerable() {
                            self.events.push(CombatEvent::HeroDodged);
                        } else {
                            let dmg: f32 = if self.hero.blocking { 10.0 } else { 26.0 };
                            self.hero.hp = (self.hero.hp - dmg).max(0.0);
                            self.hero.hit_flash_timer = 0.22;
                            self.events.push(CombatEvent::EnemyHitHero { damage: dmg as i32 });
                            if self.hero.hp <= 0.0 {
                                self.hero.action = ActionKind::Dead;
                                self.events.push(CombatEvent::HeroDefeated);
                            }
                        }
                    }
                }
            } else {
                self.boss_nova_cooldown -= dt;
                let dist = (hero_pos[0] - self.enemies[0].pos[0])
                    .hypot(hero_pos[1] - self.enemies[0].pos[1]);
                if self.boss_nova_cooldown <= 0.0
                    && dist <= 5.5
                    && self.enemies[0].action == ActionKind::Idle
                {
                    self.boss_nova_cooldown = 6.5;
                    self.boss_nova_telegraph = 0.95; // 0.95s clear telegraph to dodge out!
                    self.boss_nova_origin = self.enemies[0].pos;
                }
            }
        }

        for (idx, enemy) in self.enemies.iter_mut().enumerate() {
            enemy.hit_flash_timer = (enemy.hit_flash_timer - dt).max(0.0);
            enemy.ai_attack_cooldown = (enemy.ai_attack_cooldown - dt).max(0.0);
            if !enemy.is_alive() {
                continue;
            }

            if enemy.action != ActionKind::Idle {
                enemy.action_timer += dt;
                if enemy.action_timer >= enemy.action_duration {
                    match enemy.action {
                        ActionKind::AttackWindup => {
                            enemy.action = ActionKind::AttackActive;
                            enemy.action_timer = 0.0;
                            enemy.action_duration = 0.16;
                            enemy.attack_has_hit = false;
                        }
                        ActionKind::AttackActive => {
                            enemy.action = ActionKind::AttackRecovery;
                            enemy.action_timer = 0.0;
                            enemy.action_duration = 0.44;
                        }
                        _ => {
                            enemy.action = ActionKind::Idle;
                            enemy.action_timer = 0.0;
                            enemy.action_duration = 0.0;
                        }
                    }
                }
            }

            if !hero_alive {
                enemy.vel = [0.0, 0.0];
                continue;
            }

            // Pause boss movement during nova telegraph
            if idx == 0 && self.boss_nova_telegraph > 0.0 {
                enemy.vel = [0.0, 0.0];
                continue;
            }

            let dx = hero_pos[0] - enemy.pos[0];
            let dz = hero_pos[1] - enemy.pos[1];
            let dist = dx.hypot(dz);
            let dir_x = if dist > 0.001 { dx / dist } else { 0.0 };
            let dir_z = if dist > 0.001 { dz / dist } else { 1.0 };

            let reach = if idx == 0 { 2.75 } else { 2.25 };
            let speed = if idx == 0 { 3.2 } else { 3.7 };

            if enemy.action == ActionKind::Idle {
                enemy.yaw = dir_x.atan2(dir_z);
                if dist <= reach && enemy.ai_attack_cooldown <= 0.0 {
                    enemy.ai_attack_cooldown = if idx == 0 { 1.65 } else { 1.45 };
                    enemy.vel = [dir_x * 1.4, dir_z * 1.4];
                    enemy.action = ActionKind::AttackWindup;
                    enemy.action_timer = 0.0;
                    enemy.action_duration = if idx == 0 { 0.56 } else { 0.46 };
                    enemy.attack_has_hit = false;
                } else if dist > reach - 0.3 {
                    enemy.vel = [dir_x * speed, dir_z * speed];
                } else {
                    enemy.vel = [-dir_z * enemy.ai_strafe_dir * 1.6, dir_x * enemy.ai_strafe_dir * 1.6];
                }
            } else {
                enemy.vel[0] *= (1.0 - 7.0 * dt).max(0.0);
                enemy.vel[1] *= (1.0 - 7.0 * dt).max(0.0);
            }

            enemy.pos[0] += enemy.vel[0] * dt;
            enemy.pos[1] += enemy.vel[1] * dt;
            clamp_dungeon(&mut enemy.pos);
        }
    }

    fn resolve_melee_hits(&mut self) {
        if self.hero.is_alive()
            && self.hero.action == ActionKind::AttackActive
            && !self.hero.attack_has_hit
        {
            let hpos = self.hero.pos;
            let fwd_x = self.hero.yaw.sin();
            let fwd_z = self.hero.yaw.cos();
            let damage: f32 = 26.0;
            let mut landed = false;

            for (idx, enemy) in self.enemies.iter_mut().enumerate() {
                if !enemy.is_alive() {
                    continue;
                }
                let dx = enemy.pos[0] - hpos[0];
                let dz = enemy.pos[1] - hpos[1];
                let dist = dx.hypot(dz);
                let hit_reach = if idx == 0 { 3.1 } else { 2.6 };
                if dist <= hit_reach {
                    let dot = if dist > 0.001 {
                        (dx / dist) * fwd_x + (dz / dist) * fwd_z
                    } else {
                        1.0
                    };
                    if dot >= 0.22 {
                        landed = true;
                        enemy.hp = (enemy.hp - damage).max(0.0);
                        enemy.hit_flash_timer = 0.16;
                        let nx = if dist > 0.001 { dx / dist } else { fwd_x };
                        let nz = if dist > 0.001 { dz / dist } else { fwd_z };
                        enemy.vel = [nx * 4.5, nz * 4.5];
                        self.events.push(CombatEvent::HeroHitEnemy {
                            damage: damage as i32,
                            from_ability: false,
                        });
                        if enemy.hp <= 0.0 {
                            enemy.action = ActionKind::Dead;
                            self.events
                                .push(CombatEvent::EnemyDefeated { enemy_id: enemy.id });
                        } else if idx != 0 && enemy.action != ActionKind::AttackActive {
                            enemy.action = ActionKind::Staggered;
                            enemy.action_timer = 0.0;
                            enemy.action_duration = 0.24;
                        }
                    }
                }
            }
            if landed {
                self.hero.attack_has_hit = true;
                self.hero.energy = (self.hero.energy + 14.0).min(self.hero.max_energy);
                self.hitstop_timer = 0.04;
            }
        }

        if !self.hero.is_alive() {
            return;
        }

        for (idx, enemy) in self.enemies.iter_mut().enumerate() {
            if !enemy.is_alive()
                || enemy.action != ActionKind::AttackActive
                || enemy.attack_has_hit
            {
                continue;
            }
            let dx = self.hero.pos[0] - enemy.pos[0];
            let dz = self.hero.pos[1] - enemy.pos[1];
            let dist = dx.hypot(dz);
            let reach = if idx == 0 { 3.0 } else { 2.4 };
            if dist > reach {
                continue;
            }
            enemy.attack_has_hit = true;

            if self.hero.is_invulnerable() {
                self.events.push(CombatEvent::HeroDodged);
                continue;
            }

            let raw_damage: f32 = if idx == 0 { 24.0 } else { 14.0 };
            let to_enemy_dot = if dist > 0.001 {
                (-dx / dist) * self.hero.yaw.sin() + (-dz / dist) * self.hero.yaw.cos()
            } else {
                1.0
            };

            if self.hero.blocking && to_enemy_dot >= 0.15 {
                if self.hero.is_parrying() {
                    enemy.action = ActionKind::Staggered;
                    enemy.action_timer = 0.0;
                    enemy.action_duration = 1.15;
                    enemy.hit_flash_timer = 0.24;
                    self.hero.energy = (self.hero.energy + 22.0).min(self.hero.max_energy);
                    self.hitstop_timer = 0.06;
                    self.events
                        .push(CombatEvent::HeroParried { enemy_id: enemy.id });
                } else {
                    let chip: f32 = (raw_damage * 0.20_f32).round();
                    self.hero.hp = (self.hero.hp - chip).max(0.0);
                    self.hero.stamina = (self.hero.stamina - 16.0).max(0.0);
                    self.hero.hit_flash_timer = 0.08;
                    self.events.push(CombatEvent::HeroBlocked {
                        chip_damage: chip as i32,
                    });
                }
            } else {
                self.hero.hp = (self.hero.hp - raw_damage).max(0.0);
                self.hero.hit_flash_timer = 0.18;
                self.hitstop_timer = 0.04;
                self.events.push(CombatEvent::EnemyHitHero {
                    damage: raw_damage as i32,
                });
            }

            if self.hero.hp <= 0.0 {
                self.hero.action = ActionKind::Dead;
                self.events.push(CombatEvent::HeroDefeated);
            }
        }
    }

    fn resolve_separation(&mut self) {
        let min_dist = 1.35;
        if self.hero.is_alive() {
            for e in &mut self.enemies {
                if !e.is_alive() {
                    continue;
                }
                let dx = e.pos[0] - self.hero.pos[0];
                let dz = e.pos[1] - self.hero.pos[1];
                let d = dx.hypot(dz);
                if d < min_dist {
                    let (nx, nz) = if d > 0.001 { (dx / d, dz / d) } else { (1.0, 0.0) };
                    let push = (min_dist - d) * 0.5;
                    self.hero.pos[0] -= nx * push;
                    self.hero.pos[1] -= nz * push;
                    e.pos[0] += nx * push;
                    e.pos[1] += nz * push;
                    clamp_dungeon(&mut self.hero.pos);
                    clamp_dungeon(&mut e.pos);
                }
            }
        }
    }
}

fn clamp_dungeon(pos: &mut [f32; 2]) {
    pos[0] = pos[0].clamp(-DUNGEON_HALF_X, DUNGEON_HALF_X);
    pos[1] = pos[1].clamp(-DUNGEON_HALF_Z, DUNGEON_HALF_Z);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_shard_cannot_be_duplicated_across_applications() {
        let mut shard = DivineShard::storm_shard();
        assert_eq!(shard.location, ShardLocation::SealedInDungeon);
        assert!(!shard.apply(ShardApplication::AbsorbIntoHero));

        assert!(shard.claim_from_dungeon());
        assert!(!shard.claim_from_dungeon()); // cannot claim twice

        assert!(shard.apply(ShardApplication::ForgeIntoWeapon));
        assert_eq!(shard.location, ShardLocation::ForgedIntoWeapon);
        assert_eq!(shard.hero_sword_bonus_damage(), 14.0);
        // Enforced invariant: cannot also bind a second copy to army or city!
        assert!(!shard.apply(ShardApplication::BindToArmy));
        assert!(!shard.apply(ShardApplication::EnshrineInSolhaven));
        assert_eq!(shard.location, ShardLocation::ForgedIntoWeapon);
    }

    #[test]
    fn dungeon_clears_and_claims_shard_when_mini_boss_falls() {
        let mut d = DungeonSim::new(140.0);
        d.hero.pos = [0.0, 4.0];
        d.hero.yaw = 0.0;
        d.enemies[0].pos = [0.0, 5.8];
        d.enemies[0].hp = 20.0;

        for tick in 0..30 {
            d.step(
                1.0 / 60.0,
                FighterInput {
                    attack_pressed: tick == 0,
                    ..Default::default()
                },
            );
        }
        assert!(d.is_boss_defeated());
        assert!(d.shard_claimed);
        assert!(d.is_cleared());
    }
}
