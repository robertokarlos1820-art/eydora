//! Bevy 0.15.3 presentation layer for EYDORA Prototype A (Low-End Performance Benchmark).

use bevy::{
    diagnostic::{
        DiagnosticPath, DiagnosticsStore, FrameTimeDiagnosticsPlugin,
        SystemInformationDiagnosticsPlugin,
    },
    input::mouse::MouseMotion,
    prelude::*,
    window::{PresentMode, WindowResolution},
};
use eydora_content::GraphicsProfileConfig;
use eydora_core::{SimSeed, UnitCountPreset};
use eydora_simulation::BattlefieldSim;

#[derive(Resource)]
struct PrototypeState {
    sim: BattlefieldSim,
    preset: UnitCountPreset,
    config: GraphicsProfileConfig,
    vsync_enabled: bool,
    lod0_visible: usize,
    lod1_visible: usize,
    needs_respawn: bool,
}

#[derive(Resource)]
struct SharedSoldierAssets {
    body_mesh: Handle<Mesh>,
    head_mesh: Handle<Mesh>,
    shield_mesh: Handle<Mesh>,
    spear_mesh: Handle<Mesh>,
    lod1_mesh: Handle<Mesh>,
    armor_mat: Handle<StandardMaterial>,
    skin_mat: Handle<StandardMaterial>,
    shield_mat: Handle<StandardMaterial>,
    lod1_mat: Handle<StandardMaterial>,
}

#[derive(Component)]
struct SoldierVisual {
    sim_index: usize,
}

#[derive(Component)]
struct Lod0Part;

#[derive(Component)]
struct Lod1Part;

#[derive(Component)]
struct HudText;

#[derive(Component)]
struct SunLight;

#[derive(Component)]
struct CameraController {
    yaw: f32,
    pitch: f32,
    move_speed: f32,
    key_turn_speed: f32,
    mouse_sensitivity: f32,
}

pub fn run_prototype_a() {
    let config = GraphicsProfileConfig::survival_default();
    let initial_preset = UnitCountPreset::Twenty;
    let sim = BattlefieldSim::new(SimSeed::default(), initial_preset.count());

    App::new()
        .insert_resource(ClearColor(Color::srgb(0.56, 0.66, 0.76)))
        .insert_resource(AmbientLight {
            color: Color::srgb(0.95, 0.96, 1.0),
            brightness: 450.0,
        })
        .insert_resource(PrototypeState {
            sim,
            preset: initial_preset,
            config: config.clone(),
            vsync_enabled: false,
            lod0_visible: 0,
            lod1_visible: 0,
            needs_respawn: true,
        })
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "EYDORA — Prototype A (Low-End Performance Benchmark)".into(),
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
            SystemInformationDiagnosticsPlugin,
        ))
        .add_systems(Startup, setup_scene)
        .add_systems(
            Update,
            (
                handle_controls,
                respawn_soldiers_if_needed,
                step_and_sync_simulation,
                update_camera,
                update_lod,
                update_hud,
            )
                .chain(),
        )
        .run();
}

fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    state: Res<PrototypeState>,
) {
    // Ground plane
    let ground_mesh = meshes.add(Plane3d::default().mesh().size(120.0, 120.0));
    let ground_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.29, 0.36, 0.24),
        perceptual_roughness: 0.95,
        metallic: 0.0,
        ..default()
    });
    commands.spawn((
        Mesh3d(ground_mesh),
        MeshMaterial3d(ground_mat),
        Transform::from_xyz(0.0, 0.0, 12.0),
    ));

    // Simple directional sun light (shadows OFF by default in Survival profile)
    commands.spawn((
        DirectionalLight {
            illuminance: 8_500.0,
            shadows_enabled: state.config.shadows_enabled,
            ..default()
        },
        Transform::from_xyz(18.0, 28.0, -14.0).looking_at(Vec3::new(0.0, 0.0, 10.0), Vec3::Y),
        SunLight,
    ));

    // Shared low-poly meshes & materials reused by all soldiers
    let assets = SharedSoldierAssets {
        body_mesh: meshes.add(Capsule3d::new(0.28, 0.85)),
        head_mesh: meshes.add(Sphere::new(0.21)),
        shield_mesh: meshes.add(Cuboid::new(0.12, 0.72, 0.48)),
        spear_mesh: meshes.add(Cuboid::new(0.06, 1.85, 0.06)),
        lod1_mesh: meshes.add(Cuboid::new(0.58, 1.65, 0.44)),
        armor_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.32, 0.36, 0.45),
            perceptual_roughness: 0.75,
            ..default()
        }),
        skin_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.82, 0.68, 0.56),
            perceptual_roughness: 0.85,
            ..default()
        }),
        shield_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.55, 0.18, 0.16),
            perceptual_roughness: 0.7,
            ..default()
        }),
        lod1_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.42, 0.44, 0.50),
            perceptual_roughness: 0.9,
            ..default()
        }),
    };
    commands.insert_resource(assets);

    // Controllable camera starting in front of the formation
    let initial_pos = Vec3::new(0.0, 7.5, -13.0);
    let look_target = Vec3::new(0.0, 1.0, 8.0);
    let cam_transform = Transform::from_translation(initial_pos).looking_at(look_target, Vec3::Y);
    let (yaw, pitch, _) = cam_transform.rotation.to_euler(EulerRot::YXZ);

    commands.spawn((
        Camera3d::default(),
        cam_transform,
        CameraController {
            yaw,
            pitch,
            move_speed: 10.0,
            key_turn_speed: 1.6,
            mouse_sensitivity: 0.0035,
        },
    ));

    // Telemetry HUD panel
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(10.0),
                left: Val::Px(10.0),
                padding: UiRect::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.80)),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("EYDORA Prototype A — loading telemetry..."),
                TextFont {
                    font_size: 15.0,
                    ..default()
                },
                TextColor(Color::srgb(0.93, 0.96, 0.99)),
                HudText,
            ));
        });
}

fn handle_controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<PrototypeState>,
    mut sun_query: Query<&mut DirectionalLight, With<SunLight>>,
    mut windows: Query<&mut Window>,
) {
    let mut new_preset = None;
    if keys.just_pressed(KeyCode::Digit0) {
        new_preset = Some(UnitCountPreset::Zero);
    } else if keys.just_pressed(KeyCode::Digit1) {
        new_preset = Some(UnitCountPreset::Ten);
    } else if keys.just_pressed(KeyCode::Digit2) {
        new_preset = Some(UnitCountPreset::Twenty);
    } else if keys.just_pressed(KeyCode::Digit3) {
        new_preset = Some(UnitCountPreset::Forty);
    } else if keys.just_pressed(KeyCode::Digit4) {
        new_preset = Some(UnitCountPreset::Eighty);
    }

    if let Some(preset) = new_preset {
        state.preset = preset;
        state.sim = BattlefieldSim::new(SimSeed::default(), preset.count());
        state.needs_respawn = true;
    }

    if keys.just_pressed(KeyCode::F1) {
        state.config.shadows_enabled = !state.config.shadows_enabled;
        for mut light in &mut sun_query {
            light.shadows_enabled = state.config.shadows_enabled;
        }
    }

    if keys.just_pressed(KeyCode::F2) {
        state.config.lod_enabled = !state.config.lod_enabled;
    }

    if keys.just_pressed(KeyCode::F3) {
        state.vsync_enabled = !state.vsync_enabled;
        for mut window in &mut windows {
            window.present_mode = if state.vsync_enabled {
                PresentMode::AutoVsync
            } else {
                PresentMode::AutoNoVsync
            };
        }
    }
}

fn respawn_soldiers_if_needed(
    mut commands: Commands,
    mut state: ResMut<PrototypeState>,
    assets: Res<SharedSoldierAssets>,
    existing: Query<Entity, With<SoldierVisual>>,
) {
    if !state.needs_respawn {
        return;
    }
    state.needs_respawn = false;

    for entity in &existing {
        commands.entity(entity).despawn_recursive();
    }

    for (idx, soldier) in state.sim.soldiers.iter().enumerate() {
        let pos = Vec3::from_array(soldier.position);
        commands
            .spawn((
                Transform::from_translation(pos),
                Visibility::default(),
                SoldierVisual { sim_index: idx },
            ))
            .with_children(|parent| {
                // LOD 0: multi-part silhouette (body + head + shield + spear)
                parent
                    .spawn((
                        Transform::default(),
                        Visibility::Inherited,
                        Lod0Part,
                    ))
                    .with_children(|lod0| {
                        lod0.spawn((
                            Mesh3d(assets.body_mesh.clone()),
                            MeshMaterial3d(assets.armor_mat.clone()),
                            Transform::from_xyz(0.0, 0.72, 0.0),
                        ));
                        lod0.spawn((
                            Mesh3d(assets.head_mesh.clone()),
                            MeshMaterial3d(assets.skin_mat.clone()),
                            Transform::from_xyz(0.0, 1.56, 0.0),
                        ));
                        lod0.spawn((
                            Mesh3d(assets.shield_mesh.clone()),
                            MeshMaterial3d(assets.shield_mat.clone()),
                            Transform::from_xyz(-0.38, 0.85, 0.14),
                        ));
                        lod0.spawn((
                            Mesh3d(assets.spear_mesh.clone()),
                            MeshMaterial3d(assets.armor_mat.clone()),
                            Transform::from_xyz(0.38, 1.05, 0.12),
                        ));
                    });

                // LOD 1: single simplified box mesh for distant units
                parent.spawn((
                    Mesh3d(assets.lod1_mesh.clone()),
                    MeshMaterial3d(assets.lod1_mat.clone()),
                    Transform::from_xyz(0.0, 0.825, 0.0),
                    Visibility::Hidden,
                    Lod1Part,
                ));
            });
    }
}

fn step_and_sync_simulation(
    time: Res<Time>,
    mut state: ResMut<PrototypeState>,
    mut query: Query<(&SoldierVisual, &mut Transform)>,
) {
    let dt = time.delta_secs().min(0.05);
    state.sim.step(dt);

    for (visual, mut transform) in &mut query {
        if let Some(soldier) = state.sim.soldiers.get(visual.sim_index) {
            transform.translation = Vec3::from_array(soldier.position);
            transform.rotation = Quat::from_rotation_y(soldier.yaw);
        }
    }
}

fn update_camera(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut mouse_motion: EventReader<MouseMotion>,
    mut query: Query<(&mut Transform, &mut CameraController), With<Camera3d>>,
) {
    let dt = time.delta_secs();
    let mut mouse_delta = Vec2::ZERO;
    for ev in mouse_motion.read() {
        mouse_delta += ev.delta;
    }

    for (mut transform, mut ctrl) in &mut query {
        if mouse_buttons.pressed(MouseButton::Right) {
            ctrl.yaw -= mouse_delta.x * ctrl.mouse_sensitivity;
            ctrl.pitch = (ctrl.pitch - mouse_delta.y * ctrl.mouse_sensitivity).clamp(-1.4, 1.4);
        }

        if keys.pressed(KeyCode::ArrowLeft) {
            ctrl.yaw += ctrl.key_turn_speed * dt;
        }
        if keys.pressed(KeyCode::ArrowRight) {
            ctrl.yaw -= ctrl.key_turn_speed * dt;
        }
        if keys.pressed(KeyCode::ArrowUp) {
            ctrl.pitch = (ctrl.pitch + ctrl.key_turn_speed * dt).clamp(-1.4, 1.4);
        }
        if keys.pressed(KeyCode::ArrowDown) {
            ctrl.pitch = (ctrl.pitch - ctrl.key_turn_speed * dt).clamp(-1.4, 1.4);
        }

        transform.rotation = Quat::from_euler(EulerRot::YXZ, ctrl.yaw, ctrl.pitch, 0.0);

        let mut dir = Vec3::ZERO;
        let forward = Vec3::from(transform.forward());
        let right = Vec3::from(transform.right());
        if keys.pressed(KeyCode::KeyW) {
            dir += forward;
        }
        if keys.pressed(KeyCode::KeyS) {
            dir -= forward;
        }
        if keys.pressed(KeyCode::KeyD) {
            dir += right;
        }
        if keys.pressed(KeyCode::KeyA) {
            dir -= right;
        }
        if keys.pressed(KeyCode::KeyE) {
            dir += Vec3::Y;
        }
        if keys.pressed(KeyCode::KeyQ) {
            dir -= Vec3::Y;
        }

        if dir.length_squared() > 0.0 {
            let speed_mult = if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight)
            {
                2.5
            } else {
                1.0
            };
            transform.translation += dir.normalize() * ctrl.move_speed * speed_mult * dt;
            transform.translation.y = transform.translation.y.max(0.8);
        }
    }
}

fn update_lod(
    mut state: ResMut<PrototypeState>,
    camera_query: Query<&GlobalTransform, With<Camera3d>>,
    soldiers: Query<(&GlobalTransform, &Children), With<SoldierVisual>>,
    mut lod0_query: Query<&mut Visibility, (With<Lod0Part>, Without<Lod1Part>)>,
    mut lod1_query: Query<&mut Visibility, (With<Lod1Part>, Without<Lod0Part>)>,
) {
    let Ok(cam_tf) = camera_query.get_single() else {
        return;
    };
    let cam_pos = cam_tf.translation();
    let switch_dist_sq = state.config.lod_switch_distance * state.config.lod_switch_distance;
    let lod_enabled = state.config.lod_enabled;

    let mut lod0_count = 0usize;
    let mut lod1_count = 0usize;

    for (soldier_tf, children) in &soldiers {
        let dist_sq = cam_pos.distance_squared(soldier_tf.translation());
        let use_lod1 = lod_enabled && dist_sq >= switch_dist_sq;
        if use_lod1 {
            lod1_count += 1;
        } else {
            lod0_count += 1;
        }

        for &child in children.iter() {
            if let Ok(mut vis) = lod0_query.get_mut(child) {
                *vis = if use_lod1 {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
            }
            if let Ok(mut vis) = lod1_query.get_mut(child) {
                *vis = if use_lod1 {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }
    }

    state.lod0_visible = lod0_count;
    state.lod1_visible = lod1_count;
}

fn format_diag(diagnostics: &DiagnosticsStore, path: &DiagnosticPath) -> String {
    match diagnostics.get(path) {
        Some(diag) => match diag.smoothed() {
            Some(val) => format!("{val:.1}{}", diag.suffix),
            None => "n/a".to_string(),
        },
        None => "n/a".to_string(),
    }
}

fn update_hud(
    diagnostics: Res<DiagnosticsStore>,
    state: Res<PrototypeState>,
    mut hud_query: Query<&mut Text, With<HudText>>,
) {
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);
    let frame_ms = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);

    let status = if fps >= state.config.target_fps as f64 {
        "OK (>=30 FPS)"
    } else {
        "BELOW TARGET (<30 FPS)"
    };

    let proc_mem = format_diag(
        &diagnostics,
        &SystemInformationDiagnosticsPlugin::PROCESS_MEM_USAGE,
    );
    let proc_cpu = format_diag(
        &diagnostics,
        &SystemInformationDiagnosticsPlugin::PROCESS_CPU_USAGE,
    );
    let sys_mem = format_diag(
        &diagnostics,
        &SystemInformationDiagnosticsPlugin::SYSTEM_MEM_USAGE,
    );

    let text_content = format!(
        "EYDORA — Prototype A ({})\n\
         FPS: {:.1}  |  Frame: {:.2} ms  |  {}\n\
         Process RAM: {}  |  Process CPU: {}  |  System RAM: {}\n\
         Units: {} (LOD0: {}, LOD1: {})\n\
         Shadows [F1]: {}  |  LOD [F2]: {} ({:.0}m)  |  VSync [F3]: {}\n\
         Controls: [0..4] 0/10/20/40/80 units | WASD+QE move | Arrows/RMB look | Shift fast",
        state.config.profile.as_str(),
        fps,
        frame_ms,
        status,
        proc_mem,
        proc_cpu,
        sys_mem,
        state.preset.count(),
        state.lod0_visible,
        state.lod1_visible,
        if state.config.shadows_enabled { "ON" } else { "OFF" },
        if state.config.lod_enabled { "ON" } else { "OFF" },
        state.config.lod_switch_distance,
        if state.vsync_enabled { "ON" } else { "OFF" },
    );

    for mut text in &mut hud_query {
        text.0 = text_content.clone();
    }
}
