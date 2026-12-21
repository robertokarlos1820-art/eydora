//! Bevy 0.15.3 presentation layer for EYDORA Prototype C (Squad Command + Personal Combat).
//! Low-End First rendering: Msaa::Off, Tonemapping::None, DebandDither::Disabled, unlit vertex colors.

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
};

use crate::build_merged_box_mesh;

const FIXED_DT: f32 = 1.0 / 60.0;

#[derive(Resource)]
struct CommandWorldState {
    sim: CommandBattleSim,
    accumulator: f32,
    selection: SquadSelection,
    camera_yaw: f32,
    banner_text: String,
    banner_timer: f32,
    needs_respawn: bool,
}

#[derive(Resource)]
struct CommandAssets {
    hero_body_mesh: Handle<Mesh>,
    hero_sword_mesh: Handle<Mesh>,
    hero_shield_mesh: Handle<Mesh>,
    ally_vanguard_mesh: Handle<Mesh>,
    ally_skirmisher_mesh: Handle<Mesh>,
    enemy_vanguard_mesh: Handle<Mesh>,
    enemy_skirmisher_mesh: Handle<Mesh>,
    normal_mat: Handle<StandardMaterial>,
    hit_flash_mat: Handle<StandardMaterial>,
    routing_mat: Handle<StandardMaterial>,
}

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
struct HudHeroText;

#[derive(Component)]
struct HudSquadsText;

#[derive(Component)]
struct HudBannerText;

#[derive(Component)]
struct HpBarFill;

#[derive(Component)]
struct StaminaBarFill;

#[derive(Component)]
struct EnergyBarFill;

pub fn run_prototype_c() {
    let config = GraphicsProfileConfig::survival_default();

    App::new()
        .insert_resource(ClearColor(Color::srgb(0.48, 0.58, 0.70)))
        .insert_resource(CommandWorldState {
            sim: CommandBattleSim::new(),
            accumulator: 0.0,
            selection: SquadSelection::All,
            camera_yaw: 0.0,
            banner_text: "PROTOTYPE C — COMMAND & COMBAT".to_string(),
            banner_timer: 2.2,
            needs_respawn: true,
        })
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "EYDORA — Prototype C (Squad Command + Personal Combat)".into(),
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
        .add_systems(Startup, setup_battlefield)
        .add_systems(
            Update,
            (
                handle_command_and_restart,
                respawn_battle_if_needed,
                step_command_sim,
                sync_hero_visuals,
                sync_units_and_banners,
                update_battle_camera,
                update_command_hud,
            )
                .chain(),
        )
        .run();
}

fn setup_battlefield(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Low-End First camera (Msaa::Off, Tonemapping::None, DebandDither::Disabled)
    commands.spawn((
        Camera3d::default(),
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
        Transform::from_xyz(0.0, 9.0, -20.0).looking_at(Vec3::ZERO, Vec3::Y),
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

    // Battlefield terrain (grass + central dirt road)
    let ground_mesh = meshes.add(build_merged_box_mesh(&[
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
    commands.spawn((
        Mesh3d(ground_mesh),
        MeshMaterial3d(normal_mat.clone()),
        Transform::default(),
    ));

    // Perimeter stone markers for orientation
    let marker_mesh = meshes.add(build_merged_box_mesh(&[(
        Vec3::new(0.0, 1.4, 0.0),
        Vec3::new(1.2, 2.8, 1.2),
        [0.45, 0.44, 0.42, 1.0],
    )]));
    for x in [-FIELD_HALF_SIZE, 0.0, FIELD_HALF_SIZE] {
        for z in [-FIELD_HALF_SIZE, 0.0, FIELD_HALF_SIZE] {
            if x == 0.0 && z == 0.0 {
                continue;
            }
            commands.spawn((
                Mesh3d(marker_mesh.clone()),
                MeshMaterial3d(normal_mat.clone()),
                Transform::from_xyz(x, 0.0, z),
            ));
        }
    }

    // Hold-position banners for Allied Squad 0 (Blue) and Squad 1 (Teal)
    let banner0_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 1.4, 0.0), Vec3::new(0.10, 2.8, 0.10), [0.40, 0.28, 0.16, 1.0]),
        (Vec3::new(0.45, 2.35, 0.0), Vec3::new(0.85, 0.55, 0.08), [0.22, 0.48, 0.90, 1.0]),
    ]));
    let banner1_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 1.4, 0.0), Vec3::new(0.10, 2.8, 0.10), [0.40, 0.28, 0.16, 1.0]),
        (Vec3::new(0.45, 2.35, 0.0), Vec3::new(0.85, 0.55, 0.08), [0.18, 0.78, 0.72, 1.0]),
    ]));

    commands.spawn((
        Mesh3d(banner0_mesh),
        MeshMaterial3d(normal_mat.clone()),
        Transform::default(),
        Visibility::Inherited,
        HoldBannerVisual { squad_id: 0 },
    ));
    commands.spawn((
        Mesh3d(banner1_mesh),
        MeshMaterial3d(normal_mat.clone()),
        Transform::default(),
        Visibility::Inherited,
        HoldBannerVisual { squad_id: 1 },
    ));

    // Shard Pulse ring
    let pulse_ring_mesh = meshes.add(Torus::new(0.88, 1.0));
    let pulse_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.30, 0.85, 1.0, 0.85),
        unlit: true,
        ..default()
    });
    commands.spawn((
        Mesh3d(pulse_ring_mesh),
        MeshMaterial3d(pulse_mat),
        Transform::from_xyz(0.0, 0.18, 0.0),
        Visibility::Hidden,
        PulseRingVisual,
    ));

    // Hero meshes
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

    // Single-mesh merged squad soldier visuals (1 draw call per soldier!)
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

    commands.insert_resource(CommandAssets {
        hero_body_mesh,
        hero_sword_mesh,
        hero_shield_mesh,
        ally_vanguard_mesh,
        ally_skirmisher_mesh,
        enemy_vanguard_mesh,
        enemy_skirmisher_mesh,
        normal_mat,
        hit_flash_mat,
        routing_mat,
    });

    // --- HUD ---
    // Top-left: Hero stats & bars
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
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("EYDORA — Prototype C"),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgb(0.94, 0.96, 0.99)),
                HudHeroText,
            ));
            spawn_bar(parent, Color::srgb(0.82, 0.18, 0.18), HpBarFill);
            spawn_bar(parent, Color::srgb(0.24, 0.74, 0.34), StaminaBarFill);
            spawn_bar(parent, Color::srgb(0.22, 0.68, 0.94), EnergyBarFill);
        });

    // Top-right: Tactical Squads & Morale panel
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
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("SQUADS LOADING..."),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgb(0.92, 0.95, 0.99)),
                HudSquadsText,
            ));
        });

    // Center-top callout banner
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(12.0),
                left: Val::Percent(31.0),
                width: Val::Percent(38.0),
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.72)),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("PROTOTYPE C — COMMAND & COMBAT"),
                TextFont {
                    font_size: 18.0,
                    ..default()
                },
                TextColor(Color::srgb(1.0, 0.88, 0.35)),
                HudBannerText,
            ));
        });

    // Bottom-left compact controls legend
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
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new(
                    "COMBAT: WASD Move | LMB/J Sword | RMB/K Shield/Parry | Space Dodge | Q/E Shard Pulse | Arrows Cam\n\
                     COMMAND: [1] Vanguard [2] Skirmishers [3] All | [F1] Hold [F2] Follow [F3] Charge | [F4] Line [F5] ShieldWall [F6] Wedge | [R] Restart",
                ),
                TextFont {
                    font_size: 12.5,
                    ..default()
                },
                TextColor(Color::srgb(0.84, 0.89, 0.94)),
            ));
        });
}

fn build_soldier_mesh(armor_color: [f32; 4], shield_color: [f32; 4], has_shield: bool) -> Mesh {
    let mut parts = vec![
        (Vec3::new(0.0, 0.36, 0.0), Vec3::new(0.40, 0.72, 0.28), [0.15, 0.14, 0.14, 1.0]),
        (Vec3::new(0.0, 1.02, 0.0), Vec3::new(0.50, 0.62, 0.32), armor_color),
        (Vec3::new(0.0, 1.50, 0.0), Vec3::new(0.30, 0.32, 0.30), [0.78, 0.64, 0.50, 1.0]),
        // Weapon (right side)
        (Vec3::new(0.34, 1.06, 0.24), Vec3::new(0.07, 0.07, 1.35), [0.76, 0.78, 0.82, 1.0]),
    ];
    if has_shield {
        parts.push((
            Vec3::new(-0.34, 0.96, 0.22),
            Vec3::new(0.46, 0.74, 0.10),
            shield_color,
        ));
    } else {
        // Longer spear silhouette for skirmishers
        parts.push((
            Vec3::new(0.34, 1.12, 0.45),
            Vec3::new(0.06, 0.06, 1.95),
            [0.48, 0.36, 0.22, 1.0],
        ));
    }
    build_merged_box_mesh(&parts)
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

fn selection_label(sel: SquadSelection) -> &'static str {
    match sel {
        SquadSelection::Squad1 => "SQUAD 1 (VANGUARD)",
        SquadSelection::Squad2 => "SQUAD 2 (SKIRMISHERS)",
        SquadSelection::Squad3 => "SQUAD 3 (RANGED)",
        SquadSelection::All => "ALL SQUADS",
    }
}

fn handle_command_and_restart(
    keys: Res<ButtonInput<KeyCode>>,
    mut world: ResMut<CommandWorldState>,
) {
    if keys.just_pressed(KeyCode::KeyR) {
        world.sim = CommandBattleSim::new();
        world.accumulator = 0.0;
        world.needs_respawn = true;
        world.banner_text = "BATTLE RESTARTED".to_string();
        world.banner_timer = 1.6;
        return;
    }

    if keys.just_pressed(KeyCode::Digit1) {
        world.selection = SquadSelection::Squad1;
        world.banner_text = "SELECTED: SQUAD 1 (VANGUARD)".to_string();
        world.banner_timer = 1.2;
    } else if keys.just_pressed(KeyCode::Digit2) {
        world.selection = SquadSelection::Squad2;
        world.banner_text = "SELECTED: SQUAD 2 (SKIRMISHERS)".to_string();
        world.banner_timer = 1.2;
    } else if keys.just_pressed(KeyCode::Digit3) {
        world.selection = SquadSelection::All;
        world.banner_text = "SELECTED: ALL SQUADS".to_string();
        world.banner_timer = 1.2;
    }

    let sel = world.selection;
    if keys.just_pressed(KeyCode::F1) {
        world.sim.issue_order(sel, SquadOrder::HoldPosition);
        world.banner_text = format!("{}: HOLD POSITION!", selection_label(sel));
        world.banner_timer = 1.6;
    } else if keys.just_pressed(KeyCode::F2) {
        world.sim.issue_order(sel, SquadOrder::FollowHero);
        world.banner_text = format!("{}: FOLLOW ME!", selection_label(sel));
        world.banner_timer = 1.6;
    } else if keys.just_pressed(KeyCode::F3) {
        world.sim.issue_order(sel, SquadOrder::Charge);
        world.banner_text = format!("{}: CHARGE!", selection_label(sel));
        world.banner_timer = 1.6;
    } else if keys.just_pressed(KeyCode::F4) {
        world.sim.issue_formation(sel, Formation::Line);
        world.banner_text = format!("{}: LINE FORMATION", selection_label(sel));
        world.banner_timer = 1.4;
    } else if keys.just_pressed(KeyCode::F5) {
        world.sim.issue_formation(sel, Formation::ShieldWall);
        world.banner_text = format!("{}: SHIELD WALL (-35% DMG)", selection_label(sel));
        world.banner_timer = 1.4;
    } else if keys.just_pressed(KeyCode::F6) {
        world.sim.issue_formation(sel, Formation::Wedge);
        world.banner_text = format!("{}: WEDGE (+25% ATK)", selection_label(sel));
        world.banner_timer = 1.4;
    }
}

fn respawn_battle_if_needed(
    mut commands: Commands,
    mut world: ResMut<CommandWorldState>,
    assets: Res<CommandAssets>,
    existing_hero: Query<Entity, With<HeroRoot>>,
    existing_units: Query<Entity, With<UnitVisual>>,
) {
    if !world.needs_respawn {
        return;
    }
    world.needs_respawn = false;

    for e in &existing_hero {
        commands.entity(e).despawn_recursive();
    }
    for e in &existing_units {
        commands.entity(e).despawn_recursive();
    }

    // Spawn Hero
    let h = &world.sim.hero;
    commands
        .spawn((
            Transform::from_xyz(h.pos[0], 0.0, h.pos[1]),
            Visibility::default(),
            HeroRoot,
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

    // Spawn Squad Units (1 entity = 1 draw call per soldier)
    for (idx, u) in world.sim.units.iter().enumerate() {
        let mesh = match (u.side, u.role) {
            (UnitSide::Ally, SquadRole::Vanguard) => assets.ally_vanguard_mesh.clone(),
            (UnitSide::Ally, SquadRole::Skirmisher | SquadRole::Ranged) => {
                assets.ally_skirmisher_mesh.clone()
            }
            (UnitSide::Enemy, SquadRole::Vanguard) => assets.enemy_vanguard_mesh.clone(),
            (UnitSide::Enemy, SquadRole::Skirmisher | SquadRole::Ranged) => {
                assets.enemy_skirmisher_mesh.clone()
            }
        };
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(assets.normal_mat.clone()),
            Transform::from_xyz(u.pos[0], 0.0, u.pos[1]),
            UnitVisual { index: idx },
        ));
    }
}

fn step_command_sim(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut world: ResMut<CommandWorldState>,
) {
    let dt = time.delta_secs().min(0.05);
    if world.banner_timer > 0.0 {
        world.banner_timer = (world.banner_timer - dt).max(0.0);
    }

    if keys.pressed(KeyCode::ArrowLeft) {
        world.camera_yaw += 2.0 * dt;
    }
    if keys.pressed(KeyCode::ArrowRight) {
        world.camera_yaw -= 2.0 * dt;
    }

    let cam_fwd_x = world.camera_yaw.sin();
    let cam_fwd_z = world.camera_yaw.cos();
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

    world.accumulator += dt;
    while world.accumulator >= FIXED_DT {
        world.accumulator -= FIXED_DT;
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

        world.sim.step(FIXED_DT, input);

        for ev in world.sim.events.clone() {
            match ev {
                CommandEvent::HeroParried => {
                    world.banner_text = "PERFECT PARRY!".to_string();
                    world.banner_timer = 1.0;
                }
                CommandEvent::HeroBlocked { chip } => {
                    world.banner_text = format!("BLOCKED (-{chip})");
                    world.banner_timer = 0.6;
                }
                CommandEvent::HeroDodged => {
                    world.banner_text = "DODGED!".to_string();
                    world.banner_timer = 0.6;
                }
                CommandEvent::ShardPulseCast => {
                    world.banner_text = "SHARD PULSE!".to_string();
                    world.banner_timer = 1.0;
                }
                CommandEvent::SquadRouting { squad_id, side } => {
                    let sq_name = world.sim.squads[squad_id].name;
                    let prefix = if side == UnitSide::Ally { "ALLY" } else { "ENEMY" };
                    world.banner_text = format!("{prefix} {sq_name} ROUTING!");
                    world.banner_timer = 2.0;
                }
                CommandEvent::SquadRallied { squad_id, .. } => {
                    let sq_name = world.sim.squads[squad_id].name;
                    world.banner_text = format!("{sq_name} RALLIED!");
                    world.banner_timer = 1.6;
                }
                CommandEvent::Victory => {
                    world.banner_text = "VICTORY! ENEMY ROUTED — Press [R]".to_string();
                    world.banner_timer = 99.0;
                }
                CommandEvent::Defeat => {
                    world.banner_text = "DEFEAT! Press [R] to Retry".to_string();
                    world.banner_timer = 99.0;
                }
                CommandEvent::HeroHitUnit { .. } => {}
            }
        }
    }
}

fn sync_hero_visuals(
    world: Res<CommandWorldState>,
    assets: Res<CommandAssets>,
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
    let h = &world.sim.hero;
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
        if world.sim.pulse_vfx_timer > 0.0 {
            let p = 1.0 - (world.sim.pulse_vfx_timer / 0.45).clamp(0.0, 1.0);
            let r = 0.8 + p * 4.5;
            tf.translation = Vec3::new(world.sim.pulse_origin[0], 0.20, world.sim.pulse_origin[1]);
            tf.scale = Vec3::new(r, 1.0, r);
            *vis = Visibility::Inherited;
        } else {
            *vis = Visibility::Hidden;
        }
    }
}

fn sync_units_and_banners(
    world: Res<CommandWorldState>,
    assets: Res<CommandAssets>,
    mut units_q: Query<(&UnitVisual, &mut Transform, &mut MeshMaterial3d<StandardMaterial>)>,
    mut banners_q: Query<(&HoldBannerVisual, &mut Transform, &mut Visibility), Without<UnitVisual>>,
) {
    for (uv, mut tf, mut mat) in &mut units_q {
        if let Some(u) = world.sim.units.get(uv.index) {
            let sq = &world.sim.squads[u.squad_id];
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
        if let Some(sq) = world.sim.squads.get(banner.squad_id) {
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
    world: Res<CommandWorldState>,
    mut cam_q: Query<&mut Transform, With<Camera3d>>,
) {
    let dt = time.delta_secs();
    let hero_pos = Vec3::new(world.sim.hero.pos[0], 1.4, world.sim.hero.pos[1]);
    let dist = 10.5;
    let height = 6.2;
    let desired_pos = Vec3::new(
        hero_pos.x - world.camera_yaw.sin() * dist,
        height,
        hero_pos.z - world.camera_yaw.cos() * dist,
    );
    let look_target = Vec3::new(
        hero_pos.x + world.camera_yaw.sin() * 3.0,
        1.0,
        hero_pos.z + world.camera_yaw.cos() * 3.0,
    );

    for mut tf in &mut cam_q {
        tf.translation = tf.translation.lerp(desired_pos, (7.0 * dt).min(1.0));
        tf.look_at(look_target, Vec3::Y);
    }
}

fn update_command_hud(
    diagnostics: Res<DiagnosticsStore>,
    world: Res<CommandWorldState>,
    mut hero_q: Query<&mut Text, (With<HudHeroText>, Without<HudSquadsText>, Without<HudBannerText>)>,
    mut squads_q: Query<&mut Text, (With<HudSquadsText>, Without<HudHeroText>, Without<HudBannerText>)>,
    mut banner_q: Query<&mut Text, (With<HudBannerText>, Without<HudHeroText>, Without<HudSquadsText>)>,
    mut hp_q: Query<&mut Node, (With<HpBarFill>, Without<StaminaBarFill>, Without<EnergyBarFill>)>,
    mut stam_q: Query<&mut Node, (With<StaminaBarFill>, Without<HpBarFill>, Without<EnergyBarFill>)>,
    mut ener_q: Query<&mut Node, (With<EnergyBarFill>, Without<HpBarFill>, Without<StaminaBarFill>)>,
) {
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);
    let frame_ms = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);

    let h = &world.sim.hero;
    let cd = if h.ability_cooldown <= 0.01 {
        "READY".to_string()
    } else {
        format!("{:.1}s", h.ability_cooldown)
    };

    let hero_text = format!(
        "EYDORA — Prototype C (Command)\n\
         FPS: {:.0} ({:.1} ms)\n\
         Hero HP: {:.0}/{:.0} | Stam: {:.0} | Energy: {:.0}\n\
         Shard Pulse [Q/E]: {}",
        fps, frame_ms, h.hp, h.max_hp, h.stamina, h.energy, cd
    );
    for mut t in &mut hero_q {
        t.0 = hero_text.clone();
    }

    let sq0 = &world.sim.squads[0];
    let sq1 = &world.sim.squads[1];
    let sq2 = &world.sim.squads[2];
    let sq3 = &world.sim.squads[3];

    let sel0 = if matches!(world.selection, SquadSelection::Squad1 | SquadSelection::All) {
        ">"
    } else {
        " "
    };
    let sel1 = if matches!(world.selection, SquadSelection::Squad2 | SquadSelection::All) {
        ">"
    } else {
        " "
    };

    let sq0_state = if sq0.routing { "ROUTING!" } else { sq0.order.as_str() };
    let sq1_state = if sq1.routing { "ROUTING!" } else { sq1.order.as_str() };
    let enemy_routing = [sq2.routing, sq3.routing].iter().filter(|&&r| r).count();

    let squads_text = format!(
        "ALLIED SQUADS (Selected: {})\n\
         {sel0}[1] Vanguard: {}/8 | {} | {} | Morale {:.0}%\n\
         {sel1}[2] Skirmish: {}/8 | {} | {} | Morale {:.0}%\n\
         ENEMY FORCES: {}/16 alive (Routing squads: {}/2)\n\
         Enemy Morale: Guard {:.0}% | Raiders {:.0}%",
        selection_label(world.selection),
        world.sim.alive_in_squad(0),
        sq0_state,
        sq0.formation.as_str(),
        sq0.morale,
        world.sim.alive_in_squad(1),
        sq1_state,
        sq1.formation.as_str(),
        sq1.morale,
        world.sim.alive_on_side(UnitSide::Enemy),
        enemy_routing,
        sq2.morale,
        sq3.morale,
    );
    for mut t in &mut squads_q {
        t.0 = squads_text.clone();
    }

    for mut t in &mut banner_q {
        t.0 = if world.banner_timer > 0.0 {
            world.banner_text.clone()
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
