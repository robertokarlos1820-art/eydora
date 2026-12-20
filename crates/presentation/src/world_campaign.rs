//! Bevy 0.15.3 presentation layer for EYDORA Prototype D:
//! Global Strategic Map (2 Cities, 1 Village, 2 States, Caravan, Enemy Warband)
//! with seamless transition to 3D Tactical Battle and return to the Global Map.
//! Low-End First rendering: single persistent Camera3d with Msaa::Off, Tonemapping::None, unlit vertex colors.

use bevy::{
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    window::{PresentMode, WindowResolution},
};
use eydora_content::GraphicsProfileConfig;
use eydora_simulation::{
    combat::{ActionKind, FighterInput},
    command::{
        CommandBattleSim, CommandEvent, Formation, SquadOrder, SquadRole, SquadSelection,
        UnitSide, FIELD_HALF_SIZE,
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
}

#[derive(Component)]
struct WorldSceneEntity;

#[derive(Component)]
struct BattleSceneEntity;

#[derive(Resource)]
struct CampaignState {
    world: WorldMapSim,
    active_encounter: Option<PendingEncounter>,
    battle: Option<CommandBattleSim>,
    battle_accumulator: f32,
    battle_selection: SquadSelection,
    battle_camera_yaw: f32,
    banner_text: String,
    banner_timer: f32,
}

#[derive(Resource)]
struct CampaignAssets {
    // Shared materials (unlit vertex colors -> 60-100 FPS on Intel UHD 610)
    normal_mat: Handle<StandardMaterial>,
    hit_flash_mat: Handle<StandardMaterial>,
    routing_mat: Handle<StandardMaterial>,
    pulse_mat: Handle<StandardMaterial>,
    // World map miniatures
    world_ground_mesh: Handle<Mesh>,
    solis_city_mesh: Handle<Mesh>,
    solis_village_mesh: Handle<Mesh>,
    iron_city_mesh: Handle<Mesh>,
    mountain_mesh: Handle<Mesh>,
    player_party_mesh: Handle<Mesh>,
    caravan_mesh: Handle<Mesh>,
    warband_mesh: Handle<Mesh>,
    // Tactical battle meshes
    battle_ground_mesh: Handle<Mesh>,
    hero_body_mesh: Handle<Mesh>,
    hero_sword_mesh: Handle<Mesh>,
    hero_shield_mesh: Handle<Mesh>,
    ally_vanguard_mesh: Handle<Mesh>,
    ally_skirmisher_mesh: Handle<Mesh>,
    enemy_vanguard_mesh: Handle<Mesh>,
    enemy_skirmisher_mesh: Handle<Mesh>,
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
struct WorldHudLeft;
#[derive(Component)]
struct WorldHudRight;
#[derive(Component)]
struct WorldBannerText;

// Tactical battle markers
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
            battle_accumulator: 0.0,
            battle_selection: SquadSelection::All,
            battle_camera_yaw: 0.0,
            banner_text: "PROTOTYPE D — EYDORA GLOBAL MAP".to_string(),
            banner_timer: 2.5,
        })
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "EYDORA — Prototype D (Global Map & Battle Loop)".into(),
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
    let routing_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.90, 0.45),
        unlit: true,
        ..default()
    });
    let pulse_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.30, 0.85, 1.0, 0.85),
        unlit: true,
        ..default()
    });

    // World map terrain: green Solis plains, darker Iron Dominion eastern hills, central river + bridge, road
    let world_ground_mesh = meshes.add(build_merged_box_mesh(&[
        // Western green plains (Kingdom of Solis)
        (
            Vec3::new(-WORLD_HALF_X * 0.55, -0.30, 0.0),
            Vec3::new(WORLD_HALF_X * 1.15, 0.4, WORLD_HALF_Z * 2.4),
            [0.24, 0.38, 0.20, 1.0],
        ),
        // Eastern dark highlands (Iron Dominion)
        (
            Vec3::new(WORLD_HALF_X * 0.55, -0.30, 0.0),
            Vec3::new(WORLD_HALF_X * 1.15, 0.4, WORLD_HALF_Z * 2.4),
            [0.32, 0.29, 0.24, 1.0],
        ),
        // River dividing the two states
        (
            Vec3::new(1.5, -0.18, 0.0),
            Vec3::new(2.2, 0.22, WORLD_HALF_Z * 2.2),
            [0.18, 0.42, 0.62, 1.0],
        ),
        // Stone bridge across the river
        (
            Vec3::new(1.5, -0.02, 1.0),
            Vec3::new(3.2, 0.14, 2.6),
            [0.54, 0.50, 0.44, 1.0],
        ),
        // Trade road: Solhaven -> Oakhaven
        (
            Vec3::new(-8.2, -0.06, -7.5),
            Vec3::new(12.0, 0.06, 1.1),
            [0.52, 0.44, 0.30, 1.0],
        ),
    ]));

    let solis_city_mesh = meshes.add(build_merged_box_mesh(&[
        // Walls
        (Vec3::new(0.0, 0.65, 0.0), Vec3::new(3.4, 1.3, 3.4), [0.64, 0.62, 0.56, 1.0]),
        // Central keep
        (Vec3::new(0.0, 1.85, 0.0), Vec3::new(1.5, 1.8, 1.5), [0.74, 0.72, 0.66, 1.0]),
        // Blue royal roof
        (Vec3::new(0.0, 2.95, 0.0), Vec3::new(1.7, 0.55, 1.7), [0.18, 0.42, 0.80, 1.0]),
        // Banner
        (Vec3::new(0.0, 3.65, 0.0), Vec3::new(0.14, 1.0, 0.14), [0.90, 0.74, 0.24, 1.0]),
    ]));

    let solis_village_mesh = meshes.add(build_merged_box_mesh(&[
        // Wheat field patch
        (Vec3::new(0.0, 0.04, 0.0), Vec3::new(3.2, 0.08, 3.2), [0.72, 0.62, 0.26, 1.0]),
        // Cottage 1
        (Vec3::new(-0.7, 0.45, -0.5), Vec3::new(0.95, 0.8, 0.85), [0.58, 0.44, 0.30, 1.0]),
        (Vec3::new(-0.7, 0.98, -0.5), Vec3::new(1.1, 0.32, 1.0), [0.68, 0.30, 0.18, 1.0]),
        // Cottage 2
        (Vec3::new(0.8, 0.42, 0.6), Vec3::new(0.85, 0.75, 0.80), [0.56, 0.42, 0.28, 1.0]),
        (Vec3::new(0.8, 0.92, 0.6), Vec3::new(1.0, 0.30, 0.95), [0.22, 0.46, 0.74, 1.0]),
    ]));

    let iron_city_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.75, 0.0), Vec3::new(3.6, 1.5, 3.6), [0.26, 0.24, 0.26, 1.0]),
        (Vec3::new(0.0, 2.1, 0.0), Vec3::new(1.6, 2.0, 1.6), [0.20, 0.18, 0.20, 1.0]),
        (Vec3::new(0.0, 3.25, 0.0), Vec3::new(1.8, 0.55, 1.8), [0.64, 0.16, 0.14, 1.0]),
        (Vec3::new(0.0, 3.95, 0.0), Vec3::new(0.16, 1.0, 0.16), [0.85, 0.22, 0.18, 1.0]),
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
        // Wagon chassis
        (Vec3::new(0.0, 0.35, 0.0), Vec3::new(0.95, 0.45, 1.45), [0.52, 0.34, 0.18, 1.0]),
        // White canvas canopy
        (Vec3::new(0.0, 0.85, 0.0), Vec3::new(0.88, 0.65, 1.25), [0.90, 0.86, 0.74, 1.0]),
    ]));

    let warband_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.48, 0.0), Vec3::new(1.0, 0.96, 1.0), [0.58, 0.14, 0.14, 1.0]),
        (Vec3::new(0.0, 1.22, 0.0), Vec3::new(0.50, 0.52, 0.50), [0.26, 0.24, 0.26, 1.0]),
        (Vec3::new(0.0, 1.95, -0.1), Vec3::new(0.10, 1.4, 0.10), [0.32, 0.22, 0.18, 1.0]),
        (Vec3::new(0.35, 2.40, -0.1), Vec3::new(0.68, 0.44, 0.08), [0.84, 0.18, 0.16, 1.0]),
    ]));

    // Tactical battle assets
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
        routing_mat,
        pulse_mat,
        world_ground_mesh,
        solis_city_mesh,
        solis_village_mesh,
        iron_city_mesh,
        mountain_mesh,
        player_party_mesh,
        caravan_mesh,
        warband_mesh,
        battle_ground_mesh,
        hero_body_mesh,
        hero_sword_mesh,
        hero_shield_mesh,
        ally_vanguard_mesh,
        ally_skirmisher_mesh,
        enemy_vanguard_mesh,
        enemy_skirmisher_mesh,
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

    // Decorative border mountains
    let mountain_coords = [
        (-19.0, 10.0),
        (-13.0, 12.0),
        (19.0, -9.0),
        (20.0, 13.0),
        (-20.0, -13.0),
    ];
    for (mx, mz) in mountain_coords {
        commands.spawn((
            Mesh3d(assets.mountain_mesh.clone()),
            MeshMaterial3d(assets.normal_mat.clone()),
            Transform::from_xyz(mx, 0.0, mz),
            WorldSceneEntity,
        ));
    }

    // Settlements (Solhaven, Oakhaven, Ironhold)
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

    // Player party figurine
    let p = &campaign.world.player;
    commands.spawn((
        Mesh3d(assets.player_party_mesh.clone()),
        MeshMaterial3d(assets.normal_mat.clone()),
        Transform::from_xyz(p.pos[0], 0.0, p.pos[1]),
        PlayerPartyVisual,
        WorldSceneEntity,
    ));

    // Autonomous Caravan figurine
    let c = &campaign.world.caravan;
    commands.spawn((
        Mesh3d(assets.caravan_mesh.clone()),
        MeshMaterial3d(assets.normal_mat.clone()),
        Transform::from_xyz(c.pos[0], 0.0, c.pos[1]),
        CaravanVisual,
        WorldSceneEntity,
    ));

    // Enemy Warband figurine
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

    // World Map HUD — Left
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
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgb(0.94, 0.96, 0.99)),
                WorldHudLeft,
            ));
        });

    // World Map HUD — Right (States, Caravan, Warband & Settlement Actions)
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
                Text::new("WORLD STATUS"),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgb(0.92, 0.95, 0.99)),
                WorldHudRight,
            ));
        });

    // Center-top banner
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
            BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.74)),
            WorldSceneEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new(""),
                TextFont {
                    font_size: 18.0,
                    ..default()
                },
                TextColor(Color::srgb(1.0, 0.88, 0.35)),
                WorldBannerText,
            ));
        });

    // Bottom controls legend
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
                    "GLOBAL MAP: WASD Move Party | Space: Pause/Resume | Tab: 1x/2x Speed\n\
                     NEAR SOLHAVEN/OAKHAVEN: [F1] Recruit (+2 Troops) | [F2] Buy Grain | [F3] Sell Grain | [F4] Rest & Heal | Touch Red Warband -> 3D Battle!",
                ),
                TextFont {
                    font_size: 12.5,
                    ..default()
                },
                TextColor(Color::srgb(0.84, 0.89, 0.94)),
            ));
        });
}

fn update_world_map_sim(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut campaign: ResMut<CampaignState>,
    mut next_state: ResMut<NextState<CampaignScreen>>,
) {
    let dt = time.delta_secs().min(0.05);
    if campaign.banner_timer > 0.0 {
        campaign.banner_timer = (campaign.banner_timer - dt).max(0.0);
    }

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

    // Settlement actions when near Solhaven or Oakhaven
    if keys.just_pressed(KeyCode::F1) && campaign.world.recruit_at_nearby_settlement() {
        campaign.banner_text = "RECRUITED +1 VANGUARD, +1 SKIRMISHER".to_string();
        campaign.banner_timer = 1.6;
    }
    if keys.just_pressed(KeyCode::F2) && campaign.world.buy_grain_at_nearby_settlement() {
        campaign.banner_text = "BOUGHT 1 GRAIN".to_string();
        campaign.banner_timer = 1.2;
    }
    if keys.just_pressed(KeyCode::F3) && campaign.world.sell_grain_at_nearby_settlement() {
        campaign.banner_text = "SOLD 1 GRAIN FOR PROFIT!".to_string();
        campaign.banner_timer = 1.2;
    }
    if keys.just_pressed(KeyCode::F4) && campaign.world.rest_at_nearby_settlement() {
        campaign.banner_text = "HERO RESTED & HEALED TO FULL HP".to_string();
        campaign.banner_timer = 1.5;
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
                campaign.banner_timer = 1.8;
            }
            WorldEvent::WarbandRespawned { warband_name } => {
                campaign.banner_text = format!("IRON DOMINION DEPLOYED {warband_name}!");
                campaign.banner_timer = 2.0;
            }
            WorldEvent::EncounterStarted { warband_name } => {
                campaign.banner_text = format!("ENGAGED {warband_name}! ENTERING 3D BATTLE...");
                campaign.banner_timer = 2.0;
            }
            _ => {}
        }
    }

    // Seamless transition into 3D Tactical Battle!
    if let Some(enc) = campaign.world.pending_encounter {
        let hero_hp = campaign.world.player.hero_hp;
        let vanguard = campaign.world.player.vanguard;
        let skirmishers = campaign.world.player.skirmishers;
        campaign.active_encounter = Some(enc);
        campaign.battle = Some(CommandBattleSim::new_custom(
            hero_hp,
            vanguard,
            skirmishers,
            enc.enemy_vanguard,
            enc.enemy_skirmishers,
        ));
        campaign.battle_accumulator = 0.0;
        campaign.battle_selection = SquadSelection::All;
        campaign.battle_camera_yaw = 0.0;
        next_state.set(CampaignScreen::TacticalBattle);
    }
}

fn sync_world_map_visuals(
    campaign: Res<CampaignState>,
    mut player_q: Query<&mut Transform, With<PlayerPartyVisual>>,
    mut caravan_q: Query<
        &mut Transform,
        (With<CaravanVisual>, Without<PlayerPartyVisual>, Without<WarbandVisual>),
    >,
    mut warband_q: Query<
        (&mut Transform, &mut Visibility),
        (With<WarbandVisual>, Without<PlayerPartyVisual>, Without<CaravanVisual>),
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
}

fn update_world_camera(
    time: Res<Time>,
    campaign: Res<CampaignState>,
    mut cam_q: Query<&mut Transform, With<Camera3d>>,
) {
    let dt = time.delta_secs();
    let p = campaign.world.player.pos;
    let target = Vec3::new(p[0], 0.0, p[1]);
    let desired = Vec3::new(p[0], 17.0, p[1] - 13.5);
    for mut tf in &mut cam_q {
        tf.translation = tf.translation.lerp(desired, (6.0 * dt).min(1.0));
        tf.look_at(target, Vec3::Y);
    }
}

fn update_world_hud(
    diagnostics: Res<DiagnosticsStore>,
    campaign: Res<CampaignState>,
    mut left_q: Query<&mut Text, (With<WorldHudLeft>, Without<WorldHudRight>, Without<WorldBannerText>)>,
    mut right_q: Query<&mut Text, (With<WorldHudRight>, Without<WorldHudLeft>, Without<WorldBannerText>)>,
    mut banner_q: Query<&mut Text, (With<WorldBannerText>, Without<WorldHudLeft>, Without<WorldHudRight>)>,
) {
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);

    let w = &campaign.world;
    let p = &w.player;
    let speed_str = if w.paused {
        "PAUSED"
    } else if w.time_scale > 1.5 {
        "2x"
    } else {
        "1x"
    };

    let left_text = format!(
        "EYDORA — Prototype D (Global Map)\n\
         FPS: {:.0}  |  Day {}, {:02.0}:00 [{}]\n\
         Gold: {}  |  Grain: {}  |  Battles Won: {}\n\
         Hero HP: {:.0}/{:.0}\n\
         Army: {} Vanguard + {} Skirmishers ({} total)",
        fps,
        w.day,
        w.hour.floor(),
        speed_str,
        p.gold,
        p.grain,
        p.battles_won,
        p.hero_hp,
        p.hero_max_hp,
        p.vanguard,
        p.skirmishers,
        p.vanguard + p.skirmishers,
    );
    for mut t in &mut left_q {
        t.0 = left_text.clone();
    }

    let nearby_line = if let Some(idx) = w.nearby_friendly_settlement() {
        let s = &w.settlements[idx];
        format!(
            "\nAT {} ({}):\n\
             [F1] Recruit +2 ({}g) | [F2] Buy Grain ({}g)\n\
             [F3] Sell Grain ({}g) | [F4] Rest & Heal",
            s.name,
            s.owner.name(),
            s.recruit_cost,
            s.grain_price,
            s.grain_price
        )
    } else {
        "\nMove near Solhaven (West City) or Oakhaven (Village) to trade/recruit.".to_string()
    };

    let warband_line = if w.warband.alive {
        format!(
            "Enemy Warband: {} ({} troops) — ACTIVE",
            w.warband.name,
            w.warband.vanguard + w.warband.skirmishers
        )
    } else {
        format!(
            "Enemy Warband: DEFEATED (respawns in {:.0}s)",
            w.warband.respawn_timer.max(0.0)
        )
    };

    let right_text = format!(
        "2 STATES: {} vs {}\n\
         Solhaven (City): Pros {:.0} | Grain {}g\n\
         Oakhaven (Village): Pros {:.0} | Grain {}g\n\
         Ironhold (Enemy City): Pros {:.0}\n\
         Caravan Deliveries: {}\n\
         {}{}",
        StateId::KingdomOfSolis.name(),
        StateId::IronDominion.name(),
        w.settlements[0].prosperity,
        w.settlements[0].grain_price,
        w.settlements[1].prosperity,
        w.settlements[1].grain_price,
        w.settlements[2].prosperity,
        w.caravan.deliveries_completed,
        warband_line,
        nearby_line,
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
}

// ============================================================================
// TACTICAL BATTLE SCENE (REUSES CommandBattleSim FROM PROTOTYPE C!)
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

    // Hold position banners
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

    // Shard Pulse ring
    commands.spawn((
        Mesh3d(assets.pulse_ring_mesh.clone()),
        MeshMaterial3d(assets.pulse_mat.clone()),
        Transform::from_xyz(0.0, 0.18, 0.0),
        Visibility::Hidden,
        PulseRingVisual,
        BattleSceneEntity,
    ));

    // Hero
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

    // Squad units (exact troop counts from Global Map!)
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

    // Battle HUD — Top-left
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

    // Battle HUD — Top-right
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

    // Battle Banner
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

    // Bottom Battle controls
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
                    "BATTLE: WASD Move | LMB/J Sword | RMB/K Shield/Parry | Space Dodge | Q/E Shard Pulse | [1/2/3] Squads | [F1-F6] Orders/Formations\n\
                     RETURN TO GLOBAL MAP: [Enter] after Victory/Defeat, or [Backspace] to Retreat at any time",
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
    let finish_pressed = battle_over && (keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Escape));

    if retreat_pressed || finish_pressed {
        if let (Some(enc), Some(battle)) = (campaign.active_encounter.take(), campaign.battle.take()) {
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
        campaign.battle_camera_yaw += 2.0 * dt;
    }
    if keys.pressed(KeyCode::ArrowRight) {
        campaign.battle_camera_yaw -= 2.0 * dt;
    }

    let cam_fwd_x = campaign.battle_camera_yaw.sin();
    let cam_fwd_z = campaign.battle_camera_yaw.cos();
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

    campaign.battle_accumulator += dt;
    while campaign.battle_accumulator >= FIXED_DT {
        campaign.battle_accumulator -= FIXED_DT;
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
                    campaign.banner_text = "SHARD PULSE!".to_string();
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
        tf.translation = Vec3::new(h.pos[0], 0.0, h.pos[1]);
        let base_rot = Quat::from_rotation_y(h.yaw);
        let extra_rot = match h.action {
            ActionKind::Dead => Quat::from_rotation_x(-1.45),
            ActionKind::Dodge => Quat::from_rotation_x(0.42),
            ActionKind::AbilityCast => Quat::from_rotation_y(h.action_progress() * 1.5),
            _ => Quat::IDENTITY,
        };
        tf.rotation = base_rot * extra_rot;
        if h.action == ActionKind::Dead {
            tf.translation.y = 0.25;
        }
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
            let r = 0.8 + p * 4.5;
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
    let yaw = campaign.battle_camera_yaw;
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
         Hero HP: {:.0}/{:.0} | Stam: {:.0} | Energy: {:.0}\n\
         Shard Pulse [Q/E]: {}",
        fps, h.hp, h.max_hp, h.stamina, h.energy, cd
    );
    for mut t in &mut hero_q {
        t.0 = hero_text.clone();
    }

    let sq0 = &battle.squads[0];
    let sq1 = &battle.squads[1];
    let squads_text = format!(
        "[1] Vanguard: {} alive | {} | {} | Morale {:.0}%\n\
         [2] Skirmish: {} alive | {} | {} | Morale {:.0}%\n\
         Enemy Alive: {} | Press [Backspace] to Retreat",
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

    let hp_pct = (h.hp / h.max_hp * 100.0).clamp(0.0, 100.0);
    let stam_pct = (h.stamina / h.max_stamina * 100.0).clamp(0.0, 100.0);
    let ener_pct = (h.energy / h.max_energy * 100.0).clamp(0.0, 100.0);

    for mut node in &mut hp_q {
        node.width = Val::Percent(hp_pct);
    }
    for mut node in &mut stam_q {
        node.width = Val::Percent(stam_pct);
    }
    for mut node in &mut ener_q {
        node.width = Val::Percent(ener_pct);
    }
}
