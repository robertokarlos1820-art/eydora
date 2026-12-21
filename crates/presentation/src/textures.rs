//! Procedural painted textures (Titan Quest / Mount & Blade: Warband low-end aesthetic).
//! Generates tileable 256x256 organic grass/earth, stone/steel, and parchment textures
//! in memory (< 1 MB VRAM total) to pair with unlit vertex-color lighting for 60-100 FPS.

use bevy::{
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::{
        render_asset::RenderAssetUsages,
        render_resource::{Extent3d, TextureDimension, TextureFormat},
    },
};

fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    let mut n = (x.wrapping_mul(374_761_393) as u32)
        .wrapping_add(y.wrapping_mul(668_265_263) as u32)
        .wrapping_add(seed.wrapping_mul(1_442_695_041));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xFFFF) as f32 / 65535.0
}

/// Seamless tileable value noise in [0.0, 1.0].
fn tile_noise(u: f32, v: f32, period: i32, seed: u32) -> f32 {
    let x = u * period as f32;
    let y = v * period as f32;
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);

    let x1 = (x0 + 1).rem_euclid(period);
    let y1 = (y0 + 1).rem_euclid(period);
    let x0 = x0.rem_euclid(period);
    let y0 = y0.rem_euclid(period);

    let n00 = hash2(x0, y0, seed);
    let n10 = hash2(x1, y0, seed);
    let n01 = hash2(x0, y1, seed);
    let n11 = hash2(x1, y1, seed);

    let nx0 = n00 + (n10 - n00) * sx;
    let nx1 = n01 + (n11 - n01) * sx;
    nx0 + (nx1 - nx0) * sy
}

fn make_repeating_image(size: u32, data: Vec<u8>) -> Image {
    let mut img = Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..default()
    });
    img
}

/// Painted painterly ground texture (subtle grass strokes, earth speckles, micro-relief).
/// Designed to multiply cleanly with biome vertex colors (olive, ochre, stone, water).
pub fn build_painted_ground_texture() -> Image {
    let size = 256u32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;
            // Multi-octave organic painterly fBm
            let n1 = tile_noise(u, v, 8, 11);
            let n2 = tile_noise(u, v, 16, 23);
            let n3 = tile_noise(u, v, 32, 37);
            let n4 = tile_noise(u, v, 64, 53);
            // Subtle grass-blade directional stroke
            let blade = tile_noise(u * 2.0, v * 0.5, 32, 71);
            let val = n1 * 0.35 + n2 * 0.25 + n3 * 0.20 + n4 * 0.12 + blade * 0.08;
            // High-value neutral-warm multiplier [0.76..1.14] so vertex colors stay vibrant & detailed
            let r = ((0.78 + val * 0.34).clamp(0.0, 1.0) * 255.0) as u8;
            let g = ((0.79 + val * 0.33).clamp(0.0, 1.0) * 255.0) as u8;
            let b = ((0.74 + val * 0.32).clamp(0.0, 1.0) * 255.0) as u8;
            data.extend_from_slice(&[r, g, b, 255]);
        }
    }
    make_repeating_image(size, data)
}

/// Weathered medieval stone / brushed steel texture for castles, armor, and ruins.
pub fn build_stone_steel_texture() -> Image {
    let size = 128u32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;
            let n1 = tile_noise(u, v, 8, 101);
            let n2 = tile_noise(u, v, 24, 131);
            let n3 = tile_noise(u, v, 48, 173);
            // Subtle masonry/grain lines
            let seam_y = if y % 16 == 0 { -0.10 } else { 0.0 };
            let seam_x = if (x + (y / 16) * 8) % 32 == 0 { -0.07 } else { 0.0 };
            let val = (0.82 + (n1 * 0.45 + n2 * 0.35 + n3 * 0.20 - 0.5) * 0.34 + seam_y + seam_x)
                .clamp(0.55, 1.0);
            let c = (val * 255.0) as u8;
            data.extend_from_slice(&[c, c, (val * 248.0) as u8, 255]);
        }
    }
    make_repeating_image(size, data)
}
