//! Headless, deterministic Global Map & Strategic Simulation for EYDORA Prototype D.
//! 2 Cities, 1 Village, 2 States, autonomous Caravan, Enemy Army, battle transitions & return.
//! Zero rendering dependencies.

use eydora_content::items::{roll_battle_loot, ItemDef};
use eydora_core::EntityId;
use serde::{Deserialize, Serialize};

use crate::{
    character::HeroCharacter,
    shard::{DivineShard, ShardApplication, ShardLocation},
};

pub const WORLD_HALF_X: f32 = 24.0;
pub const WORLD_HALF_Z: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StateId {
    KingdomOfSolis,
    IronDominion,
}

impl StateId {
    pub const fn name(self) -> &'static str {
        match self {
            Self::KingdomOfSolis => "Kingdom of Solis",
            Self::IronDominion => "Iron Dominion",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SettlementKind {
    City,
    Village,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settlement {
    pub id: EntityId,
    pub name: String,
    pub kind: SettlementKind,
    pub owner: StateId,
    pub pos: [f32; 2],
    pub prosperity: f32,
    pub grain_price: i32,
    pub recruit_cost: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Caravan {
    pub id: EntityId,
    pub owner: StateId,
    pub pos: [f32; 2],
    pub yaw: f32,
    pub route_index: usize,
    pub speed: f32,
    pub deliveries_completed: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnemyWarband {
    pub id: EntityId,
    pub name: String,
    pub owner: StateId,
    pub pos: [f32; 2],
    pub yaw: f32,
    pub vanguard: usize,
    pub skirmishers: usize,
    pub speed: f32,
    pub alive: bool,
    pub respawn_timer: f32,
    pub patrol_target_idx: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerParty {
    pub pos: [f32; 2],
    pub yaw: f32,
    pub speed: f32,
    pub gold: i32,
    pub grain: i32,
    pub hero_hp: f32,
    pub hero_max_hp: f32,
    pub vanguard: usize,
    pub skirmishers: usize,
    pub battles_won: u32,
    pub character: HeroCharacter,
}

#[derive(Debug, Clone, Copy)]
pub struct PendingEncounter {
    pub warband_id: EntityId,
    pub enemy_vanguard: usize,
    pub enemy_skirmishers: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct BattleOutcome {
    pub warband_id: EntityId,
    pub victory: bool,
    pub retreated: bool,
    pub hero_hp_left: f32,
    pub surviving_vanguard: usize,
    pub surviving_skirmishers: usize,
    pub enemy_vanguard_left: usize,
    pub enemy_skirmishers_left: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorldEvent {
    CaravanDelivered { settlement_name: String },
    Recruited { vanguard: usize, skirmishers: usize, cost: i32 },
    BoughtGrain { price: i32 },
    SoldGrain { price: i32 },
    RestedAtSettlement { settlement_name: String },
    EncounterStarted { warband_name: String },
    WarbandRespawned { warband_name: String },
    ShardClaimed,
    ShardApplied { choice: ShardApplication },
    StormHuntersSpawned,
    LootFound { item_name: String },
    LeveledUp { new_level: u32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldMapSim {
    pub day: u32,
    pub hour: f32,
    pub paused: bool,
    pub time_scale: f32,
    pub settlements: Vec<Settlement>,
    pub sanctum_pos: [f32; 2],
    pub shard: DivineShard,
    pub caravan: Caravan,
    pub warband: EnemyWarband,
    pub storm_hunter: EnemyWarband,
    pub player: PlayerParty,
    pub encounter_cooldown: f32,
    #[serde(skip)]
    pub pending_encounter: Option<PendingEncounter>,
    #[serde(skip)]
    pub pending_dungeon: bool,
    #[serde(skip)]
    pub pending_loot: Vec<ItemDef>,
    #[serde(skip)]
    pub events: Vec<WorldEvent>,
}

impl WorldMapSim {
    pub fn new() -> Self {
        // 2 Cities (Solhaven, Ironhold) + 1 Village (Oakhaven) across 2 States
        let settlements = vec![
            Settlement {
                id: EntityId(10),
                name: "Solhaven".to_string(),
                kind: SettlementKind::City,
                owner: StateId::KingdomOfSolis,
                pos: [-14.0, -5.0],
                prosperity: 70.0,
                grain_price: 26,
                recruit_cost: 45,
            },
            Settlement {
                id: EntityId(11),
                name: "Oakhaven".to_string(),
                kind: SettlementKind::Village,
                owner: StateId::KingdomOfSolis,
                pos: [-2.5, -10.0],
                prosperity: 55.0,
                grain_price: 12,
                recruit_cost: 35,
            },
            Settlement {
                id: EntityId(12),
                name: "Ironhold".to_string(),
                kind: SettlementKind::City,
                owner: StateId::IronDominion,
                pos: [14.5, 7.5],
                prosperity: 75.0,
                grain_price: 30,
                recruit_cost: 50,
            },
        ];

        let caravan = Caravan {
            id: EntityId(20),
            owner: StateId::KingdomOfSolis,
            pos: [-12.0, -6.0],
            yaw: 0.0,
            route_index: 1, // heading to Oakhaven first, then Solhaven
            speed: 3.1,
            deliveries_completed: 0,
        };

        let warband = EnemyWarband {
            id: EntityId(30),
            name: "Iron Vanguard".to_string(),
            owner: StateId::IronDominion,
            pos: [10.0, 5.0],
            yaw: std::f32::consts::PI,
            vanguard: 6,
            skirmishers: 6,
            speed: 3.4,
            alive: true,
            respawn_timer: 0.0,
            patrol_target_idx: 0,
        };

        let storm_hunter = EnemyWarband {
            id: EntityId(31),
            name: "Storm Hunters".to_string(),
            owner: StateId::IronDominion,
            pos: [14.0, -7.0],
            yaw: std::f32::consts::PI,
            vanguard: 5,
            skirmishers: 7,
            speed: 4.1,
            alive: false,
            respawn_timer: 0.0,
            patrol_target_idx: 0,
        };

        let character = HeroCharacter::new();
        let max_hp = character.total_max_hp();
        let player = PlayerParty {
            pos: [-10.5, -5.5],
            yaw: 0.0,
            speed: 5.4,
            gold: 240,
            grain: 4,
            hero_hp: max_hp,
            hero_max_hp: max_hp,
            vanguard: 6,
            skirmishers: 6,
            battles_won: 0,
            character,
        };

        Self {
            day: 1,
            hour: 8.0,
            paused: false,
            time_scale: 1.0,
            settlements,
            sanctum_pos: [-5.5, 8.5],
            shard: DivineShard::storm_shard(),
            caravan,
            warband,
            storm_hunter,
            player,
            encounter_cooldown: 0.0,
            pending_encounter: None,
            pending_dungeon: false,
            pending_loot: Vec::new(),
            events: Vec::new(),
        }
    }

    pub fn is_near_sanctum(&self) -> bool {
        let d = (self.sanctum_pos[0] - self.player.pos[0])
            .hypot(self.sanctum_pos[1] - self.player.pos[1]);
        d <= 3.2
    }

    pub fn can_enter_dungeon(&self) -> bool {
        self.shard.location == ShardLocation::SealedInDungeon && self.is_near_sanctum()
    }

    pub fn complete_dungeon(&mut self, cleared: bool, hero_hp_left: f32) {
        self.pending_dungeon = false;
        self.encounter_cooldown = 2.5;
        self.sync_hero_max_hp();
        if cleared {
            self.player.hero_hp = hero_hp_left.clamp(35.0, self.player.hero_max_hp);
            if self.shard.claim_from_dungeon() {
                self.events.push(WorldEvent::ShardClaimed);
            }
            let gained = self.player.character.grant_xp(140);
            if gained > 0 {
                self.sync_hero_max_hp();
                self.events.push(WorldEvent::LeveledUp {
                    new_level: self.player.character.level,
                });
            }
            let loot = roll_battle_loot(self.day as u64 * 31 + 777, 3, 2);
            self.pending_loot.extend(loot);
        } else {
            self.player.hero_hp = hero_hp_left.clamp(35.0, self.player.hero_max_hp);
            self.player.pos = [-8.0, 5.5];
        }
    }

    pub fn take_loot_item(&mut self, idx: usize) -> Option<ItemDef> {
        if idx >= self.pending_loot.len() {
            return None;
        }
        let item = self.pending_loot.remove(idx);
        self.player.character.add_item(item.clone());
        Some(item)
    }

    pub fn leave_loot_item(&mut self, idx: usize) -> Option<ItemDef> {
        if idx >= self.pending_loot.len() {
            return None;
        }
        Some(self.pending_loot.remove(idx))
    }

    pub fn take_all_loot(&mut self) -> usize {
        let count = self.pending_loot.len();
        for item in self.pending_loot.drain(..) {
            self.player.character.add_item(item);
        }
        count
    }

    pub fn sell_inventory_item(&mut self, idx: usize) -> Option<(ItemDef, i32)> {
        self.nearby_friendly_settlement()?;
        let item = self.player.character.drop_inventory_index(idx)?;
        let gold_earned = (item.value_gold / 2).max(5);
        self.player.gold += gold_earned;
        Some((item, gold_earned))
    }

    pub fn sync_hero_max_hp(&mut self) {
        self.player.hero_max_hp = self.player.character.total_max_hp();
        self.player.hero_hp = self.player.hero_hp.min(self.player.hero_max_hp);
    }

    /// Applies the unique Divine Shard and mutates the world state accordingly.
    pub fn apply_shard_choice(&mut self, choice: ShardApplication) -> bool {
        if !self.shard.apply(choice) {
            return false;
        }
        self.events.push(WorldEvent::ShardApplied { choice });

        match choice {
            ShardApplication::EnshrineInSolhaven => {
                // Solhaven gains Storm Spire: prosperity 100, cheaper recruitment, richer market
                self.settlements[0].prosperity = 100.0;
                self.settlements[0].recruit_cost = 25;
                self.settlements[0].grain_price = 32;
            }
            ShardApplication::AbsorbIntoHero
            | ShardApplication::ForgeIntoWeapon
            | ShardApplication::BindToArmy => {
                // Consequence of awakening the Shard: Storm Hunters enter the world!
                self.storm_hunter.alive = true;
                self.storm_hunter.pos = [14.0, -7.5];
                self.events.push(WorldEvent::StormHuntersSpawned);
            }
        }
        true
    }

    /// Returns index of nearest friendly settlement if player is within interaction radius.
    pub fn nearby_friendly_settlement(&self) -> Option<usize> {
        let px = self.player.pos[0];
        let pz = self.player.pos[1];
        self.settlements.iter().enumerate().find_map(|(idx, s)| {
            if s.owner != StateId::KingdomOfSolis {
                return None;
            }
            let d = (s.pos[0] - px).hypot(s.pos[1] - pz);
            if d <= 3.6 {
                Some(idx)
            } else {
                None
            }
        })
    }

    pub fn recruit_at_nearby_settlement(&mut self) -> bool {
        let Some(idx) = self.nearby_friendly_settlement() else {
            return false;
        };
        let cost = self.settlements[idx].recruit_cost;
        let max_cap = self.player.character.max_army_size();
        if self.player.gold < cost || (self.player.vanguard + self.player.skirmishers) >= max_cap {
            return false;
        }
        self.player.gold -= cost;
        self.player.vanguard = (self.player.vanguard + 1).min(max_cap / 2);
        self.player.skirmishers = (self.player.skirmishers + 1).min(max_cap / 2);
        self.events.push(WorldEvent::Recruited {
            vanguard: 1,
            skirmishers: 1,
            cost,
        });
        true
    }

    pub fn buy_grain_at_nearby_settlement(&mut self) -> bool {
        let Some(idx) = self.nearby_friendly_settlement() else {
            return false;
        };
        let price = self.settlements[idx].grain_price;
        if self.player.gold < price {
            return false;
        }
        self.player.gold -= price;
        self.player.grain += 1;
        self.events.push(WorldEvent::BoughtGrain { price });
        true
    }

    pub fn sell_grain_at_nearby_settlement(&mut self) -> bool {
        let Some(idx) = self.nearby_friendly_settlement() else {
            return false;
        };
        if self.player.grain <= 0 {
            return false;
        }
        let price = self.settlements[idx].grain_price;
        self.player.grain -= 1;
        self.player.gold += price;
        self.events.push(WorldEvent::SoldGrain { price });
        true
    }

    pub fn rest_at_nearby_settlement(&mut self) -> bool {
        let Some(idx) = self.nearby_friendly_settlement() else {
            return false;
        };
        self.sync_hero_max_hp();
        self.player.hero_hp = self.player.hero_max_hp;
        let name = self.settlements[idx].name.clone();
        self.events.push(WorldEvent::RestedAtSettlement {
            settlement_name: name,
        });
        true
    }

    pub fn apply_battle_outcome(&mut self, outcome: BattleOutcome) {
        self.pending_encounter = None;
        self.encounter_cooldown = 3.0;
        self.sync_hero_max_hp();

        if outcome.victory {
            self.player.hero_hp = outcome.hero_hp_left.clamp(25.0, self.player.hero_max_hp);
            self.player.vanguard = outcome.surviving_vanguard;
            self.player.skirmishers = outcome.surviving_skirmishers;
            self.player.gold += 120;
            self.player.battles_won += 1;

            let gained = self.player.character.grant_xp(85);
            if gained > 0 {
                self.sync_hero_max_hp();
                self.events.push(WorldEvent::LeveledUp {
                    new_level: self.player.character.level,
                });
            }
            let loot = roll_battle_loot(
                self.day as u64 * 97 + self.player.battles_won as u64 * 17,
                2,
                if self.storm_hunter.id == outcome.warband_id { 2 } else { 1 },
            );
            self.pending_loot.extend(loot);
            if self.warband.id == outcome.warband_id {
                self.warband.alive = false;
                self.warband.respawn_timer = 18.0;
            } else if self.storm_hunter.id == outcome.warband_id {
                self.storm_hunter.alive = false;
                self.storm_hunter.respawn_timer = 26.0;
                self.player.gold += 80; // extra bounty for defeating Storm Hunters
            }
        } else if outcome.retreated {
            self.player.hero_hp = outcome.hero_hp_left.max(20.0);
            self.player.vanguard = outcome.surviving_vanguard;
            self.player.skirmishers = outcome.surviving_skirmishers;
            if self.warband.id == outcome.warband_id {
                self.warband.vanguard = outcome.enemy_vanguard_left.max(1);
                self.warband.skirmishers = outcome.enemy_skirmishers_left.max(1);
            } else if self.storm_hunter.id == outcome.warband_id {
                self.storm_hunter.vanguard = outcome.enemy_vanguard_left.max(1);
                self.storm_hunter.skirmishers = outcome.enemy_skirmishers_left.max(1);
            }
            // Push player slightly back toward Solhaven
            self.player.pos[0] = (self.player.pos[0] - 3.5).clamp(-WORLD_HALF_X, WORLD_HALF_X);
            self.player.pos[1] = (self.player.pos[1] - 2.0).clamp(-WORLD_HALF_Z, WORLD_HALF_Z);
        } else {
            // Defeat: recover at Solhaven with minimal garrison so strategic loop continues
            self.player.pos = [-12.0, -5.0];
            self.player.hero_hp = self.player.hero_max_hp * 0.6;
            self.player.vanguard = outcome.surviving_vanguard.max(3);
            self.player.skirmishers = outcome.surviving_skirmishers.max(3);
            self.player.gold = (self.player.gold - 50).max(0);
        }
    }

    /// Advance global map simulation. Runs autonomous caravan and warband even if player stands still.
    pub fn step(&mut self, dt: f32, move_x: f32, move_z: f32) {
        self.events.clear();
        if self.paused || self.pending_encounter.is_some() {
            return;
        }

        let sim_dt = dt * self.time_scale;
        self.encounter_cooldown = (self.encounter_cooldown - sim_dt).max(0.0);

        // Advance calendar clock (1 real second = ~0.5 in-game hour)
        self.hour += sim_dt * 0.5;
        if self.hour >= 24.0 {
            self.hour -= 24.0;
            self.day += 1;
        }

        // 1. Player party movement
        let len = move_x.hypot(move_z);
        if len > 0.001 {
            let nx = move_x / len;
            let nz = move_z / len;
            self.player.pos[0] += nx * self.player.speed * sim_dt;
            self.player.pos[1] += nz * self.player.speed * sim_dt;
            self.player.pos[0] = self.player.pos[0].clamp(-WORLD_HALF_X, WORLD_HALF_X);
            self.player.pos[1] = self.player.pos[1].clamp(-WORLD_HALF_Z, WORLD_HALF_Z);
            self.player.yaw = nx.atan2(nz);
        }

        // 2. Autonomous Caravan (Solhaven <-> Oakhaven trade loop)
        let target_idx = self.caravan.route_index % 2;
        let target_pos = self.settlements[target_idx].pos;
        let cdx = target_pos[0] - self.caravan.pos[0];
        let cdz = target_pos[1] - self.caravan.pos[1];
        let cdist = cdx.hypot(cdz);
        if cdist <= 1.2 {
            self.caravan.deliveries_completed += 1;
            self.settlements[target_idx].prosperity =
                (self.settlements[target_idx].prosperity + 2.5).min(100.0);
            let sname = self.settlements[target_idx].name.clone();
            self.events
                .push(WorldEvent::CaravanDelivered { settlement_name: sname });
            self.caravan.route_index = (self.caravan.route_index + 1) % 2;
        } else {
            let nx = cdx / cdist;
            let nz = cdz / cdist;
            self.caravan.pos[0] += nx * self.caravan.speed * sim_dt;
            self.caravan.pos[1] += nz * self.caravan.speed * sim_dt;
            self.caravan.yaw = nx.atan2(nz);
        }

        // 3. Autonomous Enemy Warband (patrols border, chases player if close, respawns at Ironhold)
        if !self.warband.alive {
            self.warband.respawn_timer -= sim_dt;
            if self.warband.respawn_timer <= 0.0 {
                self.warband.alive = true;
                self.warband.pos = [13.5, 6.5];
                self.warband.vanguard = 6 + (self.player.battles_won as usize).min(4);
                self.warband.skirmishers = 6 + (self.player.battles_won as usize).min(4);
                self.events.push(WorldEvent::WarbandRespawned {
                    warband_name: self.warband.name.clone(),
                });
            }
            return;
        }

        let patrol_points: [[f32; 2]; 3] = [[3.0, 2.5], [11.0, 6.0], [4.5, -4.5]];
        let pdx = self.player.pos[0] - self.warband.pos[0];
        let pdz = self.player.pos[1] - self.warband.pos[1];
        let pdist = pdx.hypot(pdz);

        // Engage player on contact!
        if pdist <= 1.9 && self.encounter_cooldown <= 0.0 {
            self.pending_encounter = Some(PendingEncounter {
                warband_id: self.warband.id,
                enemy_vanguard: self.warband.vanguard,
                enemy_skirmishers: self.warband.skirmishers,
            });
            self.events.push(WorldEvent::EncounterStarted {
                warband_name: self.warband.name.clone(),
            });
            return;
        }

        // Chase player if within aggro range (and not standing inside Solhaven safe zone)
        let player_in_city = self.nearby_friendly_settlement().is_some();
        let target = if pdist <= 8.0 && !player_in_city && self.encounter_cooldown <= 0.0 {
            self.player.pos
        } else {
            let pt = patrol_points[self.warband.patrol_target_idx % patrol_points.len()];
            if (pt[0] - self.warband.pos[0]).hypot(pt[1] - self.warband.pos[1]) <= 1.2 {
                self.warband.patrol_target_idx =
                    (self.warband.patrol_target_idx + 1) % patrol_points.len();
            }
            patrol_points[self.warband.patrol_target_idx % patrol_points.len()]
        };

        let wdx = target[0] - self.warband.pos[0];
        let wdz = target[1] - self.warband.pos[1];
        let wdist = wdx.hypot(wdz);
        if wdist > 0.2 {
            let nx = wdx / wdist;
            let nz = wdz / wdist;
            self.warband.pos[0] += nx * self.warband.speed * sim_dt;
            self.warband.pos[1] += nz * self.warband.speed * sim_dt;
            self.warband.yaw = nx.atan2(nz);
        }

        // 4. Storm Hunters (world consequence when Shard is awakened by player)
        if self.storm_hunter.alive {
            let hdx = self.player.pos[0] - self.storm_hunter.pos[0];
            let hdz = self.player.pos[1] - self.storm_hunter.pos[1];
            let hdist = hdx.hypot(hdz);
            if hdist <= 1.9 && self.encounter_cooldown <= 0.0 && !player_in_city {
                self.pending_encounter = Some(PendingEncounter {
                    warband_id: self.storm_hunter.id,
                    enemy_vanguard: self.storm_hunter.vanguard,
                    enemy_skirmishers: self.storm_hunter.skirmishers,
                });
                self.events.push(WorldEvent::EncounterStarted {
                    warband_name: self.storm_hunter.name.clone(),
                });
                return;
            }
            if hdist > 0.2 && !player_in_city {
                let nx = hdx / hdist;
                let nz = hdz / hdist;
                self.storm_hunter.pos[0] += nx * self.storm_hunter.speed * sim_dt;
                self.storm_hunter.pos[1] += nz * self.storm_hunter.speed * sim_dt;
                self.storm_hunter.yaw = nx.atan2(nz);
            }
        } else if self.shard.triggers_storm_hunters() && self.storm_hunter.respawn_timer > 0.0 {
            self.storm_hunter.respawn_timer -= sim_dt;
            if self.storm_hunter.respawn_timer <= 0.0 {
                self.storm_hunter.alive = true;
                self.storm_hunter.pos = [14.0, -7.5];
                self.events.push(WorldEvent::StormHuntersSpawned);
            }
        }
    }
}

impl Default for WorldMapSim {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caravan_operates_autonomously_without_player_input() {
        let mut world = WorldMapSim::new();
        for _ in 0..400 {
            world.step(1.0 / 30.0, 0.0, 0.0);
        }
        assert!(world.caravan.deliveries_completed >= 1);
    }

    #[test]
    fn village_to_city_grain_trade_earns_profit_and_recruitment_works() {
        let mut world = WorldMapSim::new();
        // Move player to Oakhaven village (grain price 12)
        world.player.pos = world.settlements[1].pos;
        let start_gold = world.player.gold;
        assert!(world.buy_grain_at_nearby_settlement());
        assert_eq!(world.player.gold, start_gold - 12);

        // Move player to Solhaven city (grain price 26)
        world.player.pos = world.settlements[0].pos;
        assert!(world.sell_grain_at_nearby_settlement());
        assert_eq!(world.player.gold, start_gold + 14);

        let before_v = world.player.vanguard;
        assert!(world.recruit_at_nearby_settlement());
        assert_eq!(world.player.vanguard, before_v + 1);
    }

    #[test]
    fn warband_contact_triggers_encounter_and_victory_returns_loot() {
        let mut world = WorldMapSim::new();
        world.player.pos = world.warband.pos;
        world.step(1.0 / 30.0, 0.0, 0.0);

        let enc = world.pending_encounter.expect("encounter should trigger");
        let gold_before = world.player.gold;
        world.apply_battle_outcome(BattleOutcome {
            warband_id: enc.warband_id,
            victory: true,
            retreated: false,
            hero_hp_left: 110.0,
            surviving_vanguard: 5,
            surviving_skirmishers: 4,
            enemy_vanguard_left: 0,
            enemy_skirmishers_left: 0,
        });

        assert!(world.pending_encounter.is_none());
        assert!(!world.warband.alive);
        assert_eq!(world.player.gold, gold_before + 120);
        assert_eq!(world.player.vanguard, 5);
        assert_eq!(world.player.skirmishers, 4);
    }

    #[test]
    fn shard_application_mutates_world_state_and_spawns_consequences() {
        let mut world_city = WorldMapSim::new();
        world_city.complete_dungeon(true, 120.0);
        assert!(world_city.apply_shard_choice(ShardApplication::EnshrineInSolhaven));
        assert_eq!(world_city.settlements[0].prosperity, 100.0);
        assert_eq!(world_city.settlements[0].recruit_cost, 25);
        assert!(!world_city.storm_hunter.alive);

        let mut world_hero = WorldMapSim::new();
        world_hero.complete_dungeon(true, 120.0);
        assert!(world_hero.apply_shard_choice(ShardApplication::AbsorbIntoHero));
        assert!(world_hero.storm_hunter.alive);
        // Enforced uniqueness: cannot also apply a second time
        assert!(!world_hero.apply_shard_choice(ShardApplication::ForgeIntoWeapon));
    }

    #[test]
    fn post_battle_loot_pool_lets_player_take_or_leave_each_item() {
        let mut world = WorldMapSim::new();
        world.complete_dungeon(true, 120.0);
        assert!(world.pending_loot.len() >= 3);
        let before_bag = world.player.character.inventory.len();
        let taken = world.take_loot_item(0).expect("first loot item");
        assert_eq!(world.player.character.inventory.len(), before_bag + 1);
        assert!(world.player.character.inventory.iter().any(|i| i.id == taken.id));

        let left_count_before = world.pending_loot.len();
        assert!(world.leave_loot_item(0).is_some());
        assert_eq!(world.pending_loot.len(), left_count_before - 1);
        assert_eq!(world.player.character.inventory.len(), before_bag + 1);
    }
}
