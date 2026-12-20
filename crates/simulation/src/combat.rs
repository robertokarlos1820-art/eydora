//! Headless, deterministic personal combat simulation for EYDORA Prototype B.
//! Zero rendering dependencies; framerate-independent via fixed timestep `dt`.

use eydora_core::EntityId;

pub const ARENA_RADIUS: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Faction {
    Hero,
    Enemy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Idle,
    AttackWindup,
    AttackActive,
    AttackRecovery,
    Dodge,
    AbilityCast,
    Staggered,
    Dead,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct FighterInput {
    /// Desired movement direction in world XZ plane (normalized or zero).
    pub move_x: f32,
    pub move_z: f32,
    /// Optional facing yaw override (e.g. towards locked target or camera look).
    pub desired_yaw: Option<f32>,
    pub attack_pressed: bool,
    pub block_held: bool,
    pub dodge_pressed: bool,
    pub ability_pressed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombatEvent {
    HeroHitEnemy { damage: i32, from_ability: bool },
    EnemyHitHero { damage: i32 },
    HeroBlocked { chip_damage: i32 },
    HeroParried { enemy_id: EntityId },
    HeroDodged,
    ShardPulseCast,
    EnemyDefeated { enemy_id: EntityId },
    HeroDefeated,
}

#[derive(Debug, Clone)]
pub struct Fighter {
    pub id: EntityId,
    pub faction: Faction,
    pub pos: [f32; 2], // XZ plane
    pub vel: [f32; 2],
    pub yaw: f32,

    pub hp: f32,
    pub max_hp: f32,
    pub stamina: f32,
    pub max_stamina: f32,
    pub energy: f32,
    pub max_energy: f32,

    pub action: ActionKind,
    pub action_timer: f32,
    pub action_duration: f32,
    pub attack_has_hit: bool,

    pub blocking: bool,
    pub block_held_time: f32,
    pub hit_flash_timer: f32,
    pub ability_cooldown: f32,
    pub ai_attack_cooldown: f32,
    pub ai_strafe_dir: f32,
}

impl Fighter {
    pub fn new_hero(id: EntityId) -> Self {
        Self {
            id,
            faction: Faction::Hero,
            pos: [0.0, -4.5],
            vel: [0.0, 0.0],
            yaw: 0.0,
            hp: 100.0,
            max_hp: 100.0,
            stamina: 100.0,
            max_stamina: 100.0,
            energy: 100.0,
            max_energy: 100.0,
            action: ActionKind::Idle,
            action_timer: 0.0,
            action_duration: 0.0,
            attack_has_hit: false,
            blocking: false,
            block_held_time: 0.0,
            hit_flash_timer: 0.0,
            ability_cooldown: 0.0,
            ai_attack_cooldown: 0.0,
            ai_strafe_dir: 1.0,
        }
    }

    pub fn new_enemy(id: EntityId, pos: [f32; 2], strafe_dir: f32) -> Self {
        Self {
            id,
            faction: Faction::Enemy,
            pos,
            vel: [0.0, 0.0],
            yaw: std::f32::consts::PI,
            hp: 85.0,
            max_hp: 85.0,
            stamina: 80.0,
            max_stamina: 80.0,
            energy: 0.0,
            max_energy: 0.0,
            action: ActionKind::Idle,
            action_timer: 0.0,
            action_duration: 0.0,
            attack_has_hit: false,
            blocking: false,
            block_held_time: 0.0,
            hit_flash_timer: 0.0,
            ability_cooldown: 0.0,
            ai_attack_cooldown: 0.7,
            ai_strafe_dir: strafe_dir,
        }
    }

    pub fn is_alive(&self) -> bool {
        self.action != ActionKind::Dead && self.hp > 0.0
    }

    /// True during the active invulnerability window of a dodge roll.
    pub fn is_invulnerable(&self) -> bool {
        self.action == ActionKind::Dodge && self.action_timer < 0.28
    }

    /// True if shield was raised within the perfect parry window (0.20s).
    pub fn is_parrying(&self) -> bool {
        self.blocking && self.block_held_time <= 0.20
    }

    /// Normalized progress [0.0, 1.0] of the current action for animation.
    pub fn action_progress(&self) -> f32 {
        if self.action_duration <= 0.0001 {
            0.0
        } else {
            (self.action_timer / self.action_duration).clamp(0.0, 1.0)
        }
    }

    fn set_action(&mut self, action: ActionKind, duration: f32) {
        self.action = action;
        self.action_timer = 0.0;
        self.action_duration = duration;
        self.attack_has_hit = false;
    }
}

#[derive(Debug, Clone)]
pub struct CombatArenaSim {
    pub hero: Fighter,
    pub enemies: Vec<Fighter>,
    pub elapsed_secs: f32,
    pub pulse_vfx_timer: f32,
    pub pulse_origin: [f32; 2],
    pub hitstop_timer: f32,
    pub events: Vec<CombatEvent>,
}

impl CombatArenaSim {
    pub fn new(enemy_count: usize) -> Self {
        let count = enemy_count.clamp(1, 3);
        let mut enemies = Vec::with_capacity(count);
        for i in 0..count {
            let offset_x = (i as f32 - (count as f32 - 1.0) * 0.5) * 3.2;
            let z = 4.5 + (i % 2) as f32 * 1.4;
            let strafe = if i % 2 == 0 { 1.0 } else { -1.0 };
            enemies.push(Fighter::new_enemy(
                EntityId(100 + i as u64),
                [offset_x, z],
                strafe,
            ));
        }

        Self {
            hero: Fighter::new_hero(EntityId(1)),
            enemies,
            elapsed_secs: 0.0,
            pulse_vfx_timer: 0.0,
            pulse_origin: [0.0, 0.0],
            hitstop_timer: 0.0,
            events: Vec::new(),
        }
    }

    pub fn alive_enemy_count(&self) -> usize {
        self.enemies.iter().filter(|e| e.is_alive()).count()
    }

    pub fn is_victory(&self) -> bool {
        self.hero.is_alive() && self.alive_enemy_count() == 0
    }

    pub fn is_defeat(&self) -> bool {
        !self.hero.is_alive()
    }

    /// Advance combat simulation by a fixed timestep `dt` (in seconds).
    pub fn step(&mut self, dt: f32, input: FighterInput) {
        self.events.clear();
        self.elapsed_secs += dt;

        if self.pulse_vfx_timer > 0.0 {
            self.pulse_vfx_timer = (self.pulse_vfx_timer - dt).max(0.0);
        }

        // Brief impact freeze (hitstop) for crisp melee feel
        if self.hitstop_timer > 0.0 {
            self.hitstop_timer = (self.hitstop_timer - dt).max(0.0);
            return;
        }

        self.update_hero(dt, input);
        self.update_enemies(dt);
        self.resolve_melee_hits();
        self.resolve_separation();
    }

    fn update_hero(&mut self, dt: f32, input: FighterInput) {
        let hero = &mut self.hero;
        hero.hit_flash_timer = (hero.hit_flash_timer - dt).max(0.0);
        hero.ability_cooldown = (hero.ability_cooldown - dt).max(0.0);

        if !hero.is_alive() {
            hero.blocking = false;
            return;
        }

        // Advance current action state machine
        if hero.action != ActionKind::Idle {
            hero.action_timer += dt;
            if hero.action_timer >= hero.action_duration {
                match hero.action {
                    ActionKind::AttackWindup => hero.set_action(ActionKind::AttackActive, 0.14),
                    ActionKind::AttackActive => hero.set_action(ActionKind::AttackRecovery, 0.20),
                    ActionKind::AttackRecovery
                    | ActionKind::Dodge
                    | ActionKind::AbilityCast
                    | ActionKind::Staggered => hero.set_action(ActionKind::Idle, 0.0),
                    ActionKind::Idle | ActionKind::Dead => {}
                }
            }
        }

        // Regenerate stamina and energy when not spending them
        let regen_mult = if hero.blocking { 0.35 } else { 1.0 };
        if hero.action == ActionKind::Idle {
            hero.stamina = (hero.stamina + 26.0 * regen_mult * dt).min(hero.max_stamina);
        }
        hero.energy = (hero.energy + 9.0 * dt).min(hero.max_energy);

        // Blocking is available while Idle
        if hero.action == ActionKind::Idle && input.block_held && hero.stamina >= 4.0 {
            hero.blocking = true;
            hero.block_held_time += dt;
        } else {
            hero.blocking = false;
            hero.block_held_time = 0.0;
        }

        // Normalize movement vector
        let mut mx = input.move_x;
        let mut mz = input.move_z;
        let mlen = (mx * mx + mz * mz).sqrt();
        if mlen > 0.001 {
            mx /= mlen;
            mz /= mlen;
        }

        // Trigger actions when Idle
        if hero.action == ActionKind::Idle {
            if input.dodge_pressed && hero.stamina >= 24.0 {
                hero.stamina -= 24.0;
                hero.blocking = false;
                let (dx, dz) = if mlen > 0.001 {
                    (mx, mz)
                } else {
                    (hero.yaw.sin(), hero.yaw.cos())
                };
                hero.yaw = dx.atan2(dz);
                hero.vel = [dx * 11.5, dz * 11.5];
                hero.set_action(ActionKind::Dodge, 0.36);
            } else if input.ability_pressed
                && hero.ability_cooldown <= 0.0
                && hero.energy >= 35.0
            {
                hero.energy -= 35.0;
                hero.ability_cooldown = 4.0;
                hero.blocking = false;
                hero.vel = [0.0, 0.0];
                hero.set_action(ActionKind::AbilityCast, 0.34);
                self.trigger_shard_pulse();
                return;
            } else if input.attack_pressed && hero.stamina >= 15.0 {
                hero.stamina -= 15.0;
                hero.blocking = false;
                if let Some(yaw) = input.desired_yaw {
                    hero.yaw = yaw;
                } else if mlen > 0.001 {
                    hero.yaw = mx.atan2(mz);
                }
                hero.vel = [hero.yaw.sin() * 2.2, hero.yaw.cos() * 2.2];
                hero.set_action(ActionKind::AttackWindup, 0.16);
            } else {
                // Free movement
                let speed = if hero.blocking { 2.8 } else { 5.6 };
                hero.vel = [mx * speed, mz * speed];
                if let Some(yaw) = input.desired_yaw {
                    hero.yaw = yaw;
                } else if mlen > 0.001 {
                    hero.yaw = mx.atan2(mz);
                }
            }
        } else if hero.action == ActionKind::Dodge {
            // Smooth deceleration at end of dodge
            hero.vel[0] *= (1.0 - 2.6 * dt).max(0.0);
            hero.vel[1] *= (1.0 - 2.6 * dt).max(0.0);
        } else {
            // Friction during attacks / stagger
            hero.vel[0] *= (1.0 - 8.0 * dt).max(0.0);
            hero.vel[1] *= (1.0 - 8.0 * dt).max(0.0);
        }

        // Integrate position and clamp to arena
        hero.pos[0] += hero.vel[0] * dt;
        hero.pos[1] += hero.vel[1] * dt;
        clamp_to_arena(&mut hero.pos);
    }

    fn trigger_shard_pulse(&mut self) {
        let origin = self.hero.pos;
        self.pulse_origin = origin;
        self.pulse_vfx_timer = 0.45;
        self.events.push(CombatEvent::ShardPulseCast);

        let pulse_radius = 4.6;
        let pulse_damage = 28.0;
        let mut hit_any = false;

        for enemy in &mut self.enemies {
            if !enemy.is_alive() {
                continue;
            }
            let dx = enemy.pos[0] - origin[0];
            let dz = enemy.pos[1] - origin[1];
            let dist = (dx * dx + dz * dz).sqrt();
            if dist <= pulse_radius {
                hit_any = true;
                enemy.hp = (enemy.hp - pulse_damage).max(0.0);
                enemy.hit_flash_timer = 0.20;
                let nx = if dist > 0.001 { dx / dist } else { 0.0 };
                let nz = if dist > 0.001 { dz / dist } else { 1.0 };
                enemy.vel = [nx * 9.5, nz * 9.5];

                self.events.push(CombatEvent::HeroHitEnemy {
                    damage: pulse_damage as i32,
                    from_ability: true,
                });

                if enemy.hp <= 0.0 {
                    enemy.set_action(ActionKind::Dead, 0.0);
                    self.events
                        .push(CombatEvent::EnemyDefeated { enemy_id: enemy.id });
                } else {
                    enemy.set_action(ActionKind::Staggered, 0.75);
                }
            }
        }

        if hit_any {
            self.hitstop_timer = 0.05;
        }
    }

    fn update_enemies(&mut self, dt: f32) {
        let hero_pos = self.hero.pos;
        let hero_alive = self.hero.is_alive();

        for enemy in &mut self.enemies {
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
                            enemy.set_action(ActionKind::AttackActive, 0.16)
                        }
                        ActionKind::AttackActive => {
                            enemy.set_action(ActionKind::AttackRecovery, 0.42)
                        }
                        ActionKind::AttackRecovery | ActionKind::Staggered => {
                            enemy.set_action(ActionKind::Idle, 0.0)
                        }
                        _ => {}
                    }
                }
            }

            if !hero_alive {
                enemy.vel = [0.0, 0.0];
                continue;
            }

            let dx = hero_pos[0] - enemy.pos[0];
            let dz = hero_pos[1] - enemy.pos[1];
            let dist = (dx * dx + dz * dz).sqrt();
            let dir_x = if dist > 0.001 { dx / dist } else { 0.0 };
            let dir_z = if dist > 0.001 { dz / dist } else { 1.0 };

            if enemy.action == ActionKind::Idle {
                enemy.yaw = dir_x.atan2(dir_z);

                if dist <= 2.35 && enemy.ai_attack_cooldown <= 0.0 {
                    // Readable telegraph windup (0.48s) so player can block, parry, or dodge!
                    enemy.ai_attack_cooldown = 1.45;
                    enemy.vel = [dir_x * 1.4, dir_z * 1.4];
                    enemy.set_action(ActionKind::AttackWindup, 0.48);
                } else if dist > 2.1 {
                    let speed = 3.5;
                    enemy.vel = [dir_x * speed, dir_z * speed];
                } else {
                    // Circle-strafe while waiting for attack cooldown
                    let strafe_x = -dir_z * enemy.ai_strafe_dir * 1.8;
                    let strafe_z = dir_x * enemy.ai_strafe_dir * 1.8;
                    enemy.vel = [strafe_x, strafe_z];
                }
            } else {
                enemy.vel[0] *= (1.0 - 7.0 * dt).max(0.0);
                enemy.vel[1] *= (1.0 - 7.0 * dt).max(0.0);
            }

            enemy.pos[0] += enemy.vel[0] * dt;
            enemy.pos[1] += enemy.vel[1] * dt;
            clamp_to_arena(&mut enemy.pos);
        }
    }

    fn resolve_melee_hits(&mut self) {
        // 1. Hero sword hit against enemies
        if self.hero.is_alive()
            && self.hero.action == ActionKind::AttackActive
            && !self.hero.attack_has_hit
        {
            let hero_pos = self.hero.pos;
            let fwd_x = self.hero.yaw.sin();
            let fwd_z = self.hero.yaw.cos();
            let reach = 2.65;
            let damage = 22.0;
            let mut landed = false;

            for enemy in &mut self.enemies {
                if !enemy.is_alive() {
                    continue;
                }
                let dx = enemy.pos[0] - hero_pos[0];
                let dz = enemy.pos[1] - hero_pos[1];
                let dist = (dx * dx + dz * dz).sqrt();
                if dist <= reach {
                    let dot = if dist > 0.001 {
                        (dx / dist) * fwd_x + (dz / dist) * fwd_z
                    } else {
                        1.0
                    };
                    if dot >= 0.25 {
                        landed = true;
                        enemy.hp = (enemy.hp - damage).max(0.0);
                        enemy.hit_flash_timer = 0.16;
                        let nx = if dist > 0.001 { dx / dist } else { fwd_x };
                        let nz = if dist > 0.001 { dz / dist } else { fwd_z };
                        enemy.vel = [nx * 5.0, nz * 5.0];

                        self.events.push(CombatEvent::HeroHitEnemy {
                            damage: damage as i32,
                            from_ability: false,
                        });

                        if enemy.hp <= 0.0 {
                            enemy.set_action(ActionKind::Dead, 0.0);
                            self.events
                                .push(CombatEvent::EnemyDefeated { enemy_id: enemy.id });
                        } else if enemy.action != ActionKind::AttackActive {
                            enemy.set_action(ActionKind::Staggered, 0.24);
                        }
                    }
                }
            }

            if landed {
                self.hero.attack_has_hit = true;
                self.hero.energy = (self.hero.energy + 12.0).min(self.hero.max_energy);
                self.hitstop_timer = 0.04;
            }
        }

        // 2. Enemy melee hits against hero
        if !self.hero.is_alive() {
            return;
        }

        for enemy in &mut self.enemies {
            if !enemy.is_alive()
                || enemy.action != ActionKind::AttackActive
                || enemy.attack_has_hit
            {
                continue;
            }

            let dx = self.hero.pos[0] - enemy.pos[0];
            let dz = self.hero.pos[1] - enemy.pos[1];
            let dist = (dx * dx + dz * dz).sqrt();
            if dist > 2.55 {
                continue;
            }

            let fwd_x = enemy.yaw.sin();
            let fwd_z = enemy.yaw.cos();
            let dot = if dist > 0.001 {
                (dx / dist) * fwd_x + (dz / dist) * fwd_z
            } else {
                1.0
            };
            if dot < 0.30 {
                continue;
            }

            enemy.attack_has_hit = true;

            // Check dodge invulnerability
            if self.hero.is_invulnerable() {
                self.events.push(CombatEvent::HeroDodged);
                continue;
            }

            // Check shield block / perfect parry (hero must face roughly toward attacker)
            let hero_fwd_x = self.hero.yaw.sin();
            let hero_fwd_z = self.hero.yaw.cos();
            let to_enemy_dot = if dist > 0.001 {
                (-dx / dist) * hero_fwd_x + (-dz / dist) * hero_fwd_z
            } else {
                1.0
            };

            let raw_damage: f32 = 18.0;
            if self.hero.blocking && to_enemy_dot >= 0.15 {
                if self.hero.is_parrying() {
                    // Perfect parry: zero damage, stagger enemy, refund energy!
                    enemy.set_action(ActionKind::Staggered, 1.10);
                    enemy.hit_flash_timer = 0.22;
                    self.hero.energy = (self.hero.energy + 20.0).min(self.hero.max_energy);
                    self.hitstop_timer = 0.06;
                    self.events
                        .push(CombatEvent::HeroParried { enemy_id: enemy.id });
                } else {
                    // Normal block: 80% damage reduction, stamina drain
                    let chip: f32 = (raw_damage * 0.20_f32).round();
                    self.hero.hp = (self.hero.hp - chip).max(0.0);
                    self.hero.stamina = (self.hero.stamina - 18.0).max(0.0);
                    self.hero.hit_flash_timer = 0.08;
                    self.events.push(CombatEvent::HeroBlocked {
                        chip_damage: chip as i32,
                    });
                    if self.hero.hp <= 0.0 {
                        self.hero.set_action(ActionKind::Dead, 0.0);
                        self.events.push(CombatEvent::HeroDefeated);
                    }
                }
            } else {
                // Full unblocked hit
                self.hero.hp = (self.hero.hp - raw_damage).max(0.0);
                self.hero.hit_flash_timer = 0.18;
                let nx = if dist > 0.001 { dx / dist } else { 0.0 };
                let nz = if dist > 0.001 { dz / dist } else { -1.0 };
                self.hero.vel = [nx * 5.5, nz * 5.5];
                self.hitstop_timer = 0.04;
                self.events.push(CombatEvent::EnemyHitHero {
                    damage: raw_damage as i32,
                });

                if self.hero.hp <= 0.0 {
                    self.hero.set_action(ActionKind::Dead, 0.0);
                    self.events.push(CombatEvent::HeroDefeated);
                } else {
                    self.hero.set_action(ActionKind::Staggered, 0.22);
                }
            }
        }
    }

    fn resolve_separation(&mut self) {
        let min_dist = 1.15;
        // Separate hero from alive enemies
        if self.hero.is_alive() {
            for enemy in &mut self.enemies {
                if !enemy.is_alive() {
                    continue;
                }
                separate_pair(&mut self.hero.pos, &mut enemy.pos, min_dist);
            }
        }
        // Separate alive enemies from each other
        let n = self.enemies.len();
        for i in 0..n {
            for j in (i + 1)..n {
                if self.enemies[i].is_alive() && self.enemies[j].is_alive() {
                    let (left, right) = self.enemies.split_at_mut(j);
                    separate_pair(&mut left[i].pos, &mut right[0].pos, min_dist);
                }
            }
        }
    }
}

fn separate_pair(a: &mut [f32; 2], b: &mut [f32; 2], min_dist: f32) {
    let dx = b[0] - a[0];
    let dz = b[1] - a[1];
    let dist = (dx * dx + dz * dz).sqrt();
    if dist < min_dist {
        let (nx, nz) = if dist > 0.0001 {
            (dx / dist, dz / dist)
        } else {
            (1.0, 0.0)
        };
        let push = (min_dist - dist) * 0.5;
        a[0] -= nx * push;
        a[1] -= nz * push;
        b[0] += nx * push;
        b[1] += nz * push;
        clamp_to_arena(a);
        clamp_to_arena(b);
    }
}

fn clamp_to_arena(pos: &mut [f32; 2]) {
    let r = (pos[0] * pos[0] + pos[1] * pos[1]).sqrt();
    if r > ARENA_RADIUS {
        let scale = ARENA_RADIUS / r;
        pos[0] *= scale;
        pos[1] *= scale;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hero_attack_damages_and_defeats_enemy() {
        let mut sim = CombatArenaSim::new(1);
        sim.hero.pos = [0.0, 0.0];
        sim.hero.yaw = 0.0; // facing +Z
        sim.enemies[0].pos = [0.0, 1.8];
        sim.enemies[0].hp = 20.0;

        let mut defeated = false;
        for tick in 0..30 {
            let input = FighterInput {
                attack_pressed: tick == 0,
                ..Default::default()
            };
            sim.step(1.0 / 60.0, input);
            if sim
                .events
                .iter()
                .any(|e| matches!(e, CombatEvent::EnemyDefeated { .. }))
            {
                defeated = true;
            }
        }
        assert!(defeated);
        assert!(sim.is_victory());
    }

    #[test]
    fn hero_perfect_parry_blocks_damage_and_staggers_enemy() {
        let mut sim = CombatArenaSim::new(1);
        sim.hero.pos = [0.0, 0.0];
        sim.hero.yaw = 0.0;
        sim.enemies[0].pos = [0.0, 1.8];
        sim.enemies[0].yaw = std::f32::consts::PI;
        sim.enemies[0].set_action(ActionKind::AttackActive, 0.16);

        let input = FighterInput {
            block_held: true,
            ..Default::default()
        };
        sim.step(1.0 / 60.0, input);

        assert_eq!(sim.hero.hp, sim.hero.max_hp);
        assert_eq!(sim.enemies[0].action, ActionKind::Staggered);
        assert!(sim
            .events
            .iter()
            .any(|e| matches!(e, CombatEvent::HeroParried { .. })));
    }

    #[test]
    fn hero_dodge_grants_invulnerability() {
        let mut sim = CombatArenaSim::new(1);
        sim.hero.pos = [0.0, 0.0];
        sim.enemies[0].pos = [0.0, 1.8];
        sim.enemies[0].yaw = std::f32::consts::PI;

        // Start dodge on tick 0
        sim.step(
            1.0 / 60.0,
            FighterInput {
                dodge_pressed: true,
                move_x: 1.0,
                ..Default::default()
            },
        );
        // Trigger enemy active strike while hero is mid-dodge
        sim.enemies[0].set_action(ActionKind::AttackActive, 0.16);
        sim.step(1.0 / 60.0, FighterInput::default());

        assert_eq!(sim.hero.hp, sim.hero.max_hp);
    }

    #[test]
    fn shard_pulse_ability_hits_and_sets_cooldown() {
        let mut sim = CombatArenaSim::new(2);
        sim.hero.pos = [0.0, 0.0];
        sim.enemies[0].pos = [2.0, 0.0];
        sim.enemies[1].pos = [-2.0, 0.0];

        sim.step(
            1.0 / 60.0,
            FighterInput {
                ability_pressed: true,
                ..Default::default()
            },
        );

        assert!(sim.hero.ability_cooldown > 3.5);
        assert!(sim.enemies[0].hp < sim.enemies[0].max_hp);
        assert!(sim.enemies[1].hp < sim.enemies[1].max_hp);
        assert_eq!(sim.enemies[0].action, ActionKind::Staggered);
    }
}
