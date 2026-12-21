//! Bevy 0.15.3 presentation layer for EYDORA Prototype E (Divine Legacy + Global Map + Battle):
//! - Global Map: 2 Cities, 1 Village, 2 States, Caravan, Enemy Warband, Sunken Sanctum, Storm Hunters
//! - Dungeon: Sunken Sanctum with 2 Sentinels + Storm Warden Mini-Boss (Lightning Nova telegraph)
//! - Unique Divine Shard: 4 canonical applications (Absorb / Forge Weapon / Bind to Army / Enshrine in Solhaven)
//!   with real combat modifiers and visible world-state consequences.
//! - Low-End First: single persistent Camera3d with Msaa::Off, Tonemapping::None, unlit vertex colors.

use bevy::{
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    window::{PresentMode, WindowResolution},
};
use eydora_content::GraphicsProfileConfig;
use eydora_core::EntityId;
use eydora_simulation::{
    character::Discipline,
    combat::{ActionKind, CombatEvent, Fighter, FighterInput},
    command::{
        CommandBattleSim, CommandEvent, Formation, SquadOrder, SquadRole, SquadSelection,
        UnitSide, FIELD_HALF_SIZE,
    },
    save::{SaveGame, DEFAULT_SAVE_PATH},
    shard::{
        DungeonSim, ShardApplication, ShardLocation, WorldClimateState, DUNGEON_HALF_X,
        DUNGEON_HALF_Z,
    },
    world_map::{
        BattleOutcome, PendingEncounter, SettlementKind, StateId, WorldEvent, WorldMapSim,
        WORLD_HALF_X, WORLD_HALF_Z,
    },
};

use crate::build_merged_box_mesh;

const FIXED_DT: f32 = 1.0 / 60.0;

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
enum CampaignScreen {
    #[default]
    Loading,
    WorldMap,
    TacticalBattle,
    Dungeon,
}

#[derive(Component)]
struct WorldSceneEntity;

#[derive(Component)]
struct BattleSceneEntity;

#[derive(Component)]
struct DungeonSceneEntity;

#[derive(Resource)]
struct CampaignState {
    world: WorldMapSim,
    active_encounter: Option<PendingEncounter>,
    battle: Option<CommandBattleSim>,
    dungeon: Option<DungeonSim>,
    accumulator: f32,
    battle_selection: SquadSelection,
    camera_yaw: f32,
    show_character_panel: bool,
    banner_text: String,
    banner_timer: f32,
}

#[derive(Resource)]
struct CampaignAssets {
    // Shared materials (unlit vertex colors -> 60-100 FPS on Intel UHD 610)
    normal_mat: Handle<StandardMaterial>,
    hit_flash_mat: Handle<StandardMaterial>,
    telegraph_mat: Handle<StandardMaterial>,
    stagger_mat: Handle<StandardMaterial>,
    routing_mat: Handle<StandardMaterial>,
    pulse_mat: Handle<StandardMaterial>,
    nova_warn_mat: Handle<StandardMaterial>,
    // World map miniatures
    world_ground_mesh: Handle<Mesh>,
    solis_city_mesh: Handle<Mesh>,
    solis_village_mesh: Handle<Mesh>,
    iron_city_mesh: Handle<Mesh>,
    sanctum_mesh: Handle<Mesh>,
    storm_spire_mesh: Handle<Mesh>,
    mountain_mesh: Handle<Mesh>,
    player_party_mesh: Handle<Mesh>,
    caravan_mesh: Handle<Mesh>,
    warband_mesh: Handle<Mesh>,
    storm_hunter_mesh: Handle<Mesh>,
    // Tactical battle & dungeon meshes
    battle_ground_mesh: Handle<Mesh>,
    dungeon_ground_mesh: Handle<Mesh>,
    hero_body_mesh: Handle<Mesh>,
    hero_sword_mesh: Handle<Mesh>,
    hero_storm_sword_mesh: Handle<Mesh>,
    hero_shield_mesh: Handle<Mesh>,
    ally_vanguard_mesh: Handle<Mesh>,
    ally_skirmisher_mesh: Handle<Mesh>,
    enemy_vanguard_mesh: Handle<Mesh>,
    enemy_skirmisher_mesh: Handle<Mesh>,
    boss_body_mesh: Handle<Mesh>,
    sentinel_body_mesh: Handle<Mesh>,
    banner0_mesh: Handle<Mesh>,
    banner1_mesh: Handle<Mesh>,
    pulse_ring_mesh: Handle<Mesh>,
}

// World map markers
#[derive(Component)]
struct PlayerPartyVisual;
#[derive(Component)]
struct CaravanVisual;
#[derive(Component)]
struct WarbandVisual;
#[derive(Component)]
struct StormHunterVisual;
#[derive(Component)]
struct SolhavenSpireVisual;
#[derive(Component)]
struct WorldHudLeft;
#[derive(Component)]
struct WorldHudRight;
#[derive(Component)]
struct WorldBannerText;
#[derive(Component)]
struct CharacterOverlayNode;
#[derive(Component)]
struct CharacterOverlayText;

// Battle & Dungeon shared markers
#[derive(Component)]
struct HeroRoot;
#[derive(Component)]
struct HeroBodyVisual;
#[derive(Component)]
struct HeroSwordPivot;
#[derive(Component)]
struct HeroShieldPivot;
#[derive(Component)]
struct UnitVisual {
    index: usize,
}
#[derive(Component)]
struct HoldBannerVisual {
    squad_id: usize,
}
#[derive(Component)]
struct PulseRingVisual;
#[derive(Component)]
struct BossNovaRingVisual;
#[derive(Component)]
struct DungeonEnemyRoot {
    id: EntityId,
    is_boss: bool,
}
#[derive(Component)]
struct DungeonEnemyBody {
    id: EntityId,
}
#[derive(Component)]
struct DungeonEnemySword {
    id: EntityId,
}
#[derive(Component)]
struct BattleHudHero;
#[derive(Component)]
struct BattleHudSquads;
#[derive(Component)]
struct BattleBannerText;
#[derive(Component)]
struct HpBarFill;
#[derive(Component)]
struct StaminaBarFill;
#[derive(Component)]
struct EnergyBarFill;

pub fn run_prototype_d() {
    let config = GraphicsProfileConfig::survival_default();

    App::new()
        .insert_resource(ClearColor(Color::srgb(0.44, 0.56, 0.68)))
        .insert_resource(CampaignState {
            world: WorldMapSim::new(),
            active_encounter: None,
            battle: None,
            dungeon: None,
            accumulator: 0.0,
            battle_selection: SquadSelection::All,
            camera_yaw: 0.0,
            show_character_panel: false,
            banner_text: "EYDORA MVP 0.1 — PRESS [I] FOR CHARACTER/GEAR, [F9/F10] SAVE/LOAD"
                .to_string(),
            banner_timer: 3.5,
        })
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "EYDORA — MVP 0.1 (Exile Lands: RPG, Squads, Shards & Save/Load)".into(),
                    resolution: WindowResolution::new(
                        config.default_window_width,
                        config.default_window_height,
                    ),
                    present_mode: PresentMode::AutoNoVsync,
                    ..default()
                }),
                ..default()
            }),
            FrameTimeDiagnosticsPlugin::default(),
        ))
        .init_state::<CampaignScreen>()
        .add_systems(Startup, setup_shared_camera_and_assets)
        // World Map lifecycle
        .add_systems(OnEnter(CampaignScreen::WorldMap), spawn_world_map_scene)
        .add_systems(
            OnExit(CampaignScreen::WorldMap),
            despawn_marked::<WorldSceneEntity>,
        )
        .add_systems(
            Update,
            (
                update_world_map_sim,
                sync_world_map_visuals,
                update_world_camera,
                update_world_hud,
            )
                .chain()
                .run_if(in_state(CampaignScreen::WorldMap)),
        )
        // Tactical Battle lifecycle
        .add_systems(
            OnEnter(CampaignScreen::TacticalBattle),
            spawn_tactical_battle_scene,
        )
        .add_systems(
            OnExit(CampaignScreen::TacticalBattle),
            despawn_marked::<BattleSceneEntity>,
        )
        .add_systems(
            Update,
            (
                handle_battle_orders_and_exit,
                step_tactical_battle_sim,
                sync_battle_hero,
                sync_battle_units_and_banners,
                update_battle_camera,
                update_battle_hud,
            )
                .chain()
                .run_if(in_state(CampaignScreen::TacticalBattle)),
        )
        // Dungeon lifecycle
        .add_systems(OnEnter(CampaignScreen::Dungeon), spawn_dungeon_scene)
        .add_systems(
            OnExit(CampaignScreen::Dungeon),
            despawn_marked::<DungeonSceneEntity>,
        )
        .add_systems(
            Update,
            (
                handle_dungeon_exit,
                step_dungeon_sim,
                sync_dungeon_visuals,
                update_dungeon_camera,
                update_dungeon_hud,
            )
                .chain()
                .run_if(in_state(CampaignScreen::Dungeon)),
        )
        .run();
}

fn despawn_marked<M: Component>(mut commands: Commands, q: Query<Entity, With<M>>) {
    for entity in &q {
        commands.entity(entity).despawn_recursive();
    }
}

fn setup_shared_camera_and_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut next_state: ResMut<NextState<CampaignScreen>>,
) {
    // Persistent Low-End First camera (never recreated across scene transitions!)
    commands.spawn((
        Camera3d::default(),
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
        Transform::from_xyz(-10.0, 18.0, -20.0).looking_at(Vec3::new(-10.0, 0.0, -5.0), Vec3::Y),
    ));

    let normal_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        ..default()
    });
    let hit_flash_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.35, 0.28),
        unlit: true,
        ..default()
    });
    let telegraph_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.74, 0.16),
        unlit: true,
        ..default()
    });
    let stagger_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.80, 0.62, 1.0),
        unlit: true,
        ..default()
    });
    let routing_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.90, 0.45),
        unlit: true,
        ..default()
    });
    let pulse_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.26, 0.88, 1.0, 0.85),
        unlit: true,
        ..default()
    });
    let nova_warn_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.56, 0.12, 0.88),
        unlit: true,
        ..default()
    });

    // World map terrain
    let world_ground_mesh = meshes.add(build_merged_box_mesh(&[
        (
            Vec3::new(-WORLD_HALF_X * 0.55, -0.30, 0.0),
            Vec3::new(WORLD_HALF_X * 1.15, 0.4, WORLD_HALF_Z * 2.4),
            [0.24, 0.38, 0.20, 1.0],
        ),
        (
            Vec3::new(WORLD_HALF_X * 0.55, -0.30, 0.0),
            Vec3::new(WORLD_HALF_X * 1.15, 0.4, WORLD_HALF_Z * 2.4),
            [0.32, 0.29, 0.24, 1.0],
        ),
        (
            Vec3::new(1.5, -0.18, 0.0),
            Vec3::new(2.2, 0.22, WORLD_HALF_Z * 2.2),
            [0.18, 0.42, 0.62, 1.0],
        ),
        (
            Vec3::new(1.5, -0.02, 1.0),
            Vec3::new(3.2, 0.14, 2.6),
            [0.54, 0.50, 0.44, 1.0],
        ),
        (
            Vec3::new(-8.2, -0.06, -7.5),
            Vec3::new(12.0, 0.06, 1.1),
            [0.52, 0.44, 0.30, 1.0],
        ),
    ]));

    let solis_city_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.65, 0.0), Vec3::new(3.4, 1.3, 3.4), [0.64, 0.62, 0.56, 1.0]),
        (Vec3::new(0.0, 1.85, 0.0), Vec3::new(1.5, 1.8, 1.5), [0.74, 0.72, 0.66, 1.0]),
        (Vec3::new(0.0, 2.95, 0.0), Vec3::new(1.7, 0.55, 1.7), [0.18, 0.42, 0.80, 1.0]),
        (Vec3::new(0.0, 3.65, 0.0), Vec3::new(0.14, 1.0, 0.14), [0.90, 0.74, 0.24, 1.0]),
    ]));

    let storm_spire_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 4.6, 0.0), Vec3::new(0.55, 2.4, 0.55), [0.22, 0.85, 1.0, 1.0]),
        (Vec3::new(0.0, 6.1, 0.0), Vec3::new(0.95, 0.55, 0.95), [0.75, 0.96, 1.0, 1.0]),
    ]));

    let solis_village_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.04, 0.0), Vec3::new(3.2, 0.08, 3.2), [0.72, 0.62, 0.26, 1.0]),
        (Vec3::new(-0.7, 0.45, -0.5), Vec3::new(0.95, 0.8, 0.85), [0.58, 0.44, 0.30, 1.0]),
        (Vec3::new(-0.7, 0.98, -0.5), Vec3::new(1.1, 0.32, 1.0), [0.68, 0.30, 0.18, 1.0]),
        (Vec3::new(0.8, 0.42, 0.6), Vec3::new(0.85, 0.75, 0.80), [0.56, 0.42, 0.28, 1.0]),
        (Vec3::new(0.8, 0.92, 0.6), Vec3::new(1.0, 0.30, 0.95), [0.22, 0.46, 0.74, 1.0]),
    ]));

    let iron_city_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.75, 0.0), Vec3::new(3.6, 1.5, 3.6), [0.26, 0.24, 0.26, 1.0]),
        (Vec3::new(0.0, 2.1, 0.0), Vec3::new(1.6, 2.0, 1.6), [0.20, 0.18, 0.20, 1.0]),
        (Vec3::new(0.0, 3.25, 0.0), Vec3::new(1.8, 0.55, 1.8), [0.64, 0.16, 0.14, 1.0]),
        (Vec3::new(0.0, 3.95, 0.0), Vec3::new(0.16, 1.0, 0.16), [0.85, 0.22, 0.18, 1.0]),
    ]));

    // Sunken Sanctum dungeon landmark with glowing cyan crystal obelisk
    let sanctum_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.35, 0.0), Vec3::new(3.2, 0.7, 3.2), [0.26, 0.28, 0.34, 1.0]),
        (Vec3::new(-1.1, 1.35, -1.1), Vec3::new(0.55, 2.0, 0.55), [0.34, 0.36, 0.42, 1.0]),
        (Vec3::new(1.1, 1.35, -1.1), Vec3::new(0.55, 2.0, 0.55), [0.34, 0.36, 0.42, 1.0]),
        (Vec3::new(0.0, 2.2, 0.0), Vec3::new(0.75, 2.8, 0.75), [0.22, 0.86, 1.0, 1.0]),
    ]));

    let mountain_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 1.1, 0.0), Vec3::new(3.4, 2.2, 3.4), [0.38, 0.37, 0.36, 1.0]),
        (Vec3::new(0.0, 2.6, 0.0), Vec3::new(2.0, 1.4, 2.0), [0.46, 0.45, 0.44, 1.0]),
        (Vec3::new(0.0, 3.5, 0.0), Vec3::new(1.0, 0.7, 1.0), [0.82, 0.84, 0.88, 1.0]),
    ]));

    let player_party_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.45, 0.0), Vec3::new(0.85, 0.9, 0.85), [0.20, 0.44, 0.82, 1.0]),
        (Vec3::new(0.0, 1.15, 0.0), Vec3::new(0.46, 0.50, 0.46), [0.90, 0.74, 0.24, 1.0]),
        (Vec3::new(0.0, 1.9, -0.1), Vec3::new(0.10, 1.4, 0.10), [0.50, 0.36, 0.20, 1.0]),
        (Vec3::new(0.35, 2.35, -0.1), Vec3::new(0.65, 0.42, 0.08), [0.20, 0.48, 0.92, 1.0]),
    ]));

    let caravan_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.35, 0.0), Vec3::new(0.95, 0.45, 1.45), [0.52, 0.34, 0.18, 1.0]),
        (Vec3::new(0.0, 0.85, 0.0), Vec3::new(0.88, 0.65, 1.25), [0.90, 0.86, 0.74, 1.0]),
    ]));

    let warband_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.48, 0.0), Vec3::new(1.0, 0.96, 1.0), [0.58, 0.14, 0.14, 1.0]),
        (Vec3::new(0.0, 1.22, 0.0), Vec3::new(0.50, 0.52, 0.50), [0.26, 0.24, 0.26, 1.0]),
        (Vec3::new(0.0, 1.95, -0.1), Vec3::new(0.10, 1.4, 0.10), [0.32, 0.22, 0.18, 1.0]),
        (Vec3::new(0.35, 2.40, -0.1), Vec3::new(0.68, 0.44, 0.08), [0.84, 0.18, 0.16, 1.0]),
    ]));

    let storm_hunter_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.50, 0.0), Vec3::new(1.0, 1.0, 1.0), [0.46, 0.14, 0.64, 1.0]),
        (Vec3::new(0.0, 1.25, 0.0), Vec3::new(0.52, 0.52, 0.52), [0.24, 0.84, 1.0, 1.0]),
        (Vec3::new(0.0, 2.0, -0.1), Vec3::new(0.10, 1.5, 0.10), [0.30, 0.24, 0.36, 1.0]),
        (Vec3::new(0.38, 2.45, -0.1), Vec3::new(0.70, 0.46, 0.08), [0.76, 0.24, 0.96, 1.0]),
    ]));

    // Battle & Dungeon meshes
    let battle_ground_mesh = meshes.add(build_merged_box_mesh(&[
        (
            Vec3::new(0.0, -0.25, 0.0),
            Vec3::new(FIELD_HALF_SIZE * 2.4, 0.4, FIELD_HALF_SIZE * 2.4),
            [0.24, 0.33, 0.20, 1.0],
        ),
        (
            Vec3::new(0.0, -0.02, 0.0),
            Vec3::new(10.0, 0.06, FIELD_HALF_SIZE * 2.0),
            [0.39, 0.35, 0.27, 1.0],
        ),
    ]));

    let dungeon_ground_mesh = meshes.add(build_merged_box_mesh(&[
        // Dark stone floor
        (
            Vec3::new(0.0, -0.25, 0.0),
            Vec3::new(DUNGEON_HALF_X * 2.2, 0.4, DUNGEON_HALF_Z * 2.2),
            [0.18, 0.20, 0.25, 1.0],
        ),
        // Central rune carpet
        (
            Vec3::new(0.0, -0.02, 0.0),
            Vec3::new(4.0, 0.06, DUNGEON_HALF_Z * 1.8),
            [0.14, 0.34, 0.44, 1.0],
        ),
        // North Storm Altar pedestal + glowing Shard crystal
        (
            Vec3::new(0.0, 0.55, DUNGEON_HALF_Z - 1.4),
            Vec3::new(4.2, 1.1, 2.4),
            [0.26, 0.28, 0.34, 1.0],
        ),
        (
            Vec3::new(0.0, 2.0, DUNGEON_HALF_Z - 1.4),
            Vec3::new(0.75, 1.9, 0.75),
            [0.24, 0.90, 1.0, 1.0],
        ),
        // Left & right walls
        (
            Vec3::new(-DUNGEON_HALF_X - 0.8, 2.0, 0.0),
            Vec3::new(1.2, 4.2, DUNGEON_HALF_Z * 2.2),
            [0.22, 0.23, 0.28, 1.0],
        ),
        (
            Vec3::new(DUNGEON_HALF_X + 0.8, 2.0, 0.0),
            Vec3::new(1.2, 4.2, DUNGEON_HALF_Z * 2.2),
            [0.22, 0.23, 0.28, 1.0],
        ),
    ]));

    let hero_body_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.38, 0.0), Vec3::new(0.46, 0.76, 0.32), [0.16, 0.16, 0.18, 1.0]),
        (Vec3::new(0.0, 1.08, 0.0), Vec3::new(0.60, 0.68, 0.38), [0.22, 0.42, 0.74, 1.0]),
        (Vec3::new(0.0, 1.36, 0.0), Vec3::new(0.74, 0.18, 0.40), [0.90, 0.72, 0.24, 1.0]),
        (Vec3::new(0.0, 1.62, 0.0), Vec3::new(0.34, 0.36, 0.34), [0.84, 0.68, 0.54, 1.0]),
        (Vec3::new(0.0, 0.96, -0.24), Vec3::new(0.48, 0.90, 0.08), [0.76, 0.16, 0.16, 1.0]),
    ]));
    let hero_sword_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.0, 0.12), Vec3::new(0.08, 0.08, 0.26), [0.36, 0.24, 0.14, 1.0]),
        (Vec3::new(0.0, 0.0, 0.26), Vec3::new(0.28, 0.08, 0.07), [0.86, 0.70, 0.24, 1.0]),
        (Vec3::new(0.0, 0.0, 0.84), Vec3::new(0.10, 0.05, 1.12), [0.86, 0.90, 0.95, 1.0]),
    ]));
    let hero_storm_sword_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.0, 0.12), Vec3::new(0.09, 0.09, 0.26), [0.24, 0.22, 0.34, 1.0]),
        (Vec3::new(0.0, 0.0, 0.26), Vec3::new(0.32, 0.09, 0.08), [0.92, 0.82, 0.32, 1.0]),
        (Vec3::new(0.0, 0.0, 0.90), Vec3::new(0.13, 0.06, 1.24), [0.26, 0.92, 1.0, 1.0]),
    ]));
    let hero_shield_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.58, 0.80, 0.10), [0.68, 0.18, 0.16, 1.0]),
        (Vec3::new(0.0, 0.0, 0.05), Vec3::new(0.24, 0.34, 0.06), [0.90, 0.74, 0.26, 1.0]),
    ]));

    let ally_vanguard_mesh = meshes.add(build_soldier_mesh(
        [0.20, 0.40, 0.78, 1.0],
        [0.64, 0.18, 0.16, 1.0],
        true,
    ));
    let ally_skirmisher_mesh = meshes.add(build_soldier_mesh(
        [0.16, 0.66, 0.62, 1.0],
        [0.24, 0.44, 0.46, 1.0],
        false,
    ));
    let enemy_vanguard_mesh = meshes.add(build_soldier_mesh(
        [0.52, 0.16, 0.16, 1.0],
        [0.24, 0.22, 0.24, 1.0],
        true,
    ));
    let enemy_skirmisher_mesh = meshes.add(build_soldier_mesh(
        [0.68, 0.30, 0.14, 1.0],
        [0.28, 0.24, 0.22, 1.0],
        false,
    ));

    // Storm Warden Mini-Boss (tall colossus with glowing storm core!)
    let boss_body_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.55, 0.0), Vec3::new(0.68, 1.10, 0.46), [0.16, 0.16, 0.22, 1.0]),
        (Vec3::new(0.0, 1.55, 0.0), Vec3::new(0.95, 0.96, 0.56), [0.22, 0.24, 0.34, 1.0]),
        (Vec3::new(0.0, 1.60, 0.30), Vec3::new(0.32, 0.38, 0.10), [0.26, 0.92, 1.0, 1.0]),
        (Vec3::new(0.0, 2.02, 0.0), Vec3::new(1.15, 0.26, 0.58), [0.84, 0.68, 0.24, 1.0]),
        (Vec3::new(0.0, 2.38, 0.0), Vec3::new(0.48, 0.50, 0.48), [0.30, 0.32, 0.42, 1.0]),
    ]));
    let sentinel_body_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.38, 0.0), Vec3::new(0.44, 0.76, 0.30), [0.20, 0.22, 0.28, 1.0]),
        (Vec3::new(0.0, 1.06, 0.0), Vec3::new(0.58, 0.66, 0.36), [0.26, 0.34, 0.44, 1.0]),
        (Vec3::new(0.0, 1.58, 0.0), Vec3::new(0.34, 0.34, 0.34), [0.24, 0.84, 0.96, 1.0]),
    ]));

    let banner0_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 1.4, 0.0), Vec3::new(0.10, 2.8, 0.10), [0.40, 0.28, 0.16, 1.0]),
        (Vec3::new(0.45, 2.35, 0.0), Vec3::new(0.85, 0.55, 0.08), [0.22, 0.48, 0.90, 1.0]),
    ]));
    let banner1_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 1.4, 0.0), Vec3::new(0.10, 2.8, 0.10), [0.40, 0.28, 0.16, 1.0]),
        (Vec3::new(0.45, 2.35, 0.0), Vec3::new(0.85, 0.55, 0.08), [0.18, 0.78, 0.72, 1.0]),
    ]));
    let pulse_ring_mesh = meshes.add(Torus::new(0.88, 1.0));

    commands.insert_resource(CampaignAssets {
        normal_mat,
        hit_flash_mat,
        telegraph_mat,
        stagger_mat,
        routing_mat,
        pulse_mat,
        nova_warn_mat,
        world_ground_mesh,
        solis_city_mesh,
        solis_village_mesh,
        iron_city_mesh,
        sanctum_mesh,
        storm_spire_mesh,
        mountain_mesh,
        player_party_mesh,
        caravan_mesh,
        warband_mesh,
        storm_hunter_mesh,
        battle_ground_mesh,
        dungeon_ground_mesh,
        hero_body_mesh,
        hero_sword_mesh,
        hero_storm_sword_mesh,
        hero_shield_mesh,
        ally_vanguard_mesh,
        ally_skirmisher_mesh,
        enemy_vanguard_mesh,
        enemy_skirmisher_mesh,
        boss_body_mesh,
        sentinel_body_mesh,
        banner0_mesh,
        banner1_mesh,
        pulse_ring_mesh,
    });

    next_state.set(CampaignScreen::WorldMap);
}

fn build_soldier_mesh(armor_color: [f32; 4], shield_color: [f32; 4], has_shield: bool) -> Mesh {
    let mut parts = vec![
        (Vec3::new(0.0, 0.36, 0.0), Vec3::new(0.40, 0.72, 0.28), [0.15, 0.14, 0.14, 1.0]),
        (Vec3::new(0.0, 1.02, 0.0), Vec3::new(0.50, 0.62, 0.32), armor_color),
        (Vec3::new(0.0, 1.50, 0.0), Vec3::new(0.30, 0.32, 0.30), [0.78, 0.64, 0.50, 1.0]),
        (Vec3::new(0.34, 1.06, 0.24), Vec3::new(0.07, 0.07, 1.35), [0.76, 0.78, 0.82, 1.0]),
    ];
    if has_shield {
        parts.push((
            Vec3::new(-0.34, 0.96, 0.22),
            Vec3::new(0.46, 0.74, 0.10),
            shield_color,
        ));
    } else {
        parts.push((
            Vec3::new(0.34, 1.12, 0.45),
            Vec3::new(0.06, 0.06, 1.95),
            [0.48, 0.36, 0.22, 1.0],
        ));
    }
    build_merged_box_mesh(&parts)
}

// ============================================================================
// WORLD MAP SCENE
// ============================================================================

fn spawn_world_map_scene(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    assets: Res<CampaignAssets>,
) {
    commands.spawn((
        Mesh3d(assets.world_ground_mesh.clone()),
        MeshMaterial3d(assets.normal_mat.clone()),
        Transform::default(),
        WorldSceneEntity,
    ));

    for (mx, mz) in [
        (-19.0, 10.0),
        (-13.0, 12.0),
        (19.0, -9.0),
        (20.0, 13.0),
        (-20.0, -13.0),
    ] {
        commands.spawn((
            Mesh3d(assets.mountain_mesh.clone()),
            MeshMaterial3d(assets.normal_mat.clone()),
            Transform::from_xyz(mx, 0.0, mz),
            WorldSceneEntity,
        ));
    }

    for s in &campaign.world.settlements {
        let mesh = match (s.owner, s.kind) {
            (StateId::KingdomOfSolis, SettlementKind::City) => assets.solis_city_mesh.clone(),
            (StateId::KingdomOfSolis, SettlementKind::Village) => assets.solis_village_mesh.clone(),
            (StateId::IronDominion, _) => assets.iron_city_mesh.clone(),
        };
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(assets.normal_mat.clone()),
            Transform::from_xyz(s.pos[0], 0.0, s.pos[1]),
            WorldSceneEntity,
        ));
    }

    // Glowing Storm Spire atop Solhaven (visible only when Shard is enshrined in Solhaven!)
    let sol_pos = campaign.world.settlements[0].pos;
    let spire_vis = if matches!(
        campaign.world.shard.location,
        ShardLocation::EnshrinedInCity { .. }
    ) {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    commands.spawn((
        Mesh3d(assets.storm_spire_mesh.clone()),
        MeshMaterial3d(assets.normal_mat.clone()),
        Transform::from_xyz(sol_pos[0], 0.0, sol_pos[1]),
        spire_vis,
        SolhavenSpireVisual,
        WorldSceneEntity,
    ));

    // Sunken Sanctum Dungeon Landmark
    let sp = campaign.world.sanctum_pos;
    commands.spawn((
        Mesh3d(assets.sanctum_mesh.clone()),
        MeshMaterial3d(assets.normal_mat.clone()),
        Transform::from_xyz(sp[0], 0.0, sp[1]),
        WorldSceneEntity,
    ));

    // Player party
    let p = &campaign.world.player;
    commands.spawn((
        Mesh3d(assets.player_party_mesh.clone()),
        MeshMaterial3d(assets.normal_mat.clone()),
        Transform::from_xyz(p.pos[0], 0.0, p.pos[1]),
        PlayerPartyVisual,
        WorldSceneEntity,
    ));

    // Caravan
    let c = &campaign.world.caravan;
    commands.spawn((
        Mesh3d(assets.caravan_mesh.clone()),
        MeshMaterial3d(assets.normal_mat.clone()),
        Transform::from_xyz(c.pos[0], 0.0, c.pos[1]),
        CaravanVisual,
        WorldSceneEntity,
    ));

    // Iron Vanguard Warband
    let w = &campaign.world.warband;
    commands.spawn((
        Mesh3d(assets.warband_mesh.clone()),
        MeshMaterial3d(assets.normal_mat.clone()),
        Transform::from_xyz(w.pos[0], 0.0, w.pos[1]),
        if w.alive {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        },
        WarbandVisual,
        WorldSceneEntity,
    ));

    // Storm Hunters (world consequence when Shard is awakened)
    let sh = &campaign.world.storm_hunter;
    commands.spawn((
        Mesh3d(assets.storm_hunter_mesh.clone()),
        MeshMaterial3d(assets.normal_mat.clone()),
        Transform::from_xyz(sh.pos[0], 0.0, sh.pos[1]),
        if sh.alive {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        },
        StormHunterVisual,
        WorldSceneEntity,
    ));

    // HUD — Left
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(10.0),
                left: Val::Px(10.0),
                padding: UiRect::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.84)),
            WorldSceneEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("EYDORA — GLOBAL MAP"),
                TextFont {
                    font_size: 13.5,
                    ..default()
                },
                TextColor(Color::srgb(0.94, 0.96, 0.99)),
                WorldHudLeft,
            ));
        });

    // HUD — Right
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(10.0),
                right: Val::Px(10.0),
                padding: UiRect::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.84)),
            WorldSceneEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("WORLD & SHARD"),
                TextFont {
                    font_size: 13.5,
                    ..default()
                },
                TextColor(Color::srgb(0.92, 0.95, 0.99)),
                WorldHudRight,
            ));
        });

    // Center Banner
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(12.0),
                left: Val::Percent(27.0),
                width: Val::Percent(46.0),
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.76)),
            WorldSceneEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new(""),
                TextFont {
                    font_size: 17.0,
                    ..default()
                },
                TextColor(Color::srgb(0.45, 0.92, 1.0)),
                WorldBannerText,
            ));
        });

    // Character & Inventory Overlay (toggled with [I])
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(130.0),
                left: Val::Percent(22.0),
                width: Val::Percent(56.0),
                padding: UiRect::all(Val::Px(14.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.05, 0.09, 0.93)),
            Visibility::Hidden,
            CharacterOverlayNode,
            WorldSceneEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("CHARACTER & INVENTORY"),
                TextFont {
                    font_size: 13.5,
                    ..default()
                },
                TextColor(Color::srgb(0.94, 0.96, 1.0)),
                CharacterOverlayText,
            ));
        });

    // Bottom legend
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(10.0),
                left: Val::Px(10.0),
                padding: UiRect::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.78)),
            WorldSceneEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new(
                    "MVP 0.1: WASD Move | [I] Character/Inventory | [7/8/9] Train Warrior/Stormbringer/Warlord | [G] Equip Best | [H] Heal Potion | [F9] Save | [F10] Load\n\
                     SETTLEMENT: [F1] Recruit [F2] Buy [F3] Sell [F4] Heal | SANCTUM: [E] Enter | SHARD: [F5] Absorb [F6] Forge [F7] Army [F8] Solhaven",
                ),
                TextFont {
                    font_size: 12.0,
                    ..default()
                },
                TextColor(Color::srgb(0.84, 0.89, 0.94)),
            ));
        });
}

fn update_world_map_sim(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut clear_color: ResMut<ClearColor>,
    mut campaign: ResMut<CampaignState>,
    mut next_state: ResMut<NextState<CampaignScreen>>,
) {
    let dt = time.delta_secs().min(0.05);
    if campaign.banner_timer > 0.0 {
        campaign.banner_timer = (campaign.banner_timer - dt).max(0.0);
    }

    // Dynamic world sky color reflecting Divine Shard world-state mutation!
    clear_color.0 = match campaign.world.shard.climate_state() {
        WorldClimateState::Calm => Color::srgb(0.44, 0.56, 0.68),
        WorldClimateState::StormAwakened => Color::srgb(0.18, 0.20, 0.34),
        WorldClimateState::SolisStormBlessed => Color::srgb(0.28, 0.56, 0.76),
    };

    if keys.just_pressed(KeyCode::Space) {
        campaign.world.paused = !campaign.world.paused;
    }
    if keys.just_pressed(KeyCode::Tab) {
        campaign.world.time_scale = if campaign.world.time_scale < 1.5 {
            2.0
        } else {
            1.0
        };
    }

    // MVP 0.1 Character Sheet, Disciplines, Equipment, Potions, Quick Save/Load
    if keys.just_pressed(KeyCode::KeyI) {
        campaign.show_character_panel = !campaign.show_character_panel;
    }
    if keys.just_pressed(KeyCode::Digit7)
        && campaign.world.player.character.train_discipline(Discipline::Warrior)
    {
        campaign.world.sync_hero_max_hp();
        let title = campaign.world.player.character.class_title();
        campaign.banner_text = format!("TRAINED WARRIOR! Class: {title}");
        campaign.banner_timer = 2.2;
    }
    if keys.just_pressed(KeyCode::Digit8)
        && campaign
            .world
            .player
            .character
            .train_discipline(Discipline::Stormbringer)
    {
        let title = campaign.world.player.character.class_title();
        campaign.banner_text = format!("TRAINED STORMBRINGER! Class: {title}");
        campaign.banner_timer = 2.2;
    }
    if keys.just_pressed(KeyCode::Digit9)
        && campaign.world.player.character.train_discipline(Discipline::Warlord)
    {
        let title = campaign.world.player.character.class_title();
        campaign.banner_text = format!("TRAINED WARLORD! Class: {title}");
        campaign.banner_timer = 2.2;
    }
    if keys.just_pressed(KeyCode::KeyG) {
        let swapped = campaign.world.player.character.equip_best_gear();
        campaign.world.sync_hero_max_hp();
        campaign.banner_text = if swapped > 0 {
            format!("EQUIPPED {swapped} STRONGER ITEM(S)!")
        } else {
            "ALREADY WEARING BEST GEAR".to_string()
        };
        campaign.banner_timer = 1.8;
    }
    if keys.just_pressed(KeyCode::KeyH) {
        if let Some((item_name, heal)) = campaign.world.player.character.consume_healing_item() {
            campaign.world.player.hero_hp =
                (campaign.world.player.hero_hp + heal).min(campaign.world.player.hero_max_hp);
            campaign.banner_text = format!("USED {item_name} (+{heal:.0} HP)");
        } else {
            campaign.banner_text = "NO HEALING POTIONS IN INVENTORY".to_string();
        }
        campaign.banner_timer = 1.6;
    }
    if keys.just_pressed(KeyCode::F9) {
        let save = SaveGame::from_world(&campaign.world);
        campaign.banner_text = match save.save_to_file(DEFAULT_SAVE_PATH) {
            Ok(()) => format!("GAME SAVED -> {DEFAULT_SAVE_PATH}"),
            Err(e) => format!("SAVE FAILED: {e}"),
        };
        campaign.banner_timer = 2.2;
    }
    if keys.just_pressed(KeyCode::F10) {
        campaign.banner_text = match SaveGame::load_from_file(DEFAULT_SAVE_PATH) {
            Ok(loaded) => {
                campaign.world = loaded.world;
                format!(
                    "GAME LOADED (Day {}, Lv.{})",
                    campaign.world.day, campaign.world.player.character.level
                )
            }
            Err(e) => format!("LOAD FAILED: {e}"),
        };
        campaign.banner_timer = 2.4;
    }

    // Enter Sunken Sanctum Dungeon when near the cyan ruin!
    if campaign.world.can_enter_dungeon()
        && (keys.just_pressed(KeyCode::KeyE) || keys.just_pressed(KeyCode::Enter))
    {
        let hp = campaign.world.player.hero_hp;
        campaign.world.pending_dungeon = true;
        campaign.dungeon = Some(DungeonSim::new(hp));
        campaign.accumulator = 0.0;
        campaign.camera_yaw = 0.0;
        campaign.banner_text = "SUNKEN SANCTUM — DEFEAT THE STORM WARDEN!".to_string();
        campaign.banner_timer = 2.6;
        next_state.set(CampaignScreen::Dungeon);
        return;
    }

    // Settlement actions
    if keys.just_pressed(KeyCode::F1) && campaign.world.recruit_at_nearby_settlement() {
        campaign.banner_text = "RECRUITED +1 VANGUARD, +1 SKIRMISHER".to_string();
        campaign.banner_timer = 1.6;
    }
    if keys.just_pressed(KeyCode::F2) && campaign.world.buy_grain_at_nearby_settlement() {
        campaign.banner_text = "BOUGHT 1 GRAIN".to_string();
        campaign.banner_timer = 1.2;
    }
    if keys.just_pressed(KeyCode::F3) && campaign.world.sell_grain_at_nearby_settlement() {
        campaign.banner_text = "SOLD 1 GRAIN!".to_string();
        campaign.banner_timer = 1.2;
    }
    if keys.just_pressed(KeyCode::F4) && campaign.world.rest_at_nearby_settlement() {
        campaign.banner_text = "HERO RESTED & HEALED".to_string();
        campaign.banner_timer = 1.4;
    }

    // 4 Canonical Divine Shard applications when CarriedByPlayer!
    if campaign.world.shard.location == ShardLocation::CarriedByPlayer {
        if keys.just_pressed(KeyCode::F5)
            && campaign
                .world
                .apply_shard_choice(ShardApplication::AbsorbIntoHero)
        {
            campaign.banner_text =
                "SHARD ABSORBED! STORM CALL UNLOCKED — STORM HUNTERS APPROACH!".to_string();
            campaign.banner_timer = 3.5;
        } else if keys.just_pressed(KeyCode::F6)
            && campaign
                .world
                .apply_shard_choice(ShardApplication::ForgeIntoWeapon)
        {
            campaign.banner_text =
                "STORMBLADE FORGED (+14 DMG)! STORM HUNTERS APPROACH!".to_string();
            campaign.banner_timer = 3.5;
        } else if keys.just_pressed(KeyCode::F7)
            && campaign
                .world
                .apply_shard_choice(ShardApplication::BindToArmy)
        {
            campaign.banner_text =
                "SHARD BOUND TO ARMY (+30% ATK, +25% SPD)! STORM HUNTERS APPROACH!".to_string();
            campaign.banner_timer = 3.5;
        } else if keys.just_pressed(KeyCode::F8)
            && campaign
                .world
                .apply_shard_choice(ShardApplication::EnshrineInSolhaven)
        {
            campaign.banner_text =
                "SHARD ENSHRINED IN SOLHAVEN! STORM SPIRE RAISED — PROSPERITY 100!".to_string();
            campaign.banner_timer = 3.5;
        }
    }

    let mut mx = 0.0_f32;
    let mut mz = 0.0_f32;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        mz += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        mz -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        mx -= 1.0;
    }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        mx += 1.0;
    }

    campaign.world.step(dt, mx, mz);

    for ev in campaign.world.events.clone() {
        match ev {
            WorldEvent::CaravanDelivered { settlement_name } => {
                campaign.banner_text = format!("CARAVAN DELIVERED GOODS TO {settlement_name}");
                campaign.banner_timer = 1.6;
            }
            WorldEvent::StormHuntersSpawned => {
                campaign.banner_text = "WORLD EVENT: STORM HUNTERS ARE TRACKING THE SHARD!".to_string();
                campaign.banner_timer = 2.6;
            }
            WorldEvent::EncounterStarted { warband_name } => {
                campaign.banner_text = format!("ENGAGED {warband_name}! ENTERING 3D BATTLE...");
                campaign.banner_timer = 2.0;
            }
            WorldEvent::LootFound { item_name } => {
                campaign.banner_text = format!("LOOT FOUND: {item_name}! Press [I] / [G]");
                campaign.banner_timer = 2.8;
            }
            WorldEvent::LeveledUp { new_level } => {
                campaign.banner_text = format!("LEVEL UP! Lv.{new_level} (+1 Skill Point — [7/8/9])");
                campaign.banner_timer = 3.0;
            }
            _ => {}
        }
    }

    if let Some(enc) = campaign.world.pending_encounter {
        let hero_hp = campaign.world.player.hero_hp;
        let vanguard = campaign.world.player.vanguard;
        let skirmishers = campaign.world.player.skirmishers;
        let shard_copy = campaign.world.shard.clone();
        let char_copy = campaign.world.player.character.clone();
        campaign.active_encounter = Some(enc);
        campaign.battle = Some(
            CommandBattleSim::new_custom(
                hero_hp,
                vanguard,
                skirmishers,
                enc.enemy_vanguard,
                enc.enemy_skirmishers,
            )
            .with_character(&char_copy)
            .with_shard(&shard_copy),
        );
        campaign.accumulator = 0.0;
        campaign.battle_selection = SquadSelection::All;
        campaign.camera_yaw = 0.0;
        next_state.set(CampaignScreen::TacticalBattle);
    }
}

fn sync_world_map_visuals(
    campaign: Res<CampaignState>,
    mut player_q: Query<&mut Transform, With<PlayerPartyVisual>>,
    mut caravan_q: Query<
        &mut Transform,
        (
            With<CaravanVisual>,
            Without<PlayerPartyVisual>,
            Without<WarbandVisual>,
            Without<StormHunterVisual>,
        ),
    >,
    mut warband_q: Query<
        (&mut Transform, &mut Visibility),
        (
            With<WarbandVisual>,
            Without<PlayerPartyVisual>,
            Without<CaravanVisual>,
            Without<StormHunterVisual>,
            Without<SolhavenSpireVisual>,
        ),
    >,
    mut hunter_q: Query<
        (&mut Transform, &mut Visibility),
        (
            With<StormHunterVisual>,
            Without<PlayerPartyVisual>,
            Without<CaravanVisual>,
            Without<WarbandVisual>,
            Without<SolhavenSpireVisual>,
        ),
    >,
    mut spire_q: Query<
        &mut Visibility,
        (
            With<SolhavenSpireVisual>,
            Without<WarbandVisual>,
            Without<StormHunterVisual>,
        ),
    >,
) {
    let p = &campaign.world.player;
    for mut tf in &mut player_q {
        tf.translation = Vec3::new(p.pos[0], 0.0, p.pos[1]);
        tf.rotation = Quat::from_rotation_y(p.yaw);
    }

    let c = &campaign.world.caravan;
    for mut tf in &mut caravan_q {
        tf.translation = Vec3::new(c.pos[0], 0.0, c.pos[1]);
        tf.rotation = Quat::from_rotation_y(c.yaw);
    }

    let w = &campaign.world.warband;
    for (mut tf, mut vis) in &mut warband_q {
        if w.alive {
            tf.translation = Vec3::new(w.pos[0], 0.0, w.pos[1]);
            tf.rotation = Quat::from_rotation_y(w.yaw);
            *vis = Visibility::Inherited;
        } else {
            *vis = Visibility::Hidden;
        }
    }

    let sh = &campaign.world.storm_hunter;
    for (mut tf, mut vis) in &mut hunter_q {
        if sh.alive {
            tf.translation = Vec3::new(sh.pos[0], 0.0, sh.pos[1]);
            tf.rotation = Quat::from_rotation_y(sh.yaw);
            *vis = Visibility::Inherited;
        } else {
            *vis = Visibility::Hidden;
        }
    }

    let show_spire = matches!(
        campaign.world.shard.location,
        ShardLocation::EnshrinedInCity { .. }
    );
    for mut vis in &mut spire_q {
        *vis = if show_spire {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

fn update_world_camera(
    time: Res<Time>,
    campaign: Res<CampaignState>,
    mut cam_q: Query<&mut Transform, With<Camera3d>>,
) {
    let dt = time.delta_secs();
    let p = campaign.world.player.pos;
    let target = Vec3::new(p[0], 0.0, p[1]);
    let desired = Vec3::new(p[0], 17.5, p[1] - 13.5);
    for mut tf in &mut cam_q {
        tf.translation = tf.translation.lerp(desired, (6.0 * dt).min(1.0));
        tf.look_at(target, Vec3::Y);
    }
}

fn update_world_hud(
    diagnostics: Res<DiagnosticsStore>,
    campaign: Res<CampaignState>,
    mut left_q: Query<
        &mut Text,
        (
            With<WorldHudLeft>,
            Without<WorldHudRight>,
            Without<WorldBannerText>,
            Without<CharacterOverlayText>,
        ),
    >,
    mut right_q: Query<
        &mut Text,
        (
            With<WorldHudRight>,
            Without<WorldHudLeft>,
            Without<WorldBannerText>,
            Without<CharacterOverlayText>,
        ),
    >,
    mut banner_q: Query<
        &mut Text,
        (
            With<WorldBannerText>,
            Without<WorldHudLeft>,
            Without<WorldHudRight>,
            Without<CharacterOverlayText>,
        ),
    >,
    mut overlay_vis_q: Query<&mut Visibility, With<CharacterOverlayNode>>,
    mut overlay_text_q: Query<
        &mut Text,
        (
            With<CharacterOverlayText>,
            Without<WorldHudLeft>,
            Without<WorldHudRight>,
            Without<WorldBannerText>,
        ),
    >,
) {
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);

    let w = &campaign.world;
    let p = &w.player;
    let ch = &p.character;
    let speed_str = if w.paused {
        "PAUSED"
    } else if w.time_scale > 1.5 {
        "2x"
    } else {
        "1x"
    };

    let left_text = format!(
        "EYDORA — MVP 0.1 (Exile Lands)\n\
         FPS: {:.0}  |  Day {}, {:02.0}:00 [{}]\n\
         Hero: Lv.{} {} (XP {}/{}, SP: {})\n\
         HP: {:.0}/{:.0} | Gold: {} | Grain: {} | Bag: {}\n\
         Army: {}V + {}S (Max {}) | Climate: {}",
        fps,
        w.day,
        w.hour.floor(),
        speed_str,
        ch.level,
        ch.class_title(),
        ch.xp,
        ch.xp_for_next_level(),
        ch.skill_points,
        p.hero_hp,
        p.hero_max_hp,
        p.gold,
        p.grain,
        ch.inventory.len(),
        p.vanguard,
        p.skirmishers,
        ch.max_army_size(),
        w.shard.climate_state().label(),
    );
    for mut t in &mut left_q {
        t.0 = left_text.clone();
    }

    let action_prompt = if w.can_enter_dungeon() {
        "\n>> AT SUNKEN SANCTUM! Press [E] or [Enter] to Enter Dungeon & Fight Storm Warden!"
            .to_string()
    } else if w.shard.location == ShardLocation::CarriedByPlayer {
        "\n>> SHARD UNBOUND! Choose ONE permanent fate:\n\
         [F5] Absorb (Storm Call)  |  [F6] Forge Stormblade (+14 DMG)\n\
         [F7] Bind to Army (+30% ATK)  |  [F8] Enshrine in Solhaven (Spire)"
            .to_string()
    } else if let Some(idx) = w.nearby_friendly_settlement() {
        let s = &w.settlements[idx];
        format!(
            "\nAT {}: [F1] Recruit ({}g) | [F2] Buy ({}g) | [F3] Sell ({}g) | [F4] Heal",
            s.name, s.recruit_cost, s.grain_price, s.grain_price
        )
    } else {
        "\nExplore North Cyan Ruin (Sunken Sanctum) to claim the Storm Shard!".to_string()
    };

    let hunter_line = if w.storm_hunter.alive {
        "Storm Hunters: HUNTING YOU! (Violet Army)"
    } else {
        "Storm Hunters: Inactive"
    };

    let right_text = format!(
        "DIVINE SHARD: {} (Awakening {:.0}%)\n\
         State: {}\n\
         Solhaven Pros: {:.0} | Oakhaven Pros: {:.0} | Caravan: {}\n\
         {}{}",
        w.shard.name,
        w.shard.awakening,
        w.shard.location.label(),
        w.settlements[0].prosperity,
        w.settlements[1].prosperity,
        w.caravan.deliveries_completed,
        hunter_line,
        action_prompt,
    );
    for mut t in &mut right_q {
        t.0 = right_text.clone();
    }

    for mut t in &mut banner_q {
        t.0 = if campaign.banner_timer > 0.0 {
            campaign.banner_text.clone()
        } else {
            String::new()
        };
    }

    // Character & Inventory overlay
    for mut vis in &mut overlay_vis_q {
        *vis = if campaign.show_character_panel {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }

    if campaign.show_character_panel {
        let weapon = ch
            .equipped_weapon
            .as_ref()
            .map_or("None".to_string(), |i| {
                format!("{} [{}] (+{} DMG)", i.name, i.rarity.label(), i.damage_bonus)
            });
        let armor = ch
            .equipped_armor
            .as_ref()
            .map_or("None".to_string(), |i| {
                format!("{} [{}] (+{} HP)", i.name, i.rarity.label(), i.max_hp_bonus)
            });
        let shield = ch
            .equipped_shield
            .as_ref()
            .map_or("None".to_string(), |i| {
                format!("{} [{}] (+{} HP)", i.name, i.rarity.label(), i.max_hp_bonus)
            });
        let bag_preview: String = if ch.inventory.is_empty() {
            "  (empty)".to_string()
        } else {
            ch.inventory
                .iter()
                .take(8)
                .map(|i| format!("  - {} [{}] (Power {}, Heal {})", i.name, i.rarity.label(), i.power_score(), i.heal_amount))
                .collect::<Vec<_>>()
                .join("\n")
        };

        let overlay_text = format!(
            "=== CHARACTER & INVENTORY ([I] Close) ===\n\
             Level {} {}  |  XP: {}/{}  |  Skill Points: {}\n\
             DISCIPLINES: [7] Warrior: {}  |  [8] Stormbringer: {}  |  [9] Warlord: {}\n\
             COMBAT BONUSES: Sword +{:.0} DMG | Pulse +{:.0} DMG | Army ATK x{:.2} | Max Army {}\n\
             EQUIPPED:\n\
               Weapon: {}\n\
               Armor:  {}\n\
               Shield: {}\n\
             INVENTORY ({} items — [G] Equip Best, [H] Use Healing Potion):\n\
             {}",
            ch.level,
            ch.class_title(),
            ch.xp,
            ch.xp_for_next_level(),
            ch.skill_points,
            ch.warrior_rank,
            ch.stormbringer_rank,
            ch.warlord_rank,
            ch.total_sword_damage_bonus(),
            ch.total_pulse_damage_bonus(),
            ch.army_damage_mult(),
            ch.max_army_size(),
            weapon,
            armor,
            shield,
            ch.inventory.len(),
            bag_preview,
        );
        for mut t in &mut overlay_text_q {
            t.0 = overlay_text.clone();
        }
    }
}

// ============================================================================
// SUNKEN SANCTUM DUNGEON + STORM WARDEN MINI-BOSS
// ============================================================================

fn spawn_dungeon_scene(
    mut commands: Commands,
    mut clear_color: ResMut<ClearColor>,
    campaign: Res<CampaignState>,
    assets: Res<CampaignAssets>,
) {
    clear_color.0 = Color::srgb(0.08, 0.10, 0.16);
    let Some(dungeon) = campaign.dungeon.as_ref() else {
        return;
    };

    commands.spawn((
        Mesh3d(assets.dungeon_ground_mesh.clone()),
        MeshMaterial3d(assets.normal_mat.clone()),
        Transform::default(),
        DungeonSceneEntity,
    ));

    // Hero Pulse Ring
    commands.spawn((
        Mesh3d(assets.pulse_ring_mesh.clone()),
        MeshMaterial3d(assets.pulse_mat.clone()),
        Transform::from_xyz(0.0, 0.18, 0.0),
        Visibility::Hidden,
        PulseRingVisual,
        DungeonSceneEntity,
    ));

    // Boss Lightning Nova Warning Ring
    commands.spawn((
        Mesh3d(assets.pulse_ring_mesh.clone()),
        MeshMaterial3d(assets.nova_warn_mat.clone()),
        Transform::from_xyz(0.0, 0.22, 0.0),
        Visibility::Hidden,
        BossNovaRingVisual,
        DungeonSceneEntity,
    ));

    // Hero
    let h = &dungeon.hero;
    commands
        .spawn((
            Transform::from_xyz(h.pos[0], 0.0, h.pos[1]),
            Visibility::default(),
            HeroRoot,
            DungeonSceneEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Mesh3d(assets.hero_body_mesh.clone()),
                MeshMaterial3d(assets.normal_mat.clone()),
                Transform::default(),
                HeroBodyVisual,
            ));
            parent.spawn((
                Mesh3d(assets.hero_sword_mesh.clone()),
                MeshMaterial3d(assets.normal_mat.clone()),
                Transform::from_xyz(0.44, 1.04, 0.16),
                HeroSwordPivot,
            ));
            parent.spawn((
                Mesh3d(assets.hero_shield_mesh.clone()),
                MeshMaterial3d(assets.normal_mat.clone()),
                Transform::from_xyz(-0.44, 1.02, 0.22),
                HeroShieldPivot,
            ));
        });

    // Storm Warden Mini-Boss (index 0) + 2 Sentinels
    for (idx, enemy) in dungeon.enemies.iter().enumerate() {
        let is_boss = idx == 0;
        let body_mesh = if is_boss {
            assets.boss_body_mesh.clone()
        } else {
            assets.sentinel_body_mesh.clone()
        };
        let sword_mesh = if is_boss {
            assets.hero_storm_sword_mesh.clone()
        } else {
            assets.hero_sword_mesh.clone()
        };
        let sword_offset = if is_boss {
            Vec3::new(0.68, 1.48, 0.24)
        } else {
            Vec3::new(0.42, 1.02, 0.16)
        };
        let sword_scale = if is_boss { Vec3::splat(1.45) } else { Vec3::ONE };

        commands
            .spawn((
                Transform::from_xyz(enemy.pos[0], 0.0, enemy.pos[1]),
                Visibility::default(),
                DungeonEnemyRoot {
                    id: enemy.id,
                    is_boss,
                },
                DungeonSceneEntity,
            ))
            .with_children(|parent| {
                parent.spawn((
                    Mesh3d(body_mesh),
                    MeshMaterial3d(assets.normal_mat.clone()),
                    Transform::default(),
                    DungeonEnemyBody { id: enemy.id },
                ));
                parent.spawn((
                    Mesh3d(sword_mesh),
                    MeshMaterial3d(assets.normal_mat.clone()),
                    Transform::from_translation(sword_offset).with_scale(sword_scale),
                    DungeonEnemySword { id: enemy.id },
                ));
            });
    }

    // Dungeon HUD — Top-left
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(10.0),
                left: Val::Px(10.0),
                padding: UiRect::all(Val::Px(10.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.10, 0.85)),
            DungeonSceneEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("SUNKEN SANCTUM"),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgb(0.94, 0.96, 0.99)),
                BattleHudHero,
            ));
            spawn_bar(parent, Color::srgb(0.82, 0.18, 0.18), HpBarFill);
            spawn_bar(parent, Color::srgb(0.24, 0.74, 0.34), StaminaBarFill);
            spawn_bar(parent, Color::srgb(0.22, 0.68, 0.94), EnergyBarFill);
        });

    // Dungeon Banner
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(12.0),
                left: Val::Percent(27.0),
                width: Val::Percent(46.0),
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.10, 0.80)),
            DungeonSceneEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new(""),
                TextFont {
                    font_size: 18.0,
                    ..default()
                },
                TextColor(Color::srgb(0.45, 0.92, 1.0)),
                BattleBannerText,
            ));
        });

    // Bottom legend
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(10.0),
                left: Val::Px(10.0),
                padding: UiRect::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.10, 0.80)),
            DungeonSceneEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new(
                    "DUNGEON: WASD Move | LMB/J Sword | RMB/K Shield (tap=PARRY!) | Space Dodge | Q/E Pulse | Arrows Camera\n\
                     ORANGE RING = Storm Warden Lightning Nova (Dodge out!)  |  [Enter] Claim Shard after Boss | [Backspace] Retreat",
                ),
                TextFont {
                    font_size: 12.5,
                    ..default()
                },
                TextColor(Color::srgb(0.84, 0.89, 0.94)),
            ));
        });
}

fn handle_dungeon_exit(
    keys: Res<ButtonInput<KeyCode>>,
    mut campaign: ResMut<CampaignState>,
    mut next_state: ResMut<NextState<CampaignScreen>>,
) {
    let (cleared, defeat) = campaign
        .dungeon
        .as_ref()
        .map_or((false, false), |d| (d.is_cleared(), d.is_defeat()));

    let retreat = keys.just_pressed(KeyCode::Backspace);
    let finish = (cleared || defeat)
        && (keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Escape));

    if retreat || finish {
        if let Some(dungeon) = campaign.dungeon.take() {
            let won = !retreat && dungeon.is_cleared();
            campaign.world.complete_dungeon(won, dungeon.hero.hp);
            campaign.banner_text = if won {
                "SHARD OF THE STORM GOD CLAIMED! Choose [F5/F6/F7/F8]!".to_string()
            } else {
                "RETREATED FROM SUNKEN SANCTUM".to_string()
            };
            campaign.banner_timer = 3.2;
        }
        next_state.set(CampaignScreen::WorldMap);
    }
}

fn step_dungeon_sim(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut campaign: ResMut<CampaignState>,
) {
    let dt = time.delta_secs().min(0.05);
    if campaign.banner_timer > 0.0 {
        campaign.banner_timer = (campaign.banner_timer - dt).max(0.0);
    }
    if keys.pressed(KeyCode::ArrowLeft) {
        campaign.camera_yaw += 2.0 * dt;
    }
    if keys.pressed(KeyCode::ArrowRight) {
        campaign.camera_yaw -= 2.0 * dt;
    }

    let fwd_x = campaign.camera_yaw.sin();
    let fwd_z = campaign.camera_yaw.cos();
    let right_x = -fwd_z;
    let right_z = fwd_x;

    let mut mx = 0.0;
    let mut mz = 0.0;
    if keys.pressed(KeyCode::KeyW) {
        mx += fwd_x;
        mz += fwd_z;
    }
    if keys.pressed(KeyCode::KeyS) {
        mx -= fwd_x;
        mz -= fwd_z;
    }
    if keys.pressed(KeyCode::KeyD) {
        mx += right_x;
        mz += right_z;
    }
    if keys.pressed(KeyCode::KeyA) {
        mx -= right_x;
        mz -= right_z;
    }

    let mut attack_pressed =
        mouse.just_pressed(MouseButton::Left) || keys.just_pressed(KeyCode::KeyJ);
    let block_held = mouse.pressed(MouseButton::Right) || keys.pressed(KeyCode::KeyK);
    let mut dodge_pressed = keys.just_pressed(KeyCode::Space)
        || keys.just_pressed(KeyCode::ShiftLeft)
        || keys.just_pressed(KeyCode::ShiftRight);
    let mut ability_pressed =
        keys.just_pressed(KeyCode::KeyQ) || keys.just_pressed(KeyCode::KeyE);

    campaign.accumulator += dt;
    while campaign.accumulator >= FIXED_DT {
        campaign.accumulator -= FIXED_DT;
        let input = FighterInput {
            move_x: mx,
            move_z: mz,
            desired_yaw: None,
            attack_pressed,
            block_held,
            dodge_pressed,
            ability_pressed,
        };
        attack_pressed = false;
        dodge_pressed = false;
        ability_pressed = false;

        let mut events_copy = Vec::new();
        let mut boss_just_died = false;
        if let Some(d) = campaign.dungeon.as_mut() {
            let was_cleared = d.is_cleared();
            d.step(FIXED_DT, input);
            events_copy = d.events.clone();
            boss_just_died = !was_cleared && d.is_cleared();
        }

        if boss_just_died {
            campaign.banner_text =
                "STORM WARDEN DEFEATED! SHARD CLAIMED — Press [Enter] to Return!".to_string();
            campaign.banner_timer = 99.0;
        }
        for ev in events_copy {
            match ev {
                CombatEvent::HeroParried { .. } => {
                    campaign.banner_text = "PERFECT PARRY!".to_string();
                    campaign.banner_timer = 1.1;
                }
                CombatEvent::HeroDodged => {
                    campaign.banner_text = "DODGED!".to_string();
                    campaign.banner_timer = 0.8;
                }
                CombatEvent::HeroDefeated => {
                    campaign.banner_text = "DEFEATED! Press [Enter] to Return to Map".to_string();
                    campaign.banner_timer = 99.0;
                }
                _ => {}
            }
        }
    }
}

fn find_dungeon_enemy(d: &DungeonSim, id: EntityId) -> Option<&Fighter> {
    d.enemies.iter().find(|e| e.id == id)
}

fn sync_dungeon_visuals(
    campaign: Res<CampaignState>,
    assets: Res<CampaignAssets>,
    mut hero_root: Query<&mut Transform, With<HeroRoot>>,
    mut hero_body: Query<&mut MeshMaterial3d<StandardMaterial>, With<HeroBodyVisual>>,
    mut sword_q: Query<
        &mut Transform,
        (
            With<HeroSwordPivot>,
            Without<HeroRoot>,
            Without<HeroShieldPivot>,
            Without<DungeonEnemyRoot>,
            Without<DungeonEnemySword>,
            Without<PulseRingVisual>,
            Without<BossNovaRingVisual>,
        ),
    >,
    mut shield_q: Query<
        &mut Transform,
        (
            With<HeroShieldPivot>,
            Without<HeroRoot>,
            Without<HeroSwordPivot>,
            Without<DungeonEnemyRoot>,
            Without<DungeonEnemySword>,
            Without<PulseRingVisual>,
            Without<BossNovaRingVisual>,
        ),
    >,
    mut enemy_roots: Query<
        (&DungeonEnemyRoot, &mut Transform),
        (
            Without<HeroRoot>,
            Without<HeroSwordPivot>,
            Without<HeroShieldPivot>,
            Without<DungeonEnemySword>,
            Without<PulseRingVisual>,
            Without<BossNovaRingVisual>,
        ),
    >,
    mut enemy_bodies: Query<
        (&DungeonEnemyBody, &mut MeshMaterial3d<StandardMaterial>),
        Without<HeroBodyVisual>,
    >,
    mut enemy_swords: Query<
        (&DungeonEnemySword, &mut Transform),
        (
            Without<HeroRoot>,
            Without<HeroSwordPivot>,
            Without<HeroShieldPivot>,
            Without<DungeonEnemyRoot>,
            Without<PulseRingVisual>,
            Without<BossNovaRingVisual>,
        ),
    >,
    mut pulse_q: Query<
        (&mut Transform, &mut Visibility),
        (
            With<PulseRingVisual>,
            Without<HeroRoot>,
            Without<HeroSwordPivot>,
            Without<HeroShieldPivot>,
            Without<DungeonEnemyRoot>,
            Without<DungeonEnemySword>,
            Without<BossNovaRingVisual>,
        ),
    >,
    mut nova_q: Query<
        (&mut Transform, &mut Visibility),
        (
            With<BossNovaRingVisual>,
            Without<HeroRoot>,
            Without<HeroSwordPivot>,
            Without<HeroShieldPivot>,
            Without<DungeonEnemyRoot>,
            Without<DungeonEnemySword>,
            Without<PulseRingVisual>,
        ),
    >,
) {
    let Some(d) = campaign.dungeon.as_ref() else {
        return;
    };
    let h = &d.hero;

    for mut tf in &mut hero_root {
        tf.translation = Vec3::new(h.pos[0], if h.action == ActionKind::Dead { 0.25 } else { 0.0 }, h.pos[1]);
        let base = Quat::from_rotation_y(h.yaw);
        let extra = match h.action {
            ActionKind::Dead => Quat::from_rotation_x(-1.45),
            ActionKind::Dodge => Quat::from_rotation_x(0.42),
            _ => Quat::IDENTITY,
        };
        tf.rotation = base * extra;
    }

    for mut mat in &mut hero_body {
        mat.0 = if h.hit_flash_timer > 0.0 {
            assets.hit_flash_mat.clone()
        } else {
            assets.normal_mat.clone()
        };
    }

    for mut tf in &mut sword_q {
        let p = h.action_progress();
        let (rx, ry) = match h.action {
            ActionKind::AttackWindup => (-1.25 * p, -0.75 * p),
            ActionKind::AttackActive => (-1.25 + 1.85 * p, -0.75 + 1.85 * p),
            ActionKind::AttackRecovery => (0.60 * (1.0 - p), 1.10 * (1.0 - p)),
            _ => (-0.15, 0.12),
        };
        tf.rotation = Quat::from_euler(EulerRot::YXZ, ry, rx, 0.0);
    }

    for mut tf in &mut shield_q {
        if h.blocking {
            tf.translation = Vec3::new(-0.08, 1.06, 0.48);
            tf.rotation = Quat::from_rotation_y(0.08);
        } else {
            tf.translation = Vec3::new(-0.44, 1.02, 0.22);
            tf.rotation = Quat::from_rotation_y(-0.85);
        }
    }

    for (er, mut tf) in &mut enemy_roots {
        if let Some(e) = find_dungeon_enemy(d, er.id) {
            tf.translation = Vec3::new(e.pos[0], if e.action == ActionKind::Dead { 0.30 } else { 0.0 }, e.pos[1]);
            let base = Quat::from_rotation_y(e.yaw);
            let extra = match e.action {
                ActionKind::Dead => Quat::from_rotation_x(-1.45),
                ActionKind::Staggered => Quat::from_rotation_x(-0.22),
                _ => Quat::IDENTITY,
            };
            tf.rotation = base * extra;
            let _ = er.is_boss;
        }
    }

    for (eb, mut mat) in &mut enemy_bodies {
        if let Some(e) = find_dungeon_enemy(d, eb.id) {
            mat.0 = if e.hit_flash_timer > 0.0 {
                assets.hit_flash_mat.clone()
            } else if e.action == ActionKind::AttackWindup {
                assets.telegraph_mat.clone()
            } else if e.action == ActionKind::Staggered {
                assets.stagger_mat.clone()
            } else {
                assets.normal_mat.clone()
            };
        }
    }

    for (es, mut tf) in &mut enemy_swords {
        if let Some(e) = find_dungeon_enemy(d, es.id) {
            let p = e.action_progress();
            let (rx, ry) = match e.action {
                ActionKind::AttackWindup => (-1.35 * p, -0.70 * p),
                ActionKind::AttackActive => (-1.35 + 2.0 * p, -0.70 + 1.8 * p),
                ActionKind::AttackRecovery => (0.65 * (1.0 - p), 1.1 * (1.0 - p)),
                _ => (-0.15, 0.12),
            };
            tf.rotation = Quat::from_euler(EulerRot::YXZ, ry, rx, 0.0);
        }
    }

    for (mut tf, mut vis) in &mut pulse_q {
        if d.pulse_vfx_timer > 0.0 {
            let p = 1.0 - (d.pulse_vfx_timer / 0.45).clamp(0.0, 1.0);
            let r = 0.8 + p * 4.2;
            tf.translation = Vec3::new(d.pulse_origin[0], 0.20, d.pulse_origin[1]);
            tf.scale = Vec3::new(r, 1.0, r);
            *vis = Visibility::Inherited;
        } else {
            *vis = Visibility::Hidden;
        }
    }

    for (mut tf, mut vis) in &mut nova_q {
        if d.boss_nova_telegraph > 0.0 {
            let p = 1.0 - (d.boss_nova_telegraph / 0.95).clamp(0.0, 1.0);
            let r = 1.2 + p * 3.4;
            tf.translation = Vec3::new(d.boss_nova_origin[0], 0.22, d.boss_nova_origin[1]);
            tf.scale = Vec3::new(r, 1.0, r);
            *vis = Visibility::Inherited;
        } else if d.boss_nova_vfx > 0.0 {
            tf.translation = Vec3::new(d.boss_nova_origin[0], 0.26, d.boss_nova_origin[1]);
            tf.scale = Vec3::new(4.6, 1.0, 4.6);
            *vis = Visibility::Inherited;
        } else {
            *vis = Visibility::Hidden;
        }
    }
}

fn update_dungeon_camera(
    time: Res<Time>,
    campaign: Res<CampaignState>,
    mut cam_q: Query<&mut Transform, With<Camera3d>>,
) {
    let Some(d) = campaign.dungeon.as_ref() else {
        return;
    };
    let dt = time.delta_secs();
    let hp = Vec3::new(d.hero.pos[0], 1.3, d.hero.pos[1]);
    let yaw = campaign.camera_yaw;
    let desired = Vec3::new(hp.x - yaw.sin() * 8.5, 5.4, hp.z - yaw.cos() * 8.5);
    let look = Vec3::new(hp.x + yaw.sin() * 2.5, 1.1, hp.z + yaw.cos() * 2.5);
    for mut tf in &mut cam_q {
        tf.translation = tf.translation.lerp(desired, (7.0 * dt).min(1.0));
        tf.look_at(look, Vec3::Y);
    }
}

fn update_dungeon_hud(
    diagnostics: Res<DiagnosticsStore>,
    campaign: Res<CampaignState>,
    mut hero_q: Query<&mut Text, (With<BattleHudHero>, Without<BattleBannerText>)>,
    mut banner_q: Query<&mut Text, (With<BattleBannerText>, Without<BattleHudHero>)>,
    mut hp_q: Query<&mut Node, (With<HpBarFill>, Without<StaminaBarFill>, Without<EnergyBarFill>)>,
    mut stam_q: Query<&mut Node, (With<StaminaBarFill>, Without<HpBarFill>, Without<EnergyBarFill>)>,
    mut ener_q: Query<&mut Node, (With<EnergyBarFill>, Without<HpBarFill>, Without<StaminaBarFill>)>,
) {
    let Some(d) = campaign.dungeon.as_ref() else {
        return;
    };
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|x| x.smoothed())
        .unwrap_or(0.0);

    let h = &d.hero;
    let boss = &d.enemies[0];
    let text = format!(
        "SUNKEN SANCTUM (FPS: {:.0})\n\
         Hero HP: {:.0}/{:.0} | Stam: {:.0} | Energy: {:.0}\n\
         STORM WARDEN (Mini-Boss): {:.0}/{:.0} HP  |  Alive Enemies: {}",
        fps,
        h.hp,
        h.max_hp,
        h.stamina,
        h.energy,
        boss.hp,
        boss.max_hp,
        d.alive_enemy_count(),
    );
    for mut t in &mut hero_q {
        t.0 = text.clone();
    }
    for mut t in &mut banner_q {
        t.0 = if campaign.banner_timer > 0.0 {
            campaign.banner_text.clone()
        } else {
            String::new()
        };
    }

    for mut n in &mut hp_q {
        n.width = Val::Percent((h.hp / h.max_hp * 100.0).clamp(0.0, 100.0));
    }
    for mut n in &mut stam_q {
        n.width = Val::Percent((h.stamina / h.max_stamina * 100.0).clamp(0.0, 100.0));
    }
    for mut n in &mut ener_q {
        n.width = Val::Percent((h.energy / h.max_energy * 100.0).clamp(0.0, 100.0));
    }
}

// ============================================================================
// TACTICAL BATTLE SCENE (WITH REAL DIVINE SHARD MODIFIERS!)
// ============================================================================

fn spawn_tactical_battle_scene(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    assets: Res<CampaignAssets>,
) {
    let Some(battle) = campaign.battle.as_ref() else {
        return;
    };

    commands.spawn((
        Mesh3d(assets.battle_ground_mesh.clone()),
        MeshMaterial3d(assets.normal_mat.clone()),
        Transform::default(),
        BattleSceneEntity,
    ));

    commands.spawn((
        Mesh3d(assets.banner0_mesh.clone()),
        MeshMaterial3d(assets.normal_mat.clone()),
        Transform::default(),
        Visibility::Inherited,
        HoldBannerVisual { squad_id: 0 },
        BattleSceneEntity,
    ));
    commands.spawn((
        Mesh3d(assets.banner1_mesh.clone()),
        MeshMaterial3d(assets.normal_mat.clone()),
        Transform::default(),
        Visibility::Inherited,
        HoldBannerVisual { squad_id: 1 },
        BattleSceneEntity,
    ));
    commands.spawn((
        Mesh3d(assets.pulse_ring_mesh.clone()),
        MeshMaterial3d(assets.pulse_mat.clone()),
        Transform::from_xyz(0.0, 0.18, 0.0),
        Visibility::Hidden,
        PulseRingVisual,
        BattleSceneEntity,
    ));

    // Hero — uses glowing cyan Stormblade if Shard was Forged into Weapon!
    let sword_mesh = if campaign.world.shard.location == ShardLocation::ForgedIntoWeapon {
        assets.hero_storm_sword_mesh.clone()
    } else {
        assets.hero_sword_mesh.clone()
    };
    let h = &battle.hero;
    commands
        .spawn((
            Transform::from_xyz(h.pos[0], 0.0, h.pos[1]),
            Visibility::default(),
            HeroRoot,
            BattleSceneEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Mesh3d(assets.hero_body_mesh.clone()),
                MeshMaterial3d(assets.normal_mat.clone()),
                Transform::default(),
                HeroBodyVisual,
            ));
            parent.spawn((
                Mesh3d(sword_mesh),
                MeshMaterial3d(assets.normal_mat.clone()),
                Transform::from_xyz(0.44, 1.04, 0.16),
                HeroSwordPivot,
            ));
            parent.spawn((
                Mesh3d(assets.hero_shield_mesh.clone()),
                MeshMaterial3d(assets.normal_mat.clone()),
                Transform::from_xyz(-0.44, 1.02, 0.22),
                HeroShieldPivot,
            ));
        });

    for (idx, u) in battle.units.iter().enumerate() {
        let mesh = match (u.side, u.role) {
            (UnitSide::Ally, SquadRole::Vanguard) => assets.ally_vanguard_mesh.clone(),
            (UnitSide::Ally, SquadRole::Skirmisher) => assets.ally_skirmisher_mesh.clone(),
            (UnitSide::Enemy, SquadRole::Vanguard) => assets.enemy_vanguard_mesh.clone(),
            (UnitSide::Enemy, SquadRole::Skirmisher) => assets.enemy_skirmisher_mesh.clone(),
        };
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(assets.normal_mat.clone()),
            Transform::from_xyz(u.pos[0], 0.0, u.pos[1]),
            UnitVisual { index: idx },
            BattleSceneEntity,
        ));
    }

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(10.0),
                left: Val::Px(10.0),
                padding: UiRect::all(Val::Px(10.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.82)),
            BattleSceneEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("TACTICAL BATTLE"),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgb(0.94, 0.96, 0.99)),
                BattleHudHero,
            ));
            spawn_bar(parent, Color::srgb(0.82, 0.18, 0.18), HpBarFill);
            spawn_bar(parent, Color::srgb(0.24, 0.74, 0.34), StaminaBarFill);
            spawn_bar(parent, Color::srgb(0.22, 0.68, 0.94), EnergyBarFill);
        });

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(10.0),
                right: Val::Px(10.0),
                padding: UiRect::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.82)),
            BattleSceneEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("SQUADS"),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgb(0.92, 0.95, 0.99)),
                BattleHudSquads,
            ));
        });

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(12.0),
                left: Val::Percent(30.0),
                width: Val::Percent(40.0),
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.76)),
            BattleSceneEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new(""),
                TextFont {
                    font_size: 18.0,
                    ..default()
                },
                TextColor(Color::srgb(1.0, 0.88, 0.35)),
                BattleBannerText,
            ));
        });

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(10.0),
                left: Val::Px(10.0),
                padding: UiRect::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.78)),
            BattleSceneEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new(
                    "BATTLE: WASD Move | LMB/J Sword | RMB/K Shield | Space Dodge | Q/E Shard Pulse | [1/2/3] Squads | [F1-F6] Orders/Formations\n\
                     RETURN TO GLOBAL MAP: [Enter] after Victory/Defeat, or [Backspace] to Retreat",
                ),
                TextFont {
                    font_size: 12.5,
                    ..default()
                },
                TextColor(Color::srgb(0.84, 0.89, 0.94)),
            ));
        });
}

fn spawn_bar<M: Component>(parent: &mut ChildBuilder, fill_color: Color, marker: M) {
    parent
        .spawn((
            Node {
                width: Val::Px(220.0),
                height: Val::Px(11.0),
                ..default()
            },
            BackgroundColor(Color::srgb(0.16, 0.18, 0.22)),
        ))
        .with_children(|bar_bg| {
            bar_bg.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                BackgroundColor(fill_color),
                marker,
            ));
        });
}

fn handle_battle_orders_and_exit(
    keys: Res<ButtonInput<KeyCode>>,
    mut campaign: ResMut<CampaignState>,
    mut next_state: ResMut<NextState<CampaignScreen>>,
) {
    let battle_over = campaign.battle.as_ref().map_or(false, |b| b.battle_over);
    let retreat_pressed = keys.just_pressed(KeyCode::Backspace);
    let finish_pressed = battle_over
        && (keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Escape));

    if retreat_pressed || finish_pressed {
        if let (Some(enc), Some(battle)) = (campaign.active_encounter.take(), campaign.battle.take())
        {
            let outcome = BattleOutcome {
                warband_id: enc.warband_id,
                victory: !retreat_pressed && battle.victory,
                retreated: retreat_pressed && !battle.battle_over,
                hero_hp_left: battle.hero.hp,
                surviving_vanguard: battle.alive_in_squad(0),
                surviving_skirmishers: battle.alive_in_squad(1),
                enemy_vanguard_left: battle.alive_in_squad(2),
                enemy_skirmishers_left: battle.alive_in_squad(3),
            };
            campaign.world.apply_battle_outcome(outcome);
            campaign.banner_text = if outcome.victory {
                "RETURNED TO MAP — VICTORY! (+120 GOLD)".to_string()
            } else if outcome.retreated {
                "RETREATED TO GLOBAL MAP".to_string()
            } else {
                "DEFEATED — RECOVERED AT SOLHAVEN".to_string()
            };
            campaign.banner_timer = 2.6;
        }
        next_state.set(CampaignScreen::WorldMap);
        return;
    }

    if keys.just_pressed(KeyCode::Digit1) {
        campaign.battle_selection = SquadSelection::Squad1;
    } else if keys.just_pressed(KeyCode::Digit2) {
        campaign.battle_selection = SquadSelection::Squad2;
    } else if keys.just_pressed(KeyCode::Digit3) {
        campaign.battle_selection = SquadSelection::All;
    }

    let sel = campaign.battle_selection;
    if let Some(battle) = campaign.battle.as_mut() {
        if keys.just_pressed(KeyCode::F1) {
            battle.issue_order(sel, SquadOrder::HoldPosition);
            campaign.banner_text = "ORDER: HOLD POSITION".to_string();
            campaign.banner_timer = 1.2;
        } else if keys.just_pressed(KeyCode::F2) {
            battle.issue_order(sel, SquadOrder::FollowHero);
            campaign.banner_text = "ORDER: FOLLOW ME".to_string();
            campaign.banner_timer = 1.2;
        } else if keys.just_pressed(KeyCode::F3) {
            battle.issue_order(sel, SquadOrder::Charge);
            campaign.banner_text = "ORDER: CHARGE!".to_string();
            campaign.banner_timer = 1.2;
        } else if keys.just_pressed(KeyCode::F4) {
            battle.issue_formation(sel, Formation::Line);
            campaign.banner_text = "FORMATION: LINE".to_string();
            campaign.banner_timer = 1.2;
        } else if keys.just_pressed(KeyCode::F5) {
            battle.issue_formation(sel, Formation::ShieldWall);
            campaign.banner_text = "FORMATION: SHIELD WALL".to_string();
            campaign.banner_timer = 1.2;
        } else if keys.just_pressed(KeyCode::F6) {
            battle.issue_formation(sel, Formation::Wedge);
            campaign.banner_text = "FORMATION: WEDGE".to_string();
            campaign.banner_timer = 1.2;
        }
    }
}

fn step_tactical_battle_sim(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut campaign: ResMut<CampaignState>,
) {
    let dt = time.delta_secs().min(0.05);
    if campaign.banner_timer > 0.0 {
        campaign.banner_timer = (campaign.banner_timer - dt).max(0.0);
    }

    if keys.pressed(KeyCode::ArrowLeft) {
        campaign.camera_yaw += 2.0 * dt;
    }
    if keys.pressed(KeyCode::ArrowRight) {
        campaign.camera_yaw -= 2.0 * dt;
    }

    let cam_fwd_x = campaign.camera_yaw.sin();
    let cam_fwd_z = campaign.camera_yaw.cos();
    let cam_right_x = -cam_fwd_z;
    let cam_right_z = cam_fwd_x;

    let mut move_x = 0.0;
    let mut move_z = 0.0;
    if keys.pressed(KeyCode::KeyW) {
        move_x += cam_fwd_x;
        move_z += cam_fwd_z;
    }
    if keys.pressed(KeyCode::KeyS) {
        move_x -= cam_fwd_x;
        move_z -= cam_fwd_z;
    }
    if keys.pressed(KeyCode::KeyD) {
        move_x += cam_right_x;
        move_z += cam_right_z;
    }
    if keys.pressed(KeyCode::KeyA) {
        move_x -= cam_right_x;
        move_z -= cam_right_z;
    }

    let mut attack_pressed =
        mouse.just_pressed(MouseButton::Left) || keys.just_pressed(KeyCode::KeyJ);
    let block_held = mouse.pressed(MouseButton::Right) || keys.pressed(KeyCode::KeyK);
    let mut dodge_pressed = keys.just_pressed(KeyCode::Space)
        || keys.just_pressed(KeyCode::ShiftLeft)
        || keys.just_pressed(KeyCode::ShiftRight);
    let mut ability_pressed =
        keys.just_pressed(KeyCode::KeyQ) || keys.just_pressed(KeyCode::KeyE);

    campaign.accumulator += dt;
    while campaign.accumulator >= FIXED_DT {
        campaign.accumulator -= FIXED_DT;
        let input = FighterInput {
            move_x,
            move_z,
            desired_yaw: None,
            attack_pressed,
            block_held,
            dodge_pressed,
            ability_pressed,
        };
        attack_pressed = false;
        dodge_pressed = false;
        ability_pressed = false;

        let mut events_copy = Vec::new();
        if let Some(battle) = campaign.battle.as_mut() {
            battle.step(FIXED_DT, input);
            events_copy = battle.events.clone();
        }

        for ev in events_copy {
            match ev {
                CommandEvent::HeroParried => {
                    campaign.banner_text = "PERFECT PARRY!".to_string();
                    campaign.banner_timer = 1.0;
                }
                CommandEvent::ShardPulseCast => {
                    campaign.banner_text = "STORM SHARD PULSE!".to_string();
                    campaign.banner_timer = 1.0;
                }
                CommandEvent::Victory => {
                    campaign.banner_text = "VICTORY! Press [Enter] to Return to Global Map".to_string();
                    campaign.banner_timer = 99.0;
                }
                CommandEvent::Defeat => {
                    campaign.banner_text = "DEFEAT! Press [Enter] to Return to Global Map".to_string();
                    campaign.banner_timer = 99.0;
                }
                _ => {}
            }
        }
    }
}

fn sync_battle_hero(
    campaign: Res<CampaignState>,
    assets: Res<CampaignAssets>,
    mut hero_root: Query<&mut Transform, With<HeroRoot>>,
    mut hero_body: Query<&mut MeshMaterial3d<StandardMaterial>, With<HeroBodyVisual>>,
    mut sword_q: Query<
        &mut Transform,
        (With<HeroSwordPivot>, Without<HeroRoot>, Without<HeroShieldPivot>),
    >,
    mut shield_q: Query<
        &mut Transform,
        (With<HeroShieldPivot>, Without<HeroRoot>, Without<HeroSwordPivot>),
    >,
    mut pulse_q: Query<
        (&mut Transform, &mut Visibility),
        (
            With<PulseRingVisual>,
            Without<HeroRoot>,
            Without<HeroSwordPivot>,
            Without<HeroShieldPivot>,
        ),
    >,
) {
    let Some(battle) = campaign.battle.as_ref() else {
        return;
    };
    let h = &battle.hero;

    for mut tf in &mut hero_root {
        tf.translation = Vec3::new(h.pos[0], if h.action == ActionKind::Dead { 0.25 } else { 0.0 }, h.pos[1]);
        let base_rot = Quat::from_rotation_y(h.yaw);
        let extra_rot = match h.action {
            ActionKind::Dead => Quat::from_rotation_x(-1.45),
            ActionKind::Dodge => Quat::from_rotation_x(0.42),
            ActionKind::AbilityCast => Quat::from_rotation_y(h.action_progress() * 1.5),
            _ => Quat::IDENTITY,
        };
        tf.rotation = base_rot * extra_rot;
    }

    for mut mat in &mut hero_body {
        mat.0 = if h.hit_flash_timer > 0.0 {
            assets.hit_flash_mat.clone()
        } else {
            assets.normal_mat.clone()
        };
    }

    for mut tf in &mut sword_q {
        let p = h.action_progress();
        let (rx, ry) = match h.action {
            ActionKind::AttackWindup => (-1.25 * p, -0.75 * p),
            ActionKind::AttackActive => (-1.25 + 1.85 * p, -0.75 + 1.85 * p),
            ActionKind::AttackRecovery => (0.60 * (1.0 - p), 1.10 * (1.0 - p)),
            ActionKind::AbilityCast => (-0.8, p * std::f32::consts::TAU),
            _ => (-0.15, 0.12),
        };
        tf.rotation = Quat::from_euler(EulerRot::YXZ, ry, rx, 0.0);
    }

    for mut tf in &mut shield_q {
        if h.blocking {
            tf.translation = Vec3::new(-0.08, 1.06, 0.48);
            tf.rotation = Quat::from_rotation_y(0.08);
        } else {
            tf.translation = Vec3::new(-0.44, 1.02, 0.22);
            tf.rotation = Quat::from_rotation_y(-0.85);
        }
    }

    for (mut tf, mut vis) in &mut pulse_q {
        if battle.pulse_vfx_timer > 0.0 {
            let p = 1.0 - (battle.pulse_vfx_timer / 0.45).clamp(0.0, 1.0);
            let r = 0.8 + p * (battle.hero_pulse_radius - 0.5);
            tf.translation = Vec3::new(battle.pulse_origin[0], 0.20, battle.pulse_origin[1]);
            tf.scale = Vec3::new(r, 1.0, r);
            *vis = Visibility::Inherited;
        } else {
            *vis = Visibility::Hidden;
        }
    }
}

fn sync_battle_units_and_banners(
    campaign: Res<CampaignState>,
    assets: Res<CampaignAssets>,
    mut units_q: Query<(&UnitVisual, &mut Transform, &mut MeshMaterial3d<StandardMaterial>)>,
    mut banners_q: Query<(&HoldBannerVisual, &mut Transform, &mut Visibility), Without<UnitVisual>>,
) {
    let Some(battle) = campaign.battle.as_ref() else {
        return;
    };

    for (uv, mut tf, mut mat) in &mut units_q {
        if let Some(u) = battle.units.get(uv.index) {
            let sq = &battle.squads[u.squad_id];
            tf.translation = Vec3::new(u.pos[0], if u.alive { 0.0 } else { 0.22 }, u.pos[1]);
            let base = Quat::from_rotation_y(u.yaw);
            let extra = if !u.alive {
                Quat::from_rotation_x(-1.48)
            } else if u.attack_anim_timer > 0.0 {
                Quat::from_rotation_x(0.28)
            } else {
                Quat::IDENTITY
            };
            tf.rotation = base * extra;

            mat.0 = if u.hit_flash_timer > 0.0 {
                assets.hit_flash_mat.clone()
            } else if u.alive && sq.routing {
                assets.routing_mat.clone()
            } else {
                assets.normal_mat.clone()
            };
        }
    }

    for (banner, mut tf, mut vis) in &mut banners_q {
        if let Some(sq) = battle.squads.get(banner.squad_id) {
            if sq.order == SquadOrder::HoldPosition {
                tf.translation = Vec3::new(sq.anchor[0], 0.0, sq.anchor[1]);
                tf.rotation = Quat::from_rotation_y(sq.facing_yaw);
                *vis = Visibility::Inherited;
            } else {
                *vis = Visibility::Hidden;
            }
        }
    }
}

fn update_battle_camera(
    time: Res<Time>,
    campaign: Res<CampaignState>,
    mut cam_q: Query<&mut Transform, With<Camera3d>>,
) {
    let Some(battle) = campaign.battle.as_ref() else {
        return;
    };
    let dt = time.delta_secs();
    let hero_pos = Vec3::new(battle.hero.pos[0], 1.4, battle.hero.pos[1]);
    let yaw = campaign.camera_yaw;
    let desired = Vec3::new(hero_pos.x - yaw.sin() * 10.5, 6.2, hero_pos.z - yaw.cos() * 10.5);
    let look = Vec3::new(hero_pos.x + yaw.sin() * 3.0, 1.0, hero_pos.z + yaw.cos() * 3.0);

    for mut tf in &mut cam_q {
        tf.translation = tf.translation.lerp(desired, (7.0 * dt).min(1.0));
        tf.look_at(look, Vec3::Y);
    }
}

fn update_battle_hud(
    diagnostics: Res<DiagnosticsStore>,
    campaign: Res<CampaignState>,
    mut hero_q: Query<&mut Text, (With<BattleHudHero>, Without<BattleHudSquads>, Without<BattleBannerText>)>,
    mut squads_q: Query<&mut Text, (With<BattleHudSquads>, Without<BattleHudHero>, Without<BattleBannerText>)>,
    mut banner_q: Query<&mut Text, (With<BattleBannerText>, Without<BattleHudHero>, Without<BattleHudSquads>)>,
    mut hp_q: Query<&mut Node, (With<HpBarFill>, Without<StaminaBarFill>, Without<EnergyBarFill>)>,
    mut stam_q: Query<&mut Node, (With<StaminaBarFill>, Without<HpBarFill>, Without<EnergyBarFill>)>,
    mut ener_q: Query<&mut Node, (With<EnergyBarFill>, Without<HpBarFill>, Without<StaminaBarFill>)>,
) {
    let Some(battle) = campaign.battle.as_ref() else {
        return;
    };
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);

    let h = &battle.hero;
    let cd = if h.ability_cooldown <= 0.01 {
        "READY".to_string()
    } else {
        format!("{:.1}s", h.ability_cooldown)
    };

    let hero_text = format!(
        "TACTICAL BATTLE (FPS: {:.0})\n\
         Shard: {}\n\
         Hero HP: {:.0}/{:.0} | Stam: {:.0} | Energy: {:.0}\n\
         Shard Pulse [Q/E]: {}",
        fps,
        campaign.world.shard.location.label(),
        h.hp,
        h.max_hp,
        h.stamina,
        h.energy,
        cd
    );
    for mut t in &mut hero_q {
        t.0 = hero_text.clone();
    }

    let sq0 = &battle.squads[0];
    let sq1 = &battle.squads[1];
    let squads_text = format!(
        "[1] Vanguard: {} alive | {} | {} | Morale {:.0}%\n\
         [2] Skirmish: {} alive | {} | {} | Morale {:.0}%\n\
         Enemy Alive: {} | [Backspace] Retreat",
        battle.alive_in_squad(0),
        sq0.order.as_str(),
        sq0.formation.as_str(),
        sq0.morale,
        battle.alive_in_squad(1),
        sq1.order.as_str(),
        sq1.formation.as_str(),
        sq1.morale,
        battle.alive_on_side(UnitSide::Enemy),
    );
    for mut t in &mut squads_q {
        t.0 = squads_text.clone();
    }

    for mut t in &mut banner_q {
        t.0 = if campaign.banner_timer > 0.0 {
            campaign.banner_text.clone()
        } else {
            String::new()
        };
    }

    for mut n in &mut hp_q {
        n.width = Val::Percent((h.hp / h.max_hp * 100.0).clamp(0.0, 100.0));
    }
    for mut n in &mut stam_q {
        n.width = Val::Percent((h.stamina / h.max_stamina * 100.0).clamp(0.0, 100.0));
    }
    for mut n in &mut ener_q {
        n.width = Val::Percent((h.energy / h.max_energy * 100.0).clamp(0.0, 100.0));
    }
}
