//! Bevy 0.15.3 presentation layer for EYDORA.

pub mod combat_arena;
pub mod command_battle;
pub mod glb_loader;
pub mod i18n;
pub mod icons;
pub mod sfx;
pub mod stylized_shader;
pub mod textures;
pub mod ui_panels;
pub mod visuals;
pub mod world_campaign;

pub use combat_arena::run_prototype_b;
pub use command_battle::run_prototype_c;
pub use world_campaign::run_prototype_d;

use bevy::{
    asset::RenderAssetUsages,
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    diagnostic::{
        DiagnosticPath, DiagnosticsStore, FrameTimeDiagnosticsPlugin,
        SystemInformationDiagnosticsPlugin,
    },
    input::mouse::MouseMotion,
    prelude::*,
    render::mesh::{Indices, PrimitiveTopology},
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
    unlit_mode: bool,
    msaa_enabled: bool,
    low_res_mode: bool,
    lod0_visible: usize,
    lod1_visible: usize,
    needs_respawn: bool,
}

#[derive(Resource)]
struct SharedSoldierAssets {
    lod0_mesh: Handle<Mesh>,
    lod1_mesh: Handle<Mesh>,
    lit_mat: Handle<StandardMaterial>,
    unlit_mat: Handle<StandardMaterial>,
    ground_lit_mat: Handle<StandardMaterial>,
    ground_unlit_mat: Handle<StandardMaterial>,
}

#[derive(Component)]
struct SoldierVisual {
    sim_index: usize,
    is_lod1: bool,
}

#[derive(Component)]
struct GroundPlane;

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
        .insert_resource(ClearColor(Color::srgb(0.54, 0.65, 0.76)))
        .insert_resource(AmbientLight {
            color: Color::srgb(0.95, 0.96, 1.0),
            brightness: 550.0,
        })
        .insert_resource(PrototypeState {
            sim,
            preset: initial_preset,
            config: config.clone(),
            vsync_enabled: false,
            unlit_mode: false,
            msaa_enabled: false,
            low_res_mode: false,
            lod0_visible: 0,
            lod1_visible: 0,
            needs_respawn: true,
        })
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "EYDORA — Prototype A v2 (Low-End Optimized)".into(),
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

/// Builds a single merged low-poly mesh with per-vertex colors from axis-aligned box parts.
/// Each part is `(center_offset, full_size, rgba_color)`.
pub(crate) fn build_merged_box_mesh(parts: &[(Vec3, Vec3, [f32; 4])]) -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(parts.len() * 24);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(parts.len() * 24);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(parts.len() * 24);
    let mut indices: Vec<u32> = Vec::with_capacity(parts.len() * 36);

    for &(center, size, color) in parts {
        let hx = size.x * 0.5;
        let hy = size.y * 0.5;
        let hz = size.z * 0.5;

        let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
            // +Z (front)
            (
                [0.0, 0.0, 1.0],
                [
                    [center.x - hx, center.y - hy, center.z + hz],
                    [center.x + hx, center.y - hy, center.z + hz],
                    [center.x + hx, center.y + hy, center.z + hz],
                    [center.x - hx, center.y + hy, center.z + hz],
                ],
            ),
            // -Z (back)
            (
                [0.0, 0.0, -1.0],
                [
                    [center.x + hx, center.y - hy, center.z - hz],
                    [center.x - hx, center.y - hy, center.z - hz],
                    [center.x - hx, center.y + hy, center.z - hz],
                    [center.x + hx, center.y + hy, center.z - hz],
                ],
            ),
            // +X (right)
            (
                [1.0, 0.0, 0.0],
                [
                    [center.x + hx, center.y - hy, center.z + hz],
                    [center.x + hx, center.y - hy, center.z - hz],
                    [center.x + hx, center.y + hy, center.z - hz],
                    [center.x + hx, center.y + hy, center.z + hz],
                ],
            ),
            // -X (left)
            (
                [-1.0, 0.0, 0.0],
                [
                    [center.x - hx, center.y - hy, center.z - hz],
                    [center.x - hx, center.y - hy, center.z + hz],
                    [center.x - hx, center.y + hy, center.z + hz],
                    [center.x - hx, center.y + hy, center.z - hz],
                ],
            ),
            // +Y (top)
            (
                [0.0, 1.0, 0.0],
                [
                    [center.x - hx, center.y + hy, center.z + hz],
                    [center.x + hx, center.y + hy, center.z + hz],
                    [center.x + hx, center.y + hy, center.z - hz],
                    [center.x - hx, center.y + hy, center.z - hz],
                ],
            ),
            // -Y (bottom)
            (
                [0.0, -1.0, 0.0],
                [
                    [center.x - hx, center.y - hy, center.z - hz],
                    [center.x + hx, center.y - hy, center.z - hz],
                    [center.x + hx, center.y - hy, center.z + hz],
                    [center.x - hx, center.y - hy, center.z + hz],
                ],
            ),
        ];

        for (normal, verts) in faces {
            let base = positions.len() as u32;
            positions.extend_from_slice(&verts);
            normals.extend_from_slice(&[normal; 4]);
            // Slight baked vertical shading so even unlit mode reads clearly in 3D
            let shade = match normal {
                [0.0, 1.0, 0.0] => 1.08,
                [0.0, -1.0, 0.0] => 0.65,
                [0.0, 0.0, 1.0] => 0.96,
                [0.0, 0.0, -1.0] => 0.80,
                _ => 0.88,
            };
            let shaded = [
                (color[0] * shade).min(1.0),
                (color[1] * shade).min(1.0),
                (color[2] * shade).min(1.0),
                color[3],
            ];
            colors.extend_from_slice(&[shaded; 4]);
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    state: Res<PrototypeState>,
) {
    // Shared ground materials (lit / unlit)
    let ground_lit_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.28, 0.36, 0.23),
        perceptual_roughness: 0.95,
        metallic: 0.0,
        ..default()
    });
    let ground_unlit_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.28, 0.36, 0.23),
        unlit: true,
        ..default()
    });

    let ground_mesh = meshes.add(Plane3d::default().mesh().size(120.0, 120.0));
    commands.spawn((
        Mesh3d(ground_mesh),
        MeshMaterial3d(ground_lit_mat.clone()),
        Transform::from_xyz(0.0, 0.0, 12.0),
        GroundPlane,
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

    // Single merged vertex-colored soldier mesh (1 draw call per soldier instead of 4!)
    let lod0_mesh = meshes.add(build_merged_box_mesh(&[
        // Legs / tunic base
        (Vec3::new(0.0, 0.36, 0.0), Vec3::new(0.42, 0.72, 0.30), [0.16, 0.14, 0.13, 1.0]),
        // Armored torso
        (Vec3::new(0.0, 1.02, 0.0), Vec3::new(0.52, 0.64, 0.34), [0.30, 0.36, 0.48, 1.0]),
        // Head + helmet
        (Vec3::new(0.0, 1.54, 0.0), Vec3::new(0.32, 0.34, 0.32), [0.78, 0.62, 0.48, 1.0]),
        // Shield (left)
        (Vec3::new(-0.36, 0.96, 0.14), Vec3::new(0.10, 0.72, 0.48), [0.58, 0.16, 0.14, 1.0]),
        // Spear (right)
        (Vec3::new(0.36, 1.12, 0.10), Vec3::new(0.06, 1.90, 0.06), [0.46, 0.44, 0.42, 1.0]),
    ]));

    // Simplified single-box LOD 1 mesh (12 triangles)
    let lod1_mesh = meshes.add(build_merged_box_mesh(&[(
        Vec3::new(0.0, 0.85, 0.0),
        Vec3::new(0.56, 1.70, 0.40),
        [0.36, 0.38, 0.46, 1.0],
    )]));

    let lit_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.85,
        metallic: 0.0,
        ..default()
    });
    let unlit_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        ..default()
    });

    commands.insert_resource(SharedSoldierAssets {
        lod0_mesh,
        lod1_mesh,
        lit_mat,
        unlit_mat,
        ground_lit_mat,
        ground_unlit_mat,
    });

    // Low-End First camera: MSAA Off, Tonemapping None, DebandDither Disabled
    let initial_pos = Vec3::new(0.0, 7.5, -13.0);
    let look_target = Vec3::new(0.0, 1.0, 8.0);
    let cam_transform = Transform::from_translation(initial_pos).looking_at(look_target, Vec3::Y);
    let (yaw, pitch, _) = cam_transform.rotation.to_euler(EulerRot::YXZ);

    commands.spawn((
        Camera3d::default(),
        Msaa::Off,
        Tonemapping::None,
        DebandDither::Disabled,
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
                Text::new("EYDORA Prototype A v2 — loading telemetry..."),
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
    assets: Res<SharedSoldierAssets>,
    mut sun_query: Query<&mut DirectionalLight, With<SunLight>>,
    mut windows: Query<&mut Window>,
    mut cam_msaa: Query<&mut Msaa, With<Camera3d>>,
    mut soldier_mats: Query<&mut MeshMaterial3d<StandardMaterial>, (With<SoldierVisual>, Without<GroundPlane>)>,
    mut ground_mats: Query<&mut MeshMaterial3d<StandardMaterial>, (With<GroundPlane>, Without<SoldierVisual>)>,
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

    if keys.just_pressed(KeyCode::F4) {
        state.unlit_mode = !state.unlit_mode;
        let soldier_handle = if state.unlit_mode {
            assets.unlit_mat.clone()
        } else {
            assets.lit_mat.clone()
        };
        let ground_handle = if state.unlit_mode {
            assets.ground_unlit_mat.clone()
        } else {
            assets.ground_lit_mat.clone()
        };
        for mut mat in &mut soldier_mats {
            mat.0 = soldier_handle.clone();
        }
        for mut mat in &mut ground_mats {
            mat.0 = ground_handle.clone();
        }
    }

    if keys.just_pressed(KeyCode::F5) {
        state.msaa_enabled = !state.msaa_enabled;
        for mut msaa in &mut cam_msaa {
            *msaa = if state.msaa_enabled {
                Msaa::Sample4
            } else {
                Msaa::Off
            };
        }
    }

    if keys.just_pressed(KeyCode::F6) {
        state.low_res_mode = !state.low_res_mode;
        for mut window in &mut windows {
            if state.low_res_mode {
                window.resolution.set(960.0, 540.0);
            } else {
                window.resolution.set(
                    state.config.default_window_width,
                    state.config.default_window_height,
                );
            }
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

    let mat_handle = if state.unlit_mode {
        assets.unlit_mat.clone()
    } else {
        assets.lit_mat.clone()
    };

    for (idx, soldier) in state.sim.soldiers.iter().enumerate() {
        let pos = Vec3::from_array(soldier.position);
        commands.spawn((
            Mesh3d(assets.lod0_mesh.clone()),
            MeshMaterial3d(mat_handle.clone()),
            Transform::from_translation(pos),
            SoldierVisual {
                sim_index: idx,
                is_lod1: false,
            },
        ));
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
    assets: Res<SharedSoldierAssets>,
    camera_query: Query<&GlobalTransform, With<Camera3d>>,
    mut soldiers: Query<(&GlobalTransform, &mut SoldierVisual, &mut Mesh3d)>,
) {
    let Ok(cam_tf) = camera_query.get_single() else {
        return;
    };
    let cam_pos = cam_tf.translation();
    let switch_dist_sq = state.config.lod_switch_distance * state.config.lod_switch_distance;
    let lod_enabled = state.config.lod_enabled;

    let mut lod0_count = 0usize;
    let mut lod1_count = 0usize;

    for (soldier_tf, mut visual, mut mesh) in &mut soldiers {
        let dist_sq = cam_pos.distance_squared(soldier_tf.translation());
        let use_lod1 = lod_enabled && dist_sq >= switch_dist_sq;
        if use_lod1 {
            lod1_count += 1;
        } else {
            lod0_count += 1;
        }

        if visual.is_lod1 != use_lod1 {
            visual.is_lod1 = use_lod1;
            mesh.0 = if use_lod1 {
                assets.lod1_mesh.clone()
            } else {
                assets.lod0_mesh.clone()
            };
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

    let sys_mem = format_diag(
        &diagnostics,
        &SystemInformationDiagnosticsPlugin::MEM_USAGE,
    );
    let sys_cpu = format_diag(
        &diagnostics,
        &SystemInformationDiagnosticsPlugin::CPU_USAGE,
    );

    let text_content = format!(
        "EYDORA — Prototype A v2 ({})\n\
         FPS: {:.1}  |  Frame: {:.2} ms  |  {}\n\
         System RAM: {}  |  System CPU: {}\n\
         Units: {} (LOD0: {}, LOD1: {})\n\
         Shadows[F1]: {} | LOD[F2]: {} | VSync[F3]: {} | Light[F4]: {} | MSAA[F5]: {} | Res[F6]: {}\n\
         Keys: [0..4] 0/10/20/40/80 units | WASD+QE move | Arrows/RMB look | Shift fast",
        state.config.profile.as_str(),
        fps,
        frame_ms,
        status,
        sys_mem,
        sys_cpu,
        state.preset.count(),
        state.lod0_visible,
        state.lod1_visible,
        if state.config.shadows_enabled { "ON" } else { "OFF" },
        if state.config.lod_enabled { "ON" } else { "OFF" },
        if state.vsync_enabled { "ON" } else { "OFF" },
        if state.unlit_mode { "UNLIT" } else { "PBR" },
        if state.msaa_enabled { "4x" } else { "OFF" },
        if state.low_res_mode { "960x540" } else { "1280x720" },
    );

    for mut text in &mut hud_query {
        text.0 = text_content.clone();
    }
}
