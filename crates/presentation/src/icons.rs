//! Procedural 32x32 painted pixel-art item icons (Titan Quest × Warband style).
//! Zero external PNG files, < 64 KB VRAM total, crisp dark-charcoal well contrast.

use bevy::{
    prelude::*,
    render::{
        render_asset::RenderAssetUsages,
        render_resource::{Extent3d, TextureDimension, TextureFormat},
    },
};
use eydora_content::items::{ItemDef, ItemRarity, ItemSlot};

#[derive(Resource, Clone)]
pub struct UiIcons {
    pub sword_common: Handle<Image>,
    pub sword_rare: Handle<Image>,
    pub sword_epic: Handle<Image>,
    pub armor_leather: Handle<Image>,
    pub armor_plate: Handle<Image>,
    pub armor_epic: Handle<Image>,
    pub shield_wood: Handle<Image>,
    pub shield_kite: Handle<Image>,
    pub potion_hp: Handle<Image>,
    pub shard_storm: Handle<Image>,
    pub empty_slot: Handle<Image>,
}

impl UiIcons {
    pub fn build(images: &mut Assets<Image>) -> Self {
        Self {
            sword_common: images.add(make_sword_icon([196, 204, 212], [186, 148, 62])),
            sword_rare: images.add(make_sword_icon([110, 206, 255], [232, 186, 66])),
            sword_epic: images.add(make_sword_icon([255, 198, 72], [240, 96, 42])),
            armor_leather: images.add(make_armor_icon([138, 92, 56], [96, 66, 42])),
            armor_plate: images.add(make_armor_icon([140, 166, 208], [224, 186, 68])),
            armor_epic: images.add(make_armor_icon([218, 178, 66], [72, 224, 255])),
            shield_wood: images.add(make_shield_icon([146, 98, 54], [156, 160, 168])),
            shield_kite: images.add(make_shield_icon([52, 108, 196], [232, 190, 68])),
            potion_hp: images.add(make_potion_icon([228, 42, 48])),
            shard_storm: images.add(make_shard_icon([68, 238, 255])),
            empty_slot: images.add(make_empty_icon()),
        }
    }

    pub fn for_item(&self, item: &ItemDef) -> Handle<Image> {
        match item.slot {
            ItemSlot::Weapon => match item.rarity {
                ItemRarity::Common => self.sword_common.clone(),
                ItemRarity::Uncommon | ItemRarity::Rare => self.sword_rare.clone(),
                ItemRarity::Epic | ItemRarity::Legendary => self.sword_epic.clone(),
            },
            ItemSlot::Armor => match item.rarity {
                ItemRarity::Common => self.armor_leather.clone(),
                ItemRarity::Uncommon | ItemRarity::Rare => self.armor_plate.clone(),
                ItemRarity::Epic | ItemRarity::Legendary => self.armor_epic.clone(),
            },
            ItemSlot::Shield => match item.rarity {
                ItemRarity::Common => self.shield_wood.clone(),
                _ => self.shield_kite.clone(),
            },
            ItemSlot::Consumable => self.potion_hp.clone(),
        }
    }
}

struct Canvas {
    size: usize,
    pixels: Vec<u8>,
}

impl Canvas {
    fn new(size: usize) -> Self {
        let mut pixels = vec![0u8; size * size * 4];
        // Deep matte charcoal background with subtle inner bevel
        for y in 0..size {
            for x in 0..size {
                let idx = (y * size + x) * 4;
                let border = x == 0 || y == 0 || x == size - 1 || y == size - 1;
                if border {
                    pixels[idx..idx + 4].copy_from_slice(&[92, 74, 38, 255]);
                } else {
                    let grad = ((size - y) as f32 / size as f32 * 12.0) as u8;
                    pixels[idx..idx + 4].copy_from_slice(&[18 + grad, 17 + grad, 15 + grad, 255]);
                }
            }
        }
        Self { size, pixels }
    }

    fn set(&mut self, x: i32, y: i32, rgb: [u8; 3]) {
        if x >= 1 && y >= 1 && (x as usize) < self.size - 1 && (y as usize) < self.size - 1 {
            let idx = (y as usize * self.size + x as usize) * 4;
            self.pixels[idx] = rgb[0];
            self.pixels[idx + 1] = rgb[1];
            self.pixels[idx + 2] = rgb[2];
            self.pixels[idx + 3] = 255;
        }
    }

    fn rect(&mut self, x0: i32, y0: i32, w: i32, h: i32, rgb: [u8; 3]) {
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                self.set(x, y, rgb);
            }
        }
    }

    fn into_image(self) -> Image {
        Image::new(
            Extent3d {
                width: self.size as u32,
                height: self.size as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            self.pixels,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        )
    }
}

fn make_empty_icon() -> Image {
    let mut c = Canvas::new(32);
    for i in 10..22 {
        c.set(i, 15, [48, 44, 36]);
        c.set(15, i, [48, 44, 36]);
    }
    c.into_image()
}

fn make_sword_icon(blade: [u8; 3], guard: [u8; 3]) -> Image {
    let mut c = Canvas::new(32);
    let hi = [
        blade[0].saturating_add(36),
        blade[1].saturating_add(36),
        blade[2].saturating_add(36),
    ];
    // Diagonal blade from top-right (26,5) to bottom-left (10,21)
    for i in 0..17 {
        let x = 26 - i;
        let y = 5 + i;
        c.rect(x - 1, y, 3, 3, blade);
        c.set(x, y, hi);
    }
    // Crossguard
    for i in -4..=4 {
        c.rect(10 + i, 21 + i, 2, 2, guard);
    }
    // Leather hilt & pommel
    for i in 1..6 {
        c.rect(10 - i, 21 + i, 2, 2, [110, 68, 38]);
    }
    c.rect(4, 26, 3, 3, guard);
    c.into_image()
}

fn make_armor_icon(main: [u8; 3], trim: [u8; 3]) -> Image {
    let mut c = Canvas::new(32);
    let hi = [
        main[0].saturating_add(30),
        main[1].saturating_add(30),
        main[2].saturating_add(30),
    ];
    // Shoulders / pauldrons
    c.rect(6, 7, 6, 6, trim);
    c.rect(20, 7, 6, 6, trim);
    // Cuirass torso
    c.rect(10, 8, 12, 16, main);
    c.rect(12, 9, 4, 12, hi);
    // Collar & waist belt
    c.rect(13, 6, 6, 3, [32, 28, 24]);
    c.rect(9, 20, 14, 3, trim);
    c.rect(11, 23, 10, 3, main);
    c.into_image()
}

fn make_shield_icon(main: [u8; 3], trim: [u8; 3]) -> Image {
    let mut c = Canvas::new(32);
    for y in 6..27 {
        let half_w = if y < 18 { 9 } else { (9 - (y - 17)).max(1) };
        for x in (16 - half_w)..(16 + half_w) {
            let is_rim = x == 16 - half_w || x == 16 + half_w - 1 || y == 6 || y == 26;
            c.set(x, y, if is_rim { trim } else { main });
        }
    }
    // Center emblem cross / boss
    c.rect(15, 10, 2, 12, trim);
    c.rect(11, 14, 10, 2, trim);
    c.into_image()
}

fn make_potion_icon(liquid: [u8; 3]) -> Image {
    let mut c = Canvas::new(32);
    // Cork & neck
    c.rect(14, 5, 4, 3, [156, 112, 66]);
    c.rect(13, 8, 6, 4, [160, 182, 198]);
    // Round glass flask
    for y in 12..27 {
        for x in 8..24 {
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 19.0;
            let r = dx.hypot(dy);
            if r <= 7.2 {
                if r >= 6.0 {
                    c.set(x, y, [170, 196, 212]);
                } else if y >= 16 {
                    c.set(x, y, liquid);
                } else {
                    c.set(x, y, [62, 74, 84]);
                }
            }
        }
    }
    // Specular highlight
    c.rect(11, 15, 2, 4, [255, 220, 220]);
    c.into_image()
}

fn make_shard_icon(glow: [u8; 3]) -> Image {
    let mut c = Canvas::new(32);
    let core = [220, 252, 255];
    for y in 4..28 {
        let dist_mid = (y as i32 - 16).abs();
        let half_w = (7 - dist_mid / 2).max(1);
        for x in (16 - half_w)..(16 + half_w) {
            c.set(x, y, if (x - 16).abs() <= 1 { core } else { glow });
        }
    }
    c.into_image()
}
