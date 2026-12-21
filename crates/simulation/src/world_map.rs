//! Headless, deterministic Global Map & Strategic Simulation for EYDORA Prototype D.
//! 2 Cities, 1 Village, 2 States, autonomous Caravan, Enemy Army, battle transitions & return.
//! Zero rendering dependencies.

use eydora_content::{
    goods::TradeGood,
    items::{find_item, roll_battle_loot, ItemDef},
};
use eydora_core::EntityId;
use serde::{Deserialize, Serialize};

use crate::{
    character::HeroCharacter,
    companions::{initial_companions, Companion},
    diplomacy::DiplomacyState,
    quests::{initial_mvp_quests, DynamicQuest, QuestKind},
    shard::{DivineShard, ShardApplication, ShardLocation},
    troops::{ArmyRoster, TroopType},
};

pub const WORLD_HALF_X: f32 = 76.0;
pub const WORLD_HALF_Z: f32 = 52.0;

/// Winding X-coordinate of the Great Divide River at world Z.
pub fn world_river_x(z: f32) -> f32 {
    3.5 + (z * 0.065).sin() * 5.2 + (z * 0.14).cos() * 1.6
}

/// Three stone bridges crossing the Great Divide River (north, central, south).
pub const WORLD_BRIDGE_ZS: [f32; 3] = [26.0, 6.0, -22.0];

/// Returns true if `(x, z)` is on one of the 3 stone bridges across the river.
pub fn is_on_bridge(x: f32, z: f32) -> bool {
    for bz in WORLD_BRIDGE_ZS {
        let bx = world_river_x(bz);
        if (x - bx).abs() <= 4.4 && (z - bz).abs() <= 2.4 {
            return true;
        }
    }
    false
}

/// Shared deterministic 3D heightfield for the Exile Lands continent.
/// Used identically by both simulation (collision/movement) and rendering (terrain & 3D placement).
pub fn world_terrain_height(x: f32, z: f32) -> f32 {
    let river_x = world_river_x(z);
    let d_river = (x - river_x).abs();
    let d_lake = (x + 22.0).hypot(z - 33.0);

    // Organic rolling hills + secondary ridges
    let mut h = 0.45
        + (x * 0.075).sin() * (z * 0.085).cos() * 1.35
        + (x * 0.16 + z * 0.12).sin() * 0.55
        + (x * 0.038 - z * 0.042).cos() * 0.75;
    h = h.max(0.15);

    // Eastern Iron Dominion volcanic highland plateau
    if x > river_x + 4.0 {
        let east_t = ((x - (river_x + 4.0)) / 24.0).clamp(0.0, 1.0);
        h += east_t * 1.65;
    }

    // Impassable alpine mountain ranges around continent borders
    let edge_x = (x.abs() - (WORLD_HALF_X - 9.0)).max(0.0) / 14.0;
    let edge_z = (z.abs() - (WORLD_HALF_Z - 8.0)).max(0.0) / 12.0;
    let edge = edge_x.max(edge_z);
    if edge > 0.0 {
        let ridge = 0.65 + 0.35 * ((x * 0.18).sin() * (z * 0.21).cos());
        h += edge * edge * 11.5 * ridge;
    }

    // Smoothly terrace settlement basins so castles & villages sit cleanly on the earth
    const SETTLEMENT_POS: [[f32; 2]; 11] = [
        [-42.0, -11.0],
        [-18.0, -27.0],
        [48.0, 22.0],
        [-52.0, 25.0],
        [-29.0, 7.0],
        [-46.0, -35.0],
        [-7.0, -10.0],
        [27.0, 34.0],
        [43.0, -14.0],
        [-10.0, 13.0],
        [24.0, 5.0],
    ];
    for s in SETTLEMENT_POS {
        let ds = (x - s[0]).hypot(z - s[1]);
        if ds < 7.5 {
            let blend = (ds / 7.5).clamp(0.0, 1.0);
            let target = if s[0] > 8.0 { 1.4 } else { 0.4 };
            h = target + (h - target) * (blend * blend);
        }
    }

    // Carve deep Great Divide River gorge & Sunken Lake basin
    if d_river < 4.8 {
        let t = 1.0 - (d_river / 4.8);
        h = h * (1.0 - t) - 1.35 * t * t;
    }
    if d_lake < 8.5 {
        let t = 1.0 - (d_lake / 8.5);
        h = h * (1.0 - t) - 1.15 * t * t;
    }

    h
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BattleBiome {
    SolisPlains,
    RiverFord,
    VolcanicAshlands,
    AlpineSnow,
    AncientRuins,
}

impl BattleBiome {
    /// Determines the exact 3D battlefield biome from the World Map coordinates where combat began!
    pub fn from_world_pos(x: f32, z: f32) -> Self {
        let rx = world_river_x(z);
        if (x + 22.0).hypot(z - 33.0) < 13.0 || (x - 42.0).hypot(z + 34.0) < 12.0 {
            return Self::AncientRuins;
        }
        if (x - rx).abs() < 8.5 {
            return Self::RiverFord;
        }
        if z > 32.0 || world_terrain_height(x, z) > 2.8 {
            return Self::AlpineSnow;
        }
        if x > rx + 4.0 {
            return Self::VolcanicAshlands;
        }
        Self::SolisPlains
    }

    pub fn label(self, is_ru: bool) -> &'static str {
        match (self, is_ru) {
            (Self::SolisPlains, true) => "Равнины Солиса",
            (Self::SolisPlains, false) => "Solis Plains",
            (Self::RiverFord, true) => "Речной Брод",
            (Self::RiverFord, false) => "River Ford",
            (Self::VolcanicAshlands, true) => "Пепельные Земли Доминиона",
            (Self::VolcanicAshlands, false) => "Dominion Ashlands",
            (Self::AlpineSnow, true) => "Снежные Перевалы",
            (Self::AlpineSnow, false) => "Alpine Snow Pass",
            (Self::AncientRuins, true) => "Древние Руины",
            (Self::AncientRuins, false) => "Ancient Ruins",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PoiKind {
    HealingFont,     // Titan Quest Healing Fountain -> restores 100% HP
    ExperienceShrine, // Titan Quest Shrine of Mastery -> +130 XP
    TreasureRuins,   // Ancient Relic Cache -> +120 gold + 1 rare item!
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldPoi {
    pub id: u32,
    pub kind: PoiKind,
    pub name_ru: String,
    pub name_en: String,
    pub pos: [f32; 2],
    pub claimed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeroOrigin {
    SolisKnight,
    StormAcolyte,
    FreeCaptain,
}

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

/// Returns the localized Russian or English display name for any Exile Lands settlement.
pub fn localize_settlement_name(name: &str, ru: bool) -> &str {
    if !ru {
        return name;
    }
    match name {
        "Solhaven" => "Солхейвен",
        "Oakhaven" => "Дубрава",
        "Ironhold" => "Железноград",
        "Aurenport" => "Ауренпорт",
        "Honeyford" => "Медовый Брод",
        "Greenvale" => "Зелёный Дол",
        "Stonebrook" => "Каменный Ручей",
        "Ashfield" => "Пепельное Поле",
        "Cinderpit" => "Угольная Яма",
        "Dawn Fort" => "Форт Рассвета",
        "Ashen Keep" => "Пепельная Цитадель",
        other => other,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SettlementKind {
    City,
    Village,
    Fortress,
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

impl Settlement {
    /// Deterministic market price for any of the 10 trade goods at this settlement.
    pub fn price_for_good(&self, good: TradeGood) -> i32 {
        if good == TradeGood::Grain {
            return self.grain_price;
        }
        let base = good.base_price();
        let kind_mult = match self.kind {
            SettlementKind::Village => 0.78,
            SettlementKind::City => 1.24,
            SettlementKind::Fortress => 1.32,
        };
        let hash = ((self.id.0 as usize * 7 + good.index() * 13) % 5) as i32 - 2;
        ((base as f32 * kind_mult).round() as i32 + hash * 2).max(6)
    }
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
pub struct AiLord {
    pub id: EntityId,
    pub name_ru: String,
    pub name_en: String,
    pub faction: StateId,
    pub pos: [f32; 2],
    pub yaw: f32,
    pub speed: f32,
    pub troops: usize,
    pub target_settlement_idx: usize,
    pub alive: bool,
    pub respawn_timer: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerParty {
    pub pos: [f32; 2],
    pub yaw: f32,
    pub speed: f32,
    pub gold: i32,
    pub grain: i32,
    pub cargo: [i32; 10],
    pub hero_hp: f32,
    pub hero_max_hp: f32,
    pub vanguard: usize,
    pub skirmishers: usize,
    pub roster: ArmyRoster,
    pub battles_won: u32,
    pub character: HeroCharacter,
}

#[derive(Debug, Clone, Copy)]
pub struct PendingEncounter {
    pub warband_id: EntityId,
    pub enemy_vanguard: usize,
    pub enemy_skirmishers: usize,
    pub is_colossus: bool,
    pub siege_settlement_idx: Option<usize>,
    pub biome: BattleBiome,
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
    WagesPaid { amount: i32 },
    QuestCompleted { title_ru: String, reward_gold: i32 },
    FlameShardClaimed,
    EarthShardClaimed,
    SettlementCaptured { settlement_name: String, new_owner: StateId },
    LordSkirmish { winner_ru: String, loser_ru: String },
    PoiActivated { name_ru: String, name_en: String, kind: PoiKind },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldMapSim {
    pub day: u32,
    pub hour: f32,
    pub paused: bool,
    pub time_scale: f32,
    pub settlements: Vec<Settlement>,
    pub sanctum_pos: [f32; 2],
    pub ashen_forge_pos: [f32; 2],
    pub shard: DivineShard,
    pub flame_shard_claimed: bool,
    pub earth_shard_claimed: bool,
    pub caravan: Caravan,
    pub warband: EnemyWarband,
    pub storm_hunter: EnemyWarband,
    pub world_monster: EnemyWarband,
    pub quests: Vec<DynamicQuest>,
    #[serde(default)]
    pub diplomacy: DiplomacyState,
    #[serde(default = "initial_companions")]
    pub companions: Vec<Companion>,
    #[serde(default)]
    pub ai_lords: Vec<AiLord>,
    #[serde(default = "initial_world_pois")]
    pub pois: Vec<WorldPoi>,
    pub player: PlayerParty,
    pub encounter_cooldown: f32,
    #[serde(skip)]
    pub pending_encounter: Option<PendingEncounter>,
    #[serde(skip)]
    pub pending_dungeon: bool,
    #[serde(skip)]
    pub active_dungeon_idx: u8, // 0 = Sunken Sanctum, 1 = Ashen Forge
    #[serde(skip)]
    pub pending_loot: Vec<ItemDef>,
    #[serde(skip)]
    pub events: Vec<WorldEvent>,
}

impl WorldMapSim {
    pub fn new() -> Self {
        // MVP 0.1 Exile Lands: 3 Cities, 6 Villages, 2 Fortresses across 2 Factions!
        let settlements = vec![
            // 0: City 1 (Solis)
            Settlement {
                id: EntityId(10),
                name: "Solhaven".to_string(),
                kind: SettlementKind::City,
                owner: StateId::KingdomOfSolis,
                pos: [-42.0, -11.0],
                prosperity: 70.0,
                grain_price: 26,
                recruit_cost: 45,
            },
            // 1: Village 1 (Solis)
            Settlement {
                id: EntityId(11),
                name: "Oakhaven".to_string(),
                kind: SettlementKind::Village,
                owner: StateId::KingdomOfSolis,
                pos: [-18.0, -27.0],
                prosperity: 55.0,
                grain_price: 12,
                recruit_cost: 35,
            },
            // 2: City 2 (Iron Dominion capital)
            Settlement {
                id: EntityId(12),
                name: "Ironhold".to_string(),
                kind: SettlementKind::City,
                owner: StateId::IronDominion,
                pos: [48.0, 22.0],
                prosperity: 75.0,
                grain_price: 30,
                recruit_cost: 50,
            },
            // 3: City 3 (Solis northern port)
            Settlement {
                id: EntityId(13),
                name: "Aurenport".to_string(),
                kind: SettlementKind::City,
                owner: StateId::KingdomOfSolis,
                pos: [-52.0, 25.0],
                prosperity: 66.0,
                grain_price: 24,
                recruit_cost: 42,
            },
            // 4..8: Villages 2..6
            Settlement {
                id: EntityId(14),
                name: "Honeyford".to_string(),
                kind: SettlementKind::Village,
                owner: StateId::KingdomOfSolis,
                pos: [-29.0, 7.0],
                prosperity: 52.0,
                grain_price: 13,
                recruit_cost: 34,
            },
            Settlement {
                id: EntityId(15),
                name: "Fishbend".to_string(),
                kind: SettlementKind::Village,
                owner: StateId::KingdomOfSolis,
                pos: [-46.0, -35.0],
                prosperity: 50.0,
                grain_price: 14,
                recruit_cost: 34,
            },
            Settlement {
                id: EntityId(16),
                name: "Stonecreek".to_string(),
                kind: SettlementKind::Village,
                owner: StateId::KingdomOfSolis,
                pos: [-7.0, -10.0],
                prosperity: 48.0,
                grain_price: 15,
                recruit_cost: 36,
            },
            Settlement {
                id: EntityId(17),
                name: "Ashfield".to_string(),
                kind: SettlementKind::Village,
                owner: StateId::IronDominion,
                pos: [27.0, 34.0],
                prosperity: 46.0,
                grain_price: 16,
                recruit_cost: 38,
            },
            Settlement {
                id: EntityId(18),
                name: "Rustvale".to_string(),
                kind: SettlementKind::Village,
                owner: StateId::IronDominion,
                pos: [43.0, -14.0],
                prosperity: 49.0,
                grain_price: 16,
                recruit_cost: 38,
            },
            // 9..10: 2 Border Fortresses
            Settlement {
                id: EntityId(19),
                name: "Dawn Fort".to_string(),
                kind: SettlementKind::Fortress,
                owner: StateId::KingdomOfSolis,
                pos: [-10.0, 13.0],
                prosperity: 60.0,
                grain_price: 28,
                recruit_cost: 40,
            },
            Settlement {
                id: EntityId(21),
                name: "Ashen Keep".to_string(),
                kind: SettlementKind::Fortress,
                owner: StateId::IronDominion,
                pos: [24.0, 5.0],
                prosperity: 62.0,
                grain_price: 29,
                recruit_cost: 44,
            },
        ];

        let caravan = Caravan {
            id: EntityId(20),
            owner: StateId::KingdomOfSolis,
            pos: [-34.0, -15.0],
            yaw: 0.0,
            route_index: 1,
            speed: 5.5,
            deliveries_completed: 0,
        };

        let warband = EnemyWarband {
            id: EntityId(30),
            name: "Iron Vanguard".to_string(),
            owner: StateId::IronDominion,
            pos: [28.0, 12.0],
            yaw: std::f32::consts::PI,
            vanguard: 6,
            skirmishers: 6,
            speed: 5.6,
            alive: true,
            respawn_timer: 0.0,
            patrol_target_idx: 0,
        };

        let storm_hunter = EnemyWarband {
            id: EntityId(31),
            name: "Storm Hunters".to_string(),
            owner: StateId::IronDominion,
            pos: [40.0, -20.0],
            yaw: std::f32::consts::PI,
            vanguard: 5,
            skirmishers: 7,
            speed: 6.4,
            alive: false,
            respawn_timer: 0.0,
            patrol_target_idx: 0,
        };

        // World Monster: Stone Colossus (guards the Earth Shard!)
        let world_monster = EnemyWarband {
            id: EntityId(32),
            name: "Stone Colossus".to_string(),
            owner: StateId::IronDominion,
            pos: [12.0, -24.0],
            yaw: 0.0,
            vanguard: 8,
            skirmishers: 6,
            speed: 3.4,
            alive: true,
            respawn_timer: 0.0,
            patrol_target_idx: 0,
        };

        let character = HeroCharacter::new();
        let max_hp = character.total_max_hp();
        let mut cargo = [0i32; 10];
        cargo[TradeGood::Grain.index()] = 4;
        let roster = ArmyRoster::starting_player_army();
        let player = PlayerParty {
            pos: [-36.0, -11.0],
            yaw: 0.0,
            speed: 10.2,
            gold: 260,
            grain: 4,
            cargo,
            hero_hp: max_hp,
            hero_max_hp: max_hp,
            vanguard: roster.group_count(0),
            skirmishers: roster.group_count(1) + roster.group_count(2),
            roster,
            battles_won: 0,
            character,
        };

        Self {
            day: 1,
            hour: 8.0,
            paused: false,
            time_scale: 1.0,
            settlements,
            sanctum_pos: [-22.0, 33.0],
            ashen_forge_pos: [42.0, -34.0],
            shard: DivineShard::storm_shard(),
            flame_shard_claimed: false,
            earth_shard_claimed: false,
            caravan,
            warband,
            storm_hunter,
            world_monster,
            quests: initial_mvp_quests(),
            diplomacy: DiplomacyState::default(),
            companions: initial_companions(),
            ai_lords: vec![
                AiLord {
                    id: EntityId(7001),
                    name_ru: "Лорд Кассиан (Солис)".to_string(),
                    name_en: "Lord Cassian (Solis)".to_string(),
                    faction: StateId::KingdomOfSolis,
                    pos: [-32.0, 9.0],
                    yaw: 1.5,
                    speed: 4.4,
                    troops: 15,
                    target_settlement_idx: 10, // Ashen Keep
                    alive: true,
                    respawn_timer: 0.0,
                },
                AiLord {
                    id: EntityId(7002),
                    name_ru: "Полководец Ворг (Доминион)".to_string(),
                    name_en: "Warlord Vorg (Dominion)".to_string(),
                    faction: StateId::IronDominion,
                    pos: [38.0, 14.0],
                    yaw: -1.5,
                    speed: 4.2,
                    troops: 14,
                    target_settlement_idx: 9, // Dawn Fort
                    alive: true,
                    respawn_timer: 0.0,
                },
            ],
            pois: initial_world_pois(),
            player,
            encounter_cooldown: 0.0,
            pending_encounter: None,
            pending_dungeon: false,
            active_dungeon_idx: 0,
            pending_loot: Vec::new(),
            events: Vec::new(),
        }
    }

    /// Creates a new campaign world customized for one of the 3 playable Hero Origins.
    pub fn new_with_origin(origin: HeroOrigin) -> Self {
        let mut world = Self::new();
        let mut counts = [0usize; 8];
        let ch = &mut world.player.character;
        ch.inventory.clear();

        match origin {
            HeroOrigin::SolisKnight => {
                ch.warrior_rank = 2;
                ch.stormbringer_rank = 0;
                ch.warlord_rank = 1;
                ch.equipped_weapon = find_item(2); // Solis Iron Blade
                ch.equipped_armor = find_item(12); // Riveted Chain Hauberk
                ch.equipped_shield = find_item(21); // Iron-Rimmed Kite Shield
                if let Some(p) = find_item(30) {
                    ch.inventory.push(p);
                }
                counts[TroopType::Shieldbearer.index()] = 4;
                counts[TroopType::VanguardKnight.index()] = 2;
                counts[TroopType::Archer.index()] = 2;
                world.player.gold = 280;
                world.diplomacy.solis_rep = 45;
                world.diplomacy.dominion_rep = -45;
                world.diplomacy.sworn_faction = Some(StateId::KingdomOfSolis);
            }
            HeroOrigin::StormAcolyte => {
                ch.warrior_rank = 0;
                ch.stormbringer_rank = 2;
                ch.warlord_rank = 1;
                ch.equipped_weapon = find_item(5); // Runed Vanguard Saber
                ch.equipped_armor = find_item(11); // Militia Gambeson
                ch.equipped_shield = None;
                if let Some(p) = find_item(31) {
                    ch.inventory.push(p);
                }
                if let Some(p) = find_item(30) {
                    ch.inventory.push(p);
                }
                counts[TroopType::Militia.index()] = 2;
                counts[TroopType::Archer.index()] = 3;
                counts[TroopType::StormMage.index()] = 3;
                world.player.gold = 260;
                world.diplomacy.solis_rep = 15;
                world.diplomacy.dominion_rep = -20;
                world.diplomacy.sworn_faction = None;
            }
            HeroOrigin::FreeCaptain => {
                ch.warrior_rank = 1;
                ch.stormbringer_rank = 0;
                ch.warlord_rank = 2;
                ch.equipped_weapon = find_item(3); // Mercenary Broadsword
                ch.equipped_armor = find_item(10); // Traveler Leather Vest
                ch.equipped_shield = find_item(20); // Wooden Buckler
                if let Some(p) = find_item(30) {
                    ch.inventory.push(p);
                }
                counts[TroopType::Spearman.index()] = 3;
                counts[TroopType::OutriderCavalry.index()] = 3;
                counts[TroopType::Crossbowman.index()] = 2;
                world.player.gold = 440;
                world.player.cargo[TradeGood::Grain.index()] = 6;
                world.player.grain = 6;
                world.diplomacy.solis_rep = 10;
                world.diplomacy.dominion_rep = 10;
                world.diplomacy.sworn_faction = None;
            }
        }

        world.player.roster = ArmyRoster { counts };
        world.player.vanguard = world.player.roster.group_count(0);
        world.player.skirmishers =
            world.player.roster.group_count(1) + world.player.roster.group_count(2);
        world.sync_hero_max_hp();
        world.player.hero_hp = world.player.hero_max_hp;
        world
    }

    pub fn nearby_dungeon(&self) -> Option<u8> {
        let d0 = (self.sanctum_pos[0] - self.player.pos[0])
            .hypot(self.sanctum_pos[1] - self.player.pos[1]);
        if d0 <= 3.4 && self.shard.location == ShardLocation::SealedInDungeon {
            return Some(0);
        }
        let d1 = (self.ashen_forge_pos[0] - self.player.pos[0])
            .hypot(self.ashen_forge_pos[1] - self.player.pos[1]);
        if d1 <= 3.4 && !self.flame_shard_claimed {
            return Some(1);
        }
        None
    }

    pub fn is_near_sanctum(&self) -> bool {
        self.nearby_dungeon().is_some()
    }

    pub fn can_enter_dungeon(&self) -> bool {
        self.nearby_dungeon().is_some()
    }

    pub fn shards_claimed_count(&self) -> u32 {
        let mut c = 0;
        if self.shard.location != ShardLocation::SealedInDungeon {
            c += 1;
        }
        if self.flame_shard_claimed {
            c += 1;
        }
        if self.earth_shard_claimed {
            c += 1;
        }
        c
    }

    pub fn buy_good_at_nearby_settlement(&mut self, good: TradeGood) -> bool {
        let Some(idx) = self.nearby_friendly_settlement() else {
            return false;
        };
        let price = self.settlements[idx].price_for_good(good);
        if self.player.gold < price {
            return false;
        }
        self.player.gold -= price;
        self.player.cargo[good.index()] += 1;
        self.player.grain = self.player.cargo[TradeGood::Grain.index()];
        true
    }

    pub fn sell_good_at_nearby_settlement(&mut self, good: TradeGood) -> bool {
        let Some(idx) = self.nearby_friendly_settlement() else {
            return false;
        };
        if self.player.cargo[good.index()] <= 0 {
            return false;
        }
        let price = self.settlements[idx].price_for_good(good);
        self.player.cargo[good.index()] -= 1;
        self.player.grain = self.player.cargo[TradeGood::Grain.index()];
        self.player.gold += price;
        true
    }

    /// Claims any completed quest (or delivers required goods if standing at target settlement).
    pub fn try_claim_quest(&mut self, quest_idx: usize) -> bool {
        if quest_idx >= self.quests.len() || self.quests[quest_idx].completed {
            return false;
        }
        let can_claim = match &self.quests[quest_idx].kind {
            QuestKind::DeliverGoods {
                good,
                amount,
                target_settlement,
            } => {
                let at_target = self
                    .nearby_friendly_settlement()
                    .map_or(false, |i| self.settlements[i].name == *target_settlement);
                at_target && self.player.cargo[good.index()] >= *amount
            }
            _ => self.quests[quest_idx].is_ready_to_claim(),
        };
        if !can_claim {
            return false;
        }
        if let QuestKind::DeliverGoods { good, amount, .. } = &self.quests[quest_idx].kind {
            self.player.cargo[good.index()] -= *amount;
            self.player.grain = self.player.cargo[TradeGood::Grain.index()];
        }
        let reward_gold = self.quests[quest_idx].reward_gold;
        let reward_xp = self.quests[quest_idx].reward_xp;
        let title_ru = self.quests[quest_idx].title_ru.clone();
        self.quests[quest_idx].completed = true;
        self.player.gold += reward_gold;
        let gained = self.player.character.grant_xp(reward_xp);
        if gained > 0 {
            self.sync_hero_max_hp();
        }
        self.events.push(WorldEvent::QuestCompleted {
            title_ru,
            reward_gold,
        });
        true
    }

    pub fn complete_dungeon(&mut self, cleared: bool, hero_hp_left: f32) {
        self.pending_dungeon = false;
        self.encounter_cooldown = 2.5;
        self.sync_hero_max_hp();
        if cleared {
            self.player.hero_hp = hero_hp_left.clamp(35.0, self.player.hero_max_hp);
            if self.active_dungeon_idx == 1 {
                if !self.flame_shard_claimed {
                    self.flame_shard_claimed = true;
                    self.events.push(WorldEvent::FlameShardClaimed);
                }
            } else if self.shard.claim_from_dungeon() {
                self.events.push(WorldEvent::ShardClaimed);
            }
            let gained = self.player.character.grant_xp(140);
            if gained > 0 {
                self.sync_hero_max_hp();
                self.events.push(WorldEvent::LeveledUp {
                    new_level: self.player.character.level,
                });
            }
            let loot = roll_battle_loot(
                self.day as u64 * 31 + 777 + self.active_dungeon_idx as u64 * 55,
                3,
                2,
            );
            self.pending_loot.extend(loot);
        } else {
            self.player.hero_hp = hero_hp_left.clamp(35.0, self.player.hero_max_hp);
            self.player.pos = [-12.0, -5.0];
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

    pub fn recruit_troop_type(&mut self, kind: TroopType) -> bool {
        if self.nearby_friendly_settlement().is_none() {
            return false;
        }
        let cost = kind.stats().recruit_cost;
        if self.player.gold < cost || self.player.roster.total() >= self.player.character.max_army_size() {
            return false;
        }
        self.player.gold -= cost;
        self.player.roster.add(kind, 1);
        self.sync_roster_summary();
        true
    }

    pub fn upgrade_troop_type(&mut self, from: TroopType) -> Option<TroopType> {
        if self.nearby_friendly_settlement().is_none() {
            return None;
        }
        let cost = from.stats().upgrade_cost;
        if cost <= 0 || self.player.gold < cost {
            return None;
        }
        let (promoted, _) = self.player.roster.upgrade_one(from)?;
        self.player.gold -= cost;
        self.sync_roster_summary();
        Some(promoted)
    }

    pub fn sync_roster_summary(&mut self) {
        self.player.vanguard = self.player.roster.group_count(0);
        self.player.skirmishers = self.player.roster.group_count(1) + self.player.roster.group_count(2);
    }

    pub fn recruit_at_nearby_settlement(&mut self) -> bool {
        let Some(idx) = self.nearby_friendly_settlement() else {
            return false;
        };
        let cost = self.settlements[idx].recruit_cost;
        let max_cap = self.player.character.max_army_size();
        if self.player.gold < cost || self.player.roster.total() >= max_cap {
            return false;
        }
        self.player.gold -= cost;
        self.player.roster.add(TroopType::Shieldbearer, 1);
        self.player.roster.add(TroopType::Spearman, 1);
        self.sync_roster_summary();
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

    /// Hire a named Tavern Companion (requires being near any friendly/neutral settlement).
    pub fn hire_companion(&mut self, idx: usize) -> bool {
        if self.nearby_any_settlement().is_none() {
            return false;
        }
        let Some(c) = self.companions.get_mut(idx) else {
            return false;
        };
        if c.hired || self.player.gold < c.hire_cost {
            return false;
        }
        self.player.gold -= c.hire_cost;
        c.hired = true;
        true
    }

    pub fn pay_tribute(&mut self, state: StateId) -> bool {
        if self.player.gold < 80 {
            return false;
        }
        self.player.gold -= 80;
        self.diplomacy.adjust_rep(state, 20);
        true
    }

    /// Solid world-map collision: blocks walking into deep river water (outside bridges),
    /// steep alpine mountains, or clipping through castle/city keeps!
    pub fn is_blocked_world_pos(&self, x: f32, z: f32) -> bool {
        if x.abs() > WORLD_HALF_X - 2.0 || z.abs() > WORLD_HALF_Z - 2.0 {
            return true;
        }
        let h = world_terrain_height(x, z);
        if h < -0.22 && !is_on_bridge(x, z) {
            return true;
        }
        if h > 5.0 {
            return true;
        }
        for s in &self.settlements {
            let keep_r = match s.kind {
                SettlementKind::City | SettlementKind::Fortress => 2.6,
                SettlementKind::Village => 1.7,
            };
            if (x - s.pos[0]).hypot(z - s.pos[1]) < keep_r {
                return true;
            }
        }
        false
    }

    pub fn nearby_any_settlement(&self) -> Option<usize> {
        self.settlements.iter().enumerate().find_map(|(idx, s)| {
            let dist = (s.pos[0] - self.player.pos[0]).hypot(s.pos[1] - self.player.pos[1]);
            (dist <= 6.5).then_some(idx)
        })
    }

    pub fn gift_grain_supplies(&mut self, state: StateId) -> bool {
        let g_idx = TradeGood::Grain.index();
        if self.player.cargo[g_idx] < 3 {
            return false;
        }
        self.player.cargo[g_idx] -= 3;
        self.player.grain = self.player.cargo[g_idx];
        self.diplomacy.adjust_rep(state, 15);
        true
    }

    pub fn pledge_vassalage(&mut self, state: StateId) -> bool {
        if self.diplomacy.rep(state) < 20 || self.diplomacy.sworn_faction == Some(state) {
            return false;
        }
        self.diplomacy.sworn_faction = Some(state);
        self.diplomacy.adjust_rep(state, 15);
        self.player.gold += 100;
        true
    }

    /// Initiate a 3D Fortress/City Siege against an enemy settlement!
    pub fn start_siege(&mut self, settlement_idx: usize) -> bool {
        let Some(s) = self.settlements.get(settlement_idx) else {
            return false;
        };
        let player_faction = self.diplomacy.sworn_faction.unwrap_or(StateId::KingdomOfSolis);
        if s.owner == player_faction {
            return false;
        }
        let (vanguard, skirmishers) = match s.kind {
            SettlementKind::City => (9, 7),
            SettlementKind::Fortress => (7, 6),
            SettlementKind::Village => (5, 4),
        };
        let s_name = s.name.clone();
        let biome = BattleBiome::from_world_pos(s.pos[0], s.pos[1]);
        self.pending_encounter = Some(PendingEncounter {
            warband_id: EntityId(5000 + settlement_idx as u64),
            enemy_vanguard: vanguard,
            enemy_skirmishers: skirmishers,
            is_colossus: false,
            siege_settlement_idx: Some(settlement_idx),
            biome,
        });
        self.events.push(WorldEvent::EncounterStarted {
            warband_name: format!("Siege of {s_name}"),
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
                for q in &mut self.quests {
                    if let QuestKind::DefeatWarband { current_kills, .. } = &mut q.kind {
                        *current_kills += 1;
                    }
                }
            } else if self.storm_hunter.id == outcome.warband_id {
                self.storm_hunter.alive = false;
                self.storm_hunter.respawn_timer = 26.0;
                self.player.gold += 80;
            } else if self.world_monster.id == outcome.warband_id {
                self.world_monster.alive = false;
                self.world_monster.respawn_timer = 90.0;
                self.player.gold += 220;
                if !self.earth_shard_claimed {
                    self.earth_shard_claimed = true;
                    self.sync_hero_max_hp();
                    self.events.push(WorldEvent::EarthShardClaimed);
                }
                for q in &mut self.quests {
                    if let QuestKind::SlayWorldMonster { slain, .. } = &mut q.kind {
                        *slain = true;
                    }
                }
            } else if outcome.warband_id.0 >= 5000 {
                let s_idx = (outcome.warband_id.0 - 5000) as usize;
                let new_owner = self.diplomacy.sworn_faction.unwrap_or(StateId::KingdomOfSolis);
                if let Some(s) = self.settlements.get_mut(s_idx) {
                    let old_owner = s.owner;
                    s.owner = new_owner;
                    let captured_name = s.name.clone();
                    self.diplomacy.settlements_captured += 1;
                    self.diplomacy.adjust_rep(new_owner, 20);
                    self.diplomacy.adjust_rep(old_owner, -25);
                    self.player.gold += 250;
                    let extra_loot = roll_battle_loot(
                        self.day as u64 * 131 + s_idx as u64 * 37,
                        2,
                        2,
                    );
                    self.pending_loot.extend(extra_loot);
                    self.events.push(WorldEvent::SettlementCaptured {
                        settlement_name: captured_name,
                        new_owner,
                    });
                }
            } else if outcome.warband_id.0 >= 7000 {
                if let Some(lord) = self.ai_lords.iter_mut().find(|l| l.id == outcome.warband_id) {
                    lord.alive = false;
                    lord.respawn_timer = 35.0;
                    self.player.gold += 160;
                }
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
            let wages = self.player.roster.total_daily_wages().min(self.player.gold);
            if wages > 0 {
                self.player.gold -= wages;
                self.events.push(WorldEvent::WagesPaid { amount: wages });
            }
        }

        // 1. Player party movement with solid collision (sliding along rivers, mountains, castles!)
        let len = move_x.hypot(move_z);
        if len > 0.001 {
            let nx = move_x / len;
            let nz = move_z / len;
            let step_x = nx * self.player.speed * sim_dt;
            let step_z = nz * self.player.speed * sim_dt;
            let cand_x = (self.player.pos[0] + step_x).clamp(-WORLD_HALF_X, WORLD_HALF_X);
            let cand_z = (self.player.pos[1] + step_z).clamp(-WORLD_HALF_Z, WORLD_HALF_Z);
            if !self.is_blocked_world_pos(cand_x, cand_z) {
                self.player.pos = [cand_x, cand_z];
            } else if !self.is_blocked_world_pos(cand_x, self.player.pos[1]) {
                self.player.pos[0] = cand_x;
            } else if !self.is_blocked_world_pos(self.player.pos[0], cand_z) {
                self.player.pos[1] = cand_z;
            }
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
                is_colossus: false,
                siege_settlement_idx: None,
                biome: BattleBiome::from_world_pos(self.player.pos[0], self.player.pos[1]),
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
                    is_colossus: false,
                    siege_settlement_idx: None,
                    biome: BattleBiome::from_world_pos(self.player.pos[0], self.player.pos[1]),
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
                self.storm_hunter.pos = [18.0, -9.0];
                self.events.push(WorldEvent::StormHuntersSpawned);
            }
        }

        // 5. Roaming World Monster (Stone Colossus patrolling central basin)
        if self.world_monster.alive {
            let mdx = self.player.pos[0] - self.world_monster.pos[0];
            let mdz = self.player.pos[1] - self.world_monster.pos[1];
            let mdist = mdx.hypot(mdz);
            if mdist <= 2.2 && self.encounter_cooldown <= 0.0 && !player_in_city {
                self.pending_encounter = Some(PendingEncounter {
                    warband_id: self.world_monster.id,
                    enemy_vanguard: self.world_monster.vanguard,
                    enemy_skirmishers: self.world_monster.skirmishers,
                    is_colossus: true,
                    siege_settlement_idx: None,
                    biome: BattleBiome::from_world_pos(self.player.pos[0], self.player.pos[1]),
                });
                self.events.push(WorldEvent::EncounterStarted {
                    warband_name: self.world_monster.name.clone(),
                });
                return;
            }
            let monster_pts: [[f32; 2]; 3] = [[12.0, -24.0], [15.0, 9.0], [-4.0, -16.0]];
            let pt = monster_pts[self.world_monster.patrol_target_idx % monster_pts.len()];
            if (pt[0] - self.world_monster.pos[0]).hypot(pt[1] - self.world_monster.pos[1]) <= 1.2 {
                self.world_monster.patrol_target_idx =
                    (self.world_monster.patrol_target_idx + 1) % monster_pts.len();
            }
            let target = monster_pts[self.world_monster.patrol_target_idx % monster_pts.len()];
            let tdx = target[0] - self.world_monster.pos[0];
            let tdz = target[1] - self.world_monster.pos[1];
            let tdist = tdx.hypot(tdz);
            if tdist > 0.2 {
                self.world_monster.pos[0] += (tdx / tdist) * self.world_monster.speed * sim_dt;
                self.world_monster.pos[1] += (tdz / tdist) * self.world_monster.speed * sim_dt;
                self.world_monster.yaw = tdx.atan2(tdz);
            }
        }

        // 6. Autonomous AI Lords (march on enemy forts, clash with rival lords, capture fortresses!)
        let player_faction = self.diplomacy.sworn_faction.unwrap_or(StateId::KingdomOfSolis);
        for i in 0..self.ai_lords.len() {
            if !self.ai_lords[i].alive {
                self.ai_lords[i].respawn_timer -= sim_dt;
                if self.ai_lords[i].respawn_timer <= 0.0 {
                    self.ai_lords[i].alive = true;
                    self.ai_lords[i].troops = 14;
                    self.ai_lords[i].pos = if self.ai_lords[i].faction == StateId::KingdomOfSolis {
                        [-18.0, -5.0]
                    } else {
                        [22.0, 10.0]
                    };
                }
                continue;
            }

            // Pick an enemy settlement if current target is already owned by lord's faction
            let lord_faction = self.ai_lords[i].faction;
            let cur_target = self.ai_lords[i].target_settlement_idx;
            if cur_target >= self.settlements.len()
                || self.settlements[cur_target].owner == lord_faction
            {
                if let Some(new_idx) = self
                    .settlements
                    .iter()
                    .position(|s| s.owner != lord_faction)
                {
                    self.ai_lords[i].target_settlement_idx = new_idx;
                }
            }

            let t_idx = self.ai_lords[i].target_settlement_idx.min(self.settlements.len() - 1);
            let t_pos = self.settlements[t_idx].pos;
            let lpos = self.ai_lords[i].pos;
            let dx = t_pos[0] - lpos[0];
            let dz = t_pos[1] - lpos[1];
            let dist = dx.hypot(dz);

            if dist <= 1.8 && self.settlements[t_idx].owner != lord_faction {
                // Autonomous fortress/settlement capture by AI Lord!
                self.settlements[t_idx].owner = lord_faction;
                let sname = self.settlements[t_idx].name.clone();
                self.ai_lords[i].troops = self.ai_lords[i].troops.saturating_sub(3).max(8);
                self.events.push(WorldEvent::SettlementCaptured {
                    settlement_name: sname,
                    new_owner: lord_faction,
                });
            } else if dist > 0.2 {
                let spd = self.ai_lords[i].speed;
                self.ai_lords[i].pos[0] += (dx / dist) * spd * sim_dt;
                self.ai_lords[i].pos[1] += (dz / dist) * spd * sim_dt;
                self.ai_lords[i].yaw = dx.atan2(dz);
            }

            // Player engagement with hostile AI Lord
            if lord_faction != player_faction && !player_in_city && self.encounter_cooldown <= 0.0 {
                let pd = (self.player.pos[0] - self.ai_lords[i].pos[0])
                    .hypot(self.player.pos[1] - self.ai_lords[i].pos[1]);
                if pd <= 2.1 {
                    let tr = self.ai_lords[i].troops;
                    self.pending_encounter = Some(PendingEncounter {
                        warband_id: self.ai_lords[i].id,
                        enemy_vanguard: (tr / 2).max(4),
                        enemy_skirmishers: (tr - tr / 2).max(3),
                        is_colossus: false,
                        siege_settlement_idx: None,
                        biome: BattleBiome::from_world_pos(self.player.pos[0], self.player.pos[1]),
                    });
                    self.events.push(WorldEvent::EncounterStarted {
                        warband_name: self.ai_lords[i].name_en.clone(),
                    });
                    return;
                }
            }
        }

        // Lord-vs-Lord skirmish check
        if self.ai_lords.len() >= 2 && self.ai_lords[0].alive && self.ai_lords[1].alive {
            let d = (self.ai_lords[0].pos[0] - self.ai_lords[1].pos[0])
                .hypot(self.ai_lords[0].pos[1] - self.ai_lords[1].pos[1]);
            if d <= 2.4 {
                let (win_i, lose_i) = if self.ai_lords[0].troops >= self.ai_lords[1].troops {
                    (0, 1)
                } else {
                    (1, 0)
                };
                self.ai_lords[lose_i].alive = false;
                self.ai_lords[lose_i].respawn_timer = 28.0;
                self.ai_lords[win_i].troops = self.ai_lords[win_i].troops.saturating_sub(3).max(8);
                let winner_ru = self.ai_lords[win_i].name_ru.clone();
                let loser_ru = self.ai_lords[lose_i].name_ru.clone();
                self.events.push(WorldEvent::LordSkirmish { winner_ru, loser_ru });
            }
        }

        // 7. Interactive Titan Quest World Shrines & Treasure Ruins!
        for i in 0..self.pois.len() {
            if self.pois[i].claimed {
                continue;
            }
            let ppos = self.pois[i].pos;
            if (self.player.pos[0] - ppos[0]).hypot(self.player.pos[1] - ppos[1]) <= 3.0 {
                self.pois[i].claimed = true;
                let kind = self.pois[i].kind;
                let name_ru = self.pois[i].name_ru.clone();
                let name_en = self.pois[i].name_en.clone();
                match kind {
                    PoiKind::HealingFont => {
                        self.player.hero_hp = self.player.hero_max_hp;
                    }
                    PoiKind::ExperienceShrine => {
                        let lv = self.player.character.grant_xp(130);
                        if lv > 0 {
                            self.sync_hero_max_hp();
                            self.events.push(WorldEvent::LeveledUp {
                                new_level: self.player.character.level,
                            });
                        }
                    }
                    PoiKind::TreasureRuins => {
                        self.player.gold += 140;
                        let loot = roll_battle_loot(self.day as u64 * 43 + i as u64 * 19, 1, 2);
                        self.pending_loot.extend(loot);
                    }
                }
                self.events.push(WorldEvent::PoiActivated {
                    name_ru,
                    name_en,
                    kind,
                });
            }
        }
    }
}

pub fn initial_world_pois() -> Vec<WorldPoi> {
    vec![
        WorldPoi {
            id: 1,
            kind: PoiKind::HealingFont,
            name_ru: "Источник Исцеления Солиса".to_string(),
            name_en: "Solis Healing Font".to_string(),
            pos: [-26.0, -14.0],
            claimed: false,
        },
        WorldPoi {
            id: 2,
            kind: PoiKind::ExperienceShrine,
            name_ru: "Алтарь Мастерства".to_string(),
            name_en: "Shrine of Mastery".to_string(),
            pos: [-38.0, 18.0],
            claimed: false,
        },
        WorldPoi {
            id: 3,
            kind: PoiKind::TreasureRuins,
            name_ru: "Руины Древнего Храма (Тайник)".to_string(),
            name_en: "Ancient Temple Cache".to_string(),
            pos: [-16.0, 22.0],
            claimed: false,
        },
        WorldPoi {
            id: 4,
            kind: PoiKind::ExperienceShrine,
            name_ru: "Обелиск Забытых Богов".to_string(),
            name_en: "Obelisk of Forgotten Gods".to_string(),
            pos: [32.0, -4.0],
            claimed: false,
        },
        WorldPoi {
            id: 5,
            kind: PoiKind::TreasureRuins,
            name_ru: "Схрон Железного Доминиона".to_string(),
            name_en: "Dominion Relic Cache".to_string(),
            pos: [34.0, 26.0],
            claimed: false,
        },
        WorldPoi {
            id: 6,
            kind: PoiKind::HealingFont,
            name_ru: "Горный Источник Перевала".to_string(),
            name_en: "Highland Spring Font".to_string(),
            pos: [12.0, 36.0],
            claimed: false,
        },
    ]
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

    #[test]
    fn exile_lands_region_matches_mvp_0_1_spec() {
        let world = WorldMapSim::new();
        let cities = world.settlements.iter().filter(|s| s.kind == SettlementKind::City).count();
        let villages = world.settlements.iter().filter(|s| s.kind == SettlementKind::Village).count();
        let forts = world.settlements.iter().filter(|s| s.kind == SettlementKind::Fortress).count();
        assert_eq!(cities, 3);
        assert_eq!(villages, 6);
        assert_eq!(forts, 2);
        assert!(world.world_monster.alive);
        assert_eq!(world.quests.len(), 3);
    }

    #[test]
    fn siege_victory_captures_enemy_fortress_and_updates_diplomacy() {
        let mut world = WorldMapSim::new();
        // Find an Iron Dominion fortress (Ashen Keep)
        let idx = world
            .settlements
            .iter()
            .position(|s| s.owner == StateId::IronDominion && s.kind == SettlementKind::Fortress)
            .expect("dominion fortress");
        assert!(world.start_siege(idx));
        let enc = world.pending_encounter.expect("siege encounter");
        assert_eq!(enc.siege_settlement_idx, Some(idx));

        let gold_before = world.player.gold;
        world.apply_battle_outcome(BattleOutcome {
            warband_id: enc.warband_id,
            victory: true,
            retreated: false,
            hero_hp_left: 95.0,
            surviving_vanguard: 5,
            surviving_skirmishers: 4,
            enemy_vanguard_left: 0,
            enemy_skirmishers_left: 0,
        });
        assert_eq!(world.settlements[idx].owner, StateId::KingdomOfSolis);
        assert_eq!(world.diplomacy.settlements_captured, 1);
        assert!(world.player.gold >= gold_before + 300);
    }

    #[test]
    fn hero_origins_configure_distinct_loadouts_and_diplomacy() {
        let knight = WorldMapSim::new_with_origin(HeroOrigin::SolisKnight);
        let mage = WorldMapSim::new_with_origin(HeroOrigin::StormAcolyte);
        let captain = WorldMapSim::new_with_origin(HeroOrigin::FreeCaptain);

        assert_eq!(knight.diplomacy.sworn_faction, Some(StateId::KingdomOfSolis));
        assert_eq!(knight.player.roster.get(TroopType::VanguardKnight), 2);
        assert_eq!(mage.player.roster.get(TroopType::StormMage), 3);
        assert!(mage.player.character.equipped_shield.is_none());
        assert_eq!(captain.player.gold, 440);
        assert_eq!(captain.diplomacy.dominion_rep, 10);
    }

    #[test]
    fn tavern_companion_hiring_and_ai_lords_march() {
        let mut world = WorldMapSim::new();
        // Move player to Solhaven to hire Sir Roland
        world.player.pos = world.settlements[0].pos;
        world.player.gold = 300;
        assert!(world.hire_companion(0));
        assert!(world.companions[0].hired);
        assert_eq!(world.player.gold, 120);

        let start_pos = world.ai_lords[0].pos;
        world.step(1.0, 0.0, 0.0);
        assert_ne!(world.ai_lords[0].pos, start_pos);
    }

    #[test]
    fn world_collision_blocks_river_and_castle_keep_but_allows_bridge() {
        let world = WorldMapSim::new();
        // Deep river away from bridges is blocked
        let rx = world_river_x(-5.0);
        assert!(world.is_blocked_world_pos(rx, -5.0));
        // Stone bridge over the river is passable!
        let bx = world_river_x(WORLD_BRIDGE_ZS[1]);
        assert!(!world.is_blocked_world_pos(bx, WORLD_BRIDGE_ZS[1]));
        // Inside Solhaven castle keep is blocked
        let sol = world.settlements[0].pos;
        assert!(world.is_blocked_world_pos(sol[0], sol[1]));
    }
}
