//! Dynamic 3D equipment meshes for the Hero (weapon, armor, shield visibly reflect equipped items!)
//! plus Stone Colossus 3D battle boss and World Map pine trees.

use bevy::prelude::*;
use eydora_content::items::{ItemDef, ItemRarity};

use crate::build_merged_box_mesh;

/// Builds the Hero's 3D body mesh reflecting the currently equipped Armor (or plain tunic if None).
pub fn build_hero_body_mesh(armor: Option<&ItemDef>) -> Mesh {
    let mut parts = vec![
        // Legs & head always present
        (Vec3::new(0.0, 0.38, 0.0), Vec3::new(0.44, 0.76, 0.30), [0.16, 0.16, 0.18, 1.0]),
        (Vec3::new(0.0, 1.62, 0.0), Vec3::new(0.32, 0.34, 0.32), [0.84, 0.68, 0.54, 1.0]),
    ];

    match armor {
        None => {
            // Plain linen tunic (unarmored)
            parts.push((Vec3::new(0.0, 1.06, 0.0), Vec3::new(0.50, 0.64, 0.32), [0.58, 0.55, 0.48, 1.0]));
        }
        Some(item) => {
            let (cuirass, pauldron, cloak, has_helm) = match (item.id, item.rarity) {
                (10, _) => ([0.48, 0.32, 0.20, 1.0], None, None, false), // Leather vest
                (11, _) => ([0.36, 0.42, 0.28, 1.0], Some([0.46, 0.38, 0.26, 1.0]), None, false), // Gambeson
                (12, _) => ([0.56, 0.58, 0.64, 1.0], Some([0.66, 0.68, 0.72, 1.0]), Some([0.52, 0.16, 0.16, 1.0]), true), // Chainmail
                (13, _) | (_, ItemRarity::Rare) => (
                    [0.20, 0.42, 0.78, 1.0],
                    Some([0.92, 0.76, 0.24, 1.0]),
                    Some([0.76, 0.14, 0.14, 1.0]),
                    true,
                ), // Solis Knight Plate
                (14, _) | (_, ItemRarity::Epic) => (
                    [0.18, 0.16, 0.20, 1.0],
                    Some([0.78, 0.18, 0.18, 1.0]),
                    Some([0.32, 0.08, 0.10, 1.0]),
                    true,
                ), // Dominion Blacksteel
                (15, _) | (_, ItemRarity::Legendary) => (
                    [0.92, 0.78, 0.26, 1.0],
                    Some([0.28, 0.92, 1.0, 1.0]),
                    Some([0.16, 0.46, 0.92, 1.0]),
                    true,
                ), // Aegis of the Fallen God
                _ => ([0.42, 0.44, 0.48, 1.0], Some([0.55, 0.56, 0.60, 1.0]), None, false),
            };

            parts.push((Vec3::new(0.0, 1.08, 0.0), Vec3::new(0.60, 0.68, 0.38), cuirass));
            if let Some(pcol) = pauldron {
                parts.push((Vec3::new(0.0, 1.38, 0.0), Vec3::new(0.80, 0.20, 0.42), pcol));
            }
            if let Some(ccol) = cloak {
                parts.push((Vec3::new(0.0, 0.96, -0.24), Vec3::new(0.50, 0.92, 0.08), ccol));
            }
            if has_helm {
                let helm_col = pauldron.unwrap_or(cuirass);
                parts.push((Vec3::new(0.0, 1.76, 0.0), Vec3::new(0.38, 0.20, 0.38), helm_col));
                parts.push((Vec3::new(0.0, 1.92, -0.04), Vec3::new(0.10, 0.22, 0.36), [0.92, 0.22, 0.18, 1.0]));
            }
        }
    }

    build_merged_box_mesh(&parts)
}

/// Builds the Hero's 3D sword mesh reflecting the currently equipped Weapon (or None if unequipped).
pub fn build_hero_sword_mesh(weapon: Option<&ItemDef>, storm_shard_forged: bool) -> Option<Mesh> {
    let item = weapon?;
    let (blade_len, blade_w, blade_col, guard_col) = if storm_shard_forged {
        (1.30, 0.14, [0.24, 0.94, 1.0, 1.0], [0.95, 0.84, 0.30, 1.0])
    } else {
        match (item.id, item.rarity) {
            (1, _) => (0.85, 0.08, [0.48, 0.36, 0.30, 1.0], [0.34, 0.28, 0.24, 1.0]), // Rusty short sword
            (2, _) => (1.08, 0.09, [0.78, 0.82, 0.86, 1.0], [0.72, 0.58, 0.22, 1.0]), // Solis iron blade
            (3, _) => (1.20, 0.12, [0.84, 0.88, 0.92, 1.0], [0.64, 0.64, 0.68, 1.0]), // Broadsword
            (4, _) => (1.16, 0.18, [0.42, 0.26, 0.26, 1.0], [0.24, 0.22, 0.24, 1.0]), // Dominion cleaver
            (5, _) | (_, ItemRarity::Rare) => (1.26, 0.11, [0.42, 0.78, 1.0, 1.0], [0.86, 0.72, 0.24, 1.0]), // Runed saber
            (6, _) | (_, ItemRarity::Epic) => (1.36, 0.13, [1.0, 0.78, 0.22, 1.0], [0.96, 0.42, 0.14, 1.0]), // Sunforged longsword
            (7, _) | (_, ItemRarity::Legendary) => (1.52, 0.16, [0.32, 0.96, 1.0, 1.0], [0.98, 0.84, 0.26, 1.0]), // Tempest greatsword
            _ => (1.10, 0.10, [0.82, 0.86, 0.90, 1.0], [0.78, 0.64, 0.24, 1.0]),
        }
    };

    Some(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.0, 0.12), Vec3::new(0.08, 0.08, 0.26), [0.34, 0.22, 0.14, 1.0]),
        (Vec3::new(0.0, 0.0, 0.26), Vec3::new(0.32, 0.09, 0.08), guard_col),
        (
            Vec3::new(0.0, 0.0, 0.28 + blade_len * 0.5),
            Vec3::new(blade_w, 0.055, blade_len),
            blade_col,
        ),
    ]))
}

/// Builds the Hero's 3D shield mesh reflecting the currently equipped Shield (or None if unequipped).
pub fn build_hero_shield_mesh(shield: Option<&ItemDef>) -> Option<Mesh> {
    let item = shield?;
    let (w, h, main_col, trim_col) = match (item.id, item.rarity) {
        (20, _) => (0.44, 0.48, [0.54, 0.36, 0.20, 1.0], [0.46, 0.46, 0.50, 1.0]), // Wooden buckler
        (21, _) => (0.56, 0.78, [0.56, 0.58, 0.64, 1.0], [0.76, 0.62, 0.22, 1.0]), // Iron kite shield
        (22, _) | (_, ItemRarity::Rare) => (0.68, 1.02, [0.18, 0.40, 0.78, 1.0], [0.94, 0.78, 0.26, 1.0]), // Solis tower shield
        (23, _) | (_, ItemRarity::Epic) | (_, ItemRarity::Legendary) => {
            (0.74, 1.08, [0.20, 0.24, 0.44, 1.0], [0.28, 0.92, 1.0, 1.0])
        } // Stormward bulwark
        _ => (0.56, 0.76, [0.64, 0.20, 0.18, 1.0], [0.88, 0.72, 0.24, 1.0]),
    };

    Some(build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.0, 0.0), Vec3::new(w, h, 0.10), main_col),
        (Vec3::new(0.0, 0.0, 0.05), Vec3::new(w * 0.45, h * 0.48, 0.06), trim_col),
    ]))
}

/// Towering 4.4m tall 3D Stone Colossus boss for Tactical Battle!
pub fn build_colossus_battle_mesh() -> Mesh {
    build_merged_box_mesh(&[
        // Massive stone legs
        (Vec3::new(-0.55, 0.75, 0.0), Vec3::new(0.75, 1.50, 0.75), [0.38, 0.36, 0.33, 1.0]),
        (Vec3::new(0.55, 0.75, 0.0), Vec3::new(0.75, 1.50, 0.75), [0.38, 0.36, 0.33, 1.0]),
        // Huge rocky torso
        (Vec3::new(0.0, 2.35, 0.0), Vec3::new(2.20, 1.75, 1.35), [0.46, 0.44, 0.40, 1.0]),
        // Glowing emerald Earth Shard core in chest
        (Vec3::new(0.0, 2.40, 0.72), Vec3::new(0.72, 0.72, 0.22), [0.24, 0.96, 0.48, 1.0]),
        // Mossy shoulder boulders
        (Vec3::new(-1.35, 2.95, 0.0), Vec3::new(0.95, 0.90, 0.95), [0.34, 0.44, 0.30, 1.0]),
        (Vec3::new(1.35, 2.95, 0.0), Vec3::new(0.95, 0.90, 0.95), [0.34, 0.44, 0.30, 1.0]),
        // Crushing stone arms / fists
        (Vec3::new(-1.45, 1.70, 0.35), Vec3::new(0.72, 1.65, 0.72), [0.42, 0.40, 0.36, 1.0]),
        (Vec3::new(1.45, 1.70, 0.35), Vec3::new(0.72, 1.65, 0.72), [0.42, 0.40, 0.36, 1.0]),
        // Stone head with glowing emerald eyes
        (Vec3::new(0.0, 3.65, 0.05), Vec3::new(1.05, 0.95, 0.95), [0.36, 0.35, 0.32, 1.0]),
        (Vec3::new(0.0, 3.70, 0.56), Vec3::new(0.62, 0.18, 0.10), [0.32, 1.0, 0.52, 1.0]),
    ])
}

/// Low-poly stylized pine tree for World Map forests.
pub fn build_pine_tree_mesh() -> Mesh {
    build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.45, 0.0), Vec3::new(0.28, 0.9, 0.28), [0.36, 0.24, 0.14, 1.0]),
        (Vec3::new(0.0, 1.25, 0.0), Vec3::new(1.25, 0.95, 1.25), [0.14, 0.32, 0.16, 1.0]),
        (Vec3::new(0.0, 2.05, 0.0), Vec3::new(0.85, 0.85, 0.85), [0.18, 0.38, 0.18, 1.0]),
        (Vec3::new(0.0, 2.65, 0.0), Vec3::new(0.42, 0.55, 0.42), [0.22, 0.44, 0.22, 1.0]),
    ])
}

/// Helper: appends a segmented low-poly road between two XZ world coordinates.
fn push_road(parts: &mut Vec<(Vec3, Vec3, [f32; 4])>, a: [f32; 2], b: [f32; 2], width: f32) {
    let dx = b[0] - a[0];
    let dz = b[1] - a[1];
    let dist = dx.hypot(dz);
    let steps = (dist / 1.35).ceil().max(2.0) as usize;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = a[0] + dx * t;
        let z = a[1] + dz * t;
        // Slight organic wobble
        let wobble = (t * std::f32::consts::PI * 2.0).sin() * 0.22;
        let col = if i % 2 == 0 {
            [0.56, 0.47, 0.32, 1.0]
        } else {
            [0.52, 0.43, 0.29, 1.0]
        };
        parts.push((
            Vec3::new(x + wobble * 0.4, 0.015, z + wobble * 0.4),
            Vec3::new(width, 0.05, width),
            col,
        ));
    }
}

/// Rich low-poly World Map terrain with hills, winding Great Divide river,
/// Sunken Lake, stone bridges, and trade roads (1 merged draw call!).
pub fn build_world_ground_mesh(world_half_x: f32, world_half_z: f32) -> Mesh {
    let mut parts: Vec<(Vec3, Vec3, [f32; 4])> = Vec::new();

    // Base continental slabs: Kingdom of Solis (green) vs Iron Dominion (ashlands)
    parts.push((
        Vec3::new(-world_half_x * 0.52, -0.30, 0.0),
        Vec3::new(world_half_x * 1.18, 0.42, world_half_z * 2.45),
        [0.24, 0.39, 0.20, 1.0],
    ));
    parts.push((
        Vec3::new(world_half_x * 0.54, -0.30, 0.0),
        Vec3::new(world_half_x * 1.16, 0.42, world_half_z * 2.45),
        [0.33, 0.29, 0.24, 1.0],
    ));

    // Sunlit Solis meadows & fertile patches
    for &(x, z, sx, sz, col) in &[
        (-18.0, -5.0, 11.0, 9.0, [0.28, 0.44, 0.23, 1.0]),
        (-13.0, 3.0, 9.0, 8.0, [0.27, 0.43, 0.22, 1.0]),
        (-22.0, 9.0, 10.0, 9.0, [0.22, 0.36, 0.19, 1.0]),
        (-8.0, -12.0, 9.5, 7.5, [0.30, 0.46, 0.24, 1.0]),
        // Iron Dominion volcanic plateaus
        (20.0, 10.0, 12.0, 9.0, [0.28, 0.24, 0.21, 1.0]),
        (17.0, -13.0, 11.0, 9.0, [0.36, 0.25, 0.20, 1.0]),
        (13.0, 2.0, 9.0, 8.0, [0.30, 0.27, 0.23, 1.0]),
    ] {
        parts.push((Vec3::new(x, -0.08, z), Vec3::new(sx, 0.08, sz), col));
    }

    // Gentle low-poly hills around the edges for depth & silhouette
    for &(x, z, sx, h, sz, col) in &[
        (-29.0, -16.0, 7.5, 1.4, 6.5, [0.21, 0.34, 0.18, 1.0]),
        (-28.0, 17.0, 8.0, 1.6, 6.0, [0.20, 0.33, 0.19, 1.0]),
        (-15.0, -19.5, 9.0, 1.2, 5.0, [0.24, 0.37, 0.20, 1.0]),
        (28.5, -17.0, 8.0, 1.8, 6.5, [0.26, 0.22, 0.20, 1.0]),
        (29.0, 16.5, 8.5, 2.0, 7.0, [0.25, 0.22, 0.20, 1.0]),
        (7.0, -19.0, 8.0, 1.3, 5.0, [0.30, 0.27, 0.23, 1.0]),
    ] {
        parts.push((Vec3::new(x, h * 0.4 - 0.1, z), Vec3::new(sx, h, sz), col));
    }

    // Winding Great Divide River (sandy banks + bright water segments)
    let river_segs = 32;
    for i in 0..=river_segs {
        let t = i as f32 / river_segs as f32;
        let z = -world_half_z * 1.1 + t * (world_half_z * 2.2);
        let x = 1.6 + (z * 0.14).sin() * 2.1;
        // Sandy bank
        parts.push((
            Vec3::new(x, -0.08, z),
            Vec3::new(3.5, 0.12, 2.2),
            [0.44, 0.40, 0.30, 1.0],
        ));
        // Water channel
        let wcol = if i % 2 == 0 {
            [0.16, 0.46, 0.70, 1.0]
        } else {
            [0.19, 0.50, 0.74, 1.0]
        };
        parts.push((Vec3::new(x, -0.02, z), Vec3::new(2.2, 0.10, 2.2), wcol));
    }

    // Sunken Lake surrounding the Sunken Sanctum [-10.0, 14.5]
    parts.push((
        Vec3::new(-10.0, -0.06, 14.5),
        Vec3::new(7.4, 0.10, 6.2),
        [0.40, 0.42, 0.34, 1.0],
    ));
    parts.push((
        Vec3::new(-10.0, -0.01, 14.5),
        Vec3::new(6.2, 0.08, 5.0),
        [0.14, 0.48, 0.68, 1.0],
    ));

    // Trade Roads connecting major settlements
    push_road(&mut parts, [-18.0, -5.0], [-7.5, -12.0], 1.15); // Solhaven -> Oakhaven
    push_road(&mut parts, [-18.0, -5.0], [-13.0, 3.0], 1.15); // Solhaven -> Honeyford
    push_road(&mut parts, [-13.0, 3.0], [-23.0, 11.0], 1.05); // Honeyford -> Aurenport
    push_road(&mut parts, [-13.0, 3.0], [-4.0, 6.0], 1.15); // Honeyford -> Dawn Fort
    push_road(&mut parts, [-4.0, 6.0], [11.0, 2.0], 1.20); // Dawn Fort -> Ashen Keep (main bridge!)
    push_road(&mut parts, [11.0, 2.0], [22.0, 10.0], 1.15); // Ashen Keep -> Ironhold
    push_road(&mut parts, [11.0, 2.0], [19.0, -6.0], 1.05); // Ashen Keep -> Rustvale
    push_road(&mut parts, [-7.5, -12.0], [19.0, -6.0], 0.95); // Southern frontier road

    // Two Stone Bridges over the Great Divide River
    for &(bz, bw) in &[(4.2_f32, 3.6_f32), (-9.2_f32, 3.2_f32)] {
        let bx = 1.6 + (bz * 0.14).sin() * 2.1;
        parts.push((
            Vec3::new(bx, 0.08, bz),
            Vec3::new(bw, 0.16, 1.9),
            [0.58, 0.55, 0.50, 1.0],
        ));
        // Stone railings
        parts.push((
            Vec3::new(bx, 0.24, bz - 0.85),
            Vec3::new(bw, 0.22, 0.20),
            [0.46, 0.44, 0.40, 1.0],
        ));
        parts.push((
            Vec3::new(bx, 0.24, bz + 0.85),
            Vec3::new(bw, 0.22, 0.20),
            [0.46, 0.44, 0.40, 1.0],
        ));
    }

    build_merged_box_mesh(&parts)
}

/// Rich low-poly Tactical Battlefield terrain with dirt clash zone, trampled road,
/// and perimeter boulders (1 single merged draw call!).
pub fn build_battle_ground_mesh(field_half: f32) -> Mesh {
    let mut parts: Vec<(Vec3, Vec3, [f32; 4])> = vec![
        // Grassy battlefield floor
        (
            Vec3::new(0.0, -0.25, 0.0),
            Vec3::new(field_half * 2.4, 0.5, field_half * 2.4),
            [0.24, 0.34, 0.20, 1.0],
        ),
        // Central trampled dirt clash zone
        (
            Vec3::new(0.0, 0.01, 0.0),
            Vec3::new(field_half * 0.95, 0.04, field_half * 0.85),
            [0.34, 0.30, 0.22, 1.0],
        ),
        // Crossroad track
        (
            Vec3::new(0.0, 0.015, 0.0),
            Vec3::new(field_half * 2.1, 0.03, 3.2),
            [0.40, 0.35, 0.25, 1.0],
        ),
    ];

    // Perimeter boulders and rocky outcrops for framing
    let edge = field_half + 1.8;
    for i in 0..16 {
        let ang = (i as f32 / 16.0) * std::f32::consts::TAU + 0.2;
        let x = ang.cos() * edge;
        let z = ang.sin() * edge;
        let h = 0.8 + ((i * 7) % 4) as f32 * 0.45;
        let w = 1.4 + ((i * 5) % 3) as f32 * 0.65;
        parts.push((
            Vec3::new(x, h * 0.45, z),
            Vec3::new(w, h, w * 0.85),
            [0.38, 0.37, 0.35, 1.0],
        ));
    }

    build_merged_box_mesh(&parts)
}

/// Crescent sword slash arc in the XZ plane for melee & Storm Dash VFX.
pub fn build_slash_arc_mesh(color: [f32; 4]) -> Mesh {
    let mut parts = Vec::new();
    let segs = 7;
    let radius = 1.38;
    for i in 0..segs {
        let t = i as f32 / (segs - 1) as f32;
        let ang = -0.95 + t * 1.90; // ~110 degrees arc in front (+Z)
        let x = ang.sin() * radius;
        let z = ang.cos() * radius;
        let thickness = 0.16 + (1.0 - (t - 0.5).abs() * 2.0) * 0.24;
        parts.push((
            Vec3::new(x, 0.0, z),
            Vec3::new(0.36, 0.06, thickness),
            color,
        ));
    }
    build_merged_box_mesh(&parts)
}

/// Small crisp spark cube for hit/block/parry/magic bursts.
pub fn build_spark_mesh() -> Mesh {
    build_merged_box_mesh(&[(
        Vec3::ZERO,
        Vec3::new(0.14, 0.14, 0.14),
        [1.0, 1.0, 1.0, 1.0],
    )])
}
