//! Bevy 0.15.3 presentation layer for EYDORA Prototype E (Divine Legacy + Global Map + Battle):
//! - Global Map: 2 Cities, 1 Village, 2 States, Caravan, Enemy Warband, Sunken Sanctum, Storm Hunters
//! - Dungeon: Sunken Sanctum with 2 Sentinels + Storm Warden Mini-Boss (Lightning Nova telegraph)
//! - Unique Divine Shard: 4 canonical applications (Absorb / Forge Weapon / Bind to Army / Enshrine in Solhaven)
//!   with real combat modifiers and visible world-state consequences.
//! - Low-End First: single persistent Camera3d with Msaa::Off, Tonemapping::None, unlit vertex colors.

use bevy::{
    app::AppExit,
    audio::AudioSource,
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    window::{MonitorSelection, PresentMode, WindowPosition, WindowResolution},
};
use eydora_content::GraphicsProfileConfig;
use eydora_core::EntityId;
use eydora_simulation::{
    character::Discipline,
    combat::{ActionKind, CombatEvent, Fighter, FighterInput},
    command::{
        CommandBattleSim, CommandEvent, Formation, ProjectileKind, SquadOrder, SquadSelection,
        UnitSide, FIELD_HALF_SIZE,
    },
    save::{SaveGame, DEFAULT_SAVE_PATH},
    shard::{
        DungeonSim, ShardApplication, ShardLocation, WorldClimateState, DUNGEON_HALF_X,
        DUNGEON_HALF_Z,
    },
    troops::{ArmyRoster, TroopType},
    world_map::{
        localize_settlement_name, world_river_x, world_terrain_height, BattleBiome, BattleOutcome,
        HeroOrigin, PendingEncounter, PoiKind, SettlementKind, StateId, WorldEvent, WorldMapSim,
        WORLD_BRIDGE_ZS, WORLD_HALF_X, WORLD_HALF_Z,
    },
};

use crate::{
    build_merged_box_mesh,
    glb_loader::load_embedded_glb,
    i18n::{class_title, climate_label, item_name, shard_location_label, Language},
    icons::UiIcons,
    sfx::{AmbienceAudio, SfxAssets},
    stylized_shader::{StylizedMaterial, StylizedShaderPlugin, StylizedUniform},
    textures::{build_painted_ground_texture, build_stone_steel_texture},
    ui_panels::{
        load_embedded_cyrillic_font, spawn_army_modal, spawn_character_create_ui,
        spawn_diplomacy_modal, spawn_inventory_modal, spawn_loot_modal, spawn_main_menu_ui,
        spawn_market_quests_modal, spawn_settings_modal, spawn_world_toolbar, ModalRoot, UiAction,
        UiFont,
    },
    visuals::{
        build_battle_ground_mesh, build_battle_ground_mesh_for_biome, build_hero_body_mesh,
        build_hero_leg_mesh, build_hero_shield_mesh, build_hero_sword_mesh, build_poi_mesh,
        build_ruined_column_mesh, build_shadow_disc_mesh, build_siege_fortress_mesh,
        build_siege_wall_mesh, build_slash_arc_mesh, build_spark_mesh, build_stone_bridge_mesh,
        build_world_ground_mesh,
    },
};

const FIXED_DT: f32 = 1.0 / 60.0;

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
enum CampaignScreen {
    #[default]
    Loading,
    MainMenu,
    CharacterCreate,
    WorldMap,
    TacticalBattle,
    Dungeon,
}

#[derive(Component)]
struct MenuSceneEntity;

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
    lang: Language,
    show_character_panel: bool,
    show_market_panel: bool,
    show_army_panel: bool,
    show_settings_panel: bool,
    show_diplomacy_panel: bool,
    vsync_enabled: bool,
    low_res_mode: bool,
    modal_dirty: bool,
    banner_text: String,
    banner_timer: f32,
}

#[derive(Resource)]
struct CampaignAssets {
    // Shared materials (unlit vertex colors -> 60-100 FPS on Intel UHD 610)
    normal_mat: Handle<StandardMaterial>,
    ground_mat: Handle<StandardMaterial>,
    stone_mat: Handle<StandardMaterial>,
    shadow_mat: Handle<StandardMaterial>,
    cel_ground_mat: Handle<StylizedMaterial>,
    cel_stone_mat: Handle<StylizedMaterial>,
    cel_unit_mat: Handle<StylizedMaterial>,
    hit_flash_mat: Handle<StandardMaterial>,
    telegraph_mat: Handle<StandardMaterial>,
    stagger_mat: Handle<StandardMaterial>,
    routing_mat: Handle<StandardMaterial>,
    pulse_mat: Handle<StandardMaterial>,
    nova_warn_mat: Handle<StandardMaterial>,
    spark_hit_mat: Handle<StandardMaterial>,
    spark_gold_mat: Handle<StandardMaterial>,
    spark_cyan_mat: Handle<StandardMaterial>,
    slash_gold_mesh: Handle<Mesh>,
    slash_storm_mesh: Handle<Mesh>,
    spark_mesh: Handle<Mesh>,
    shadow_disc_mesh: Handle<Mesh>,
    ruined_column_mesh: Handle<Mesh>,
    siege_wall_mesh: Handle<Mesh>,
    // World map miniatures
    world_ground_mesh: Handle<Mesh>,
    solis_city_mesh: Handle<Mesh>,
    solhaven_mesh: Handle<Mesh>,
    aurenport_mesh: Handle<Mesh>,
    solis_village_mesh: Handle<Mesh>,
    dominion_village_mesh: Handle<Mesh>,
    solis_fort_mesh: Handle<Mesh>,
    iron_city_mesh: Handle<Mesh>,
    iron_fort_mesh: Handle<Mesh>,
    poi_font_mesh: Handle<Mesh>,
    poi_shrine_mesh: Handle<Mesh>,
    poi_ruins_mesh: Handle<Mesh>,
    bridge_mesh: Handle<Mesh>,
    sanctum_mesh: Handle<Mesh>,
    ashen_forge_mesh: Handle<Mesh>,
    storm_spire_mesh: Handle<Mesh>,
    mountain_mesh: Handle<Mesh>,
    pine_tree_mesh: Handle<Mesh>,
    cypress_tree_mesh: Handle<Mesh>,
    player_party_mesh: Handle<Mesh>,
    caravan_mesh: Handle<Mesh>,
    warband_mesh: Handle<Mesh>,
    storm_hunter_mesh: Handle<Mesh>,
    world_monster_mesh: Handle<Mesh>,
    colossus_battle_mesh: Handle<Mesh>,
    // Tactical battle & dungeon meshes
    battle_ground_mesh: Handle<Mesh>,
    dungeon_ground_mesh: Handle<Mesh>,
    hero_body_mesh: Handle<Mesh>,
    hero_leg_mesh: Handle<Mesh>,
    hero_sword_mesh: Handle<Mesh>,
    hero_storm_sword_mesh: Handle<Mesh>,
    hero_shield_mesh: Handle<Mesh>,
    ally_vanguard_mesh: Handle<Mesh>,
    ally_skirmisher_mesh: Handle<Mesh>,
    ally_cavalry_mesh: Handle<Mesh>,
    ally_archer_mesh: Handle<Mesh>,
    ally_mage_mesh: Handle<Mesh>,
    enemy_vanguard_mesh: Handle<Mesh>,
    enemy_skirmisher_mesh: Handle<Mesh>,
    enemy_archer_mesh: Handle<Mesh>,
    arrow_mesh: Handle<Mesh>,
    lightning_orb_mesh: Handle<Mesh>,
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
struct WorldMonsterVisual;
#[derive(Component)]
struct AiLordVisual {
    index: usize,
}
#[derive(Component)]
struct SolhavenSpireVisual;
#[derive(Component)]
struct WorldHudLeft;
#[derive(Component)]
struct WorldHudRight;
#[derive(Component)]
struct WorldBannerText;
#[derive(Component)]
struct WorldLegendText;
#[derive(Component)]
struct FloatingMapLabel {
    target: MapLabelTarget,
}
#[derive(Clone, Copy)]
enum MapLabelTarget {
    Settlement(usize),
    Sanctum,
    AshenForge,
    Colossus,
    AiLord(usize),
    Poi(usize),
}
#[derive(Component)]
struct MinimapDot {
    target: MinimapTarget,
}
#[derive(Clone, Copy)]
enum MinimapTarget {
    Player,
    Caravan,
    Warband,
    StormHunter,
    Colossus,
    AiLord(usize),
}
#[derive(Component)]
struct DungeonLegendText;
#[derive(Component)]
struct BattleLegendText;

// Battle & Dungeon shared markers
#[derive(Component)]
struct HeroRoot;
#[derive(Component)]
struct HeroBodyVisual;
#[derive(Component)]
struct HeroLeftLeg;
#[derive(Component)]
struct HeroRightLeg;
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
struct ProjectileVisual;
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

#[derive(Component)]
struct SlashVfx {
    lifetime: f32,
    max_life: f32,
    spin_speed: f32,
    base_scale: f32,
}

#[derive(Component)]
struct SparkVfx {
    vel: Vec3,
    lifetime: f32,
    max_life: f32,
}

#[derive(Clone, Copy)]
enum HpBarTarget {
    BattleUnit(usize),
    DungeonEnemy(EntityId),
}

#[derive(Component)]
struct FloatingHpBar {
    target: HpBarTarget,
    bar_width: f32,
}

#[derive(Component)]
struct FloatingHpBarFill;

#[derive(Component)]
struct FloatingCritText {
    world_pos: Vec3,
    lifetime: f32,
}

pub fn run_prototype_d() {
    let config = GraphicsProfileConfig::survival_default();

    App::new()
        .insert_resource(ClearColor(Color::srgb(0.60, 0.70, 0.78)))
        .insert_resource(CampaignState {
            world: WorldMapSim::new(),
            active_encounter: None,
            battle: None,
            dungeon: None,
            accumulator: 0.0,
            battle_selection: SquadSelection::All,
            camera_yaw: 0.0,
            lang: Language::Ru,
            show_character_panel: false,
            show_market_panel: false,
            show_army_panel: false,
            show_settings_panel: false,
            show_diplomacy_panel: false,
            vsync_enabled: false,
            low_res_mode: false,
            modal_dirty: false,
            banner_text:
                "EYDORA v0.12 — [G] Дипломатия/Осада | [I] Инвентарь | [U] Армия | [T] Рынок | [O] Настройки/Звук | [L] RU/EN"
                    .to_string(),
            banner_timer: 4.0,
        })
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "EYDORA — Расколотая Божественность (v0.12)".into(),
                    resolution: WindowResolution::new(
                        config.default_window_width.min(1200.0),
                        config.default_window_height.min(660.0),
                    ),
                    position: WindowPosition::Centered(MonitorSelection::Primary),
                    present_mode: PresentMode::AutoNoVsync,
                    ..default()
                }),
                ..default()
            }),
            FrameTimeDiagnosticsPlugin::default(),
            StylizedShaderPlugin,
        ))
        .init_state::<CampaignScreen>()
        .add_systems(Startup, setup_shared_camera_and_assets)
        // Main Menu & Character Creation lifecycle
        .add_systems(OnEnter(CampaignScreen::MainMenu), spawn_main_menu_scene)
        .add_systems(
            OnExit(CampaignScreen::MainMenu),
            despawn_marked::<MenuSceneEntity>,
        )
        .add_systems(
            OnEnter(CampaignScreen::CharacterCreate),
            spawn_character_create_scene,
        )
        .add_systems(
            OnExit(CampaignScreen::CharacterCreate),
            despawn_marked::<MenuSceneEntity>,
        )
        .add_systems(
            Update,
            (handle_menu_buttons, update_menu_camera).run_if(
                in_state(CampaignScreen::MainMenu).or(in_state(CampaignScreen::CharacterCreate)),
            ),
        )
        // World Map lifecycle
        .add_systems(OnEnter(CampaignScreen::WorldMap), spawn_world_map_scene)
        .add_systems(
            OnExit(CampaignScreen::WorldMap),
            (
                despawn_marked::<WorldSceneEntity>,
                despawn_marked::<ModalRoot>,
            ),
        )
        .add_systems(
            Update,
            (
                handle_modal_buttons,
                update_world_map_sim,
                rebuild_modal_ui_if_dirty,
                sync_world_map_visuals,
                sync_ai_lords_visuals,
                update_world_camera,
                update_world_labels_and_minimap,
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
                sync_battle_projectiles,
                update_combat_vfx,
                update_battle_camera,
                update_battle_hp_bars,
                update_floating_crit_texts,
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
                update_combat_vfx,
                update_dungeon_camera,
                update_dungeon_hp_bars,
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
    mut cel_materials: ResMut<Assets<StylizedMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut fonts: ResMut<Assets<Font>>,
    mut audio_assets: ResMut<Assets<AudioSource>>,
    mut next_state: ResMut<NextState<CampaignScreen>>,
) {
    let font_handle = load_embedded_cyrillic_font(&mut fonts);
    commands.insert_resource(UiFont(font_handle));
    commands.insert_resource(UiIcons::build(&mut images));
    commands.insert_resource(SfxAssets::build(&mut audio_assets));
    // Persistent Low-End First camera with Warband/Titan-Quest distance horizon fog!
    commands.spawn((
        Camera3d::default(),
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
        DistanceFog {
            color: Color::srgb(0.62, 0.71, 0.78),
            falloff: FogFalloff::Linear {
                start: 38.0,
                end: 105.0,
            },
            ..default()
        },
        Transform::from_xyz(-10.0, 18.0, -20.0).looking_at(Vec3::new(-10.0, 0.0, -5.0), Vec3::Y),
    ));

    let ground_tex = images.add(build_painted_ground_texture());
    let ground_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(ground_tex.clone()),
        unlit: true,
        ..default()
    });
    let stone_tex = images.add(build_stone_steel_texture());
    let stone_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(stone_tex.clone()),
        unlit: true,
        ..default()
    });
    let base_uniform = StylizedUniform {
        sun_dir: Vec4::new(0.48, 0.80, 0.36, 0.0),
        sun_color: Vec4::new(1.0, 0.95, 0.84, 1.0),
        shadow_tint: Vec4::new(0.48, 0.56, 0.70, 1.0),
        fog_color: Vec4::new(0.60, 0.70, 0.78, 1.0),
        params: Vec4::new(0.45, 58.0, 145.0, 1.0),
    };
    let cel_ground_mat = cel_materials.add(StylizedMaterial {
        uniform: base_uniform,
        base_tex: ground_tex.clone(),
    });
    let cel_stone_mat = cel_materials.add(StylizedMaterial {
        uniform: StylizedUniform {
            params: Vec4::new(0.60, 42.0, 115.0, 1.0),
            ..base_uniform
        },
        base_tex: stone_tex,
    });
    let cel_unit_mat = cel_materials.add(StylizedMaterial {
        uniform: StylizedUniform {
            params: Vec4::new(0.85, 52.0, 138.0, 0.0),
            ..base_uniform
        },
        base_tex: ground_tex,
    });
    let shadow_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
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
    let spark_hit_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.42, 0.14),
        unlit: true,
        ..default()
    });
    let spark_gold_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.90, 0.34),
        unlit: true,
        ..default()
    });
    let spark_cyan_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.32, 0.96, 1.0),
        unlit: true,
        ..default()
    });
    let slash_gold_mesh = meshes.add(build_slash_arc_mesh([1.0, 0.92, 0.62, 1.0]));
    let slash_storm_mesh = meshes.add(build_slash_arc_mesh([0.28, 0.96, 1.0, 1.0]));
    let spark_mesh = meshes.add(build_spark_mesh());
    let shadow_disc_mesh = meshes.add(build_shadow_disc_mesh(0.65));
    let ruined_column_mesh = meshes.add(build_ruined_column_mesh());
    let siege_wall_mesh = meshes.add(build_siege_wall_mesh());

    // World map terrain (hills, winding Great Divide river, Sunken Lake, bridges, trade roads)
    let world_ground_mesh = meshes.add(build_world_ground_mesh(WORLD_HALF_X, WORLD_HALF_Z));

    // Original sculpted low-poly glTF 2.0 (.glb) 3D models — UNIQUE per city, fort, and village!
    let solis_city_mesh = meshes.add(load_embedded_glb(include_bytes!(
        "../assets/models/solis_castle.glb"
    )));
    let solhaven_mesh = meshes.add(load_embedded_glb(include_bytes!(
        "../assets/models/solhaven_acropolis.glb"
    )));
    let aurenport_mesh = meshes.add(load_embedded_glb(include_bytes!(
        "../assets/models/aurenport_harbor.glb"
    )));

    let storm_spire_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 4.6, 0.0), Vec3::new(0.55, 2.4, 0.55), [0.22, 0.85, 1.0, 1.0]),
        (Vec3::new(0.0, 6.1, 0.0), Vec3::new(0.95, 0.55, 0.95), [0.75, 0.96, 1.0, 1.0]),
    ]));

    let solis_village_mesh = meshes.add(load_embedded_glb(include_bytes!(
        "../assets/models/medieval_village.glb"
    )));
    let dominion_village_mesh = meshes.add(load_embedded_glb(include_bytes!(
        "../assets/models/dominion_mining_village.glb"
    )));

    let iron_city_mesh = meshes.add(load_embedded_glb(include_bytes!(
        "../assets/models/iron_citadel.glb"
    )));

    let solis_fort_mesh = meshes.add(load_embedded_glb(include_bytes!(
        "../assets/models/dawn_fort.glb"
    )));

    let iron_fort_mesh = meshes.add(load_embedded_glb(include_bytes!(
        "../assets/models/ashen_keep.glb"
    )));
    let poi_font_mesh = meshes.add(build_poi_mesh(PoiKind::HealingFont));
    let poi_shrine_mesh = meshes.add(build_poi_mesh(PoiKind::ExperienceShrine));
    let poi_ruins_mesh = meshes.add(build_poi_mesh(PoiKind::TreasureRuins));
    let bridge_mesh = meshes.add(build_stone_bridge_mesh());

    // Sunken Sanctum (Dungeon 1 - Cyan Storm Crystal)
    let sanctum_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.35, 0.0), Vec3::new(3.2, 0.7, 3.2), [0.26, 0.28, 0.34, 1.0]),
        (Vec3::new(-1.1, 1.35, -1.1), Vec3::new(0.55, 2.0, 0.55), [0.34, 0.36, 0.42, 1.0]),
        (Vec3::new(1.1, 1.35, -1.1), Vec3::new(0.55, 2.0, 0.55), [0.34, 0.36, 0.42, 1.0]),
        (Vec3::new(0.0, 2.2, 0.0), Vec3::new(0.75, 2.8, 0.75), [0.22, 0.86, 1.0, 1.0]),
    ]));

    // Ashen Forge (Dungeon 2 - Fiery Orange Flame Crystal)
    let ashen_forge_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.40, 0.0), Vec3::new(3.4, 0.8, 3.4), [0.22, 0.16, 0.14, 1.0]),
        (Vec3::new(-1.1, 1.4, -1.1), Vec3::new(0.6, 2.0, 0.6), [0.30, 0.20, 0.18, 1.0]),
        (Vec3::new(1.1, 1.4, -1.1), Vec3::new(0.6, 2.0, 0.6), [0.30, 0.20, 0.18, 1.0]),
        (Vec3::new(0.0, 2.2, 0.0), Vec3::new(0.85, 2.8, 0.85), [1.0, 0.42, 0.12, 1.0]),
    ]));

    let mountain_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 1.1, 0.0), Vec3::new(3.4, 2.2, 3.4), [0.38, 0.37, 0.36, 1.0]),
        (Vec3::new(0.0, 2.6, 0.0), Vec3::new(2.0, 1.4, 2.0), [0.46, 0.45, 0.44, 1.0]),
        (Vec3::new(0.0, 3.5, 0.0), Vec3::new(1.0, 0.7, 1.0), [0.82, 0.84, 0.88, 1.0]),
    ]));
    let pine_tree_mesh = meshes.add(load_embedded_glb(include_bytes!(
        "../assets/models/pine_tree.glb"
    )));
    let cypress_tree_mesh = meshes.add(load_embedded_glb(include_bytes!(
        "../assets/models/cypress_tree.glb"
    )));
    let colossus_battle_mesh = meshes.add(load_embedded_glb(include_bytes!(
        "../assets/models/stone_colossus.glb"
    )));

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

    // Giant Stone Colossus World Monster (sculpted .glb model with glowing Earth Shard core!)
    let world_monster_mesh = colossus_battle_mesh.clone();

    // Battle & Dungeon meshes
    let battle_ground_mesh = meshes.add(build_battle_ground_mesh(FIELD_HALF_SIZE));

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

    let hero_body_mesh = meshes.add(build_hero_body_mesh(None));
    let hero_leg_mesh = meshes.add(build_hero_leg_mesh());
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

    // Sculpted low-poly glTF 2.0 (.glb) allied unit models (embedded in .exe!)
    let ally_vanguard_mesh = meshes.add(load_embedded_glb(include_bytes!(
        "../assets/models/solis_knight.glb"
    )));
    let ally_skirmisher_mesh = meshes.add(build_soldier_mesh(
        [0.16, 0.66, 0.62, 1.0],
        [0.24, 0.44, 0.46, 1.0],
        false,
    ));
    let ally_cavalry_mesh = meshes.add(load_embedded_glb(include_bytes!(
        "../assets/models/solis_cavalry.glb"
    )));
    let ally_archer_mesh = meshes.add(load_embedded_glb(include_bytes!(
        "../assets/models/solis_archer.glb"
    )));
    let ally_mage_mesh = meshes.add(load_embedded_glb(include_bytes!(
        "../assets/models/storm_mage.glb"
    )));
    // Sculpted Iron Dominion Enemy .glb models!
    let enemy_vanguard_mesh = meshes.add(load_embedded_glb(include_bytes!(
        "../assets/models/dominion_knight.glb"
    )));
    let enemy_skirmisher_mesh = meshes.add(load_embedded_glb(include_bytes!(
        "../assets/models/dominion_raider.glb"
    )));
    let enemy_archer_mesh = meshes.add(load_embedded_glb(include_bytes!(
        "../assets/models/dominion_archer.glb"
    )));
    let arrow_mesh = meshes.add(build_merged_box_mesh(&[(
        Vec3::ZERO,
        Vec3::new(0.08, 0.08, 0.95),
        [0.95, 0.86, 0.42, 1.0],
    )]));
    let lightning_orb_mesh = meshes.add(build_merged_box_mesh(&[(
        Vec3::ZERO,
        Vec3::new(0.32, 0.32, 0.32),
        [0.28, 0.92, 1.0, 1.0],
    )]));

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
        ground_mat,
        stone_mat,
        shadow_mat,
        cel_ground_mat,
        cel_stone_mat,
        cel_unit_mat,
        hit_flash_mat,
        telegraph_mat,
        stagger_mat,
        routing_mat,
        pulse_mat,
        nova_warn_mat,
        spark_hit_mat,
        spark_gold_mat,
        spark_cyan_mat,
        slash_gold_mesh,
        slash_storm_mesh,
        spark_mesh,
        shadow_disc_mesh,
        ruined_column_mesh,
        siege_wall_mesh,
        world_ground_mesh,
        solis_city_mesh,
        solhaven_mesh,
        aurenport_mesh,
        solis_village_mesh,
        dominion_village_mesh,
        solis_fort_mesh,
        iron_city_mesh,
        iron_fort_mesh,
        poi_font_mesh,
        poi_shrine_mesh,
        poi_ruins_mesh,
        bridge_mesh,
        sanctum_mesh,
        ashen_forge_mesh,
        storm_spire_mesh,
        mountain_mesh,
        pine_tree_mesh,
        cypress_tree_mesh,
        player_party_mesh,
        caravan_mesh,
        warband_mesh,
        storm_hunter_mesh,
        world_monster_mesh,
        colossus_battle_mesh,
        battle_ground_mesh,
        dungeon_ground_mesh,
        hero_body_mesh,
        hero_leg_mesh,
        hero_sword_mesh,
        hero_storm_sword_mesh,
        hero_shield_mesh,
        ally_vanguard_mesh,
        ally_skirmisher_mesh,
        ally_cavalry_mesh,
        ally_archer_mesh,
        ally_mage_mesh,
        enemy_vanguard_mesh,
        enemy_skirmisher_mesh,
        enemy_archer_mesh,
        arrow_mesh,
        lightning_orb_mesh,
        boss_body_mesh,
        sentinel_body_mesh,
        banner0_mesh,
        banner1_mesh,
        pulse_ring_mesh,
    });

    next_state.set(CampaignScreen::MainMenu);
}

fn spawn_menu_backdrop(
    commands: &mut Commands,
    assets: &CampaignAssets,
    sfx: &SfxAssets,
) {
    sfx.spawn_loop(commands, &sfx.world_ambience, 0.14, MenuSceneEntity);
    // Stylized cel-shaded world terrain + Solhaven Acropolis diorama right in front of the menu camera!
    commands.spawn((
        Mesh3d(assets.world_ground_mesh.clone()),
        MeshMaterial3d(assets.cel_ground_mat.clone()),
        Transform::default(),
        MenuSceneEntity,
    ));
    let sy = world_terrain_height(-42.0, -11.0).max(0.05);
    commands
        .spawn((
            Mesh3d(assets.solhaven_mesh.clone()),
            MeshMaterial3d(assets.cel_unit_mat.clone()),
            Transform::from_xyz(-42.0, sy, -11.0).with_scale(Vec3::splat(1.35)),
            MenuSceneEntity,
        ))
        .with_children(|p| {
            p.spawn((
                Mesh3d(assets.shadow_disc_mesh.clone()),
                MeshMaterial3d(assets.shadow_mat.clone()),
                Transform::default().with_scale(Vec3::splat(3.6)),
            ));
        });
    for (ti, &(tx, tz)) in [
        (-48.0, -6.0), (-50.0, -14.0), (-36.0, -5.0), (-34.0, -16.0),
        (-45.0, -18.0), (-39.0, -3.0), (-52.0, -9.0), (-32.0, -11.0),
    ]
    .iter()
    .enumerate()
    {
        let ty = world_terrain_height(tx, tz).max(0.05);
        let tmesh = if ti % 2 == 0 {
            assets.cypress_tree_mesh.clone()
        } else {
            assets.pine_tree_mesh.clone()
        };
        commands.spawn((
            Mesh3d(tmesh),
            MeshMaterial3d(assets.cel_unit_mat.clone()),
            Transform::from_xyz(tx, ty, tz).with_scale(Vec3::splat(1.3)),
            MenuSceneEntity,
        ));
    }
    let fy = world_terrain_height(-36.0, -14.0).max(0.08);
    commands.spawn((
        Mesh3d(assets.poi_font_mesh.clone()),
        MeshMaterial3d(assets.cel_unit_mat.clone()),
        Transform::from_xyz(-36.0, fy, -14.0).with_scale(Vec3::splat(1.2)),
        MenuSceneEntity,
    ));
    // Pre-warm opaque StandardMaterial pipeline during menu load so 3D battles render on frame 1!
    commands.spawn((
        Mesh3d(assets.player_party_mesh.clone()),
        MeshMaterial3d(assets.normal_mat.clone()),
        Transform::from_xyz(-42.0, -8.0, -11.0).with_scale(Vec3::splat(0.01)),
        MenuSceneEntity,
    ));
}

fn spawn_main_menu_scene(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    assets: Res<CampaignAssets>,
    sfx: Res<SfxAssets>,
    ui_font: Res<UiFont>,
) {
    spawn_menu_backdrop(&mut commands, &assets, &sfx);
    let has_save = std::path::Path::new(DEFAULT_SAVE_PATH).exists();
    spawn_main_menu_ui(&mut commands, &ui_font.0, campaign.lang, has_save, MenuSceneEntity);
}

fn spawn_character_create_scene(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    assets: Res<CampaignAssets>,
    sfx: Res<SfxAssets>,
    icons: Res<UiIcons>,
    ui_font: Res<UiFont>,
) {
    spawn_menu_backdrop(&mut commands, &assets, &sfx);
    spawn_character_create_ui(
        &mut commands,
        &ui_font.0,
        &icons,
        campaign.lang,
        MenuSceneEntity,
    );
}

fn update_menu_camera(time: Res<Time>, mut cam_q: Query<&mut Transform, With<Camera3d>>) {
    let t = time.elapsed_secs() * 0.16;
    let focus = Vec3::new(-42.0, 2.2, -11.0);
    let pos = Vec3::new(focus.x + t.cos() * 20.0, 12.5, focus.z + t.sin() * 20.0);
    for mut tf in &mut cam_q {
        *tf = Transform::from_translation(pos).looking_at(focus, Vec3::Y);
    }
}

fn handle_menu_buttons(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut campaign: ResMut<CampaignState>,
    assets: Res<CampaignAssets>,
    sfx: Res<SfxAssets>,
    icons: Res<UiIcons>,
    ui_font: Res<UiFont>,
    state: Res<State<CampaignScreen>>,
    mut next_state: ResMut<NextState<CampaignScreen>>,
    mut exit_events: EventWriter<AppExit>,
    menu_entities: Query<Entity, With<MenuSceneEntity>>,
    interaction_q: Query<(&Interaction, &UiAction), Changed<Interaction>>,
) {
    let mut lang_toggled = keys.just_pressed(KeyCode::KeyL);

    // Keyboard [Enter] shortcut for fast menu navigation
    if keys.just_pressed(KeyCode::Enter) {
        if *state.get() == CampaignScreen::MainMenu {
            sfx.play(&mut commands, &sfx.ui_click, 0.55);
            next_state.set(CampaignScreen::CharacterCreate);
            return;
        } else if *state.get() == CampaignScreen::CharacterCreate {
            sfx.play(&mut commands, &sfx.victory_fanfare, 0.65);
            campaign.world = WorldMapSim::new_with_origin(HeroOrigin::SolisKnight);
            campaign.show_character_panel = false;
            campaign.show_market_panel = false;
            campaign.show_army_panel = false;
            campaign.show_settings_panel = false;
            campaign.show_diplomacy_panel = false;
            next_state.set(CampaignScreen::WorldMap);
            return;
        }
    }

    for (interaction, action) in &interaction_q {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match *action {
            UiAction::MenuNewGame => {
                sfx.play(&mut commands, &sfx.ui_click, 0.55);
                next_state.set(CampaignScreen::CharacterCreate);
            }
            UiAction::MenuContinue => {
                if let Ok(save) = SaveGame::load_from_file(DEFAULT_SAVE_PATH) {
                    sfx.play(&mut commands, &sfx.victory_fanfare, 0.55);
                    campaign.world = save.world;
                    campaign.show_character_panel = false;
                    campaign.show_market_panel = false;
                    campaign.show_army_panel = false;
                    campaign.show_settings_panel = false;
                    campaign.show_diplomacy_panel = false;
                    next_state.set(CampaignScreen::WorldMap);
                }
            }
            UiAction::MenuBackToMain => {
                sfx.play(&mut commands, &sfx.ui_click, 0.50);
                next_state.set(CampaignScreen::MainMenu);
            }
            UiAction::StartOrigin(origin) => {
                sfx.play(&mut commands, &sfx.victory_fanfare, 0.65);
                campaign.world = WorldMapSim::new_with_origin(origin);
                campaign.show_character_panel = false;
                campaign.show_market_panel = false;
                campaign.show_army_panel = false;
                campaign.show_settings_panel = false;
                campaign.show_diplomacy_panel = false;
                campaign.banner_text = campaign
                    .lang
                    .t(
                        "ПОХОД НАЧАЛСЯ! Нажмите [I] для осмотра экипировки или [G] у города.",
                        "CAMPAIGN BEGUN! Press [I] to inspect your gear or [G] near a settlement.",
                    )
                    .to_string();
                campaign.banner_timer = 3.5;
                next_state.set(CampaignScreen::WorldMap);
            }
            UiAction::ToggleLanguage => {
                sfx.play(&mut commands, &sfx.ui_click, 0.50);
                lang_toggled = true;
            }
            UiAction::MenuExit => {
                exit_events.send(AppExit::Success);
            }
            _ => {}
        }
    }

    if lang_toggled {
        campaign.lang = campaign.lang.toggle();
        for e in &menu_entities {
            commands.entity(e).despawn_recursive();
        }
        spawn_menu_backdrop(&mut commands, &assets, &sfx);
        if *state.get() == CampaignScreen::MainMenu {
            let has_save = std::path::Path::new(DEFAULT_SAVE_PATH).exists();
            spawn_main_menu_ui(&mut commands, &ui_font.0, campaign.lang, has_save, MenuSceneEntity);
        } else {
            spawn_character_create_ui(
                &mut commands,
                &ui_font.0,
                &icons,
                campaign.lang,
                MenuSceneEntity,
            );
        }
    }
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
    mut campaign: ResMut<CampaignState>,
    assets: Res<CampaignAssets>,
    sfx: Res<SfxAssets>,
    ui_font: Res<UiFont>,
) {
    sfx.spawn_loop(&mut commands, &sfx.world_ambience, 0.16, WorldSceneEntity);
    // If returning from a victorious battle/dungeon with loot, immediately open the Loot Modal!
    if !campaign.world.pending_loot.is_empty() || campaign.show_character_panel {
        campaign.modal_dirty = true;
    }
    let font = &ui_font.0;
    commands.spawn((
        Mesh3d(assets.world_ground_mesh.clone()),
        MeshMaterial3d(assets.cel_ground_mat.clone()),
        Transform::default(),
        WorldSceneEntity,
    ));

    // Three real 3D Arched Stone Bridges with parapets & glowing lanterns over the Great Divide River!
    for bz in WORLD_BRIDGE_ZS {
        let bx = world_river_x(bz);
        commands.spawn((
            Mesh3d(assets.bridge_mesh.clone()),
            MeshMaterial3d(assets.cel_stone_mat.clone()),
            Transform::from_xyz(bx, 0.0, bz),
            WorldSceneEntity,
        ));
    }

    // Classical Titan Quest ruined columns framing Sunken Sanctum [-22, 33]
    for (cx, cz) in [(-25.5, 29.5), (-18.5, 29.5), (-25.5, 36.5), (-18.5, 36.5)] {
        let cy = world_terrain_height(cx, cz).max(0.0);
        commands.spawn((
            Mesh3d(assets.ruined_column_mesh.clone()),
            MeshMaterial3d(assets.cel_unit_mat.clone()),
            Transform::from_xyz(cx, cy, cz).with_scale(Vec3::splat(0.95)),
            WorldSceneEntity,
        ));
    }

    for (mx, mz) in [
        (-28.0, 15.0),
        (-16.0, 18.0),
        (26.0, -14.0),
        (28.0, 16.0),
        (-28.0, -17.0),
        (5.0, 18.0),
    ] {
        commands.spawn((
            Mesh3d(assets.mountain_mesh.clone()),
            MeshMaterial3d(assets.cel_unit_mat.clone()),
            Transform::from_xyz(mx, world_terrain_height(mx, mz).max(0.0), mz),
            WorldSceneEntity,
        ));
    }

    // Dense stylized pine & cypress forest groves seated on real 3D terrain across the 152x104 continent!
    for (i, &(tx, tz)) in [
        (-54.0, -5.0), (-51.0, -2.0), (-56.0, -8.5), (-49.0, -16.0), (-53.0, -21.0),
        (-36.0, 18.0), (-32.0, 21.0), (-38.0, 22.0), (-42.0, 15.0), (-35.0, 12.0),
        (-25.0, -32.0), (-22.0, -35.0), (-28.0, -34.0), (-15.0, -36.0), (-32.0, -26.0),
        (-13.0, -19.0), (-10.0, -21.0), (-15.0, 4.0), (-19.0, -2.0), (-24.0, -6.0),
        (-45.0, 11.0), (-48.0, 8.0), (-5.0, 26.0), (-8.0, 31.0), (-2.0, 34.0),
        (18.0, -26.0), (24.0, -30.0), (32.0, -5.0), (28.0, -16.0), (14.0, -12.0),
        (36.0, 18.0), (40.0, 20.0), (-60.0, 14.0), (-58.0, 4.0), (-62.0, -14.0),
        (18.0, 22.0), (22.0, 26.0), (34.0, 36.0), (16.0, 38.0), (50.0, 8.0),
    ]
    .iter()
    .enumerate()
    {
        let ty = world_terrain_height(tx, tz).max(0.05);
        let sc = 1.05 + ((i * 7) % 5) as f32 * 0.14;
        let tmesh = if tx < -10.0 && tz < 16.0 && (i % 2 == 0) {
            assets.cypress_tree_mesh.clone()
        } else {
            assets.pine_tree_mesh.clone()
        };
        commands
            .spawn((
                Mesh3d(tmesh),
                MeshMaterial3d(assets.cel_unit_mat.clone()),
                Transform::from_xyz(tx, ty, tz).with_scale(Vec3::splat(sc)),
                WorldSceneEntity,
            ))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(assets.shadow_disc_mesh.clone()),
                    MeshMaterial3d(assets.shadow_mat.clone()),
                    Transform::default().with_scale(Vec3::splat(1.4)),
                ));
            });
    }

    // Interactive Titan Quest World Shrines & Ancient Treasure Ruins!
    for (p_idx, poi) in campaign.world.pois.iter().enumerate() {
        let pmesh = match poi.kind {
            PoiKind::HealingFont => assets.poi_font_mesh.clone(),
            PoiKind::ExperienceShrine => assets.poi_shrine_mesh.clone(),
            PoiKind::TreasureRuins => assets.poi_ruins_mesh.clone(),
        };
        let py = world_terrain_height(poi.pos[0], poi.pos[1]).max(0.08);
        commands
            .spawn((
                Mesh3d(pmesh),
                MeshMaterial3d(assets.cel_unit_mat.clone()),
                Transform::from_xyz(poi.pos[0], py, poi.pos[1]).with_scale(Vec3::splat(1.15)),
                WorldSceneEntity,
            ))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(assets.shadow_disc_mesh.clone()),
                    MeshMaterial3d(assets.shadow_mat.clone()),
                    Transform::default().with_scale(Vec3::splat(1.8)),
                ));
            });
        let p_lbl = if campaign.lang == Language::Ru {
            &poi.name_ru
        } else {
            &poi.name_en
        };
        let p_col = match poi.kind {
            PoiKind::HealingFont => Color::srgb(0.32, 1.0, 0.82),
            PoiKind::ExperienceShrine => Color::srgb(1.0, 0.88, 0.32),
            PoiKind::TreasureRuins => Color::srgb(1.0, 0.72, 0.24),
        };
        spawn_floating_label(&mut commands, font, p_lbl, p_col, MapLabelTarget::Poi(p_idx));
    }

    for s in &campaign.world.settlements {
        // Unique architectural model per settlement & faction!
        let mesh = match (s.name.as_str(), s.owner, s.kind) {
            ("Solhaven", _, _) => assets.solhaven_mesh.clone(),
            ("Aurenport", _, _) => assets.aurenport_mesh.clone(),
            ("Dawn Fort", _, _) => assets.solis_fort_mesh.clone(),
            ("Ashen Keep", _, _) => assets.iron_fort_mesh.clone(),
            ("Ironhold", _, _) => assets.iron_city_mesh.clone(),
            (_, StateId::KingdomOfSolis, SettlementKind::City) => assets.solis_city_mesh.clone(),
            (_, StateId::KingdomOfSolis, SettlementKind::Village) => assets.solis_village_mesh.clone(),
            (_, StateId::KingdomOfSolis, SettlementKind::Fortress) => assets.solis_fort_mesh.clone(),
            (_, StateId::IronDominion, SettlementKind::Fortress) => assets.iron_fort_mesh.clone(),
            (_, StateId::IronDominion, SettlementKind::Village) => assets.dominion_village_mesh.clone(),
            (_, StateId::IronDominion, SettlementKind::City) => assets.iron_city_mesh.clone(),
        };
        let sy = world_terrain_height(s.pos[0], s.pos[1]).max(0.05);
        commands
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d(assets.cel_unit_mat.clone()),
                Transform::from_xyz(s.pos[0], sy, s.pos[1]).with_scale(Vec3::splat(1.22)),
                WorldSceneEntity,
            ))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(assets.shadow_disc_mesh.clone()),
                    MeshMaterial3d(assets.shadow_mat.clone()),
                    Transform::default().with_scale(Vec3::splat(3.4)),
                ));
            });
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
        MeshMaterial3d(assets.cel_unit_mat.clone()),
        Transform::from_xyz(sol_pos[0], world_terrain_height(sol_pos[0], sol_pos[1]).max(0.08), sol_pos[1]),
        spire_vis,
        SolhavenSpireVisual,
        WorldSceneEntity,
    ));

    // 2 Dungeons: Sunken Sanctum (Cyan) + Ashen Forge (Orange)
    let sp = campaign.world.sanctum_pos;
    commands.spawn((
        Mesh3d(assets.sanctum_mesh.clone()),
        MeshMaterial3d(assets.cel_unit_mat.clone()),
        Transform::from_xyz(sp[0], world_terrain_height(sp[0], sp[1]).max(0.08), sp[1]),
        WorldSceneEntity,
    ));
    let fp = campaign.world.ashen_forge_pos;
    commands.spawn((
        Mesh3d(assets.ashen_forge_mesh.clone()),
        MeshMaterial3d(assets.cel_unit_mat.clone()),
        Transform::from_xyz(fp[0], world_terrain_height(fp[0], fp[1]).max(0.08), fp[1]),
        WorldSceneEntity,
    ));

    // World Monster: Stone Colossus
    let wm = &campaign.world.world_monster;
    commands.spawn((
        Mesh3d(assets.world_monster_mesh.clone()),
        MeshMaterial3d(assets.cel_unit_mat.clone()),
        Transform::from_xyz(wm.pos[0], world_terrain_height(wm.pos[0], wm.pos[1]).max(0.08), wm.pos[1]),
        if wm.alive {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        },
        WorldMonsterVisual,
        WorldSceneEntity,
    ));

    // Player party (instant cel-shaded pawn + grounded shadow disc!)
    let p = &campaign.world.player;
    commands
        .spawn((
            Mesh3d(assets.player_party_mesh.clone()),
            MeshMaterial3d(assets.cel_unit_mat.clone()),
            Transform::from_xyz(p.pos[0], world_terrain_height(p.pos[0], p.pos[1]).max(0.08), p.pos[1]),
            PlayerPartyVisual,
            WorldSceneEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Mesh3d(assets.shadow_disc_mesh.clone()),
                MeshMaterial3d(assets.shadow_mat.clone()),
                Transform::from_xyz(0.0, 0.04, 0.0).with_scale(Vec3::splat(1.35)),
            ));
        });

    // Caravan
    let c = &campaign.world.caravan;
    commands.spawn((
        Mesh3d(assets.caravan_mesh.clone()),
        MeshMaterial3d(assets.cel_unit_mat.clone()),
        Transform::from_xyz(c.pos[0], world_terrain_height(c.pos[0], c.pos[1]).max(0.08), c.pos[1]),
        CaravanVisual,
        WorldSceneEntity,
    ));

    // Iron Vanguard Warband
    let w = &campaign.world.warband;
    commands.spawn((
        Mesh3d(assets.warband_mesh.clone()),
        MeshMaterial3d(assets.cel_unit_mat.clone()),
        Transform::from_xyz(w.pos[0], world_terrain_height(w.pos[0], w.pos[1]).max(0.08), w.pos[1]),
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
        MeshMaterial3d(assets.cel_unit_mat.clone()),
        Transform::from_xyz(sh.pos[0], world_terrain_height(sh.pos[0], sh.pos[1]).max(0.08), sh.pos[1]),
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
                Text::new("EYDORA"),
                TextFont {
                    font: font.clone(),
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
                Text::new("МИР"),
                TextFont {
                    font: font.clone(),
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
                left: Val::Percent(25.0),
                width: Val::Percent(50.0),
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.78)),
            WorldSceneEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new(""),
                TextFont {
                    font: font.clone(),
                    font_size: 16.5,
                    ..default()
                },
                TextColor(Color::srgb(0.45, 0.92, 1.0)),
                WorldBannerText,
            ));
        });

    // Floating 3D-projected labels for all 11 settlements, 2 dungeons, and Stone Colossus
    for (idx, s) in campaign.world.settlements.iter().enumerate() {
        let col = if s.owner == StateId::KingdomOfSolis {
            Color::srgb(0.62, 0.86, 1.0)
        } else {
            Color::srgb(1.0, 0.56, 0.52)
        };
        let s_lbl = localize_settlement_name(&s.name, campaign.lang == Language::Ru);
        spawn_floating_label(&mut commands, font, s_lbl, col, MapLabelTarget::Settlement(idx));
    }
    spawn_floating_label(
        &mut commands,
        font,
        campaign.lang.t("Затопленное Святилище", "Sunken Sanctum"),
        Color::srgb(0.32, 0.94, 1.0),
        MapLabelTarget::Sanctum,
    );
    spawn_floating_label(
        &mut commands,
        font,
        campaign.lang.t("Кузница Пепла", "Ashen Forge"),
        Color::srgb(1.0, 0.62, 0.24),
        MapLabelTarget::AshenForge,
    );
    spawn_floating_label(
        &mut commands,
        font,
        campaign.lang.t("КАМЕННЫЙ ИСПОЛИН", "STONE COLOSSUS"),
        Color::srgb(0.42, 1.0, 0.54),
        MapLabelTarget::Colossus,
    );
    // Autonomous AI Lords 3D pawns + floating labels!
    for (idx, lord) in campaign.world.ai_lords.iter().enumerate() {
        let is_solis = lord.faction == StateId::KingdomOfSolis;
        let mesh = if is_solis {
            assets.player_party_mesh.clone()
        } else {
            assets.warband_mesh.clone()
        };
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(assets.cel_unit_mat.clone()),
            Transform::from_xyz(lord.pos[0], world_terrain_height(lord.pos[0], lord.pos[1]).max(0.08), lord.pos[1]).with_scale(Vec3::splat(1.15)),
            Visibility::Inherited,
            AiLordVisual { index: idx },
            WorldSceneEntity,
        ));
        let lbl = if campaign.lang == Language::Ru {
            &lord.name_ru
        } else {
            &lord.name_en
        };
        spawn_floating_label(
            &mut commands,
            font,
            lbl,
            if is_solis {
                Color::srgb(0.48, 0.84, 1.0)
            } else {
                Color::srgb(1.0, 0.44, 0.36)
            },
            MapLabelTarget::AiLord(idx),
        );
    }

    // Live Tactical Minimap (bottom-right)
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(10.0),
                right: Val::Px(10.0),
                width: Val::Px(180.0),
                height: Val::Px(120.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.11, 0.10, 0.08, 0.90)),
            BorderColor(Color::srgb(0.72, 0.58, 0.28)),
            WorldSceneEntity,
        ))
        .with_children(|mm| {
            // Static dots for 11 settlements
            for s in &campaign.world.settlements {
                let (mx, my) = world_to_minimap(s.pos);
                let col = if s.owner == StateId::KingdomOfSolis {
                    Color::srgb(0.28, 0.62, 1.0)
                } else {
                    Color::srgb(0.88, 0.24, 0.22)
                };
                let sz = if s.kind == SettlementKind::City { 6.0 } else { 4.0 };
                mm.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(mx - sz * 0.5),
                        top: Val::Px(my - sz * 0.5),
                        width: Val::Px(sz),
                        height: Val::Px(sz),
                        ..default()
                    },
                    BackgroundColor(col),
                ));
            }
            // Static dots for 2 dungeons
            for (pos, col) in [
                (campaign.world.sanctum_pos, Color::srgb(0.24, 0.92, 1.0)),
                (campaign.world.ashen_forge_pos, Color::srgb(1.0, 0.48, 0.14)),
            ] {
                let (mx, my) = world_to_minimap(pos);
                mm.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(mx - 3.0),
                        top: Val::Px(my - 3.0),
                        width: Val::Px(6.0),
                        height: Val::Px(6.0),
                        ..default()
                    },
                    BackgroundColor(col),
                ));
            }
            // Dynamic moving dots
            for (target, col, sz) in [
                (MinimapTarget::Caravan, Color::WHITE, 4.0),
                (MinimapTarget::Warband, Color::srgb(1.0, 0.20, 0.20), 6.0),
                (MinimapTarget::StormHunter, Color::srgb(0.82, 0.30, 1.0), 6.0),
                (MinimapTarget::Colossus, Color::srgb(0.30, 1.0, 0.48), 8.0),
                (MinimapTarget::AiLord(0), Color::srgb(0.34, 0.78, 1.0), 6.0),
                (MinimapTarget::AiLord(1), Color::srgb(1.0, 0.36, 0.18), 6.0),
                (MinimapTarget::Player, Color::srgb(1.0, 0.90, 0.24), 7.0),
            ] {
                mm.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        width: Val::Px(sz),
                        height: Val::Px(sz),
                        ..default()
                    },
                    BackgroundColor(col),
                    MinimapDot { target },
                ));
            }
        });

    // Warband-style clickable bottom parchment & bronze toolbar
    spawn_world_toolbar(&mut commands, font, campaign.lang, WorldSceneEntity);
}

fn handle_modal_buttons(
    mut commands: Commands,
    mut campaign: ResMut<CampaignState>,
    mut sfx: ResMut<SfxAssets>,
    mut next_state: ResMut<NextState<CampaignScreen>>,
    mut windows: Query<&mut Window>,
    ambience_q: Query<Entity, With<AmbienceAudio>>,
    interaction_q: Query<(&Interaction, &UiAction), Changed<Interaction>>,
) {
    let lang = campaign.lang;
    for (interaction, action) in &interaction_q {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match *action {
            UiAction::TakeLoot(idx) => {
                if let Some(it) = campaign.world.take_loot_item(idx) {
                    sfx.play(&mut commands, &sfx.loot_take, 0.55);
                    let n = item_name(lang, &it);
                    campaign.banner_text = format!("{}: {n}", lang.t("Забрано в сумку", "Looted"));
                    campaign.banner_timer = 1.6;
                    campaign.modal_dirty = true;
                }
            }
            UiAction::LeaveLoot(idx) => {
                if let Some(it) = campaign.world.leave_loot_item(idx) {
                    let n = item_name(lang, &it);
                    campaign.banner_text = format!("{}: {n}", lang.t("Оставлено", "Left behind"));
                    campaign.banner_timer = 1.4;
                    campaign.modal_dirty = true;
                }
            }
            UiAction::TakeAllLoot => {
                let count = campaign.world.take_all_loot();
                campaign.banner_text = format!(
                    "{}: {count}",
                    lang.t("Забрано предметов", "Looted all items")
                );
                campaign.banner_timer = 1.8;
                campaign.modal_dirty = true;
            }
            UiAction::CloseLoot => {
                campaign.world.pending_loot.clear();
                campaign.modal_dirty = true;
            }
            UiAction::EquipBagItem(idx) => {
                if campaign
                    .world
                    .player
                    .character
                    .equip_inventory_index(idx)
                    .is_some()
                {
                    sfx.play(&mut commands, &sfx.ui_equip, 0.62);
                    campaign.world.sync_hero_max_hp();
                    campaign.banner_text =
                        lang.t("Экипировка обновлена", "Equipment updated").to_string();
                    campaign.banner_timer = 1.4;
                    campaign.modal_dirty = true;
                }
            }
            UiAction::UseBagItem(idx) => {
                if let Some((_, heal)) = campaign.world.player.character.use_inventory_index(idx) {
                    sfx.play(&mut commands, &sfx.potion_drink, 0.65);
                    campaign.world.player.hero_hp = (campaign.world.player.hero_hp + heal)
                        .min(campaign.world.player.hero_max_hp);
                    campaign.banner_text = format!(
                        "{} (+{heal:.0} HP)",
                        lang.t("Выпито зелье", "Drank potion")
                    );
                    campaign.banner_timer = 1.5;
                    campaign.modal_dirty = true;
                }
            }
            UiAction::SellBagItem(idx) => {
                if let Some((it, gold)) = campaign.world.sell_inventory_item(idx) {
                    sfx.play(&mut commands, &sfx.coin_trade, 0.55);
                    let n = item_name(lang, &it);
                    campaign.banner_text = format!(
                        "{}: {n} (+{gold}{})",
                        lang.t("Продано", "Sold"),
                        lang.t(" зол.", "g")
                    );
                    campaign.banner_timer = 1.6;
                    campaign.modal_dirty = true;
                }
            }
            UiAction::DropBagItem(idx) => {
                if let Some(it) = campaign.world.player.character.drop_inventory_index(idx) {
                    let n = item_name(lang, &it);
                    campaign.banner_text = format!("{}: {n}", lang.t("Выброшено", "Dropped"));
                    campaign.banner_timer = 1.4;
                    campaign.modal_dirty = true;
                }
            }
            UiAction::UnequipSlot(slot) => {
                if campaign
                    .world
                    .player
                    .character
                    .unequip_slot(slot)
                    .is_some()
                {
                    campaign.world.sync_hero_max_hp();
                    campaign.banner_text = lang.t("Предмет снят в сумку", "Unequipped to bag").to_string();
                    campaign.banner_timer = 1.4;
                    campaign.modal_dirty = true;
                }
            }
            UiAction::EquipBestGear => {
                let swapped = campaign.world.player.character.equip_best_gear();
                campaign.world.sync_hero_max_hp();
                campaign.banner_text = if swapped > 0 {
                    format!("{}: {swapped}", lang.t("Надето лучших предметов", "Equipped better items"))
                } else {
                    lang.t("Уже надета лучшая экипировка", "Already wearing best gear").to_string()
                };
                campaign.banner_timer = 1.6;
                campaign.modal_dirty = true;
            }
            UiAction::TrainDiscipline(disc) => {
                if campaign.world.player.character.train_discipline(disc) {
                    campaign.world.sync_hero_max_hp();
                    let title = class_title(lang, campaign.world.player.character.class_title());
                    campaign.banner_text = format!("{}: {title}", lang.t("Класс", "Class"));
                    campaign.banner_timer = 2.0;
                    campaign.modal_dirty = true;
                }
            }
            UiAction::ToggleLanguage => {
                campaign.lang = campaign.lang.toggle();
                let new_lang = campaign.lang;
                campaign.banner_text =
                    format!("{}: {}", new_lang.t("Язык", "Language"), new_lang.code());
                campaign.banner_timer = 1.6;
                campaign.modal_dirty = true;
            }
            UiAction::CloseInventory => {
                campaign.show_character_panel = false;
                campaign.modal_dirty = true;
            }
            UiAction::BuyGood(good) => {
                if campaign.world.buy_good_at_nearby_settlement(good) {
                    let gname = match lang {
                        Language::Ru => good.name_ru(),
                        Language::En => good.name_en(),
                    };
                    campaign.banner_text = format!("{}: {gname}", lang.t("Куплено", "Bought"));
                    campaign.banner_timer = 1.2;
                    campaign.modal_dirty = true;
                }
            }
            UiAction::SellGood(good) => {
                if campaign.world.sell_good_at_nearby_settlement(good) {
                    let gname = match lang {
                        Language::Ru => good.name_ru(),
                        Language::En => good.name_en(),
                    };
                    campaign.banner_text = format!("{}: {gname}", lang.t("Продано", "Sold"));
                    campaign.banner_timer = 1.2;
                    campaign.modal_dirty = true;
                }
            }
            UiAction::ClaimQuest(idx) => {
                if campaign.world.try_claim_quest(idx) {
                    campaign.banner_text = lang.t("Задание выполнено! Награда получена!", "Quest completed! Reward claimed!").to_string();
                    campaign.banner_timer = 2.2;
                    campaign.modal_dirty = true;
                } else {
                    campaign.banner_text = lang.t("Условия задания ещё не выполнены", "Quest requirements not yet met").to_string();
                    campaign.banner_timer = 1.6;
                }
            }
            UiAction::RecruitTroops => {
                if campaign.world.recruit_at_nearby_settlement() {
                    campaign.banner_text = lang.t("Нанято +2 бойца", "Recruited +2 troops").to_string();
                    campaign.banner_timer = 1.4;
                    campaign.modal_dirty = true;
                }
            }
            UiAction::RestHeal => {
                if campaign.world.rest_at_nearby_settlement() {
                    campaign.banner_text = lang.t("Герой отдохнул (HP 100%)", "Hero rested (Full HP)").to_string();
                    campaign.banner_timer = 1.4;
                    campaign.modal_dirty = true;
                }
            }
            UiAction::CloseMarket => {
                campaign.show_market_panel = false;
                campaign.modal_dirty = true;
            }
            UiAction::RecruitTroop(kind) => {
                if campaign.world.recruit_troop_type(kind) {
                    let n = match lang {
                        Language::Ru => kind.name_ru(),
                        Language::En => kind.name_en(),
                    };
                    campaign.banner_text = format!("{}: {n}", lang.t("Нанят", "Recruited"));
                    campaign.banner_timer = 1.4;
                    campaign.modal_dirty = true;
                }
            }
            UiAction::UpgradeTroop(from) => {
                if let Some(promoted) = campaign.world.upgrade_troop_type(from) {
                    let n = match lang {
                        Language::Ru => promoted.name_ru(),
                        Language::En => promoted.name_en(),
                    };
                    campaign.banner_text = format!("{}: {n}!", lang.t("Повышен до", "Upgraded to"));
                    campaign.banner_timer = 1.6;
                    campaign.modal_dirty = true;
                }
            }
            UiAction::CloseArmy => {
                sfx.play(&mut commands, &sfx.ui_click, 0.45);
                campaign.show_army_panel = false;
                campaign.modal_dirty = true;
            }
            UiAction::HireCompanion(idx) => {
                if campaign.world.hire_companion(idx) {
                    sfx.play(&mut commands, &sfx.victory_fanfare, 0.62);
                    let cname = if lang == Language::Ru {
                        campaign.world.companions[idx].name_ru.clone()
                    } else {
                        campaign.world.companions[idx].name_en.clone()
                    };
                    campaign.banner_text = format!(
                        "{}: {cname}!",
                        lang.t("Спутник присоединился к отряду", "Companion joined your party")
                    );
                    campaign.banner_timer = 2.4;
                    campaign.modal_dirty = true;
                }
            }
            UiAction::ToggleVsync => {
                campaign.vsync_enabled = !campaign.vsync_enabled;
                for mut win in &mut windows {
                    win.present_mode = if campaign.vsync_enabled {
                        PresentMode::AutoVsync
                    } else {
                        PresentMode::AutoNoVsync
                    };
                }
                campaign.modal_dirty = true;
            }
            UiAction::ToggleLowRes => {
                campaign.low_res_mode = !campaign.low_res_mode;
                for mut win in &mut windows {
                    if campaign.low_res_mode {
                        win.resolution.set(960.0, 540.0);
                    } else {
                        win.resolution.set(1280.0, 720.0);
                    }
                }
                campaign.modal_dirty = true;
            }
            UiAction::ToggleMute => {
                sfx.muted = !sfx.muted;
                if sfx.muted {
                    for e in &ambience_q {
                        commands.entity(e).despawn_recursive();
                    }
                } else {
                    sfx.spawn_loop(&mut commands, &sfx.world_ambience, 0.16, WorldSceneEntity);
                }
                campaign.modal_dirty = true;
            }
            UiAction::CloseSettings => {
                campaign.show_settings_panel = false;
                campaign.modal_dirty = true;
            }
            UiAction::PayTribute(state) => {
                if campaign.world.pay_tribute(state) {
                    sfx.play(&mut commands, &sfx.coin_trade, 0.55);
                    campaign.banner_text = lang
                        .t("Дань уплачена (+20 к репутации)!", "Tribute paid (+20 reputation)!")
                        .to_string();
                    campaign.banner_timer = 1.8;
                    campaign.modal_dirty = true;
                }
            }
            UiAction::GiftGrain(state) => {
                if campaign.world.gift_grain_supplies(state) {
                    sfx.play(&mut commands, &sfx.coin_trade, 0.55);
                    campaign.banner_text = lang
                        .t("Припасы переданы (+15 к репутации)!", "Supplies gifted (+15 reputation)!")
                        .to_string();
                    campaign.banner_timer = 1.8;
                    campaign.modal_dirty = true;
                }
            }
            UiAction::PledgeVassalage(state) => {
                if campaign.world.pledge_vassalage(state) {
                    sfx.play(&mut commands, &sfx.victory_fanfare, 0.55);
                    campaign.banner_text = lang
                        .t("Вассальная клятва принесена! (+100 зол.)", "Vassalage pledged! (+100 gold)")
                        .to_string();
                    campaign.banner_timer = 2.4;
                    campaign.modal_dirty = true;
                }
            }
            UiAction::StartSiege(idx) => {
                if campaign.world.start_siege(idx) {
                    sfx.play(&mut commands, &sfx.war_cry, 0.70);
                    campaign.show_diplomacy_panel = false;
                    campaign.modal_dirty = true;
                }
            }
            UiAction::CloseDiplomacy => {
                sfx.play(&mut commands, &sfx.ui_click, 0.45);
                campaign.show_diplomacy_panel = false;
                campaign.modal_dirty = true;
            }
            UiAction::OpenInventory => {
                sfx.play(&mut commands, &sfx.ui_click, 0.50);
                campaign.show_character_panel = !campaign.show_character_panel;
                campaign.show_market_panel = false;
                campaign.show_army_panel = false;
                campaign.show_settings_panel = false;
                campaign.show_diplomacy_panel = false;
                campaign.modal_dirty = true;
            }
            UiAction::OpenArmy => {
                sfx.play(&mut commands, &sfx.ui_click, 0.50);
                campaign.show_army_panel = !campaign.show_army_panel;
                campaign.show_character_panel = false;
                campaign.show_market_panel = false;
                campaign.show_settings_panel = false;
                campaign.show_diplomacy_panel = false;
                campaign.modal_dirty = true;
            }
            UiAction::OpenMarket => {
                sfx.play(&mut commands, &sfx.ui_click, 0.50);
                campaign.show_market_panel = !campaign.show_market_panel;
                campaign.show_character_panel = false;
                campaign.show_army_panel = false;
                campaign.show_settings_panel = false;
                campaign.show_diplomacy_panel = false;
                campaign.modal_dirty = true;
            }
            UiAction::OpenDiplomacy => {
                sfx.play(&mut commands, &sfx.ui_click, 0.50);
                campaign.show_diplomacy_panel = !campaign.show_diplomacy_panel;
                campaign.show_character_panel = false;
                campaign.show_market_panel = false;
                campaign.show_army_panel = false;
                campaign.show_settings_panel = false;
                campaign.modal_dirty = true;
            }
            UiAction::OpenSettings => {
                sfx.play(&mut commands, &sfx.ui_click, 0.50);
                campaign.show_settings_panel = !campaign.show_settings_panel;
                campaign.show_character_panel = false;
                campaign.show_market_panel = false;
                campaign.show_army_panel = false;
                campaign.show_diplomacy_panel = false;
                campaign.modal_dirty = true;
            }
            UiAction::QuickSave => {
                sfx.play(&mut commands, &sfx.coin_trade, 0.45);
                let save = SaveGame::from_world(&campaign.world);
                campaign.banner_text = match save.save_to_file(DEFAULT_SAVE_PATH) {
                    Ok(()) => format!("{}: {DEFAULT_SAVE_PATH}", lang.t("Игра сохранена", "Game saved")),
                    Err(e) => format!("{}: {e}", lang.t("Ошибка сохранения", "Save failed")),
                };
                campaign.banner_timer = 2.0;
            }
            UiAction::ReturnToMainMenu => {
                sfx.play(&mut commands, &sfx.ui_click, 0.55);
                campaign.show_settings_panel = false;
                campaign.modal_dirty = true;
                next_state.set(CampaignScreen::MainMenu);
            }
            UiAction::MenuNewGame
            | UiAction::MenuContinue
            | UiAction::MenuExit
            | UiAction::MenuBackToMain
            | UiAction::StartOrigin(_) => {}
        }
    }
}

fn rebuild_modal_ui_if_dirty(
    mut commands: Commands,
    mut campaign: ResMut<CampaignState>,
    diagnostics: Res<DiagnosticsStore>,
    sfx: Res<SfxAssets>,
    icons: Res<UiIcons>,
    ui_font: Res<UiFont>,
    existing_modals: Query<Entity, With<ModalRoot>>,
) {
    if !campaign.modal_dirty {
        return;
    }
    campaign.modal_dirty = false;

    for e in &existing_modals {
        commands.entity(e).despawn_recursive();
    }

    if !campaign.world.pending_loot.is_empty() {
        spawn_loot_modal(&mut commands, &ui_font.0, &icons, campaign.lang, &campaign.world);
    } else if campaign.show_character_panel {
        spawn_inventory_modal(&mut commands, &ui_font.0, &icons, campaign.lang, &campaign.world);
    } else if campaign.show_market_panel {
        spawn_market_quests_modal(&mut commands, &ui_font.0, campaign.lang, &campaign.world);
    } else if campaign.show_army_panel {
        spawn_army_modal(&mut commands, &ui_font.0, campaign.lang, &campaign.world);
    } else if campaign.show_diplomacy_panel {
        spawn_diplomacy_modal(&mut commands, &ui_font.0, campaign.lang, &campaign.world);
    } else if campaign.show_settings_panel {
        let fps = diagnostics
            .get(&FrameTimeDiagnosticsPlugin::FPS)
            .and_then(|d| d.smoothed())
            .unwrap_or(0.0);
        let ms = diagnostics
            .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
            .and_then(|d| d.smoothed())
            .unwrap_or(0.0);
        spawn_settings_modal(
            &mut commands,
            &ui_font.0,
            campaign.lang,
            fps,
            ms,
            campaign.vsync_enabled,
            campaign.low_res_mode,
            sfx.muted,
        );
    }
}

fn update_world_map_sim(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut clear_color: ResMut<ClearColor>,
    mut cel_materials: ResMut<Assets<StylizedMaterial>>,
    assets: Res<CampaignAssets>,
    mut fog_q: Query<&mut DistanceFog, With<Camera3d>>,
    mut campaign: ResMut<CampaignState>,
    mut next_state: ResMut<NextState<CampaignScreen>>,
) {
    let dt = time.delta_secs().min(0.05);
    if campaign.banner_timer > 0.0 {
        campaign.banner_timer = (campaign.banner_timer - dt).max(0.0);
    }

    // Smooth Day / Night & Weather Sky + Stylized Shader Sunlight + Horizon Fog!
    let hr = campaign.world.hour;
    let (day_sky, sun_col, sh_tint, sun_dir) = if (5.0..8.0).contains(&hr) {
        let t = (hr - 5.0) / 3.0;
        (
            Color::srgb(0.22 + 0.58 * t, 0.26 + 0.42 * t, 0.38 + 0.34 * t),
            Vec4::new(1.0, 0.78 + 0.17 * t, 0.58 + 0.26 * t, 1.0),
            Vec4::new(0.42, 0.46, 0.62, 1.0),
            Vec4::new(0.75, 0.45 + 0.35 * t, 0.30, 0.0),
        )
    } else if (8.0..17.0).contains(&hr) {
        (
            Color::srgb(0.60, 0.70, 0.78),
            Vec4::new(1.0, 0.95, 0.84, 1.0),
            Vec4::new(0.48, 0.56, 0.70, 1.0),
            Vec4::new(0.48, 0.80, 0.36, 0.0),
        )
    } else if (17.0..20.5).contains(&hr) {
        let t = (hr - 17.0) / 3.5;
        (
            Color::srgb(0.76 - 0.56 * t, 0.50 - 0.32 * t, 0.42 - 0.14 * t),
            Vec4::new(1.0 - 0.35 * t, 0.68 - 0.25 * t, 0.44 + 0.15 * t, 1.0),
            Vec4::new(0.40, 0.38, 0.56, 1.0),
            Vec4::new(-0.72, 0.55 - 0.25 * t, 0.35, 0.0),
        )
    } else {
        (
            Color::srgb(0.15, 0.19, 0.30),
            Vec4::new(0.54, 0.64, 0.86, 1.0),
            Vec4::new(0.22, 0.26, 0.42, 1.0),
            Vec4::new(-0.35, 0.75, -0.35, 0.0),
        )
    };
    let final_sky = match campaign.world.shard.climate_state() {
        WorldClimateState::Calm => day_sky,
        WorldClimateState::StormAwakened => Color::srgb(0.16, 0.19, 0.32),
        WorldClimateState::SolisStormBlessed => day_sky,
    };
    clear_color.0 = final_sky;
    let srgba = final_sky.to_srgba();
    let fog_vec = Vec4::new(srgba.red, srgba.green, srgba.blue, 1.0);
    for h in [&assets.cel_ground_mat, &assets.cel_stone_mat, &assets.cel_unit_mat] {
        if let Some(m) = cel_materials.get_mut(h) {
            m.uniform.sun_dir = sun_dir;
            m.uniform.sun_color = sun_col;
            m.uniform.shadow_tint = sh_tint;
            m.uniform.fog_color = fog_vec;
        }
    }
    for mut fog in &mut fog_q {
        fog.color = final_sky;
    }

    // Toggle language RU <-> EN at any time with [L]
    if keys.just_pressed(KeyCode::KeyL) {
        campaign.lang = campaign.lang.toggle();
        let l = campaign.lang;
        campaign.banner_text = format!("{}: {}", l.t("Язык", "Language"), l.code());
        campaign.banner_timer = 1.6;
        campaign.modal_dirty = true;
    }

    let lang = campaign.lang;

    // If Post-Battle Loot modal is open, handle keyboard shortcuts and pause map movement
    if !campaign.world.pending_loot.is_empty() {
        if keys.just_pressed(KeyCode::KeyA) {
            let count = campaign.world.take_all_loot();
            campaign.banner_text = format!("{}: {count}", lang.t("Забрано предметов", "Looted all items"));
            campaign.banner_timer = 1.8;
            campaign.modal_dirty = true;
        } else if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Escape) {
            campaign.world.pending_loot.clear();
            campaign.modal_dirty = true;
        }
        return;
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

    // Modals: [I] Inventory, [T] Market & Quests, [U] Army (8 Troop Types), [O] Settings & Diagnostics
    if keys.just_pressed(KeyCode::KeyI)
        || (campaign.show_character_panel && keys.just_pressed(KeyCode::Escape))
    {
        campaign.show_character_panel = !campaign.show_character_panel;
        if campaign.show_character_panel {
            campaign.show_market_panel = false;
            campaign.show_army_panel = false;
            campaign.show_settings_panel = false;
        }
        campaign.modal_dirty = true;
    }
    if keys.just_pressed(KeyCode::KeyT)
        || (campaign.show_market_panel && keys.just_pressed(KeyCode::Escape))
    {
        campaign.show_market_panel = !campaign.show_market_panel;
        if campaign.show_market_panel {
            campaign.show_character_panel = false;
            campaign.show_army_panel = false;
            campaign.show_settings_panel = false;
        }
        campaign.modal_dirty = true;
    }
    if keys.just_pressed(KeyCode::KeyU)
        || (campaign.show_army_panel && keys.just_pressed(KeyCode::Escape))
    {
        campaign.show_army_panel = !campaign.show_army_panel;
        if campaign.show_army_panel {
            campaign.show_character_panel = false;
            campaign.show_market_panel = false;
            campaign.show_settings_panel = false;
        }
        campaign.modal_dirty = true;
    }
    if keys.just_pressed(KeyCode::KeyO)
        || (campaign.show_settings_panel && keys.just_pressed(KeyCode::Escape))
    {
        campaign.show_settings_panel = !campaign.show_settings_panel;
        if campaign.show_settings_panel {
            campaign.show_character_panel = false;
            campaign.show_market_panel = false;
            campaign.show_army_panel = false;
            campaign.show_diplomacy_panel = false;
        }
        campaign.modal_dirty = true;
    }
    if keys.just_pressed(KeyCode::KeyG)
        || (campaign.show_diplomacy_panel && keys.just_pressed(KeyCode::Escape))
    {
        campaign.show_diplomacy_panel = !campaign.show_diplomacy_panel;
        if campaign.show_diplomacy_panel {
            campaign.show_character_panel = false;
            campaign.show_market_panel = false;
            campaign.show_army_panel = false;
            campaign.show_settings_panel = false;
        }
        campaign.modal_dirty = true;
    }
    if keys.just_pressed(KeyCode::Digit7)
        && campaign.world.player.character.train_discipline(Discipline::Warrior)
    {
        campaign.world.sync_hero_max_hp();
        let title = class_title(lang, campaign.world.player.character.class_title());
        campaign.banner_text = format!("{} ({title})", lang.t("Прокачан Воин!", "Trained Warrior!"));
        campaign.banner_timer = 2.2;
        campaign.modal_dirty = true;
    }
    if keys.just_pressed(KeyCode::Digit8)
        && campaign
            .world
            .player
            .character
            .train_discipline(Discipline::Stormbringer)
    {
        let title = class_title(lang, campaign.world.player.character.class_title());
        campaign.banner_text = format!(
            "{} ({title})",
            lang.t("Прокачан Буревестник!", "Trained Stormbringer!")
        );
        campaign.banner_timer = 2.2;
        campaign.modal_dirty = true;
    }
    if keys.just_pressed(KeyCode::Digit9)
        && campaign.world.player.character.train_discipline(Discipline::Warlord)
    {
        let title = class_title(lang, campaign.world.player.character.class_title());
        campaign.banner_text = format!(
            "{} ({title})",
            lang.t("Прокачан Полководец!", "Trained Warlord!")
        );
        campaign.banner_timer = 2.2;
        campaign.modal_dirty = true;
    }
    if keys.just_pressed(KeyCode::KeyG) {
        let swapped = campaign.world.player.character.equip_best_gear();
        campaign.world.sync_hero_max_hp();
        campaign.banner_text = if swapped > 0 {
            format!("{}: {swapped}", lang.t("Надето лучших предметов", "Equipped better items"))
        } else {
            lang.t("Уже надета лучшая экипировка", "Already wearing best gear").to_string()
        };
        campaign.banner_timer = 1.8;
        campaign.modal_dirty = true;
    }
    if keys.just_pressed(KeyCode::KeyH) {
        if let Some((_, heal)) = campaign.world.player.character.consume_healing_item() {
            campaign.world.player.hero_hp =
                (campaign.world.player.hero_hp + heal).min(campaign.world.player.hero_max_hp);
            campaign.banner_text = format!("{} (+{heal:.0} HP)", lang.t("Выпито зелье", "Used potion"));
            campaign.modal_dirty = true;
        } else {
            campaign.banner_text = lang.t("Нет зелий лечения в сумке", "No healing potions in bag").to_string();
        }
        campaign.banner_timer = 1.6;
    }
    if keys.just_pressed(KeyCode::F9) {
        let save = SaveGame::from_world(&campaign.world);
        campaign.banner_text = match save.save_to_file(DEFAULT_SAVE_PATH) {
            Ok(()) => format!("{} -> {DEFAULT_SAVE_PATH}", lang.t("Сохранено", "Saved")),
            Err(e) => format!("{}: {e}", lang.t("Ошибка сохранения", "Save failed")),
        };
        campaign.banner_timer = 2.2;
    }
    if keys.just_pressed(KeyCode::F10) {
        campaign.banner_text = match SaveGame::load_from_file(DEFAULT_SAVE_PATH) {
            Ok(loaded) => {
                campaign.world = loaded.world;
                campaign.modal_dirty = true;
                format!(
                    "{} ({} {}, {} {})",
                    lang.t("Загружено", "Loaded"),
                    lang.t("День", "Day"),
                    campaign.world.day,
                    lang.t("Ур.", "Lv."),
                    campaign.world.player.character.level
                )
            }
            Err(e) => format!("{}: {e}", lang.t("Ошибка загрузки", "Load failed")),
        };
        campaign.banner_timer = 2.4;
    }

    // Pause global map movement while any modal is open
    if campaign.show_character_panel
        || campaign.show_market_panel
        || campaign.show_army_panel
        || campaign.show_settings_panel
        || campaign.show_diplomacy_panel
    {
        return;
    }

    // Enter Sunken Sanctum (0) or Ashen Forge (1) Dungeon when near either ruin!
    if let Some(d_idx) = campaign.world.nearby_dungeon() {
        if keys.just_pressed(KeyCode::KeyE) || keys.just_pressed(KeyCode::Enter) {
            let hp = campaign.world.player.hero_hp;
            campaign.world.pending_dungeon = true;
            campaign.world.active_dungeon_idx = d_idx;
            campaign.dungeon = Some(DungeonSim::new(hp));
            campaign.accumulator = 0.0;
            campaign.camera_yaw = 0.0;
            campaign.banner_text = if d_idx == 1 {
                lang.t("КУЗНИЦА ПЕПЛА — ОДОЛЕЙТЕ ХРАНИТЕЛЯ ОСКОЛКА!", "ASHEN FORGE — DEFEAT THE GUARDIAN!").to_string()
            } else {
                lang.t("ЗАТОПЛЕННОЕ СВЯТИЛИЩЕ — ОДОЛЕЙТЕ СТРАЖА БУРИ!", "SUNKEN SANCTUM — DEFEAT THE STORM WARDEN!").to_string()
            };
            campaign.banner_timer = 2.6;
            next_state.set(CampaignScreen::Dungeon);
            return;
        }
    }

    // Settlement actions
    if keys.just_pressed(KeyCode::F1) && campaign.world.recruit_at_nearby_settlement() {
        campaign.banner_text = lang
            .t("НАНЯТЫ ВОИНЫ: +1 ПЕХОТИНЕЦ, +1 ЗАСТРЕЛЬЩИК", "RECRUITED +1 VANGUARD, +1 SKIRMISHER")
            .to_string();
        campaign.banner_timer = 1.6;
    }
    if keys.just_pressed(KeyCode::F2) && campaign.world.buy_grain_at_nearby_settlement() {
        campaign.banner_text = lang.t("КУПЛЕНО: 1 ЗЕРНО", "BOUGHT 1 GRAIN").to_string();
        campaign.banner_timer = 1.2;
    }
    if keys.just_pressed(KeyCode::F3) && campaign.world.sell_grain_at_nearby_settlement() {
        campaign.banner_text = lang.t("ПРОДАНО: 1 ЗЕРНО!", "SOLD 1 GRAIN!").to_string();
        campaign.banner_timer = 1.2;
    }
    if keys.just_pressed(KeyCode::F4) && campaign.world.rest_at_nearby_settlement() {
        campaign.banner_text = lang.t("ГЕРОЙ ОТДОХНУЛ И ИСЦЕЛИЛСЯ", "HERO RESTED & HEALED").to_string();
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
                let loc_name = localize_settlement_name(&settlement_name, lang == Language::Ru);
                campaign.banner_text = format!(
                    "{}: {loc_name}",
                    lang.t("КАРАВАН ДОСТАВИЛ ТОВАРЫ В", "CARAVAN DELIVERED GOODS TO")
                );
                campaign.banner_timer = 1.6;
            }
            WorldEvent::StormHuntersSpawned => {
                campaign.banner_text = lang
                    .t(
                        "СОБЫТИЕ МИРА: ОХОТНИКИ ЗА БУРЕЙ ВЫШЛИ НА СЛЕД ОСКОЛКА!",
                        "WORLD EVENT: STORM HUNTERS ARE TRACKING THE SHARD!",
                    )
                    .to_string();
                campaign.banner_timer = 2.6;
            }
            WorldEvent::EncounterStarted { warband_name } => {
                campaign.banner_text = format!(
                    "{}: {warband_name}!",
                    lang.t("СТОЛКНОВЕНИЕ — НАЧАЛО 3D-БОЯ", "ENGAGED — ENTERING 3D BATTLE")
                );
                campaign.banner_timer = 2.0;
            }
            WorldEvent::LootFound { item_name } => {
                campaign.banner_text = format!(
                    "{}: {item_name}! [I]",
                    lang.t("НАЙДЕНА ДОБЫЧА", "LOOT FOUND")
                );
                campaign.banner_timer = 2.8;
            }
            WorldEvent::LeveledUp { new_level } => {
                campaign.banner_text = format!(
                    "{} {new_level} (+1 {})",
                    lang.t("НОВЫЙ УРОВЕНЬ! Ур.", "LEVEL UP! Lv."),
                    lang.t("очко навыка — [I]", "Skill Point — [I]")
                );
                campaign.banner_timer = 3.0;
            }
            WorldEvent::LordSkirmish { winner_ru, loser_ru } => {
                campaign.banner_text = format!("ХРОНИКА: {winner_ru} разбил в бою {loser_ru}!");
                campaign.banner_timer = 3.2;
            }
            WorldEvent::SettlementCaptured { settlement_name, new_owner } => {
                let fac = if new_owner == StateId::KingdomOfSolis {
                    lang.t("Королевство Солис", "Kingdom of Solis")
                } else {
                    lang.t("Железный Доминион", "Iron Dominion")
                };
                campaign.banner_text = format!(
                    "{}: {settlement_name} -> {fac}!",
                    lang.t("КРЕПОСТЬ ЗАХВАЧЕНА", "SETTLEMENT CAPTURED")
                );
                campaign.banner_timer = 3.5;
            }
            WorldEvent::PoiActivated { name_ru, name_en, kind } => {
                let nm = if lang == Language::Ru { name_ru } else { name_en };
                let eff = match kind {
                    PoiKind::HealingFont => lang.t("HP полностью восстановлено!", "HP fully restored!"),
                    PoiKind::ExperienceShrine => lang.t("+130 Опыта!", "+130 XP!"),
                    PoiKind::TreasureRuins => lang.t("+140 золота и редкая добыча!", "+140 gold & rare loot!"),
                };
                campaign.banner_text = format!("{nm}: {eff}");
                campaign.banner_timer = 3.2;
                campaign.modal_dirty = true;
            }
            _ => {}
        }
    }

    if let Some(enc) = campaign.world.pending_encounter {
        let hero_hp = campaign.world.player.hero_hp;
        let ally_roster = campaign.world.player.roster.clone();
        let shard_copy = campaign.world.shard.clone();
        let char_copy = campaign.world.player.character.clone();
        let companions_copy = campaign.world.companions.clone();
        campaign.active_encounter = Some(enc);
        let mut sim = if enc.is_colossus {
            CommandBattleSim::new_colossus_battle(hero_hp, &ally_roster)
        } else {
            let enemy_roster = ArmyRoster::enemy_warband(enc.enemy_vanguard, enc.enemy_skirmishers);
            let mut s = CommandBattleSim::new_from_rosters(hero_hp, &ally_roster, &enemy_roster);
            if enc.siege_settlement_idx.is_some() {
                s.setup_siege_wall_archers();
            }
            s
        };
        sim.spawn_companions(&companions_copy);
        campaign.battle = Some(sim.with_character(&char_copy).with_shard(&shard_copy));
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
            Without<WorldMonsterVisual>,
        ),
    >,
    mut warband_q: Query<
        (&mut Transform, &mut Visibility),
        (
            With<WarbandVisual>,
            Without<PlayerPartyVisual>,
            Without<CaravanVisual>,
            Without<StormHunterVisual>,
            Without<WorldMonsterVisual>,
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
            Without<WorldMonsterVisual>,
            Without<SolhavenSpireVisual>,
        ),
    >,
    mut monster_q: Query<
        (&mut Transform, &mut Visibility),
        (
            With<WorldMonsterVisual>,
            Without<PlayerPartyVisual>,
            Without<CaravanVisual>,
            Without<WarbandVisual>,
            Without<StormHunterVisual>,
            Without<SolhavenSpireVisual>,
        ),
    >,
    mut spire_q: Query<
        &mut Visibility,
        (
            With<SolhavenSpireVisual>,
            Without<WarbandVisual>,
            Without<StormHunterVisual>,
            Without<WorldMonsterVisual>,
        ),
    >,
) {
    let p = &campaign.world.player;
    for mut tf in &mut player_q {
        let py = world_terrain_height(p.pos[0], p.pos[1]).max(0.08);
        tf.translation = Vec3::new(p.pos[0], py, p.pos[1]);
        tf.rotation = Quat::from_rotation_y(p.yaw);
    }

    let c = &campaign.world.caravan;
    for mut tf in &mut caravan_q {
        let cy = world_terrain_height(c.pos[0], c.pos[1]).max(0.08);
        tf.translation = Vec3::new(c.pos[0], cy, c.pos[1]);
        tf.rotation = Quat::from_rotation_y(c.yaw);
    }

    let w = &campaign.world.warband;
    for (mut tf, mut vis) in &mut warband_q {
        if w.alive {
            let wy = world_terrain_height(w.pos[0], w.pos[1]).max(0.08);
            tf.translation = Vec3::new(w.pos[0], wy, w.pos[1]);
            tf.rotation = Quat::from_rotation_y(w.yaw);
            *vis = Visibility::Inherited;
        } else {
            *vis = Visibility::Hidden;
        }
    }

    let sh = &campaign.world.storm_hunter;
    for (mut tf, mut vis) in &mut hunter_q {
        if sh.alive {
            let shy = world_terrain_height(sh.pos[0], sh.pos[1]).max(0.08);
            tf.translation = Vec3::new(sh.pos[0], shy, sh.pos[1]);
            tf.rotation = Quat::from_rotation_y(sh.yaw);
            *vis = Visibility::Inherited;
        } else {
            *vis = Visibility::Hidden;
        }
    }

    let wm = &campaign.world.world_monster;
    for (mut tf, mut vis) in &mut monster_q {
        if wm.alive {
            let wmy = world_terrain_height(wm.pos[0], wm.pos[1]).max(0.08);
            tf.translation = Vec3::new(wm.pos[0], wmy, wm.pos[1]);
            tf.rotation = Quat::from_rotation_y(wm.yaw);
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

fn sync_ai_lords_visuals(
    campaign: Res<CampaignState>,
    mut lord_q: Query<(&AiLordVisual, &mut Transform, &mut Visibility)>,
) {
    for (lv, mut tf, mut vis) in &mut lord_q {
        if let Some(lord) = campaign.world.ai_lords.get(lv.index) {
            if lord.alive {
                let ly = world_terrain_height(lord.pos[0], lord.pos[1]).max(0.08);
                tf.translation = Vec3::new(lord.pos[0], ly, lord.pos[1]);
                tf.rotation = Quat::from_rotation_y(lord.yaw);
                *vis = Visibility::Inherited;
            } else {
                *vis = Visibility::Hidden;
            }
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
    let desired = Vec3::new(p[0], 17.5, p[1] - 13.5);
    for mut tf in &mut cam_q {
        tf.translation = tf.translation.lerp(desired, (6.0 * dt).min(1.0));
        tf.look_at(target, Vec3::Y);
    }
}

fn spawn_floating_label(
    commands: &mut Commands,
    font: &Handle<Font>,
    text: &str,
    color: Color,
    target: MapLabelTarget,
) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(-200.0),
                top: Val::Px(-200.0),
                padding: UiRect::axes(Val::Px(4.0), Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.05, 0.08, 0.70)),
            FloatingMapLabel { target },
            WorldSceneEntity,
        ))
        .with_children(|p| {
            p.spawn((
                Text::new(text),
                TextFont {
                    font: font.clone(),
                    font_size: 11.5,
                    ..default()
                },
                TextColor(color),
            ));
        });
}

fn world_to_minimap(pos: [f32; 2]) -> (f32, f32) {
    // World X: -WORLD_HALF_X..+WORLD_HALF_X (left-right mirrored by camera looking from -Z toward +Z)
    let nx = (1.0 - (pos[0] + WORLD_HALF_X) / (WORLD_HALF_X * 2.0)).clamp(0.03, 0.97);
    let ny = (1.0 - (pos[1] + WORLD_HALF_Z) / (WORLD_HALF_Z * 2.0)).clamp(0.03, 0.97);
    (nx * 176.0, ny * 116.0)
}

fn update_world_labels_and_minimap(
    campaign: Res<CampaignState>,
    cam_q: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut labels_q: Query<(&FloatingMapLabel, &mut Node, &mut Visibility), Without<MinimapDot>>,
    mut dots_q: Query<(&MinimapDot, &mut Node, &mut Visibility), Without<FloatingMapLabel>>,
) {
    let w = &campaign.world;
    let hide_overlay = !w.pending_loot.is_empty()
        || campaign.show_character_panel
        || campaign.show_market_panel
        || campaign.show_army_panel
        || campaign.show_settings_panel
        || campaign.show_diplomacy_panel;

    if let Ok((camera, cam_tf)) = cam_q.get_single() {
        for (lbl, mut node, mut vis) in &mut labels_q {
            if hide_overlay {
                *vis = Visibility::Hidden;
                continue;
            }
            let world_pos = match lbl.target {
                MapLabelTarget::Settlement(idx) => {
                    let p = w.settlements[idx].pos;
                    Vec3::new(p[0], 3.8, p[1])
                }
                MapLabelTarget::Sanctum => Vec3::new(w.sanctum_pos[0], 4.0, w.sanctum_pos[1]),
                MapLabelTarget::AshenForge => {
                    Vec3::new(w.ashen_forge_pos[0], 4.0, w.ashen_forge_pos[1])
                }
                MapLabelTarget::Colossus => {
                    if !w.world_monster.alive {
                        *vis = Visibility::Hidden;
                        continue;
                    }
                    Vec3::new(w.world_monster.pos[0], 4.6, w.world_monster.pos[1])
                }
                MapLabelTarget::AiLord(idx) => {
                    let Some(lord) = w.ai_lords.get(idx) else {
                        *vis = Visibility::Hidden;
                        continue;
                    };
                    if !lord.alive {
                        *vis = Visibility::Hidden;
                        continue;
                    }
                    Vec3::new(lord.pos[0], 3.4, lord.pos[1])
                }
                MapLabelTarget::Poi(idx) => {
                    let Some(poi) = w.pois.get(idx) else {
                        *vis = Visibility::Hidden;
                        continue;
                    };
                    if poi.claimed {
                        *vis = Visibility::Hidden;
                        continue;
                    }
                    let py = world_terrain_height(poi.pos[0], poi.pos[1]).max(0.08);
                    Vec3::new(poi.pos[0], py + 3.6, poi.pos[1])
                }
            };
            if let Ok(screen_pos) = camera.world_to_viewport(cam_tf, world_pos) {
                node.left = Val::Px(screen_pos.x - 42.0);
                node.top = Val::Px(screen_pos.y - 10.0);
                *vis = Visibility::Inherited;
            } else {
                *vis = Visibility::Hidden;
            }
        }
    }

    for (dot, mut node, mut vis) in &mut dots_q {
        let (pos, visible) = match dot.target {
            MinimapTarget::Player => (w.player.pos, true),
            MinimapTarget::Caravan => (w.caravan.pos, true),
            MinimapTarget::Warband => (w.warband.pos, w.warband.alive),
            MinimapTarget::StormHunter => (w.storm_hunter.pos, w.storm_hunter.alive),
            MinimapTarget::Colossus => (w.world_monster.pos, w.world_monster.alive),
            MinimapTarget::AiLord(idx) => w
                .ai_lords
                .get(idx)
                .map_or(([0.0, 0.0], false), |l| (l.pos, l.alive)),
        };
        if visible {
            let (mx, my) = world_to_minimap(pos);
            node.left = Val::Px(mx - 3.0);
            node.top = Val::Px(my - 3.0);
            *vis = Visibility::Inherited;
        } else {
            *vis = Visibility::Hidden;
        }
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
            Without<WorldLegendText>,
        ),
    >,
    mut right_q: Query<
        &mut Text,
        (
            With<WorldHudRight>,
            Without<WorldHudLeft>,
            Without<WorldBannerText>,
            Without<WorldLegendText>,
        ),
    >,
    mut banner_q: Query<
        &mut Text,
        (
            With<WorldBannerText>,
            Without<WorldHudLeft>,
            Without<WorldHudRight>,
            Without<WorldLegendText>,
        ),
    >,
    mut legend_q: Query<
        &mut Text,
        (
            With<WorldLegendText>,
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

    let lang = campaign.lang;
    let w = &campaign.world;
    let p = &w.player;
    let ch = &p.character;
    let speed_str = if w.paused {
        lang.t("ПАУЗА", "PAUSED")
    } else if w.time_scale > 1.5 {
        "2x"
    } else {
        "1x"
    };

    let left_text = format!(
        "EYDORA v0.12 ({})\n\
         FPS: {:.0}  |  {} {}, {:02.0}:00 [{}]  |  [L] {}\n\
         {}: {} {} ({}) | XP {}/{} | {}: {}\n\
         HP: {:.0}/{:.0} | {}: {} | {}: {} | {}: {}\n\
         {}: {}Щ + {}К ({}: {}) | {}",
        lang.t("Земли Изгнанников", "Exile Lands"),
        fps,
        lang.t("День", "Day"),
        w.day,
        w.hour.floor(),
        speed_str,
        lang.code(),
        lang.t("Герой", "Hero"),
        lang.t("Ур.", "Lv."),
        ch.level,
        class_title(lang, ch.class_title()),
        ch.xp,
        ch.xp_for_next_level(),
        lang.t("Очки", "SP"),
        ch.skill_points,
        p.hero_hp,
        p.hero_max_hp,
        lang.t("Зол.", "Gold"),
        p.gold,
        lang.t("Зерно", "Grain"),
        p.grain,
        lang.t("Сумка", "Bag"),
        ch.inventory.len(),
        lang.t("Армия", "Army"),
        p.vanguard,
        p.skirmishers,
        lang.t("Макс", "Max"),
        ch.max_army_size(),
        climate_label(lang, w.shard.climate_state()),
    );
    for mut t in &mut left_q {
        t.0 = left_text.clone();
    }

    let action_prompt = if w.can_enter_dungeon() {
        lang.t(
            "\n>> ЗАТОПЛЕННОЕ СВЯТИЛИЩЕ! Нажмите [E] или [Enter] для входа в подземелье!",
            "\n>> AT SUNKEN SANCTUM! Press [E] or [Enter] to Enter Dungeon!",
        )
        .to_string()
    } else if w.shard.location == ShardLocation::CarriedByPlayer {
        lang.t(
            "\n>> ОСКОЛОК У ГЕРОЯ! Выберите судьбу (один раз):\n[F5] Поглотить (Зов Бури) | [F6] Выковать клинок (+14 ур.)\n[F7] Связать с армией (+30% ур.) | [F8] Установить в Солхейвене",
            "\n>> SHARD UNBOUND! Choose ONE permanent fate:\n[F5] Absorb (Storm Call) | [F6] Forge Stormblade (+14 DMG)\n[F7] Bind to Army (+30% ATK) | [F8] Enshrine in Solhaven",
        )
        .to_string()
    } else if let Some(idx) = w.nearby_friendly_settlement() {
        let s = &w.settlements[idx];
        format!(
            "\n{} {}: [F1] {} ({}g) | [F2] {} ({}g) | [F3] {} ({}g) | [F4] {}",
            lang.t("ПОСЕЛЕНИЕ", "AT"),
            localize_settlement_name(&s.name, lang == Language::Ru),
            lang.t("Найм", "Recruit"),
            s.recruit_cost,
            lang.t("Купить зерно", "Buy Grain"),
            s.grain_price,
            lang.t("Продать", "Sell"),
            s.grain_price,
            lang.t("Отдых", "Heal"),
        )
    } else {
        lang.t(
            "\nИдите к голубой руине на севере (Святилище) за Осколком Грозы!",
            "\nExplore North Cyan Ruin (Sunken Sanctum) to claim the Storm Shard!",
        )
        .to_string()
    };

    let hunter_line = if w.storm_hunter.alive {
        lang.t("Охотники Бури: ПРЕСЛЕДУЮТ ВАС!", "Storm Hunters: HUNTING YOU!")
    } else {
        lang.t("Охотники Бури: неактивны", "Storm Hunters: Inactive")
    };

    let right_text = format!(
        "{}: {}/3  |  {} ({:.0}%)\n\
         {}: {}\n\
         {}: 3 {} • 6 {} • 2 {} • 2 {}\n\
         {}: {} | {}: {}\n\
         {}{}",
        lang.t("ОСКОЛКИ", "SHARDS"),
        w.shards_claimed_count(),
        lang.t("Осколок Грозы", "Storm Shard"),
        w.shard.awakening,
        lang.t("Статус", "State"),
        shard_location_label(lang, w.shard.location),
        lang.t("Земли Изгнанников", "Exile Lands"),
        lang.t("гор.", "cit."),
        lang.t("дер.", "vil."),
        lang.t("креп.", "fort."),
        lang.t("подз.", "dung."),
        lang.t("Каменный Исполин", "Stone Colossus"),
        if w.world_monster.alive {
            lang.t("БРОДИТ", "ROAMING")
        } else {
            lang.t("ПОВЕРЖЕН", "SLAIN")
        },
        lang.t("Караван", "Caravan"),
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

    let legend = lang.t(
        "КАРТА: WASD | [G] Дипломатия и Осада | [I] Инвентарь | [U] Армия | [T] Рынок/Задания | [O] Настройки/Звук | [L] RU/EN | [F9/F10] Сохр.\nПОСЕЛЕНИЕ: [G] Наместник/Штурм [U] Найм [T] Рынок [F4] Лечение | ПОДЗЕМЕЛЬЯ: [E] Вход | ОСКОЛОК: [F5-F8]",
        "MAP: WASD | [G] Diplomacy & Siege | [I] Inventory | [U] Army | [T] Market/Quests | [O] Settings/Audio | [L] RU/EN | [F9/F10] Save\nSETTLEMENT: [G] Governor/Siege [U] Troops [T] Market [F4] Heal | DUNGEONS: [E] Enter | SHARD: [F5-F8]",
    );
    for mut t in &mut legend_q {
        t.0 = legend.to_string();
    }
}

// ============================================================================
// SUNKEN SANCTUM DUNGEON + STORM WARDEN MINI-BOSS
// ============================================================================

fn spawn_dungeon_scene(
    mut commands: Commands,
    mut clear_color: ResMut<ClearColor>,
    mut meshes: ResMut<Assets<Mesh>>,
    campaign: Res<CampaignState>,
    assets: Res<CampaignAssets>,
    ui_font: Res<UiFont>,
) {
    let font = &ui_font.0;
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

    // Hero (dynamically reflects equipped Armor, Weapon, and Shield!)
    let ch = &campaign.world.player.character;
    let storm_forged = campaign.world.shard.location == ShardLocation::ForgedIntoWeapon;
    let body_mesh = meshes.add(build_hero_body_mesh(ch.equipped_armor.as_ref()));
    let sword_opt = build_hero_sword_mesh(ch.equipped_weapon.as_ref(), storm_forged)
        .map(|m| meshes.add(m));
    let shield_opt = build_hero_shield_mesh(ch.equipped_shield.as_ref()).map(|m| meshes.add(m));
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
                Mesh3d(assets.shadow_disc_mesh.clone()),
                MeshMaterial3d(assets.shadow_mat.clone()),
                Transform::default(),
            ));
            parent.spawn((
                Mesh3d(body_mesh),
                MeshMaterial3d(assets.normal_mat.clone()),
                Transform::default(),
                HeroBodyVisual,
            ));
            parent.spawn((
                Mesh3d(assets.hero_leg_mesh.clone()),
                MeshMaterial3d(assets.normal_mat.clone()),
                Transform::from_xyz(-0.14, 0.74, 0.0),
                HeroLeftLeg,
            ));
            parent.spawn((
                Mesh3d(assets.hero_leg_mesh.clone()),
                MeshMaterial3d(assets.normal_mat.clone()),
                Transform::from_xyz(0.14, 0.74, 0.0),
                HeroRightLeg,
            ));
            if let Some(sm) = sword_opt {
                parent.spawn((
                    Mesh3d(sm),
                    MeshMaterial3d(assets.normal_mat.clone()),
                    Transform::from_xyz(0.44, 1.04, 0.16),
                    HeroSwordPivot,
                ));
            }
            if let Some(shm) = shield_opt {
                parent.spawn((
                    Mesh3d(shm),
                    MeshMaterial3d(assets.normal_mat.clone()),
                    Transform::from_xyz(-0.44, 1.02, 0.22),
                    HeroShieldPivot,
                ));
            }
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

        let (bar_w, bar_h, bar_col) = if is_boss {
            (110.0, 9.0, Color::srgb(0.28, 0.88, 1.0))
        } else {
            (46.0, 5.0, Color::srgb(0.92, 0.24, 0.24))
        };
        spawn_floating_hp_bar(
            &mut commands,
            HpBarTarget::DungeonEnemy(enemy.id),
            bar_w,
            bar_h,
            bar_col,
            true,
        );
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
                Text::new("СВЯТИЛИЩЕ"),
                TextFont {
                    font: font.clone(),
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
                left: Val::Percent(25.0),
                width: Val::Percent(50.0),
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
                    font: font.clone(),
                    font_size: 17.5,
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
                Text::new(""),
                TextFont {
                    font: font.clone(),
                    font_size: 12.5,
                    ..default()
                },
                TextColor(Color::srgb(0.84, 0.89, 0.94)),
                DungeonLegendText,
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
    mut commands: Commands,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    assets: Res<CampaignAssets>,
    sfx: Res<SfxAssets>,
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
        let mut hero_pos = [0.0_f32; 2];
        let mut hero_yaw = 0.0_f32;
        let did_attack_click = input.attack_pressed;
        if let Some(d) = campaign.dungeon.as_mut() {
            let was_cleared = d.is_cleared();
            d.step(FIXED_DT, input);
            events_copy = d.events.clone();
            boss_just_died = !was_cleared && d.is_cleared();
            hero_pos = d.hero.pos;
            hero_yaw = d.hero.yaw;
        }

        let storm_forged = campaign.world.shard.location == ShardLocation::ForgedIntoWeapon;
        if did_attack_click {
            sfx.play(&mut commands, &sfx.sword_swing, 0.50);
            spawn_slash_vfx(
                &mut commands,
                if storm_forged {
                    assets.slash_storm_mesh.clone()
                } else {
                    assets.slash_gold_mesh.clone()
                },
                assets.normal_mat.clone(),
                Vec3::new(hero_pos[0], 1.10, hero_pos[1]),
                hero_yaw,
                1.05,
                true,
            );
        }

        if boss_just_died {
            sfx.play(&mut commands, &sfx.victory_fanfare, 0.70);
            campaign.banner_text = campaign
                .lang
                .t(
                    "СТРАЖ БУРИ ПОВЕРЖЕН! ОСКОЛОК ПОЛУЧЕН — Нажмите [Enter] для возврата!",
                    "STORM WARDEN DEFEATED! SHARD CLAIMED — Press [Enter] to Return!",
                )
                .to_string();
            campaign.banner_timer = 99.0;
        }
        let strike_origin = Vec3::new(
            hero_pos[0] + hero_yaw.sin() * 1.2,
            1.15,
            hero_pos[1] + hero_yaw.cos() * 1.2,
        );
        for ev in events_copy {
            match ev {
                CombatEvent::HeroHitEnemy { .. } => {
                    sfx.play(&mut commands, &sfx.sword_hit, 0.55);
                    spawn_sparks_vfx(
                        &mut commands,
                        assets.spark_mesh.clone(),
                        assets.spark_hit_mat.clone(),
                        strike_origin,
                        6,
                        5.2,
                        true,
                    );
                }
                CombatEvent::EnemyHitHero { .. } => {
                    sfx.play(&mut commands, &sfx.sword_hit, 0.45);
                    spawn_sparks_vfx(
                        &mut commands,
                        assets.spark_mesh.clone(),
                        assets.spark_hit_mat.clone(),
                        Vec3::new(hero_pos[0], 1.15, hero_pos[1]),
                        5,
                        4.2,
                        true,
                    );
                }
                CombatEvent::HeroBlocked { .. } => {
                    sfx.play(&mut commands, &sfx.shield_block, 0.55);
                    spawn_sparks_vfx(
                        &mut commands,
                        assets.spark_mesh.clone(),
                        assets.spark_gold_mat.clone(),
                        strike_origin,
                        5,
                        4.5,
                        true,
                    );
                }
                CombatEvent::HeroParried { .. } => {
                    sfx.play(&mut commands, &sfx.parry_ring, 0.65);
                    campaign.banner_text = campaign
                        .lang
                        .t("ИДЕАЛЬНОЕ ПАРИРОВАНИЕ!", "PERFECT PARRY!")
                        .to_string();
                    campaign.banner_timer = 1.1;
                    spawn_sparks_vfx(
                        &mut commands,
                        assets.spark_mesh.clone(),
                        assets.spark_gold_mat.clone(),
                        strike_origin,
                        10,
                        6.8,
                        true,
                    );
                }
                CombatEvent::ShardPulseCast => {
                    sfx.play(&mut commands, &sfx.shard_pulse, 0.68);
                    spawn_sparks_vfx(
                        &mut commands,
                        assets.spark_mesh.clone(),
                        assets.spark_cyan_mat.clone(),
                        Vec3::new(hero_pos[0], 1.1, hero_pos[1]),
                        12,
                        8.0,
                        true,
                    );
                }
                CombatEvent::HeroDodged => {
                    sfx.play(&mut commands, &sfx.dodge_whoosh, 0.55);
                    campaign.banner_text = campaign.lang.t("УКЛОНЕНИЕ!", "DODGED!").to_string();
                    campaign.banner_timer = 0.8;
                }
                CombatEvent::HeroDefeated => {
                    campaign.banner_text = campaign
                        .lang
                        .t(
                            "ПОРАЖЕНИЕ! Нажмите [Enter], чтобы вернуться на карту",
                            "DEFEATED! Press [Enter] to Return to Map",
                        )
                        .to_string();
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
    mut hero_q: Query<&mut Text, (With<BattleHudHero>, Without<BattleBannerText>, Without<DungeonLegendText>)>,
    mut banner_q: Query<&mut Text, (With<BattleBannerText>, Without<BattleHudHero>, Without<DungeonLegendText>)>,
    mut legend_q: Query<&mut Text, (With<DungeonLegendText>, Without<BattleHudHero>, Without<BattleBannerText>)>,
    mut hp_q: Query<&mut Node, (With<HpBarFill>, Without<StaminaBarFill>, Without<EnergyBarFill>)>,
    mut stam_q: Query<&mut Node, (With<StaminaBarFill>, Without<HpBarFill>, Without<EnergyBarFill>)>,
    mut ener_q: Query<&mut Node, (With<EnergyBarFill>, Without<HpBarFill>, Without<StaminaBarFill>)>,
) {
    let Some(d) = campaign.dungeon.as_ref() else {
        return;
    };
    let lang = campaign.lang;
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|x| x.smoothed())
        .unwrap_or(0.0);

    let h = &d.hero;
    let boss = &d.enemies[0];
    let text = format!(
        "{} (FPS: {:.0})\n\
         HP: {:.0}/{:.0} | {}: {:.0} | {}: {:.0}\n\
         {}: {:.0}/{:.0} HP  |  {}: {}",
        lang.t("ЗАТОПЛЕННОЕ СВЯТИЛИЩЕ", "SUNKEN SANCTUM"),
        fps,
        h.hp,
        h.max_hp,
        lang.t("Вын", "Stam"),
        h.stamina,
        lang.t("Энерг", "Energy"),
        h.energy,
        lang.t("СТРАЖ БУРИ (Мини-босс)", "STORM WARDEN (Mini-Boss)"),
        boss.hp,
        boss.max_hp,
        lang.t("Врагов", "Alive Enemies"),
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
    let leg = lang.t(
        "ПОДЗЕМЕЛЬЕ: WASD Движение | ЛКМ/J Меч | ПКМ/K Щит (парирование!) | Space Уклонение | Q/E Импульс | Стрелки Камера\nОРАНЖЕВОЕ КОЛЬЦО = Взрыв молний босса (уклоняйтесь!) | [Enter] Забрать Осколок и добычу | [Backspace] Отступить",
        "DUNGEON: WASD Move | LMB/J Sword | RMB/K Shield (Parry!) | Space Dodge | Q/E Pulse | Arrows Camera\nORANGE RING = Boss Lightning Nova (Dodge out!) | [Enter] Claim Shard & Loot | [Backspace] Retreat",
    );
    for mut t in &mut legend_q {
        t.0 = leg.to_string();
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
    mut meshes: ResMut<Assets<Mesh>>,
    campaign: Res<CampaignState>,
    assets: Res<CampaignAssets>,
    sfx: Res<SfxAssets>,
    ui_font: Res<UiFont>,
) {
    let font = &ui_font.0;
    let Some(battle) = campaign.battle.as_ref() else {
        return;
    };
    sfx.spawn_loop(&mut commands, &sfx.battle_ambience, 0.18, BattleSceneEntity);

    // Biome-Matched 3D Battlefield Terrain matching the exact World Map region where combat began!
    let biome = campaign
        .active_encounter
        .map_or(BattleBiome::SolisPlains, |e| e.biome);
    let dynamic_ground = meshes.add(build_battle_ground_mesh_for_biome(FIELD_HALF_SIZE, biome));
    commands.spawn((
        Mesh3d(dynamic_ground),
        MeshMaterial3d(assets.cel_ground_mat.clone()),
        Transform::default(),
        BattleSceneEntity,
    ));

    // Real Multi-Layered 3D Siege Fortress styled uniquely for Solis Marble vs Iron Dominion Basalt!
    if let Some(s_idx) = campaign
        .active_encounter
        .and_then(|e| e.siege_settlement_idx)
    {
        let is_solis_fort = campaign
            .world
            .settlements
            .get(s_idx)
            .map_or(false, |s| s.owner == StateId::KingdomOfSolis);
        let fort_mesh = meshes.add(build_siege_fortress_mesh(is_solis_fort));
        commands.spawn((
            Mesh3d(fort_mesh),
            MeshMaterial3d(assets.cel_stone_mat.clone()),
            Transform::from_xyz(0.0, 0.0, 11.5),
            BattleSceneEntity,
        ));
    }

    // Classical Titan Quest ruined limestone columns & Warband trees framing the battlefield
    for (cx, cz) in [
        (-16.0, -14.0),
        (16.0, -14.0),
        (-18.0, 12.0),
        (18.0, 12.0),
        (-12.0, 17.0),
        (12.0, 17.0),
    ] {
        commands.spawn((
            Mesh3d(assets.ruined_column_mesh.clone()),
            MeshMaterial3d(assets.normal_mat.clone()),
            Transform::from_xyz(cx, 0.0, cz),
            BattleSceneEntity,
        ));
    }
    for (tx, tz) in [
        (-20.0, -6.0),
        (-21.0, 4.0),
        (20.0, -5.0),
        (21.0, 6.0),
        (-6.0, 20.0),
        (7.0, 20.0),
    ] {
        commands.spawn((
            Mesh3d(assets.pine_tree_mesh.clone()),
            MeshMaterial3d(assets.normal_mat.clone()),
            Transform::from_xyz(tx, 0.0, tz).with_scale(Vec3::splat(1.35)),
            BattleSceneEntity,
        ));
    }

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

    // Hero — dynamically builds 3D armor, sword & shield from currently equipped inventory items!
    let ch = &campaign.world.player.character;
    let storm_forged = campaign.world.shard.location == ShardLocation::ForgedIntoWeapon;
    let body_mesh = meshes.add(build_hero_body_mesh(ch.equipped_armor.as_ref()));
    let sword_opt = build_hero_sword_mesh(ch.equipped_weapon.as_ref(), storm_forged)
        .map(|m| meshes.add(m));
    let shield_opt = build_hero_shield_mesh(ch.equipped_shield.as_ref()).map(|m| meshes.add(m));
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
                Mesh3d(assets.shadow_disc_mesh.clone()),
                MeshMaterial3d(assets.shadow_mat.clone()),
                Transform::default(),
            ));
            parent.spawn((
                Mesh3d(body_mesh),
                MeshMaterial3d(assets.normal_mat.clone()),
                Transform::default(),
                HeroBodyVisual,
            ));
            parent.spawn((
                Mesh3d(assets.hero_leg_mesh.clone()),
                MeshMaterial3d(assets.normal_mat.clone()),
                Transform::from_xyz(-0.14, 0.74, 0.0),
                HeroLeftLeg,
            ));
            parent.spawn((
                Mesh3d(assets.hero_leg_mesh.clone()),
                MeshMaterial3d(assets.normal_mat.clone()),
                Transform::from_xyz(0.14, 0.74, 0.0),
                HeroRightLeg,
            ));
            if let Some(sm) = sword_opt {
                parent.spawn((
                    Mesh3d(sm),
                    MeshMaterial3d(assets.normal_mat.clone()),
                    Transform::from_xyz(0.44, 1.04, 0.16),
                    HeroSwordPivot,
                ));
            }
            if let Some(shm) = shield_opt {
                parent.spawn((
                    Mesh3d(shm),
                    MeshMaterial3d(assets.normal_mat.clone()),
                    Transform::from_xyz(-0.44, 1.02, 0.22),
                    HeroShieldPivot,
                ));
            }
        });

    for (idx, u) in battle.units.iter().enumerate() {
        let mesh = if u.is_colossus_boss {
            assets.colossus_battle_mesh.clone()
        } else {
            match (u.side, u.troop_type) {
                (UnitSide::Ally, TroopType::OutriderCavalry) => assets.ally_cavalry_mesh.clone(),
                (UnitSide::Ally, TroopType::Archer | TroopType::Crossbowman) => {
                    assets.ally_archer_mesh.clone()
                }
                (UnitSide::Ally, TroopType::StormMage) => assets.ally_mage_mesh.clone(),
                (UnitSide::Ally, TroopType::Spearman) => assets.ally_skirmisher_mesh.clone(),
                (UnitSide::Ally, _) => assets.ally_vanguard_mesh.clone(),
                (UnitSide::Enemy, TroopType::Archer | TroopType::Crossbowman | TroopType::StormMage) => {
                    assets.enemy_archer_mesh.clone()
                }
                (UnitSide::Enemy, TroopType::Spearman | TroopType::OutriderCavalry) => {
                    assets.enemy_skirmisher_mesh.clone()
                }
                (UnitSide::Enemy, _) => assets.enemy_vanguard_mesh.clone(),
            }
        };
        commands
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d(assets.normal_mat.clone()),
                Transform::from_xyz(u.pos[0], 0.0, u.pos[1]),
                UnitVisual { index: idx },
                BattleSceneEntity,
            ))
            .with_children(|p| {
                let sh_scale = if u.is_colossus_boss { 2.8 } else { 0.95 };
                p.spawn((
                    Mesh3d(assets.shadow_disc_mesh.clone()),
                    MeshMaterial3d(assets.shadow_mat.clone()),
                    Transform::default().with_scale(Vec3::splat(sh_scale)),
                ));
            });
        let (bar_w, bar_h, bar_col) = if u.is_colossus_boss {
            (120.0, 10.0, Color::srgb(0.28, 0.96, 0.48))
        } else if u.side == UnitSide::Ally {
            (34.0, 4.5, Color::srgb(0.26, 0.86, 0.42))
        } else {
            (34.0, 4.5, Color::srgb(0.92, 0.24, 0.24))
        };
        spawn_floating_hp_bar(
            &mut commands,
            HpBarTarget::BattleUnit(idx),
            bar_w,
            bar_h,
            bar_col,
            false,
        );
    }

    // Titan Quest style bronze-framed Top-Left Hero Status & Bars
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(10.0),
                left: Val::Px(10.0),
                padding: UiRect::all(Val::Px(10.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.11, 0.10, 0.08, 0.92)),
            BorderColor(Color::srgb(0.72, 0.58, 0.28)),
            BattleSceneEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("БОЙ"),
                TextFont {
                    font: font.clone(),
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgb(0.95, 0.90, 0.76)),
                BattleHudHero,
            ));
            spawn_bar(parent, Color::srgb(0.82, 0.16, 0.16), HpBarFill);
            spawn_bar(parent, Color::srgb(0.24, 0.74, 0.34), StaminaBarFill);
            spawn_bar(parent, Color::srgb(0.20, 0.64, 0.92), EnergyBarFill);
        });

    // Titan Quest × Warband Bottom-Center Bronze Skill Hotbar
    let lang = campaign.lang;
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(46.0),
                left: Val::Percent(22.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                column_gap: Val::Px(6.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.11, 0.10, 0.08, 0.94)),
            BorderColor(Color::srgb(0.76, 0.62, 0.28)),
            BattleSceneEntity,
        ))
        .with_children(|bar| {
            for (key, lbl, col) in [
                ("ЛКМ", lang.t("Удар", "Strike"), Color::srgb(0.94, 0.86, 0.60)),
                ("ПКМ", lang.t("Щит/Пар.", "Shield"), Color::srgb(0.78, 0.82, 0.88)),
                ("Space", lang.t("Уклон.", "Dodge"), Color::srgb(0.55, 0.90, 0.62)),
                ("Q", lang.t("Импульс", "Pulse"), Color::srgb(0.32, 0.94, 1.0)),
                ("E", lang.t("Клич", "War Cry"), Color::srgb(1.0, 0.82, 0.30)),
                ("C", lang.t("Рывок", "Dash"), Color::srgb(0.42, 0.88, 1.0)),
            ] {
                bar.spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(8.0), Val::Px(5.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.07, 0.07, 0.06, 0.98)),
                    BorderColor(Color::srgb(0.68, 0.54, 0.26)),
                ))
                .with_children(|slot| {
                    slot.spawn((
                        Text::new(format!("[{key}] {lbl}")),
                        TextFont {
                            font: font.clone(),
                            font_size: 12.5,
                            ..default()
                        },
                        TextColor(col),
                    ));
                });
            }
        });

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(10.0),
                right: Val::Px(10.0),
                padding: UiRect::all(Val::Px(10.0)),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.11, 0.10, 0.08, 0.92)),
            BorderColor(Color::srgb(0.72, 0.58, 0.28)),
            BattleSceneEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("ОТРЯДЫ"),
                TextFont {
                    font: font.clone(),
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
                left: Val::Percent(25.0),
                width: Val::Percent(50.0),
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
                    font: font.clone(),
                    font_size: 17.5,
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
                Text::new(""),
                TextFont {
                    font: font.clone(),
                    font_size: 12.5,
                    ..default()
                },
                TextColor(Color::srgb(0.84, 0.89, 0.94)),
                BattleLegendText,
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
            let surviving_roster = battle.surviving_roster(UnitSide::Ally);
            let outcome = BattleOutcome {
                warband_id: enc.warband_id,
                victory: !retreat_pressed && battle.victory,
                retreated: retreat_pressed && !battle.battle_over,
                hero_hp_left: battle.hero.hp,
                surviving_vanguard: battle.alive_in_squad(0),
                surviving_skirmishers: battle.alive_in_squad(1) + battle.alive_in_squad(2),
                enemy_vanguard_left: battle.alive_in_squad(3),
                enemy_skirmishers_left: battle.alive_in_squad(4) + battle.alive_in_squad(5),
            };
            if surviving_roster.total() > 0 {
                campaign.world.player.roster = surviving_roster;
                campaign.world.sync_roster_summary();
            }
            campaign.world.apply_battle_outcome(outcome);
            let lang = campaign.lang;
            campaign.banner_text = if outcome.victory {
                lang.t("ПОБЕДА! (+120 зол.) Выберите добычу!", "VICTORY! (+120g) Choose your loot!").to_string()
            } else if outcome.retreated {
                lang.t("Отступление на глобальную карту", "Retreated to Global Map").to_string()
            } else {
                lang.t("Поражение — восстановление в Солхейвене", "Defeated — recovered at Solhaven").to_string()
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
        campaign.battle_selection = SquadSelection::Squad3;
    } else if keys.just_pressed(KeyCode::Digit4) {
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
    mut commands: Commands,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    assets: Res<CampaignAssets>,
    sfx: Res<SfxAssets>,
    ui_font: Res<UiFont>,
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
    let mut ability_pressed = keys.just_pressed(KeyCode::KeyQ);
    let war_cry_ok = keys.just_pressed(KeyCode::KeyE)
        && campaign
            .battle
            .as_mut()
            .map_or(false, |b| b.trigger_war_cry());
    if war_cry_ok {
        campaign.banner_text = campaign
            .lang
            .t("БОЕВОЙ КЛИЧ! (+25 Мораль, +35 Вын.)", "WAR CRY! (+25 Morale, +35 Stam)")
            .to_string();
        campaign.banner_timer = 1.4;
    }
    let storm_dash_ok = keys.just_pressed(KeyCode::KeyC)
        && campaign
            .battle
            .as_mut()
            .map_or(false, |b| b.trigger_storm_dash());
    if storm_dash_ok {
        campaign.banner_text = campaign
            .lang
            .t("РЫВОК КЛИНКА!", "STORM DASH!")
            .to_string();
        campaign.banner_timer = 1.1;
    }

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
        let mut hero_pos = [0.0_f32; 2];
        let mut hero_yaw = 0.0_f32;
        let did_attack_click = input.attack_pressed;
        if let Some(battle) = campaign.battle.as_mut() {
            battle.step(FIXED_DT, input);
            events_copy = battle.events.clone();
            hero_pos = battle.hero.pos;
            hero_yaw = battle.hero.yaw;
        }

        let storm_forged = campaign.world.shard.location == ShardLocation::ForgedIntoWeapon;
        if did_attack_click {
            sfx.play(&mut commands, &sfx.sword_swing, 0.50);
            spawn_slash_vfx(
                &mut commands,
                if storm_forged {
                    assets.slash_storm_mesh.clone()
                } else {
                    assets.slash_gold_mesh.clone()
                },
                assets.normal_mat.clone(),
                Vec3::new(hero_pos[0], 1.10, hero_pos[1]),
                hero_yaw,
                1.08,
                false,
            );
        }

        let strike_origin = Vec3::new(
            hero_pos[0] + hero_yaw.sin() * 1.25,
            1.15,
            hero_pos[1] + hero_yaw.cos() * 1.25,
        );
        for ev in events_copy {
            match ev {
                CommandEvent::HeroHitUnit { damage, is_crit } => {
                    sfx.play(&mut commands, &sfx.sword_hit, 0.55);
                    spawn_sparks_vfx(
                        &mut commands,
                        assets.spark_mesh.clone(),
                        if is_crit {
                            assets.spark_gold_mat.clone()
                        } else {
                            assets.spark_hit_mat.clone()
                        },
                        strike_origin,
                        if is_crit { 10 } else { 6 },
                        if is_crit { 6.6 } else { 5.2 },
                        false,
                    );
                    // Floating 3D-projected damage numbers ONLY on Critical Hits!
                    if is_crit {
                        sfx.play(&mut commands, &sfx.parry_ring, 0.42);
                        let label = format!("{} -{damage}!", campaign.lang.t("КРИТ", "CRIT"));
                        commands.spawn((
                            Text::new(label),
                            TextFont {
                                font: ui_font.0.clone(),
                                font_size: 20.0,
                                ..default()
                            },
                            TextColor(Color::srgb(1.0, 0.86, 0.24)),
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(-200.0),
                                top: Val::Px(-200.0),
                                ..default()
                            },
                            FloatingCritText {
                                world_pos: strike_origin + Vec3::new(0.0, 1.2, 0.0),
                                lifetime: 0.95,
                            },
                            BattleSceneEntity,
                        ));
                    }
                }
                CommandEvent::HeroBlocked { .. } => {
                    sfx.play(&mut commands, &sfx.shield_block, 0.55);
                    spawn_sparks_vfx(
                        &mut commands,
                        assets.spark_mesh.clone(),
                        assets.spark_gold_mat.clone(),
                        strike_origin,
                        5,
                        4.5,
                        false,
                    );
                }
                CommandEvent::HeroParried => {
                    sfx.play(&mut commands, &sfx.parry_ring, 0.65);
                    campaign.banner_text = campaign
                        .lang
                        .t("ИДЕАЛЬНОЕ ПАРИРОВАНИЕ!", "PERFECT PARRY!")
                        .to_string();
                    campaign.banner_timer = 1.0;
                    spawn_sparks_vfx(
                        &mut commands,
                        assets.spark_mesh.clone(),
                        assets.spark_gold_mat.clone(),
                        strike_origin,
                        10,
                        6.8,
                        false,
                    );
                }
                CommandEvent::ShardPulseCast => {
                    sfx.play(&mut commands, &sfx.shard_pulse, 0.68);
                    campaign.banner_text = campaign
                        .lang
                        .t("ИМПУЛЬС ОСКОЛКА БУРИ!", "STORM SHARD PULSE!")
                        .to_string();
                    campaign.banner_timer = 1.0;
                    spawn_sparks_vfx(
                        &mut commands,
                        assets.spark_mesh.clone(),
                        assets.spark_cyan_mat.clone(),
                        Vec3::new(hero_pos[0], 1.1, hero_pos[1]),
                        12,
                        8.0,
                        false,
                    );
                }
                CommandEvent::WarCryCast => {
                    sfx.play(&mut commands, &sfx.war_cry, 0.68);
                    spawn_sparks_vfx(
                        &mut commands,
                        assets.spark_mesh.clone(),
                        assets.spark_gold_mat.clone(),
                        Vec3::new(hero_pos[0], 1.5, hero_pos[1]),
                        10,
                        6.0,
                        false,
                    );
                }
                CommandEvent::StormDashCast => {
                    sfx.play(&mut commands, &sfx.storm_dash, 0.62);
                    spawn_slash_vfx(
                        &mut commands,
                        assets.slash_storm_mesh.clone(),
                        assets.normal_mat.clone(),
                        Vec3::new(hero_pos[0], 1.15, hero_pos[1]),
                        hero_yaw,
                        1.85,
                        false,
                    );
                    spawn_sparks_vfx(
                        &mut commands,
                        assets.spark_mesh.clone(),
                        assets.spark_cyan_mat.clone(),
                        strike_origin,
                        8,
                        7.2,
                        false,
                    );
                }
                CommandEvent::HeroDodged => {
                    sfx.play(&mut commands, &sfx.dodge_whoosh, 0.55);
                }
                CommandEvent::Victory => {
                    sfx.play(&mut commands, &sfx.victory_fanfare, 0.72);
                    campaign.banner_text = campaign
                        .lang
                        .t(
                            "ПОБЕДА! Нажмите [Enter], чтобы вернуться на карту и забрать добычу",
                            "VICTORY! Press [Enter] to Return to Global Map",
                        )
                        .to_string();
                    campaign.banner_timer = 99.0;
                }
                CommandEvent::Defeat => {
                    campaign.banner_text = campaign
                        .lang
                        .t(
                            "ПОРАЖЕНИЕ! Нажмите [Enter], чтобы вернуться на карту",
                            "DEFEAT! Press [Enter] to Return to Global Map",
                        )
                        .to_string();
                    campaign.banner_timer = 99.0;
                }
                _ => {}
            }
        }
    }
}

fn sync_battle_hero(
    time: Res<Time>,
    campaign: Res<CampaignState>,
    assets: Res<CampaignAssets>,
    mut hero_root: Query<&mut Transform, With<HeroRoot>>,
    mut hero_body: Query<&mut MeshMaterial3d<StandardMaterial>, With<HeroBodyVisual>>,
    mut left_leg_q: Query<
        &mut Transform,
        (
            With<HeroLeftLeg>,
            Without<HeroRoot>,
            Without<HeroRightLeg>,
            Without<HeroSwordPivot>,
            Without<HeroShieldPivot>,
            Without<PulseRingVisual>,
        ),
    >,
    mut right_leg_q: Query<
        &mut Transform,
        (
            With<HeroRightLeg>,
            Without<HeroRoot>,
            Without<HeroLeftLeg>,
            Without<HeroSwordPivot>,
            Without<HeroShieldPivot>,
            Without<PulseRingVisual>,
        ),
    >,
    mut sword_q: Query<
        &mut Transform,
        (
            With<HeroSwordPivot>,
            Without<HeroRoot>,
            Without<HeroShieldPivot>,
            Without<HeroLeftLeg>,
            Without<HeroRightLeg>,
        ),
    >,
    mut shield_q: Query<
        &mut Transform,
        (
            With<HeroShieldPivot>,
            Without<HeroRoot>,
            Without<HeroSwordPivot>,
            Without<HeroLeftLeg>,
            Without<HeroRightLeg>,
        ),
    >,
    mut pulse_q: Query<
        (&mut Transform, &mut Visibility),
        (
            With<PulseRingVisual>,
            Without<HeroRoot>,
            Without<HeroSwordPivot>,
            Without<HeroShieldPivot>,
            Without<HeroLeftLeg>,
            Without<HeroRightLeg>,
        ),
    >,
) {
    let Some(battle) = campaign.battle.as_ref() else {
        return;
    };
    let h = &battle.hero;
    let t = time.elapsed_secs();
    let speed = h.vel[0].hypot(h.vel[1]);

    // Articulated alternating leg stride!
    let leg_angle = if h.action != ActionKind::Dead && speed > 0.35 {
        (t * 11.5).sin() * 0.68
    } else {
        0.0
    };
    for mut tf in &mut left_leg_q {
        tf.rotation = Quat::from_rotation_x(leg_angle);
    }
    for mut tf in &mut right_leg_q {
        tf.rotation = Quat::from_rotation_x(-leg_angle);
    }

    for mut tf in &mut hero_root {
        let (bob_y, stride_roll, charge_lean) = if h.action == ActionKind::Dead {
            (0.25, 0.0, 0.0)
        } else if speed > 0.35 {
            let phase = t * 11.5;
            (phase.sin().abs() * 0.13, phase.sin() * 0.08, 0.07)
        } else {
            ((t * 2.6).sin() * 0.025, 0.0, 0.0)
        };
        tf.translation = Vec3::new(h.pos[0], bob_y, h.pos[1]);
        let base_rot = Quat::from_rotation_y(h.yaw);
        let extra_rot = match h.action {
            ActionKind::Dead => Quat::from_rotation_x(-1.45),
            ActionKind::Dodge => Quat::from_rotation_x(0.45),
            ActionKind::AbilityCast => Quat::from_rotation_y(h.action_progress() * 1.5),
            _ => Quat::from_euler(EulerRot::YXZ, 0.0, charge_lean, stride_roll),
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
    time: Res<Time>,
    campaign: Res<CampaignState>,
    assets: Res<CampaignAssets>,
    mut units_q: Query<(&UnitVisual, &mut Transform, &mut MeshMaterial3d<StandardMaterial>)>,
    mut banners_q: Query<(&HoldBannerVisual, &mut Transform, &mut Visibility), Without<UnitVisual>>,
) {
    let Some(battle) = campaign.battle.as_ref() else {
        return;
    };
    let t = time.elapsed_secs();

    for (uv, mut tf, mut mat) in &mut units_q {
        if let Some(u) = battle.units.get(uv.index) {
            let sq = &battle.squads[u.squad_id];
            let speed = u.vel[0].hypot(u.vel[1]);
            let phase_offset = uv.index as f32 * 0.93;
            let (bob_y, sway_z, lean_x) = if !u.alive {
                (0.22, 0.0, 0.0)
            } else if u.is_colossus_boss {
                let ph = t * 5.2 + phase_offset;
                if speed > 0.2 {
                    (ph.sin().abs() * 0.24, ph.sin() * 0.06, 0.06)
                } else {
                    ((t * 2.0).sin() * 0.05, 0.0, 0.0)
                }
            } else if speed > 0.25 {
                let ph = t * 10.5 + phase_offset;
                (ph.sin().abs() * 0.13, ph.sin() * 0.09, 0.08)
            } else {
                ((t * 2.4 + phase_offset).sin() * 0.02, 0.0, 0.0)
            };

            let wall_y = if u.on_siege_wall && u.alive { 4.45 } else { 0.0 };
            tf.translation = Vec3::new(u.pos[0], bob_y + wall_y, u.pos[1]);
            let base = Quat::from_rotation_y(u.yaw);
            let extra = if !u.alive {
                Quat::from_rotation_x(-1.48)
            } else if u.attack_anim_timer > 0.0 {
                let swing = (u.attack_anim_timer / 0.28).clamp(0.0, 1.0);
                Quat::from_euler(EulerRot::YXZ, 0.38 * swing, 0.30 * swing, sway_z)
            } else {
                Quat::from_euler(EulerRot::YXZ, 0.0, lean_x, sway_z)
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

fn sync_battle_projectiles(
    mut commands: Commands,
    campaign: Res<CampaignState>,
    assets: Res<CampaignAssets>,
    existing: Query<Entity, With<ProjectileVisual>>,
) {
    for e in &existing {
        commands.entity(e).despawn();
    }
    let Some(battle) = campaign.battle.as_ref() else {
        return;
    };
    for p in &battle.projectiles {
        let mesh = match p.kind {
            ProjectileKind::Lightning => assets.lightning_orb_mesh.clone(),
            ProjectileKind::Arrow | ProjectileKind::Bolt => assets.arrow_mesh.clone(),
        };
        let yaw = p.vel[0].atan2(p.vel[1]);
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(assets.normal_mat.clone()),
            Transform::from_xyz(p.pos[0], 1.15, p.pos[1]).with_rotation(Quat::from_rotation_y(yaw)),
            ProjectileVisual,
            BattleSceneEntity,
        ));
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
    mut hero_q: Query<
        &mut Text,
        (
            With<BattleHudHero>,
            Without<BattleHudSquads>,
            Without<BattleBannerText>,
            Without<BattleLegendText>,
        ),
    >,
    mut squads_q: Query<
        &mut Text,
        (
            With<BattleHudSquads>,
            Without<BattleHudHero>,
            Without<BattleBannerText>,
            Without<BattleLegendText>,
        ),
    >,
    mut banner_q: Query<
        &mut Text,
        (
            With<BattleBannerText>,
            Without<BattleHudHero>,
            Without<BattleHudSquads>,
            Without<BattleLegendText>,
        ),
    >,
    mut legend_q: Query<
        &mut Text,
        (
            With<BattleLegendText>,
            Without<BattleHudHero>,
            Without<BattleHudSquads>,
            Without<BattleBannerText>,
        ),
    >,
    mut hp_q: Query<&mut Node, (With<HpBarFill>, Without<StaminaBarFill>, Without<EnergyBarFill>)>,
    mut stam_q: Query<&mut Node, (With<StaminaBarFill>, Without<HpBarFill>, Without<EnergyBarFill>)>,
    mut ener_q: Query<&mut Node, (With<EnergyBarFill>, Without<HpBarFill>, Without<StaminaBarFill>)>,
) {
    let Some(battle) = campaign.battle.as_ref() else {
        return;
    };
    let lang = campaign.lang;
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);

    let h = &battle.hero;
    let cd_q = if h.ability_cooldown <= 0.01 {
        lang.t("ГОТОВО", "READY").to_string()
    } else {
        format!("{:.1}s", h.ability_cooldown)
    };
    let cd_e = if battle.war_cry_cooldown <= 0.01 {
        lang.t("ГОТОВО", "READY").to_string()
    } else {
        format!("{:.1}s", battle.war_cry_cooldown)
    };
    let cd_c = if battle.storm_dash_cooldown <= 0.01 {
        lang.t("ГОТОВО", "READY").to_string()
    } else {
        format!("{:.1}s", battle.storm_dash_cooldown)
    };

    let boss_line = if let Some(boss) = battle.units.iter().find(|u| u.is_colossus_boss) {
        format!(
            "\n{}: {:.0}/{:.0} HP",
            lang.t("КАМЕННЫЙ ИСПОЛИН (БОСС)", "STONE COLOSSUS (BOSS)"),
            boss.hp,
            boss.max_hp
        )
    } else {
        String::new()
    };

    let hero_text = format!(
        "{} (FPS: {:.0})\n\
         HP: {:.0}/{:.0} | {}: {:.0} | {}: {:.0}\n\
         [Q] {}: {} | [E] {}: {} | [C] {}: {}{}",
        lang.t("ТАКТИЧЕСКИЙ БОЙ", "TACTICAL BATTLE"),
        fps,
        h.hp,
        h.max_hp,
        lang.t("Вын", "Stam"),
        h.stamina,
        lang.t("Энерг", "Energy"),
        h.energy,
        lang.t("Импульс", "Pulse"),
        cd_q,
        lang.t("Клич", "WarCry"),
        cd_e,
        lang.t("Рывок", "Dash"),
        cd_c,
        boss_line,
    );
    for mut t in &mut hero_q {
        t.0 = hero_text.clone();
    }

    let sq0 = &battle.squads[0];
    let sq1 = &battle.squads[1];
    let sq2 = &battle.squads[2];
    let squads_text = format!(
        "[1] {}: {} | {} | {} | {:.0}%\n\
         [2] {}: {} | {} | {} | {:.0}%\n\
         [3] {}: {} | {} | {} | {:.0}%\n\
         [4] {} | {}: {} | [Backspace] {}",
        lang.t("Пехота", "Infantry"),
        battle.alive_in_squad(0),
        sq0.order.as_str(),
        sq0.formation.as_str(),
        sq0.morale,
        lang.t("Конница/Копья", "Cav/Spears"),
        battle.alive_in_squad(1),
        sq1.order.as_str(),
        sq1.formation.as_str(),
        sq1.morale,
        lang.t("Стрелки/Маги", "Ranged/Mages"),
        battle.alive_in_squad(2),
        sq2.order.as_str(),
        sq2.formation.as_str(),
        sq2.morale,
        lang.t("Все отряды", "All Squads"),
        lang.t("Врагов", "Enemies"),
        battle.alive_on_side(UnitSide::Enemy),
        lang.t("Отступить", "Retreat"),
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

    let leg = lang.t(
        "БОЙ: WASD | ЛКМ/J Меч | ПКМ/K Щит | Space Уклонение | [Q] Импульс [E] Клич [C] Рывок | [1/2/3/4] Отряды | [F1-F6] Приказы/Строй\nВОЗВРАТ: [Enter] после победы (откроется окно добычи!), [Backspace] Отступить",
        "BATTLE: WASD | LMB/J Sword | RMB/K Shield | Space Dodge | [Q] Pulse [E] WarCry [C] Dash | [1/2/3/4] Squads | [F1-F6] Orders/Formations\nRETURN: [Enter] after victory (opens Loot Screen!), [Backspace] Retreat",
    );
    for mut t in &mut legend_q {
        t.0 = leg.to_string();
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

fn spawn_slash_vfx(
    commands: &mut Commands,
    mesh: Handle<Mesh>,
    mat: Handle<StandardMaterial>,
    pos: Vec3,
    yaw: f32,
    scale: f32,
    is_dungeon: bool,
) {
    let mut e = commands.spawn((
        Mesh3d(mesh),
        MeshMaterial3d(mat),
        Transform::from_translation(pos)
            .with_rotation(Quat::from_rotation_y(yaw - 0.55))
            .with_scale(Vec3::splat(scale)),
        SlashVfx {
            lifetime: 0.18,
            max_life: 0.18,
            spin_speed: 6.5,
            base_scale: scale,
        },
    ));
    if is_dungeon {
        e.insert(DungeonSceneEntity);
    } else {
        e.insert(BattleSceneEntity);
    }
}

fn spawn_sparks_vfx(
    commands: &mut Commands,
    mesh: Handle<Mesh>,
    mat: Handle<StandardMaterial>,
    origin: Vec3,
    count: usize,
    speed: f32,
    is_dungeon: bool,
) {
    for i in 0..count {
        let ang = (i as f32 / count as f32) * std::f32::consts::TAU + (i as f32 * 0.37);
        let up = 2.2 + ((i * 3) % 4) as f32 * 0.9;
        let vel = Vec3::new(ang.cos() * speed, up, ang.sin() * speed);
        let mut e = commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(origin),
            SparkVfx {
                vel,
                lifetime: 0.32,
                max_life: 0.32,
            },
        ));
        if is_dungeon {
            e.insert(DungeonSceneEntity);
        } else {
            e.insert(BattleSceneEntity);
        }
    }
}

fn spawn_floating_hp_bar(
    commands: &mut Commands,
    target: HpBarTarget,
    width: f32,
    height: f32,
    fill_color: Color,
    is_dungeon: bool,
) {
    let mut e = commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(-200.0),
            top: Val::Px(-200.0),
            width: Val::Px(width),
            height: Val::Px(height),
            padding: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.04, 0.05, 0.08, 0.82)),
        Visibility::Hidden,
        FloatingHpBar {
            target,
            bar_width: width,
        },
    ));
    if is_dungeon {
        e.insert(DungeonSceneEntity);
    } else {
        e.insert(BattleSceneEntity);
    }
    e.with_children(|p| {
        p.spawn((
            Node {
                width: Val::Px(width - 2.0),
                height: Val::Percent(100.0),
                ..default()
            },
            BackgroundColor(fill_color),
            FloatingHpBarFill,
        ));
    });
}

fn update_combat_vfx(
    time: Res<Time>,
    mut commands: Commands,
    mut slashes: Query<(Entity, &mut SlashVfx, &mut Transform), Without<SparkVfx>>,
    mut sparks: Query<(Entity, &mut SparkVfx, &mut Transform), Without<SlashVfx>>,
) {
    let dt = time.delta_secs().min(0.05);
    for (entity, mut slash, mut tf) in &mut slashes {
        slash.lifetime -= dt;
        if slash.lifetime <= 0.0 {
            commands.entity(entity).despawn_recursive();
            continue;
        }
        let ratio = (slash.lifetime / slash.max_life).clamp(0.0, 1.0);
        tf.rotate_y(slash.spin_speed * dt);
        let s = slash.base_scale * (1.0 + (1.0 - ratio) * 0.25);
        tf.scale = Vec3::new(s, (ratio * 1.4).min(1.0), s);
    }

    for (entity, mut spark, mut tf) in &mut sparks {
        spark.lifetime -= dt;
        if spark.lifetime <= 0.0 {
            commands.entity(entity).despawn_recursive();
            continue;
        }
        spark.vel.y -= 14.0 * dt;
        tf.translation += spark.vel * dt;
        if tf.translation.y < 0.05 {
            tf.translation.y = 0.05;
            spark.vel.y = -spark.vel.y * 0.35;
        }
        let ratio = (spark.lifetime / spark.max_life).clamp(0.0, 1.0);
        tf.scale = Vec3::splat(ratio.max(0.1));
    }
}

fn update_battle_hp_bars(
    campaign: Res<CampaignState>,
    cam_q: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut bar_q: Query<(&FloatingHpBar, &mut Node, &mut Visibility, &Children), Without<FloatingHpBarFill>>,
    mut fill_q: Query<&mut Node, With<FloatingHpBarFill>>,
) {
    let Some(battle) = campaign.battle.as_ref() else {
        return;
    };
    let Ok((camera, cam_tf)) = cam_q.get_single() else {
        return;
    };

    for (bar, mut node, mut vis, children) in &mut bar_q {
        let HpBarTarget::BattleUnit(idx) = bar.target else {
            continue;
        };
        let Some(u) = battle.units.get(idx) else {
            *vis = Visibility::Hidden;
            continue;
        };
        if !u.alive {
            *vis = Visibility::Hidden;
            continue;
        }
        // Always show boss bar; for normal soldiers show once damaged to keep battlefield crisp
        let ratio = (u.hp / u.max_hp).clamp(0.0, 1.0);
        if !u.is_colossus_boss && ratio >= 0.995 {
            *vis = Visibility::Hidden;
            continue;
        }
        let wall_y = if u.on_siege_wall { 4.45 } else { 0.0 };
        let y_offset = if u.is_colossus_boss { 4.8 } else { 2.25 + wall_y };
        let world_pos = Vec3::new(u.pos[0], y_offset, u.pos[1]);
        if let Ok(screen_pos) = camera.world_to_viewport(cam_tf, world_pos) {
            node.left = Val::Px(screen_pos.x - bar.bar_width * 0.5);
            node.top = Val::Px(screen_pos.y - 8.0);
            *vis = Visibility::Inherited;
            if let Some(&child) = children.first() {
                if let Ok(mut fill_node) = fill_q.get_mut(child) {
                    fill_node.width = Val::Px((bar.bar_width - 2.0) * ratio);
                }
            }
        } else {
            *vis = Visibility::Hidden;
        }
    }
}

fn update_floating_crit_texts(
    time: Res<Time>,
    mut commands: Commands,
    cam_q: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut crit_q: Query<(Entity, &mut FloatingCritText, &mut Node, &mut Visibility)>,
) {
    let dt = time.delta_secs().min(0.05);
    let Ok((camera, cam_tf)) = cam_q.get_single() else {
        return;
    };
    for (entity, mut crit, mut node, mut vis) in &mut crit_q {
        crit.lifetime -= dt;
        if crit.lifetime <= 0.0 {
            commands.entity(entity).despawn_recursive();
            continue;
        }
        crit.world_pos.y += 1.9 * dt;
        if let Ok(screen_pos) = camera.world_to_viewport(cam_tf, crit.world_pos) {
            node.left = Val::Px(screen_pos.x - 42.0);
            node.top = Val::Px(screen_pos.y - 12.0);
            *vis = Visibility::Inherited;
        } else {
            *vis = Visibility::Hidden;
        }
    }
}

fn update_dungeon_hp_bars(
    campaign: Res<CampaignState>,
    cam_q: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut bar_q: Query<(&FloatingHpBar, &mut Node, &mut Visibility, &Children), Without<FloatingHpBarFill>>,
    mut fill_q: Query<&mut Node, With<FloatingHpBarFill>>,
) {
    let Some(d) = campaign.dungeon.as_ref() else {
        return;
    };
    let Ok((camera, cam_tf)) = cam_q.get_single() else {
        return;
    };

    for (bar, mut node, mut vis, children) in &mut bar_q {
        let HpBarTarget::DungeonEnemy(id) = bar.target else {
            continue;
        };
        let Some(e) = find_dungeon_enemy(d, id) else {
            *vis = Visibility::Hidden;
            continue;
        };
        if !e.is_alive() {
            *vis = Visibility::Hidden;
            continue;
        }
        let is_boss = d.enemies.first().map_or(false, |b| b.id == e.id);
        let ratio = (e.hp / e.max_hp).clamp(0.0, 1.0);
        let y_offset = if is_boss { 3.1 } else { 2.3 };
        let world_pos = Vec3::new(e.pos[0], y_offset, e.pos[1]);
        if let Ok(screen_pos) = camera.world_to_viewport(cam_tf, world_pos) {
            node.left = Val::Px(screen_pos.x - bar.bar_width * 0.5);
            node.top = Val::Px(screen_pos.y - 8.0);
            *vis = Visibility::Inherited;
            if let Some(&child) = children.first() {
                if let Ok(mut fill_node) = fill_q.get_mut(child) {
                    fill_node.width = Val::Px((bar.bar_width - 2.0) * ratio);
                }
            }
        } else {
            *vis = Visibility::Hidden;
        }
    }
}
