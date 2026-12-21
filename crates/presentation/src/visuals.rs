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
