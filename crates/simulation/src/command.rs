//! Headless, deterministic squad command + personal combat simulation for EYDORA Prototype C.
//! Combines hero melee combat with two allied squads, orders, formations, and morale.
//! Zero rendering dependencies; framerate-independent via fixed timestep `dt`.

use eydora_core::EntityId;

use crate::{
    character::HeroCharacter,
    combat::{ActionKind, Fighter, FighterInput},
    shard::DivineShard,
};

pub const FIELD_HALF_SIZE: f32 = 28.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SquadSelection {
    Squad1,
    Squad2,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SquadOrder {
    HoldPosition,
    FollowHero,
    Charge,
}

impl SquadOrder {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::HoldPosition => "HOLD",
            Self::FollowHero => "FOLLOW",
            Self::Charge => "CHARGE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formation {
    Line,
    ShieldWall,
    Wedge,
}

impl Formation {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Line => "LINE",
            Self::ShieldWall => "SHIELD WALL",
            Self::Wedge => "WEDGE",
        }
    }

    pub const fn incoming_damage_mult(self) -> f32 {
        match self {
            Self::Line => 1.0,
            Self::ShieldWall => 0.65,
            Self::Wedge => 1.05,
        }
    }

    pub const fn outgoing_damage_mult(self) -> f32 {
        match self {
            Self::Line => 1.0,
            Self::ShieldWall => 0.90,
            Self::Wedge => 1.25,
        }
    }

    pub const fn move_speed_mult(self) -> f32 {
        match self {
            Self::Line => 1.0,
            Self::ShieldWall => 0.72,
            Self::Wedge => 1.12,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitSide {
    Ally,
    Enemy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SquadRole {
    Vanguard,
    Skirmisher,
}

#[derive(Debug, Clone)]
pub struct Squad {
    pub id: usize,
    pub name: &'static str,
    pub side: UnitSide,
    pub role: SquadRole,
    pub order: SquadOrder,
    pub formation: Formation,
    pub anchor: [f32; 2],
    pub facing_yaw: f32,
    pub morale: f32,
    pub routing: bool,
}

impl Squad {
    pub fn new(
        id: usize,
        name: &'static str,
        side: UnitSide,
        role: SquadRole,
        anchor: [f32; 2],
        facing_yaw: f32,
    ) -> Self {
        Self {
            id,
            name,
            side,
            role,
            order: if side == UnitSide::Ally {
                SquadOrder::HoldPosition
            } else {
                SquadOrder::Charge
            },
            formation: if role == SquadRole::Vanguard {
                Formation::ShieldWall
            } else {
                Formation::Line
            },
            anchor,
            facing_yaw,
            morale: 100.0,
            routing: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SquadUnit {
    pub id: EntityId,
    pub squad_id: usize,
    pub slot_index: usize,
    pub side: UnitSide,
    pub role: SquadRole,
    pub pos: [f32; 2],
    pub vel: [f32; 2],
    pub yaw: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub base_damage: f32,
    pub base_speed: f32,
    pub attack_cooldown: f32,
    pub attack_anim_timer: f32,
    pub hit_flash_timer: f32,
    pub alive: bool,
}

impl SquadUnit {
    fn new(
        id: EntityId,
        squad_id: usize,
        slot_index: usize,
        side: UnitSide,
        role: SquadRole,
        pos: [f32; 2],
        yaw: f32,
    ) -> Self {
        let (max_hp, base_damage, base_speed) = match role {
            SquadRole::Vanguard => (80.0, 11.0, 3.6),
            SquadRole::Skirmisher => (60.0, 14.0, 4.4),
        };
        Self {
            id,
            squad_id,
            slot_index,
            side,
            role,
            pos,
            vel: [0.0, 0.0],
            yaw,
            hp: max_hp,
            max_hp,
            base_damage,
            base_speed,
            attack_cooldown: 0.4 + (slot_index as f32) * 0.07,
            attack_anim_timer: 0.0,
            hit_flash_timer: 0.0,
            alive: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandEvent {
    HeroHitUnit { damage: i32 },
    HeroParried,
    HeroBlocked { chip: i32 },
    HeroDodged,
    ShardPulseCast,
    SquadRouting { squad_id: usize, side: UnitSide },
    SquadRallied { squad_id: usize, side: UnitSide },
    Victory,
    Defeat,
}

#[derive(Debug, Clone)]
pub struct CommandBattleSim {
    pub hero: Fighter,
    pub squads: Vec<Squad>,
    pub units: Vec<SquadUnit>,
    pub elapsed_secs: f32,
    pub pulse_vfx_timer: f32,
    pub pulse_origin: [f32; 2],
    pub hero_sword_bonus: f32,
    pub hero_pulse_bonus: f32,
    pub hero_pulse_radius: f32,
    pub hero_pulse_cd: f32,
    pub ally_dmg_mult: f32,
    pub ally_spd_mult: f32,
    pub battle_over: bool,
    pub victory: bool,
    pub events: Vec<CommandEvent>,
}

impl CommandBattleSim {
    pub fn new() -> Self {
        Self::new_custom(140.0, 8, 8, 8, 8)
    }

    pub fn new_custom(
        hero_hp: f32,
        ally_vanguard: usize,
        ally_skirmishers: usize,
        enemy_vanguard: usize,
        enemy_skirmishers: usize,
    ) -> Self {
        let mut hero = Fighter::new_hero(EntityId(1));
        hero.pos = [0.0, -10.5];
        hero.yaw = 0.0;
        hero.max_hp = 140.0;
        hero.hp = hero_hp.clamp(20.0, hero.max_hp);

        let squads = vec![
            // Allied Squad 0 (key 1)
            Squad::new(
                0,
                "Vanguard",
                UnitSide::Ally,
                SquadRole::Vanguard,
                [-4.5, -8.0],
                0.0,
            ),
            // Allied Squad 1 (key 2)
            Squad::new(
                1,
                "Skirmishers",
                UnitSide::Ally,
                SquadRole::Skirmisher,
                [4.5, -8.0],
                0.0,
            ),
            // Enemy Squad 2
            Squad::new(
                2,
                "Iron Guard",
                UnitSide::Enemy,
                SquadRole::Vanguard,
                [-4.5, 11.0],
                std::f32::consts::PI,
            ),
            // Enemy Squad 3
            Squad::new(
                3,
                "Raiders",
                UnitSide::Enemy,
                SquadRole::Skirmisher,
                [4.5, 11.0],
                std::f32::consts::PI,
            ),
        ];

        let counts = [
            ally_vanguard.min(12),
            ally_skirmishers.min(12),
            enemy_vanguard.min(12),
            enemy_skirmishers.min(12),
        ];

        let mut units = Vec::with_capacity(counts.iter().sum());
        let mut next_id = 100u64;
        for (sq_idx, sq) in squads.iter().enumerate() {
            let count = counts[sq_idx];
            for slot in 0..count {
                let pos = formation_slot_world(sq.anchor, sq.facing_yaw, sq.formation, slot, count.max(1));
                units.push(SquadUnit::new(
                    EntityId(next_id),
                    sq.id,
                    slot,
                    sq.side,
                    sq.role,
                    pos,
                    sq.facing_yaw,
                ));
                next_id += 1;
            }
        }

        Self {
            hero,
            squads,
            units,
            elapsed_secs: 0.0,
            pulse_vfx_timer: 0.0,
            pulse_origin: [0.0, 0.0],
            hero_sword_bonus: 0.0,
            hero_pulse_bonus: 0.0,
            hero_pulse_radius: 5.0,
            hero_pulse_cd: 4.0,
            ally_dmg_mult: 1.0,
            ally_spd_mult: 1.0,
            battle_over: false,
            victory: false,
            events: Vec::new(),
        }
    }

    pub fn with_shard(mut self, shard: &DivineShard) -> Self {
        self.hero_sword_bonus += shard.hero_sword_bonus_damage();
        self.hero_pulse_bonus += shard.hero_pulse_bonus_damage();
        self.hero_pulse_radius = shard.hero_pulse_radius();
        self.hero_pulse_cd = self.hero_pulse_cd.min(shard.hero_pulse_cooldown());
        self.ally_dmg_mult *= shard.ally_army_damage_mult();
        self.ally_spd_mult *= shard.ally_army_speed_mult();
        self
    }

    pub fn with_character(mut self, ch: &HeroCharacter) -> Self {
        self.hero.max_hp = ch.total_max_hp();
        self.hero.hp = self.hero.hp.clamp(20.0, self.hero.max_hp);
        self.hero_sword_bonus += ch.total_sword_damage_bonus();
        self.hero_pulse_bonus += ch.total_pulse_damage_bonus();
        self.hero_pulse_cd = (self.hero_pulse_cd - ch.total_pulse_cooldown_reduction()).max(1.4);
        self.ally_dmg_mult *= ch.army_damage_mult();
        self.ally_spd_mult *= ch.army_speed_mult();
        self
    }

    pub fn issue_order(&mut self, selection: SquadSelection, order: SquadOrder) {
        let hero_pos = self.hero.pos;
        let hero_yaw = self.hero.yaw;
        for sq in &mut self.squads {
            if sq.side != UnitSide::Ally {
                continue;
            }
            if matches_selection(sq.id, selection) {
                sq.order = order;
                if order == SquadOrder::HoldPosition {
                    let offset_x = match (selection, sq.id) {
                        (SquadSelection::All, 0) => -3.5,
                        (SquadSelection::All, 1) => 3.5,
                        _ => 0.0,
                    };
                    let right_x = -hero_yaw.cos();
                    let right_z = hero_yaw.sin();
                    sq.anchor = [
                        hero_pos[0] + right_x * offset_x,
                        hero_pos[1] + right_z * offset_x,
                    ];
                    clamp_to_field(&mut sq.anchor);
                    sq.facing_yaw = hero_yaw;
                }
            }
        }
    }

    pub fn issue_formation(&mut self, selection: SquadSelection, formation: Formation) {
        for sq in &mut self.squads {
            if sq.side != UnitSide::Ally {
                continue;
            }
            if matches_selection(sq.id, selection) {
                sq.formation = formation;
            }
        }
    }

    pub fn alive_in_squad(&self, squad_id: usize) -> usize {
        self.units
            .iter()
            .filter(|u| u.alive && u.squad_id == squad_id)
            .count()
    }

    pub fn alive_on_side(&self, side: UnitSide) -> usize {
        self.units
            .iter()
            .filter(|u| u.alive && u.side == side)
            .count()
    }

    pub fn step(&mut self, dt: f32, hero_input: FighterInput) {
        self.events.clear();
        self.elapsed_secs += dt;

        if self.pulse_vfx_timer > 0.0 {
            self.pulse_vfx_timer = (self.pulse_vfx_timer - dt).max(0.0);
        }

        self.update_hero(dt, hero_input);
        self.update_squad_anchors(dt);
        self.update_units(dt);
        self.resolve_hero_melee();
        self.resolve_unit_separation();
        self.update_morale_and_victory(dt);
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
        let mlen = (mx * mx + mz * mz).sqrt();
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
                hero.ability_cooldown = self.hero_pulse_cd;
                hero.blocking = false;
                hero.vel = [0.0, 0.0];
                hero.action = ActionKind::AbilityCast;
                hero.action_timer = 0.0;
                hero.action_duration = 0.30;
                self.trigger_shard_pulse();
                return;
            } else if input.attack_pressed && hero.stamina >= 14.0 {
                hero.stamina -= 14.0;
                hero.blocking = false;
                if let Some(yaw) = input.desired_yaw {
                    hero.yaw = yaw;
                } else if mlen > 0.001 {
                    hero.yaw = mx.atan2(mz);
                }
                hero.vel = [hero.yaw.sin() * 2.0, hero.yaw.cos() * 2.0];
                hero.action = ActionKind::AttackWindup;
                hero.action_timer = 0.0;
                hero.action_duration = 0.14;
                hero.attack_has_hit = false;
            } else {
                let speed = if hero.blocking { 3.0 } else { 6.0 };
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
        clamp_to_field(&mut hero.pos);
    }

    fn trigger_shard_pulse(&mut self) {
        let origin = self.hero.pos;
        self.pulse_origin = origin;
        self.pulse_vfx_timer = 0.45;
        self.events.push(CommandEvent::ShardPulseCast);

        let pulse_radius = self.hero_pulse_radius;
        let pulse_damage: f32 = 34.0 + self.hero_pulse_bonus;
        let mut casualties_by_squad = [0usize; 4];

        for unit in &mut self.units {
            if !unit.alive || unit.side != UnitSide::Enemy {
                continue;
            }
            let dx = unit.pos[0] - origin[0];
            let dz = unit.pos[1] - origin[1];
            let dist = (dx * dx + dz * dz).sqrt();
            if dist <= pulse_radius {
                unit.hp = (unit.hp - pulse_damage).max(0.0);
                unit.hit_flash_timer = 0.22;
                let nx = if dist > 0.001 { dx / dist } else { 0.0 };
                let nz = if dist > 0.001 { dz / dist } else { 1.0 };
                unit.vel = [nx * 10.0, nz * 10.0];
                if unit.hp <= 0.0 {
                    unit.alive = false;
                    casualties_by_squad[unit.squad_id] += 1;
                }
            }
        }

        for (sq_id, lost) in casualties_by_squad.iter().enumerate() {
            if *lost > 0 {
                self.apply_casualty_morale(sq_id, *lost);
            }
        }
    }

    fn update_squad_anchors(&mut self, _dt: f32) {
        let hero_pos = self.hero.pos;
        let hero_yaw = self.hero.yaw;
        let fwd_x = hero_yaw.sin();
        let fwd_z = hero_yaw.cos();
        let right_x = -fwd_z;
        let right_z = fwd_x;

        for sq in &mut self.squads {
            if sq.side == UnitSide::Ally && sq.order == SquadOrder::FollowHero {
                let side_offset = if sq.id == 0 { -3.5 } else { 3.5 };
                let back_offset = -3.2;
                sq.anchor = [
                    hero_pos[0] + right_x * side_offset + fwd_x * back_offset,
                    hero_pos[1] + right_z * side_offset + fwd_z * back_offset,
                ];
                clamp_to_field(&mut sq.anchor);
                sq.facing_yaw = hero_yaw;
            }
        }
    }

    fn update_units(&mut self, dt: f32) {
        let snapshot: Vec<(EntityId, UnitSide, [f32; 2], bool, usize)> = self
            .units
            .iter()
            .map(|u| (u.id, u.side, u.pos, u.alive, u.squad_id))
            .collect();
        let hero_pos = self.hero.pos;
        let hero_alive = self.hero.is_alive();
        let squads_snap = self.squads.clone();

        // Collect melee hits to apply after movement
        let mut unit_damage: Vec<(usize, f32)> = Vec::new();
        let mut hero_hits: Vec<(f32, [f32; 2])> = Vec::new();

        for i in 0..self.units.len() {
            let unit = &mut self.units[i];
            unit.hit_flash_timer = (unit.hit_flash_timer - dt).max(0.0);
            unit.attack_cooldown = (unit.attack_cooldown - dt).max(0.0);
            unit.attack_anim_timer = (unit.attack_anim_timer - dt).max(0.0);

            if !unit.alive {
                continue;
            }

            let sq = &squads_snap[unit.squad_id];

            // If squad is routing, flee toward own map edge!
            if sq.routing {
                let flee_z = if unit.side == UnitSide::Ally {
                    -FIELD_HALF_SIZE
                } else {
                    FIELD_HALF_SIZE
                };
                let dx = 0.0;
                let dz = flee_z - unit.pos[1];
                let dir_z = if dz >= 0.0 { 1.0 } else { -1.0 };
                let speed = unit.base_speed * 1.2;
                unit.vel = [dx, dir_z * speed];
                unit.yaw = 0.0_f32.atan2(dir_z);
                unit.pos[0] += unit.vel[0] * dt;
                unit.pos[1] += unit.vel[1] * dt;
                clamp_to_field(&mut unit.pos);
                continue;
            }

            // Find nearest living opposing unit (or hero if enemy)
            let mut nearest_target: Option<(usize, [f32; 2], f32)> = None;
            for (j, &(_, other_side, other_pos, other_alive, other_sq)) in
                snapshot.iter().enumerate()
            {
                if !other_alive || other_side == unit.side || squads_snap[other_sq].routing {
                    continue;
                }
                let dx = other_pos[0] - unit.pos[0];
                let dz = other_pos[1] - unit.pos[1];
                let d2 = dx * dx + dz * dz;
                if nearest_target.map_or(true, |(_, _, best)| d2 < best) {
                    nearest_target = Some((j, other_pos, d2));
                }
            }

            // Check distance to hero for enemy units
            let mut target_is_hero = false;
            if unit.side == UnitSide::Enemy && hero_alive {
                let dx = hero_pos[0] - unit.pos[0];
                let dz = hero_pos[1] - unit.pos[1];
                let d2 = dx * dx + dz * dz;
                if nearest_target.map_or(true, |(_, _, best)| d2 < best) {
                    nearest_target = Some((usize::MAX, hero_pos, d2));
                    target_is_hero = true;
                }
            }

            let slot_pos = formation_slot_world(
                sq.anchor,
                sq.facing_yaw,
                sq.formation,
                unit.slot_index,
                8,
            );

            let engage_radius_sq = match sq.order {
                SquadOrder::Charge => f32::MAX,
                SquadOrder::HoldPosition => 4.2 * 4.2,
                SquadOrder::FollowHero => 4.8 * 4.8,
            };

            let side_speed_mult = if unit.side == UnitSide::Ally {
                self.ally_spd_mult
            } else {
                1.0
            };
            let move_speed = unit.base_speed * sq.formation.move_speed_mult() * side_speed_mult;

            if let Some((target_idx, tpos, d2)) = nearest_target {
                let dist = d2.sqrt();
                if dist <= 1.85 {
                    // Melee attack!
                    let dx = tpos[0] - unit.pos[0];
                    let dz = tpos[1] - unit.pos[1];
                    unit.yaw = dx.atan2(dz);
                    unit.vel[0] *= (1.0 - 8.0 * dt).max(0.0);
                    unit.vel[1] *= (1.0 - 8.0 * dt).max(0.0);

                    if unit.attack_cooldown <= 0.0 {
                        unit.attack_cooldown = 1.15;
                        unit.attack_anim_timer = 0.28;
                        let side_dmg_mult = if unit.side == UnitSide::Ally {
                            self.ally_dmg_mult
                        } else {
                            1.0
                        };
                        let dmg = unit.base_damage * sq.formation.outgoing_damage_mult() * side_dmg_mult;
                        if target_is_hero {
                            hero_hits.push((dmg, unit.pos));
                        } else {
                            unit_damage.push((target_idx, dmg));
                        }
                    }
                } else if d2 <= engage_radius_sq {
                    // Advance toward enemy target
                    let dx = tpos[0] - unit.pos[0];
                    let dz = tpos[1] - unit.pos[1];
                    unit.yaw = dx.atan2(dz);
                    unit.vel = [(dx / dist) * move_speed, (dz / dist) * move_speed];
                } else {
                    move_toward_slot(unit, slot_pos, sq.facing_yaw, move_speed, dt);
                }
            } else {
                move_toward_slot(unit, slot_pos, sq.facing_yaw, move_speed, dt);
            }

            unit.pos[0] += unit.vel[0] * dt;
            unit.pos[1] += unit.vel[1] * dt;
            clamp_to_field(&mut unit.pos);
        }

        // Apply unit-vs-unit damage (respecting defender formation!)
        let mut casualties = [0usize; 4];
        for (target_idx, raw_dmg) in unit_damage {
            let defender = &mut self.units[target_idx];
            if !defender.alive {
                continue;
            }
            let def_mult = self.squads[defender.squad_id]
                .formation
                .incoming_damage_mult();
            let final_dmg = raw_dmg * def_mult;
            defender.hp = (defender.hp - final_dmg).max(0.0);
            defender.hit_flash_timer = 0.14;
            if defender.hp <= 0.0 {
                defender.alive = false;
                casualties[defender.squad_id] += 1;
            }
        }
        for (sq_id, lost) in casualties.iter().enumerate() {
            if *lost > 0 {
                self.apply_casualty_morale(sq_id, *lost);
            }
        }

        // Apply enemy-vs-hero hits (with dodge, block, parry!)
        if self.hero.is_alive() {
            for (raw_dmg, attacker_pos) in hero_hits {
                if !self.hero.is_alive() {
                    break;
                }
                if self.hero.is_invulnerable() {
                    self.events.push(CommandEvent::HeroDodged);
                    continue;
                }
                let dx = attacker_pos[0] - self.hero.pos[0];
                let dz = attacker_pos[1] - self.hero.pos[1];
                let dist = (dx * dx + dz * dz).sqrt().max(0.001);
                let dot = (dx / dist) * self.hero.yaw.sin() + (dz / dist) * self.hero.yaw.cos();

                if self.hero.blocking && dot >= 0.1 {
                    if self.hero.is_parrying() {
                        self.hero.energy = (self.hero.energy + 18.0).min(self.hero.max_energy);
                        self.events.push(CommandEvent::HeroParried);
                    } else {
                        let chip: f32 = (raw_dmg * 0.25_f32).round();
                        self.hero.hp = (self.hero.hp - chip).max(0.0);
                        self.hero.stamina = (self.hero.stamina - 12.0).max(0.0);
                        self.hero.hit_flash_timer = 0.08;
                        self.events.push(CommandEvent::HeroBlocked { chip: chip as i32 });
                    }
                } else {
                    self.hero.hp = (self.hero.hp - raw_dmg).max(0.0);
                    self.hero.hit_flash_timer = 0.16;
                }

                if self.hero.hp <= 0.0 {
                    self.hero.action = ActionKind::Dead;
                }
            }
        }
    }

    fn resolve_hero_melee(&mut self) {
        if !self.hero.is_alive()
            || self.hero.action != ActionKind::AttackActive
            || self.hero.attack_has_hit
        {
            return;
        }

        let hpos = self.hero.pos;
        let fwd_x = self.hero.yaw.sin();
        let fwd_z = self.hero.yaw.cos();
        let reach = 2.75;
        let damage: f32 = 28.0 + self.hero_sword_bonus;
        let mut hit_any = false;
        let mut casualties = [0usize; 4];

        for unit in &mut self.units {
            if !unit.alive || unit.side != UnitSide::Enemy {
                continue;
            }
            let dx = unit.pos[0] - hpos[0];
            let dz = unit.pos[1] - hpos[1];
            let dist = (dx * dx + dz * dz).sqrt();
            if dist <= reach {
                let dot = if dist > 0.001 {
                    (dx / dist) * fwd_x + (dz / dist) * fwd_z
                } else {
                    1.0
                };
                if dot >= 0.20 {
                    hit_any = true;
                    unit.hp = (unit.hp - damage).max(0.0);
                    unit.hit_flash_timer = 0.18;
                    let nx = if dist > 0.001 { dx / dist } else { fwd_x };
                    let nz = if dist > 0.001 { dz / dist } else { fwd_z };
                    unit.vel = [nx * 5.5, nz * 5.5];
                    self.events.push(CommandEvent::HeroHitUnit {
                        damage: damage as i32,
                    });
                    if unit.hp <= 0.0 {
                        unit.alive = false;
                        casualties[unit.squad_id] += 1;
                    }
                }
            }
        }

        if hit_any {
            self.hero.attack_has_hit = true;
            self.hero.energy = (self.hero.energy + 14.0).min(self.hero.max_energy);
            for (sq_id, lost) in casualties.iter().enumerate() {
                if *lost > 0 {
                    self.apply_casualty_morale(sq_id, *lost);
                }
            }
        }
    }

    fn apply_casualty_morale(&mut self, lost_squad_id: usize, count: usize) {
        let lost_side = self.squads[lost_squad_id].side;
        // Heavy morale hit to the squad that suffered casualties
        let sq = &mut self.squads[lost_squad_id];
        sq.morale = (sq.morale - (count as f32) * 14.0).max(0.0);
        // Small morale boost to opposing squads
        for other in &mut self.squads {
            if other.side != lost_side && !other.routing {
                other.morale = (other.morale + (count as f32) * 3.0).min(100.0);
            }
        }
    }

    fn update_morale_and_victory(&mut self, dt: f32) {
        let hero_pos = self.hero.pos;
        let hero_alive = self.hero.is_alive();

        for sq_idx in 0..self.squads.len() {
            // Commander presence aura boosts allied squads within 8m
            if self.squads[sq_idx].side == UnitSide::Ally && hero_alive {
                let near_hero = self.units.iter().any(|u| {
                    u.alive
                        && u.squad_id == sq_idx
                        && (u.pos[0] - hero_pos[0]).hypot(u.pos[1] - hero_pos[1]) <= 8.5
                });
                if near_hero {
                    self.squads[sq_idx].morale =
                        (self.squads[sq_idx].morale + 3.2 * dt).min(100.0);
                }
            }

            let sq = &mut self.squads[sq_idx];
            if !sq.routing && sq.morale < 20.0 {
                sq.routing = true;
                self.events.push(CommandEvent::SquadRouting {
                    squad_id: sq.id,
                    side: sq.side,
                });
            } else if sq.routing && sq.morale >= 38.0 {
                sq.routing = false;
                self.events.push(CommandEvent::SquadRallied {
                    squad_id: sq.id,
                    side: sq.side,
                });
            }
        }

        if !self.battle_over {
            let enemies_fighting = self
                .units
                .iter()
                .any(|u| u.alive && u.side == UnitSide::Enemy && !self.squads[u.squad_id].routing);
            let allies_fighting = self.hero.is_alive()
                && self.units.iter().any(|u| {
                    u.alive && u.side == UnitSide::Ally && !self.squads[u.squad_id].routing
                });

            if !enemies_fighting {
                self.battle_over = true;
                self.victory = true;
                self.events.push(CommandEvent::Victory);
            } else if !self.hero.is_alive() || (!allies_fighting && self.alive_on_side(UnitSide::Ally) == 0) {
                self.battle_over = true;
                self.victory = false;
                self.events.push(CommandEvent::Defeat);
            }
        }
    }

    fn resolve_unit_separation(&mut self) {
        let min_dist = 1.05;
        let n = self.units.len();
        for i in 0..n {
            if !self.units[i].alive {
                continue;
            }
            for j in (i + 1)..n {
                if !self.units[j].alive {
                    continue;
                }
                let dx = self.units[j].pos[0] - self.units[i].pos[0];
                let dz = self.units[j].pos[1] - self.units[i].pos[1];
                let dist = (dx * dx + dz * dz).sqrt();
                if dist < min_dist {
                    let (nx, nz) = if dist > 0.0001 {
                        (dx / dist, dz / dist)
                    } else {
                        (1.0, 0.0)
                    };
                    let push = (min_dist - dist) * 0.5;
                    self.units[i].pos[0] -= nx * push;
                    self.units[i].pos[1] -= nz * push;
                    self.units[j].pos[0] += nx * push;
                    self.units[j].pos[1] += nz * push;
                    clamp_to_field(&mut self.units[i].pos);
                    clamp_to_field(&mut self.units[j].pos);
                }
            }
        }
    }
}

impl Default for CommandBattleSim {
    fn default() -> Self {
        Self::new()
    }
}

fn matches_selection(squad_id: usize, selection: SquadSelection) -> bool {
    match selection {
        SquadSelection::Squad1 => squad_id == 0,
        SquadSelection::Squad2 => squad_id == 1,
        SquadSelection::All => squad_id == 0 || squad_id == 1,
    }
}

fn move_toward_slot(
    unit: &mut SquadUnit,
    slot_pos: [f32; 2],
    facing_yaw: f32,
    move_speed: f32,
    dt: f32,
) {
    let dx = slot_pos[0] - unit.pos[0];
    let dz = slot_pos[1] - unit.pos[1];
    let dist = (dx * dx + dz * dz).sqrt();
    if dist > 0.25 {
        let speed = move_speed.min(dist / dt.max(0.01));
        unit.vel = [(dx / dist) * speed, (dz / dist) * speed];
        unit.yaw = dx.atan2(dz);
    } else {
        unit.vel = [0.0, 0.0];
        unit.yaw = facing_yaw;
    }
}

/// Computes local-to-world formation slot position for `slot` of `total` soldiers.
pub fn formation_slot_world(
    anchor: [f32; 2],
    facing_yaw: f32,
    formation: Formation,
    slot: usize,
    total: usize,
) -> [f32; 2] {
    let (local_x, local_z) = match formation {
        Formation::Line => {
            let cols = 4usize;
            let row = slot / cols;
            let col = slot % cols;
            let x = (col as f32 - (cols.min(total) as f32 - 1.0) * 0.5) * 1.75;
            let z = -(row as f32) * 1.75;
            (x, z)
        }
        Formation::ShieldWall => {
            let cols = 4usize;
            let row = slot / cols;
            let col = slot % cols;
            let x = (col as f32 - (cols.min(total) as f32 - 1.0) * 0.5) * 1.18;
            let z = -(row as f32) * 1.25;
            (x, z)
        }
        Formation::Wedge => {
            if slot == 0 {
                (0.0, 1.0)
            } else {
                let rank = ((slot + 1) / 2) as f32;
                let side = if slot % 2 == 1 { -1.0 } else { 1.0 };
                (side * rank * 1.25, 1.0 - rank * 1.35)
            }
        }
    };

    let fwd_x = facing_yaw.sin();
    let fwd_z = facing_yaw.cos();
    let right_x = -fwd_z;
    let right_z = fwd_x;

    [
        anchor[0] + right_x * local_x + fwd_x * local_z,
        anchor[1] + right_z * local_x + fwd_z * local_z,
    ]
}

fn clamp_to_field(pos: &mut [f32; 2]) {
    pos[0] = pos[0].clamp(-FIELD_HALF_SIZE, FIELD_HALF_SIZE);
    pos[1] = pos[1].clamp(-FIELD_HALF_SIZE, FIELD_HALF_SIZE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formations_produce_distinct_slot_layouts() {
        let line = formation_slot_world([0.0, 0.0], 0.0, Formation::Line, 1, 8);
        let wall = formation_slot_world([0.0, 0.0], 0.0, Formation::ShieldWall, 1, 8);
        let wedge = formation_slot_world([0.0, 0.0], 0.0, Formation::Wedge, 1, 8);
        assert_ne!(line, wall);
        assert_ne!(wall, wedge);
    }

    #[test]
    fn shield_wall_reduces_damage_compared_to_line() {
        assert!(Formation::ShieldWall.incoming_damage_mult() < Formation::Line.incoming_damage_mult());
        assert!(Formation::Wedge.outgoing_damage_mult() > Formation::Line.outgoing_damage_mult());
    }

    #[test]
    fn issuing_orders_updates_selected_allied_squads() {
        let mut sim = CommandBattleSim::new();
        sim.issue_order(SquadSelection::Squad1, SquadOrder::Charge);
        sim.issue_formation(SquadSelection::Squad2, Formation::Wedge);

        assert_eq!(sim.squads[0].order, SquadOrder::Charge);
        assert_eq!(sim.squads[1].order, SquadOrder::HoldPosition);
        assert_eq!(sim.squads[1].formation, Formation::Wedge);
    }

    #[test]
    fn heavy_casualties_break_squad_morale_into_routing() {
        let mut sim = CommandBattleSim::new();
        sim.apply_casualty_morale(2, 6);
        sim.step(1.0 / 60.0, FighterInput::default());
        assert!(sim.squads[2].morale < 20.0);
        assert!(sim.squads[2].routing);
    }
}
