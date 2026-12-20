//! Bevy 0.15.3 presentation layer for EYDORA Prototype B (Personal Combat).
//! Uses the Low-End First rendering profile verified in Prototype A:
//! Msaa::Off, Tonemapping::None, DebandDither::Disabled, unlit vertex-colored meshes.

use bevy::{
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    window::{PresentMode, WindowResolution},
};
use eydora_content::GraphicsProfileConfig;
use eydora_core::EntityId;
use eydora_simulation::combat::{
    ActionKind, CombatArenaSim, CombatEvent, Fighter, FighterInput, ARENA_RADIUS,
};

use crate::build_merged_box_mesh;

const FIXED_DT: f32 = 1.0 / 60.0;

#[derive(Resource)]
struct CombatWorldState {
    sim: CombatArenaSim,
    accumulator: f32,
    enemy_count: usize,
    lock_on: bool,
    camera_yaw: f32,
    banner_text: String,
    banner_timer: f32,
    needs_respawn: bool,
}

#[derive(Resource)]
struct CombatAssets {
    hero_body_mesh: Handle<Mesh>,
    enemy_body_mesh: Handle<Mesh>,
    sword_mesh: Handle<Mesh>,
    shield_mesh: Handle<Mesh>,
    normal_mat: Handle<StandardMaterial>,
    hit_flash_mat: Handle<StandardMaterial>,
    telegraph_mat: Handle<StandardMaterial>,
    stagger_mat: Handle<StandardMaterial>,
}

#[derive(Component)]
struct FighterRoot {
    id: EntityId,
    is_hero: bool,
}

#[derive(Component)]
struct FighterBodyVisual {
    id: EntityId,
}

#[derive(Component)]
struct SwordPivot {
    id: EntityId,
}

#[derive(Component)]
struct ShieldPivot {
    id: EntityId,
}

#[derive(Component)]
struct PulseRingVisual;

#[derive(Component)]
struct LockRingVisual;

#[derive(Component)]
struct HudStatsText;

#[derive(Component)]
struct HudBannerText;

#[derive(Component)]
struct HpBarFill;

#[derive(Component)]
struct StaminaBarFill;

#[derive(Component)]
struct EnergyBarFill;

pub fn run_prototype_b() {
    let config = GraphicsProfileConfig::survival_default();

    App::new()
        .insert_resource(ClearColor(Color::srgb(0.45, 0.54, 0.66)))
        .insert_resource(CombatWorldState {
            sim: CombatArenaSim::new(1),
            accumulator: 0.0,
            enemy_count: 1,
            lock_on: true,
            camera_yaw: 0.0,
            banner_text: "PROTOTYPE B — DUEL START".to_string(),
            banner_timer: 2.0,
            needs_respawn: true,
        })
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "EYDORA — Prototype B (Personal Combat)".into(),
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
        .add_systems(Startup, setup_arena)
        .add_systems(
            Update,
            (
                handle_arena_restart,
                respawn_fighters_if_needed,
                step_combat_simulation,
                sync_fighter_visuals,
                update_follow_camera,
                update_hud,
            )
                .chain(),
        )
        .run();
}

fn setup_arena(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Low-End First camera (verified 100 FPS on Intel UHD 610)
    commands.spawn((
        Camera3d::default(),
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
        Transform::from_xyz(0.0, 5.5, -12.0).looking_at(Vec3::new(0.0, 1.0, 0.0), Vec3::Y),
    ));

    // Arena floor (unlit vertex-colored stone/sand disc approximated by octagon/box + outer ground)
    let outer_ground = meshes.add(build_merged_box_mesh(&[(
        Vec3::new(0.0, -0.25, 0.0),
        Vec3::new(80.0, 0.4, 80.0),
        [0.22, 0.27, 0.19, 1.0],
    )]));
    let arena_floor = meshes.add(Cylinder::new(ARENA_RADIUS + 0.6, 0.16));
    let arena_ring = meshes.add(Torus::new(ARENA_RADIUS + 0.3, ARENA_RADIUS + 0.8));
    let pillar_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 1.8, 0.0), Vec3::new(1.1, 3.6, 1.1), [0.46, 0.45, 0.42, 1.0]),
        (Vec3::new(0.0, 3.75, 0.0), Vec3::new(1.4, 0.35, 1.4), [0.56, 0.54, 0.49, 1.0]),
    ]));

    let normal_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        ..default()
    });
    let floor_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.42, 0.39, 0.33),
        unlit: true,
        ..default()
    });
    let ring_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.55, 0.50, 0.40),
        unlit: true,
        ..default()
    });

    commands.spawn((
        Mesh3d(outer_ground),
        MeshMaterial3d(normal_mat.clone()),
        Transform::default(),
    ));
    commands.spawn((
        Mesh3d(arena_floor),
        MeshMaterial3d(floor_mat),
        Transform::from_xyz(0.0, -0.08, 0.0),
    ));
    commands.spawn((
        Mesh3d(arena_ring),
        MeshMaterial3d(ring_mat),
        Transform::from_xyz(0.0, 0.05, 0.0),
    ));

    // 8 arena perimeter pillars for clear spatial orientation
    for i in 0..8 {
        let angle = (i as f32) * std::f32::consts::TAU / 8.0;
        let x = angle.cos() * (ARENA_RADIUS + 1.1);
        let z = angle.sin() * (ARENA_RADIUS + 1.1);
        commands.spawn((
            Mesh3d(pillar_mesh.clone()),
            MeshMaterial3d(normal_mat.clone()),
            Transform::from_xyz(x, 0.0, z),
        ));
    }

    // Shared fighter meshes (vertex-colored, unlit, crisp silhouette)
    let hero_body_mesh = meshes.add(build_merged_box_mesh(&[
        // Legs
        (Vec3::new(0.0, 0.38, 0.0), Vec3::new(0.44, 0.76, 0.30), [0.16, 0.16, 0.18, 1.0]),
        // Blue-steel cuirass
        (Vec3::new(0.0, 1.06, 0.0), Vec3::new(0.56, 0.66, 0.36), [0.22, 0.40, 0.66, 1.0]),
        // Gold shoulder trim
        (Vec3::new(0.0, 1.32, 0.0), Vec3::new(0.68, 0.16, 0.38), [0.82, 0.66, 0.24, 1.0]),
        // Head
        (Vec3::new(0.0, 1.58, 0.0), Vec3::new(0.32, 0.34, 0.32), [0.82, 0.66, 0.52, 1.0]),
        // Cloak back marker (helps tell facing direction immediately)
        (Vec3::new(0.0, 0.92, -0.22), Vec3::new(0.46, 0.85, 0.08), [0.58, 0.14, 0.14, 1.0]),
    ]));

    let enemy_body_mesh = meshes.add(build_merged_box_mesh(&[
        // Legs
        (Vec3::new(0.0, 0.38, 0.0), Vec3::new(0.46, 0.76, 0.32), [0.14, 0.12, 0.12, 1.0]),
        // Dark iron/crimson armor
        (Vec3::new(0.0, 1.08, 0.0), Vec3::new(0.60, 0.68, 0.38), [0.36, 0.18, 0.18, 1.0]),
        // Spiked pauldrons
        (Vec3::new(0.0, 1.34, 0.0), Vec3::new(0.74, 0.18, 0.40), [0.28, 0.26, 0.28, 1.0]),
        // Helmeted head
        (Vec3::new(0.0, 1.60, 0.0), Vec3::new(0.34, 0.36, 0.34), [0.42, 0.42, 0.46, 1.0]),
    ]));

    // Sword mesh (origin at hilt so pivoting rotates naturally!)
    let sword_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.0, 0.12), Vec3::new(0.08, 0.08, 0.26), [0.36, 0.24, 0.14, 1.0]),
        (Vec3::new(0.0, 0.0, 0.26), Vec3::new(0.28, 0.08, 0.07), [0.78, 0.64, 0.24, 1.0]),
        (Vec3::new(0.0, 0.0, 0.82), Vec3::new(0.09, 0.05, 1.08), [0.84, 0.88, 0.92, 1.0]),
    ]));

    // Shield mesh
    let shield_mesh = meshes.add(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.56, 0.78, 0.10), [0.64, 0.18, 0.16, 1.0]),
        (Vec3::new(0.0, 0.0, 0.05), Vec3::new(0.22, 0.32, 0.06), [0.85, 0.70, 0.26, 1.0]),
    ]));

    let pulse_ring_mesh = meshes.add(Torus::new(0.88, 1.0));
    let lock_ring_mesh = meshes.add(Torus::new(0.65, 0.78));

    let hit_flash_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.35, 0.30),
        unlit: true,
        ..default()
    });
    let telegraph_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.72, 0.18),
        unlit: true,
        ..default()
    });
    let stagger_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.82, 0.65, 1.0),
        unlit: true,
        ..default()
    });
    let pulse_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.30, 0.85, 1.0, 0.85),
        unlit: true,
        ..default()
    });
    let lock_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.86, 0.22),
        unlit: true,
        ..default()
    });

    // Shard Pulse expanding ring (hidden when inactive)
    commands.spawn((
        Mesh3d(pulse_ring_mesh.clone()),
        MeshMaterial3d(pulse_mat.clone()),
        Transform::from_xyz(0.0, 0.18, 0.0),
        Visibility::Hidden,
        PulseRingVisual,
    ));

    // Target Lock-On ring under nearest enemy
    commands.spawn((
        Mesh3d(lock_ring_mesh.clone()),
        MeshMaterial3d(lock_mat.clone()),
        Transform::from_xyz(0.0, 0.12, 0.0),
        Visibility::Hidden,
        LockRingVisual,
    ));

    commands.insert_resource(CombatAssets {
        hero_body_mesh,
        enemy_body_mesh,
        sword_mesh,
        shield_mesh,
        normal_mat,
        hit_flash_mat,
        telegraph_mat,
        stagger_mat,
    });

    // --- HUD ---
    // Top-left panel: FPS + Hero Bars + Enemy status
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(10.0),
                left: Val::Px(10.0),
                padding: UiRect::all(Val::Px(10.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.82)),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("EYDORA — Prototype B"),
                TextFont {
                    font_size: 15.0,
                    ..default()
                },
                TextColor(Color::srgb(0.94, 0.96, 0.99)),
                HudStatsText,
            ));

            // HP Bar
            spawn_bar(parent, Color::srgb(0.82, 0.18, 0.18), HpBarFill);
            // Stamina Bar
            spawn_bar(parent, Color::srgb(0.24, 0.74, 0.34), StaminaBarFill);
            // Energy Bar (Shard Pulse)
            spawn_bar(parent, Color::srgb(0.22, 0.68, 0.94), EnergyBarFill);
        });

    // Center-top combat callout banner
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(14.0),
                left: Val::Percent(32.0),
                width: Val::Percent(36.0),
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.72)),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("PROTOTYPE B — DUEL START"),
                TextFont {
                    font_size: 20.0,
                    ..default()
                },
                TextColor(Color::srgb(1.0, 0.88, 0.35)),
                HudBannerText,
            ));
        });

    // Bottom-left controls legend
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(10.0),
                left: Val::Px(10.0),
                padding: UiRect::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.75)),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new(
                    "WASD: Move | LMB/J: Sword | RMB/K: Shield (tap=PARRY!) | Space/Shift: Dodge\n\
                     Q/E: Shard Pulse | Tab/F: Lock-On | Arrows: Camera | [1/2/3]: 1-3 Enemies | R: Restart",
                ),
                TextFont {
                    font_size: 13.0,
                    ..default()
                },
                TextColor(Color::srgb(0.84, 0.88, 0.92)),
            ));
        });
}

fn spawn_bar<M: Component>(parent: &mut ChildBuilder, fill_color: Color, marker: M) {
    parent
        .spawn((
            Node {
                width: Val::Px(240.0),
                height: Val::Px(12.0),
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

fn handle_arena_restart(keys: Res<ButtonInput<KeyCode>>, mut world: ResMut<CombatWorldState>) {
    let mut restart_with = None;
    if keys.just_pressed(KeyCode::KeyR) {
        restart_with = Some(world.enemy_count);
    } else if keys.just_pressed(KeyCode::Digit1) {
        restart_with = Some(1);
    } else if keys.just_pressed(KeyCode::Digit2) {
        restart_with = Some(2);
    } else if keys.just_pressed(KeyCode::Digit3) {
        restart_with = Some(3);
    }

    if let Some(count) = restart_with {
        world.enemy_count = count;
        world.sim = CombatArenaSim::new(count);
        world.accumulator = 0.0;
        world.needs_respawn = true;
        world.banner_text = format!("DUEL RESTARTED ({count} ENEMIES)");
        world.banner_timer = 1.6;
    }

    if keys.just_pressed(KeyCode::Tab) || keys.just_pressed(KeyCode::KeyF) {
        world.lock_on = !world.lock_on;
        world.banner_text = if world.lock_on {
            "LOCK-ON: ON".to_string()
        } else {
            "LOCK-ON: OFF".to_string()
        };
        world.banner_timer = 1.0;
    }
}

fn respawn_fighters_if_needed(
    mut commands: Commands,
    mut world: ResMut<CombatWorldState>,
    assets: Res<CombatAssets>,
    existing: Query<Entity, With<FighterRoot>>,
) {
    if !world.needs_respawn {
        return;
    }
    world.needs_respawn = false;

    for entity in &existing {
        commands.entity(entity).despawn_recursive();
    }

    spawn_fighter_visual(&mut commands, &assets, &world.sim.hero, true);
    for enemy in &world.sim.enemies {
        spawn_fighter_visual(&mut commands, &assets, enemy, false);
    }
}

fn spawn_fighter_visual(
    commands: &mut Commands,
    assets: &CombatAssets,
    fighter: &Fighter,
    is_hero: bool,
) {
    let body_mesh = if is_hero {
        assets.hero_body_mesh.clone()
    } else {
        assets.enemy_body_mesh.clone()
    };

    commands
        .spawn((
            Transform::from_xyz(fighter.pos[0], 0.0, fighter.pos[1]),
            Visibility::default(),
            FighterRoot {
                id: fighter.id,
                is_hero,
            },
        ))
        .with_children(|parent| {
            // Body mesh
            parent.spawn((
                Mesh3d(body_mesh),
                MeshMaterial3d(assets.normal_mat.clone()),
                Transform::default(),
                FighterBodyVisual { id: fighter.id },
            ));

            // Right hand sword pivot
            parent.spawn((
                Mesh3d(assets.sword_mesh.clone()),
                MeshMaterial3d(assets.normal_mat.clone()),
                Transform::from_xyz(0.42, 1.02, 0.16),
                SwordPivot { id: fighter.id },
            ));

            // Left hand shield pivot (hero has full kite shield; enemy has buckler)
            let shield_scale = if is_hero { Vec3::ONE } else { Vec3::splat(0.75) };
            parent.spawn((
                Mesh3d(assets.shield_mesh.clone()),
                MeshMaterial3d(assets.normal_mat.clone()),
                Transform::from_xyz(-0.42, 1.00, 0.22).with_scale(shield_scale),
                ShieldPivot { id: fighter.id },
            ));
        });
}

fn find_nearest_alive_enemy(sim: &CombatArenaSim) -> Option<&Fighter> {
    let hx = sim.hero.pos[0];
    let hz = sim.hero.pos[1];
    sim.enemies
        .iter()
        .filter(|e| e.is_alive())
        .min_by(|a, b| {
            let da = (a.pos[0] - hx).powi(2) + (a.pos[1] - hz).powi(2);
            let db = (b.pos[0] - hx).powi(2) + (b.pos[1] - hz).powi(2);
            da.total_cmp(&db)
        })
}

fn step_combat_simulation(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut world: ResMut<CombatWorldState>,
) {
    let dt = time.delta_secs().min(0.05);
    if world.banner_timer > 0.0 {
        world.banner_timer = (world.banner_timer - dt).max(0.0);
    }

    // Manual camera yaw with left/right arrow keys
    if keys.pressed(KeyCode::ArrowLeft) {
        world.camera_yaw += 2.0 * dt;
    }
    if keys.pressed(KeyCode::ArrowRight) {
        world.camera_yaw -= 2.0 * dt;
    }

    // Gentle auto-align camera toward locked enemy
    let locked_yaw = if world.lock_on {
        find_nearest_alive_enemy(&world.sim).map(|enemy| {
            let dx = enemy.pos[0] - world.sim.hero.pos[0];
            let dz = enemy.pos[1] - world.sim.hero.pos[1];
            dx.atan2(dz)
        })
    } else {
        None
    };

    if let Some(target_yaw) = locked_yaw {
        let diff = wrap_angle(target_yaw - world.camera_yaw);
        world.camera_yaw += diff * (4.5 * dt).min(1.0);
    }

    // Camera-relative WASD movement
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
            desired_yaw: locked_yaw,
            attack_pressed,
            block_held,
            dodge_pressed,
            ability_pressed,
        };
        // Consume one-shot button presses on the first fixed tick
        attack_pressed = false;
        dodge_pressed = false;
        ability_pressed = false;

        world.sim.step(FIXED_DT, input);

        for ev in world.sim.events.clone() {
            match ev {
                CombatEvent::HeroParried { .. } => {
                    world.banner_text = "PERFECT PARRY! (+20 Energy)".to_string();
                    world.banner_timer = 1.3;
                }
                CombatEvent::HeroBlocked { chip_damage } => {
                    world.banner_text = format!("BLOCKED (-{chip_damage} HP)");
                    world.banner_timer = 0.8;
                }
                CombatEvent::HeroDodged => {
                    world.banner_text = "DODGED!".to_string();
                    world.banner_timer = 0.8;
                }
                CombatEvent::ShardPulseCast => {
                    world.banner_text = "SHARD PULSE!".to_string();
                    world.banner_timer = 1.1;
                }
                CombatEvent::HeroHitEnemy {
                    damage,
                    from_ability,
                } => {
                    if !from_ability {
                        world.banner_text = format!("HIT -{damage}");
                        world.banner_timer = 0.6;
                    }
                }
                CombatEvent::EnemyHitHero { damage } => {
                    world.banner_text = format!("TOOK -{damage} HP!");
                    world.banner_timer = 0.8;
                }
                CombatEvent::EnemyDefeated { .. } => {
                    if world.sim.is_victory() {
                        world.banner_text = "VICTORY! Press [R] or [1/2/3]".to_string();
                        world.banner_timer = 99.0;
                    } else {
                        world.banner_text = "ENEMY DEFEATED!".to_string();
                        world.banner_timer = 1.2;
                    }
                }
                CombatEvent::HeroDefeated => {
                    world.banner_text = "DEFEATED! Press [R] to Retry".to_string();
                    world.banner_timer = 99.0;
                }
            }
        }
    }
}

fn find_fighter(sim: &CombatArenaSim, id: EntityId) -> Option<&Fighter> {
    if sim.hero.id == id {
        Some(&sim.hero)
    } else {
        sim.enemies.iter().find(|e| e.id == id)
    }
}

fn sync_fighter_visuals(
    world: Res<CombatWorldState>,
    assets: Res<CombatAssets>,
    mut roots: Query<(&FighterRoot, &mut Transform)>,
    mut bodies: Query<(&FighterBodyVisual, &mut MeshMaterial3d<StandardMaterial>)>,
    mut swords: Query<(&SwordPivot, &mut Transform), (Without<FighterRoot>, Without<ShieldPivot>)>,
    mut shields: Query<(&ShieldPivot, &mut Transform), (Without<FighterRoot>, Without<SwordPivot>)>,
    mut pulse_q: Query<
        (&mut Transform, &mut Visibility),
        (
            With<PulseRingVisual>,
            Without<FighterRoot>,
            Without<SwordPivot>,
            Without<ShieldPivot>,
            Without<LockRingVisual>,
        ),
    >,
    mut lock_q: Query<
        (&mut Transform, &mut Visibility),
        (
            With<LockRingVisual>,
            Without<FighterRoot>,
            Without<SwordPivot>,
            Without<ShieldPivot>,
            Without<PulseRingVisual>,
        ),
    >,
) {
    // Sync fighter root transforms (position, facing yaw, dodge lean, death topple)
    for (root, mut tf) in &mut roots {
        if let Some(f) = find_fighter(&world.sim, root.id) {
            tf.translation = Vec3::new(f.pos[0], 0.0, f.pos[1]);
            let base_rot = Quat::from_rotation_y(f.yaw);
            let extra_rot = match f.action {
                ActionKind::Dead => Quat::from_rotation_x(-1.45),
                ActionKind::Dodge => Quat::from_rotation_x(0.42),
                ActionKind::Staggered => Quat::from_rotation_x(-0.22),
                ActionKind::AbilityCast => Quat::from_rotation_y(f.action_progress() * 1.5),
                _ => Quat::IDENTITY,
            };
            tf.rotation = base_rot * extra_rot;
            if f.action == ActionKind::Dead {
                tf.translation.y = 0.25;
            }
            let _ = root.is_hero;
        }
    }

    // Sync body material feedback (hit flash, enemy attack telegraph, stagger)
    for (body, mut mat) in &mut bodies {
        if let Some(f) = find_fighter(&world.sim, body.id) {
            mat.0 = if f.hit_flash_timer > 0.0 {
                assets.hit_flash_mat.clone()
            } else if f.action == ActionKind::AttackWindup && f.id != world.sim.hero.id {
                assets.telegraph_mat.clone()
            } else if f.action == ActionKind::Staggered {
                assets.stagger_mat.clone()
            } else {
                assets.normal_mat.clone()
            };
        }
    }

    // Sync sword swing animation
    for (sword, mut tf) in &mut swords {
        if let Some(f) = find_fighter(&world.sim, sword.id) {
            let p = f.action_progress();
            let (rot_x, rot_y) = match f.action {
                ActionKind::AttackWindup => (-1.25 * p, -0.75 * p),
                ActionKind::AttackActive => (-1.25 + 1.85 * p, -0.75 + 1.85 * p),
                ActionKind::AttackRecovery => (0.60 * (1.0 - p), 1.10 * (1.0 - p)),
                ActionKind::AbilityCast => (-0.8, p * std::f32::consts::TAU),
                _ => (-0.15, 0.12),
            };
            tf.rotation = Quat::from_euler(EulerRot::YXZ, rot_y, rot_x, 0.0);
        }
    }

    // Sync shield block stance
    for (shield, mut tf) in &mut shields {
        if let Some(f) = find_fighter(&world.sim, shield.id) {
            if f.blocking {
                tf.translation = Vec3::new(-0.08, 1.05, 0.48);
                tf.rotation = Quat::from_rotation_y(0.08);
            } else {
                tf.translation = Vec3::new(-0.42, 1.00, 0.22);
                tf.rotation = Quat::from_rotation_y(-0.85);
            }
        }
    }

    // Sync Shard Pulse expanding ring VFX
    for (mut tf, mut vis) in &mut pulse_q {
        if world.sim.pulse_vfx_timer > 0.0 {
            let progress = 1.0 - (world.sim.pulse_vfx_timer / 0.45).clamp(0.0, 1.0);
            let radius = 0.8 + progress * 4.2;
            tf.translation = Vec3::new(world.sim.pulse_origin[0], 0.20, world.sim.pulse_origin[1]);
            tf.scale = Vec3::new(radius, 1.0, radius);
            *vis = Visibility::Inherited;
        } else {
            *vis = Visibility::Hidden;
        }
    }

    // Sync Lock-On ring under nearest alive enemy
    for (mut tf, mut vis) in &mut lock_q {
        if world.lock_on {
            if let Some(enemy) = find_nearest_alive_enemy(&world.sim) {
                tf.translation = Vec3::new(enemy.pos[0], 0.10, enemy.pos[1]);
                *vis = Visibility::Inherited;
                continue;
            }
        }
        *vis = Visibility::Hidden;
    }
}

fn update_follow_camera(
    time: Res<Time>,
    world: Res<CombatWorldState>,
    mut cam_q: Query<&mut Transform, With<Camera3d>>,
) {
    let dt = time.delta_secs();
    let hero_pos = Vec3::new(world.sim.hero.pos[0], 1.25, world.sim.hero.pos[1]);
    let dist = 7.8;
    let height = 4.4;
    let desired_pos = Vec3::new(
        hero_pos.x - world.camera_yaw.sin() * dist,
        height,
        hero_pos.z - world.camera_yaw.cos() * dist,
    );

    let look_target = if world.lock_on {
        if let Some(enemy) = find_nearest_alive_enemy(&world.sim) {
            let epos = Vec3::new(enemy.pos[0], 1.1, enemy.pos[1]);
            hero_pos.lerp(epos, 0.35)
        } else {
            hero_pos
        }
    } else {
        hero_pos
    };

    for mut tf in &mut cam_q {
        tf.translation = tf.translation.lerp(desired_pos, (8.0 * dt).min(1.0));
        tf.look_at(look_target, Vec3::Y);
    }
}

fn update_hud(
    diagnostics: Res<DiagnosticsStore>,
    world: Res<CombatWorldState>,
    mut stats_q: Query<&mut Text, (With<HudStatsText>, Without<HudBannerText>)>,
    mut banner_q: Query<&mut Text, (With<HudBannerText>, Without<HudStatsText>)>,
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
    let cd_str = if h.ability_cooldown <= 0.01 {
        "READY".to_string()
    } else {
        format!("{:.1}s", h.ability_cooldown)
    };

    let enemy_hp_line = if let Some(enemy) = find_nearest_alive_enemy(&world.sim) {
        format!(
            "Target Enemy HP: {:.0}/{:.0}  (Alive: {}/{})",
            enemy.hp,
            enemy.max_hp,
            world.sim.alive_enemy_count(),
            world.sim.enemies.len()
        )
    } else {
        format!("All Enemies Defeated (0/{})", world.sim.enemies.len())
    };

    let stats_text = format!(
        "EYDORA — Prototype B (Personal Combat)\n\
         FPS: {:.0} ({:.1} ms)  |  Lock-On: {}\n\
         HP: {:.0}/{:.0}  |  Stamina: {:.0}/{:.0}  |  Energy: {:.0}/{:.0}\n\
         Shard Pulse [Q/E]: {}\n\
         {}",
        fps,
        frame_ms,
        if world.lock_on { "ON" } else { "OFF" },
        h.hp,
        h.max_hp,
        h.stamina,
        h.max_stamina,
        h.energy,
        h.max_energy,
        cd_str,
        enemy_hp_line,
    );

    for mut t in &mut stats_q {
        t.0 = stats_text.clone();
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

fn wrap_angle(mut a: f32) -> f32 {
    while a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    while a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}
