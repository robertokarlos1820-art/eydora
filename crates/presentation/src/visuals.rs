//! Dynamic 3D equipment meshes for the Hero (weapon, armor, shield visibly reflect equipped items!)
//! plus Stone Colossus 3D battle boss and World Map pine trees.

use bevy::{
    prelude::*,
    render::{
        mesh::{Indices, PrimitiveTopology},
        render_asset::RenderAssetUsages,
    },
};
use eydora_content::items::{ItemDef, ItemRarity};
use eydora_simulation::world_map::{
    world_river_x, world_terrain_height, BattleBiome, PoiKind, WORLD_BRIDGE_ZS,
};

use crate::build_merged_box_mesh;

/// Builds the Hero's upper 3D body mesh (torso, pauldrons, cloak, helm) without legs
/// so articulated Left & Right Legs can genuinely stride forward and backward!
pub fn build_hero_body_mesh(armor: Option<&ItemDef>) -> Mesh {
    let mut parts = vec![
        // Head always present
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

/// Distance from point `p` to line segment `a..b` in XZ plane.
fn dist_to_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let vx = b[0] - a[0];
    let vz = b[1] - a[1];
    let wx = p[0] - a[0];
    let wz = p[1] - a[1];
    let len_sq = vx * vx + vz * vz;
    if len_sq < 1e-5 {
        return wx.hypot(wz);
    }
    let t = ((wx * vx + wz * vz) / len_sq).clamp(0.0, 1.0);
    let cx = a[0] + vx * t;
    let cz = a[1] + vz * t;
    (p[0] - cx).hypot(p[1] - cz)
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Articulated Hero leg mesh pivoted at hip (y = 0 at hip, extends down to boot at -0.76).
pub fn build_hero_leg_mesh() -> Mesh {
    build_merged_box_mesh(&[
        (Vec3::new(0.0, -0.22, 0.0), Vec3::new(0.18, 0.44, 0.22), [0.22, 0.20, 0.22, 1.0]),
        (Vec3::new(0.0, -0.56, 0.03), Vec3::new(0.20, 0.32, 0.28), [0.32, 0.22, 0.14, 1.0]),
    ])
}

/// Smooth, UV-mapped, vertex-shaded 96x64 heightfield World Map matching `world_terrain_height(x, z)`.
/// Expanded 152x104 Exile Lands continent with alpine snow ridges, winding river gorge, 3 stone bridges,
/// and organically blended trade roads!
pub fn build_world_ground_mesh(world_half_x: f32, world_half_z: f32) -> Mesh {
    let cols = 96usize;
    let rows = 64usize;
    let ext_x = world_half_x + 18.0;
    let ext_z = world_half_z + 16.0;

    let roads: [([f32; 2], [f32; 2]); 9] = [
        ([-42.0, -11.0], [-18.0, -27.0]), // Solhaven -> Oakhaven
        ([-42.0, -11.0], [-29.0, 7.0]),   // Solhaven -> Honeyford
        ([-29.0, 7.0], [-52.0, 25.0]),    // Honeyford -> Aurenport
        ([-29.0, 7.0], [-10.0, 13.0]),    // Honeyford -> Dawn Fort
        ([-10.0, 13.0], [24.0, 5.0]),     // Dawn Fort -> Ashen Keep (central bridge!)
        ([24.0, 5.0], [48.0, 22.0]),      // Ashen Keep -> Ironhold
        ([24.0, 5.0], [43.0, -14.0]),     // Ashen Keep -> Rustvale
        ([-18.0, -27.0], [43.0, -14.0]),  // Southern bridge road
        ([-10.0, 13.0], [27.0, 34.0]),    // Northern bridge road
    ];

    let mut grid_pos = vec![Vec3::ZERO; (cols + 1) * (rows + 1)];
    for r in 0..=rows {
        let tz = r as f32 / rows as f32;
        let z = -ext_z + tz * ext_z * 2.0;
        for c in 0..=cols {
            let tx = c as f32 / cols as f32;
            let x = -ext_x + tx * ext_x * 2.0;
            let y = world_terrain_height(x, z);
            grid_pos[r * (cols + 1) + c] = Vec3::new(x, y, z);
        }
    }

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let mut push_tri = |a: Vec3, b: Vec3, c: Vec3, force_col: Option<[f32; 3]>| {
        let n = (b - a).cross(c - a).normalize_or_zero();
        let n = if n.y < 0.0 { -n } else { n };
        let base_idx = positions.len() as u32;
        for p in [a, b, c] {
            let base = if let Some(fc) = force_col {
                fc
            } else {
                let river_x = world_river_x(p.z);
                let east_blend = ((p.x - river_x + 7.0) / 14.0).clamp(0.0, 1.0);
                let solis_col = [0.39, 0.48, 0.23];
                let dom_col = [0.50, 0.41, 0.30];
                let mut col = lerp3(solis_col, dom_col, east_blend);

                let var = ((p.x * 0.11).sin() * (p.z * 0.12).cos()) * 0.05;
                col = [col[0] + var, col[1] + var, col[2] + var * 0.5];

                if p.y < 0.05 {
                    let shore = ((-p.y + 0.05) / 0.45).clamp(0.0, 1.0);
                    col = lerp3(col, [0.68, 0.60, 0.42], shore);
                }
                let mut min_road = 99.0_f32;
                for (ra, rb) in roads {
                    min_road = min_road.min(dist_to_segment([p.x, p.z], ra, rb));
                }
                if min_road < 1.85 && p.y > -0.18 {
                    let rt = (1.0 - min_road / 1.85).clamp(0.0, 1.0);
                    col = lerp3(col, [0.72, 0.62, 0.43], rt * 0.88);
                }
                if p.y > 2.2 {
                    let rock_t = ((p.y - 2.2) / 2.2).clamp(0.0, 1.0);
                    col = lerp3(col, [0.50, 0.46, 0.40], rock_t);
                }
                if p.y > 5.2 {
                    let snow_t = ((p.y - 5.2) / 2.4).clamp(0.0, 1.0);
                    col = lerp3(col, [0.90, 0.93, 0.96], snow_t);
                }
                col
            };
            positions.push([p.x, p.y, p.z]);
            normals.push([n.x, n.y, n.z]);
            uvs.push([p.x * 0.11, p.z * 0.11]);
            colors.push([
                base[0].clamp(0.0, 1.0),
                base[1].clamp(0.0, 1.0),
                base[2].clamp(0.0, 1.0),
                1.0,
            ]);
        }
        indices.extend_from_slice(&[base_idx, base_idx + 1, base_idx + 2]);
    };

    for r in 0..rows {
        for c in 0..cols {
            let p00 = grid_pos[r * (cols + 1) + c];
            let p10 = grid_pos[r * (cols + 1) + c + 1];
            let p01 = grid_pos[(r + 1) * (cols + 1) + c];
            let p11 = grid_pos[(r + 1) * (cols + 1) + c + 1];
            push_tri(p00, p01, p10, None);
            push_tri(p10, p01, p11, None);
        }
    }

    // Recessed slate-teal water plane at y = -0.22 filling the river gorge & Sunken Lake
    let water_y = -0.22;
    let w_col = Some([0.18, 0.44, 0.58]);
    let w00 = Vec3::new(-ext_x, water_y, -ext_z);
    let w10 = Vec3::new(ext_x, water_y, -ext_z);
    let w01 = Vec3::new(-ext_x, water_y, ext_z);
    let w11 = Vec3::new(ext_x, water_y, ext_z);
    push_tri(w00, w01, w10, w_col);
    push_tri(w10, w01, w11, w_col);

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// Smooth, UV-mapped Warband-style Tactical Battlefield heightfield MATCHED TO THE WORLD MAP BIOME
/// where the battle started (Solis Plains, River Ford, Volcanic Ashlands, Alpine Snow, Ancient Ruins)!
pub fn build_battle_ground_mesh_for_biome(field_half: f32, biome: BattleBiome) -> Mesh {
    let segs = 44usize;
    let ext = field_half + 18.0;
    let mut grid = vec![Vec3::ZERO; (segs + 1) * (segs + 1)];
    for r in 0..=segs {
        let z = -ext + (r as f32 / segs as f32) * ext * 2.0;
        for c in 0..=segs {
            let x = -ext + (c as f32 / segs as f32) * ext * 2.0;
            let dist = x.hypot(z);
            let outer = (dist - (field_half - 1.0)).max(0.0) / 14.0;
            let mut h = outer * outer * 4.2 * (0.65 + 0.35 * (x * 0.25).sin() * (z * 0.22).cos());
            if biome == BattleBiome::RiverFord {
                let d_stream = (x - (z * 0.18).sin() * 4.5).abs();
                if d_stream < 4.5 {
                    h -= (1.0 - d_stream / 4.5) * 0.32;
                }
            }
            grid[r * (segs + 1) + c] = Vec3::new(x, h, z);
        }
    }

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let (base_col, center_col, hill_col) = match biome {
        BattleBiome::SolisPlains => ([0.36, 0.44, 0.21], [0.49, 0.41, 0.28], [0.43, 0.42, 0.32]),
        BattleBiome::RiverFord => ([0.38, 0.45, 0.24], [0.64, 0.56, 0.38], [0.46, 0.44, 0.35]),
        BattleBiome::VolcanicAshlands => ([0.32, 0.27, 0.24], [0.40, 0.30, 0.24], [0.24, 0.20, 0.20]),
        BattleBiome::AlpineSnow => ([0.78, 0.83, 0.88], [0.62, 0.67, 0.72], [0.88, 0.92, 0.96]),
        BattleBiome::AncientRuins => ([0.44, 0.46, 0.34], [0.66, 0.63, 0.54], [0.54, 0.50, 0.42]),
    };

    let mut push_tri = |a: Vec3, b: Vec3, c: Vec3| {
        let n = (b - a).cross(c - a).normalize_or_zero();
        let n = if n.y < 0.0 { -n } else { n };
        let base_idx = positions.len() as u32;
        for p in [a, b, c] {
            let center_t = (1.0 - p.x.hypot(p.z) / (field_half * 0.65)).clamp(0.0, 1.0);
            let road_t = (1.0 - p.z.abs() / 2.6).clamp(0.0, 1.0);
            let mut col = lerp3(base_col, center_col, (center_t * 0.55).max(road_t * 0.72));
            if biome == BattleBiome::RiverFord && p.y < -0.08 {
                let wt = ((-p.y - 0.08) / 0.20).clamp(0.0, 1.0);
                col = lerp3(col, [0.22, 0.52, 0.66], wt);
            }
            if biome == BattleBiome::VolcanicAshlands && p.y > 1.8 {
                let lava_t = ((p.y - 1.8) / 2.0).clamp(0.0, 1.0) * 0.35;
                col = lerp3(col, [0.95, 0.36, 0.10], lava_t);
            }
            if p.y > 0.65 {
                let hill_t = ((p.y - 0.65) / 2.2).clamp(0.0, 1.0);
                col = lerp3(col, hill_col, hill_t);
            }
            positions.push([p.x, p.y, p.z]);
            normals.push([n.x, n.y, n.z]);
            uvs.push([p.x * 0.24, p.z * 0.24]);
            colors.push([col[0].clamp(0.0, 1.0), col[1].clamp(0.0, 1.0), col[2].clamp(0.0, 1.0), 1.0]);
        }
        indices.extend_from_slice(&[base_idx, base_idx + 1, base_idx + 2]);
    };

    for r in 0..segs {
        for c in 0..segs {
            let p00 = grid[r * (segs + 1) + c];
            let p10 = grid[r * (segs + 1) + c + 1];
            let p01 = grid[(r + 1) * (segs + 1) + c];
            let p11 = grid[(r + 1) * (segs + 1) + c + 1];
            push_tri(p00, p01, p10);
            push_tri(p10, p01, p11);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

pub fn build_battle_ground_mesh(field_half: f32) -> Mesh {
    build_battle_ground_mesh_for_biome(field_half, BattleBiome::SolisPlains)
}

/// Soft directional cast shadow projected along the sunlight angle (0.0 ms shadow-map cost!).
pub fn build_shadow_disc_mesh(radius: f32) -> Mesh {
    let sides = 10usize;
    let mut positions = Vec::with_capacity(sides + 1);
    let mut normals = Vec::with_capacity(sides + 1);
    let mut colors = Vec::with_capacity(sides + 1);
    let mut indices = Vec::with_capacity(sides * 3);

    // Offset slightly opposite sunlight (-0.35, -0.28) so shadows visibly stretch away from the sun!
    let ox = -radius * 0.42;
    let oz = -radius * 0.34;
    positions.push([ox, 0.04, oz]);
    normals.push([0.0, 1.0, 0.0]);
    colors.push([0.04, 0.05, 0.08, 0.62]);

    for i in 0..sides {
        let ang = (i as f32 / sides as f32) * std::f32::consts::TAU;
        positions.push([
            ox + ang.cos() * radius * 1.32,
            0.04,
            oz + ang.sin() * radius * 0.95,
        ]);
        normals.push([0.0, 1.0, 0.0]);
        colors.push([0.04, 0.05, 0.08, 0.08]);
    }
    for i in 0..sides {
        let next = if i + 1 == sides { 1 } else { i + 2 };
        indices.extend_from_slice(&[0u32, next as u32, (i + 1) as u32]);
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// Classical Titan Quest weathered limestone ruined column for sanctums & battlefields.
pub fn build_ruined_column_mesh() -> Mesh {
    build_merged_box_mesh(&[
        (Vec3::new(0.0, 0.20, 0.0), Vec3::new(1.15, 0.40, 1.15), [0.64, 0.59, 0.49, 1.0]),
        (Vec3::new(0.0, 1.45, 0.0), Vec3::new(0.76, 2.15, 0.76), [0.74, 0.69, 0.58, 1.0]),
        (Vec3::new(0.0, 2.68, 0.0), Vec3::new(1.05, 0.34, 1.05), [0.68, 0.63, 0.52, 1.0]),
    ])
}

/// Multi-layered 3D Siege Fortress styled uniquely per faction:
/// Solis White-Marble & Royal-Blue Acropolis vs Iron Dominion Black-Basalt & Crimson Citadel!
pub fn build_siege_fortress_mesh(is_solis: bool) -> Mesh {
    let (stone, dark_stone, banner, fire) = if is_solis {
        (
            [0.82, 0.79, 0.72, 1.0],
            [0.64, 0.60, 0.54, 1.0],
            [0.18, 0.46, 0.86, 1.0],
            [0.98, 0.84, 0.30, 1.0],
        )
    } else {
        (
            [0.44, 0.42, 0.40, 1.0],
            [0.26, 0.24, 0.26, 1.0],
            [0.84, 0.16, 0.16, 1.0],
            [1.0, 0.52, 0.12, 1.0],
        )
    };
    let wood = [0.36, 0.22, 0.12, 1.0];

    let mut parts = vec![
        // Outer curtain walls leaving a breached central gate
        (Vec3::new(-11.5, 2.2, 0.0), Vec3::new(15.0, 4.4, 2.5), stone),
        (Vec3::new(11.5, 2.2, 0.0), Vec3::new(15.0, 4.4, 2.5), stone),
        // Gatehouse archway & heavy lintel
        (Vec3::new(0.0, 4.3, 0.0), Vec3::new(8.4, 1.6, 2.9), dark_stone),
        // Splintered gate doors pushed inward
        (Vec3::new(-3.6, 1.6, 1.3), Vec3::new(0.45, 3.2, 2.2), wood),
        (Vec3::new(3.6, 1.6, 1.3), Vec3::new(0.45, 3.2, 2.2), wood),
        // Two inner gatehouse flanking towers
        (Vec3::new(-4.8, 3.6, -0.2), Vec3::new(3.0, 7.2, 3.4), dark_stone),
        (Vec3::new(4.8, 3.6, -0.2), Vec3::new(3.0, 7.2, 3.4), dark_stone),
        // Two outer corner bastion towers
        (Vec3::new(-18.8, 3.8, -0.4), Vec3::new(3.6, 7.6, 3.6), dark_stone),
        (Vec3::new(18.8, 3.8, -0.4), Vec3::new(3.6, 7.6, 3.6), dark_stone),
        // Inner courtyard side walls (enclosing the fortress bailey!)
        (Vec3::new(-18.8, 2.4, 8.0), Vec3::new(2.2, 4.8, 16.0), stone),
        (Vec3::new(18.8, 2.4, 8.0), Vec3::new(2.2, 4.8, 16.0), stone),
        // Towering Central Citadel Keep rising behind the courtyard!
        (Vec3::new(0.0, 4.4, 14.5), Vec3::new(12.0, 8.8, 8.0), dark_stone),
        (Vec3::new(0.0, 9.6, 14.5), Vec3::new(6.8, 3.8, 5.4), stone),
        (Vec3::new(-6.2, 5.8, 11.2), Vec3::new(2.6, 11.6, 2.6), dark_stone),
        (Vec3::new(6.2, 5.8, 11.2), Vec3::new(2.6, 11.6, 2.6), dark_stone),
        // Crimson Dominion banners on gatehouse & keep
        (Vec3::new(-4.8, 4.8, -2.0), Vec3::new(1.1, 2.6, 0.12), banner),
        (Vec3::new(4.8, 4.8, -2.0), Vec3::new(1.1, 2.6, 0.12), banner),
        (Vec3::new(0.0, 7.2, 10.3), Vec3::new(2.0, 4.2, 0.15), banner),
        // Flaming iron braziers flanking the gatehouse
        (Vec3::new(-4.6, 0.7, -2.4), Vec3::new(0.75, 1.4, 0.75), dark_stone),
        (Vec3::new(-4.6, 1.65, -2.4), Vec3::new(0.65, 0.65, 0.65), fire),
        (Vec3::new(4.6, 0.7, -2.4), Vec3::new(0.75, 1.4, 0.75), dark_stone),
        (Vec3::new(4.6, 1.65, -2.4), Vec3::new(0.65, 0.65, 0.65), fire),
    ];

    // Crenellations / merlons along top of both outer curtain walls
    for i in 0..7 {
        let x = -17.0 + i as f32 * 1.9;
        parts.push((Vec3::new(x, 4.8, -0.95), Vec3::new(1.0, 0.85, 0.55), dark_stone));
        parts.push((Vec3::new(-x, 4.8, -0.95), Vec3::new(1.0, 0.85, 0.55), dark_stone));
    }

    build_merged_box_mesh(&parts)
}

pub fn build_siege_wall_mesh() -> Mesh {
    build_siege_fortress_mesh(false)
}

/// Interactive Titan Quest World Map Shrine / Treasure Ruins landmark mesh!
pub fn build_poi_mesh(kind: PoiKind) -> Mesh {
    match kind {
        PoiKind::HealingFont => build_merged_box_mesh(&[
            (Vec3::new(0.0, 0.25, 0.0), Vec3::new(2.2, 0.5, 2.2), [0.80, 0.77, 0.70, 1.0]),
            (Vec3::new(0.0, 0.60, 0.0), Vec3::new(1.6, 0.24, 1.6), [0.22, 0.94, 0.78, 1.0]),
            (Vec3::new(0.0, 1.45, 0.0), Vec3::new(0.45, 1.5, 0.45), [0.86, 0.83, 0.76, 1.0]),
            (Vec3::new(0.0, 2.35, 0.0), Vec3::new(0.65, 0.45, 0.65), [0.30, 1.0, 0.85, 1.0]),
        ]),
        PoiKind::ExperienceShrine => build_merged_box_mesh(&[
            (Vec3::new(0.0, 0.22, 0.0), Vec3::new(1.8, 0.44, 1.8), [0.64, 0.60, 0.52, 1.0]),
            (Vec3::new(0.0, 1.55, 0.0), Vec3::new(0.75, 2.3, 0.75), [0.78, 0.74, 0.64, 1.0]),
            (Vec3::new(0.0, 3.05, 0.0), Vec3::new(0.55, 0.75, 0.55), [1.0, 0.84, 0.24, 1.0]),
        ]),
        PoiKind::TreasureRuins => build_merged_box_mesh(&[
            (Vec3::new(-0.9, 1.1, 0.0), Vec3::new(0.42, 2.2, 0.42), [0.72, 0.68, 0.58, 1.0]),
            (Vec3::new(0.9, 1.1, 0.0), Vec3::new(0.42, 2.2, 0.42), [0.72, 0.68, 0.58, 1.0]),
            (Vec3::new(0.0, 2.3, 0.0), Vec3::new(2.3, 0.36, 0.52), [0.68, 0.64, 0.54, 1.0]),
            (Vec3::new(0.0, 0.35, 0.0), Vec3::new(0.95, 0.65, 0.62), [0.96, 0.76, 0.20, 1.0]),
        ]),
    }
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

/// Real 3D Arched Stone Bridge with stone piers, parapets, cobblestone deck & glowing bronze lanterns!
pub fn build_stone_bridge_mesh() -> Mesh {
    let stone = [0.68, 0.63, 0.54, 1.0];
    let dark_stone = [0.48, 0.44, 0.38, 1.0];
    let lantern = [1.0, 0.84, 0.34, 1.0];
    build_merged_box_mesh(&[
        // Arched cobblestone roadway (center slightly raised)
        (Vec3::new(0.0, 0.42, 0.0), Vec3::new(4.8, 0.36, 3.6), stone),
        (Vec3::new(-3.4, 0.22, 0.0), Vec3::new(2.8, 0.34, 3.6), stone),
        (Vec3::new(3.4, 0.22, 0.0), Vec3::new(2.8, 0.34, 3.6), stone),
        // Stone piers plunging into the river gorge
        (Vec3::new(-2.4, -0.55, 0.0), Vec3::new(1.1, 1.7, 3.8), dark_stone),
        (Vec3::new(2.4, -0.55, 0.0), Vec3::new(1.1, 1.7, 3.8), dark_stone),
        // Twin stone parapets (railings)
        (Vec3::new(0.0, 0.88, -1.65), Vec3::new(9.2, 0.65, 0.36), dark_stone),
        (Vec3::new(0.0, 0.88, 1.65), Vec3::new(9.2, 0.65, 0.36), dark_stone),
        // 4 bridgehead pillars with glowing lanterns
        (Vec3::new(-4.4, 1.15, -1.65), Vec3::new(0.62, 1.25, 0.62), stone),
        (Vec3::new(4.4, 1.15, -1.65), Vec3::new(0.62, 1.25, 0.62), stone),
        (Vec3::new(-4.4, 1.15, 1.65), Vec3::new(0.62, 1.25, 0.62), stone),
        (Vec3::new(4.4, 1.15, 1.65), Vec3::new(0.62, 1.25, 0.62), stone),
        (Vec3::new(-4.4, 1.92, -1.65), Vec3::new(0.36, 0.36, 0.36), lantern),
        (Vec3::new(4.4, 1.92, -1.65), Vec3::new(0.36, 0.36, 0.36), lantern),
        (Vec3::new(-4.4, 1.92, 1.65), Vec3::new(0.36, 0.36, 0.36), lantern),
        (Vec3::new(4.4, 1.92, 1.65), Vec3::new(0.36, 0.36, 0.36), lantern),
    ])
}

/// Small crisp spark cube for hit/block/parry/magic bursts.
pub fn build_spark_mesh() -> Mesh {
    build_merged_box_mesh(&[(
        Vec3::ZERO,
        Vec3::new(0.14, 0.14, 0.14),
        [1.0, 1.0, 1.0, 1.0],
    )])
}
