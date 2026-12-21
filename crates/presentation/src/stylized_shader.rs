//! Ultra-fast custom Stylized Cel-Shading + Rim-Light + Horizon Fog WGSL Material.
//! Built specifically for Low-End First (Intel UHD 610, DX12 SM5, 60-80 FPS @ 720p):
//! gives authentic Titan Quest / stylized medieval shading, dynamic day/night sunlight,
//! cool shadow tints, rim highlights, and tiled textures without heavy PBR overhead.

use bevy::{
    asset::load_internal_asset,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderRef, ShaderType},
};

pub const CEL_SHADER_HANDLE: Handle<Shader> =
    Handle::weak_from_u128(0x7E4D_1A2B_9C8E_4F10_A1B2_C3D4_E5F6_0901);

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct StylizedUniform {
    pub sun_dir: Vec4,
    pub sun_color: Vec4,
    pub shadow_tint: Vec4,
    pub fog_color: Vec4,
    /// x = rim_strength, y = fog_start, z = fog_end, w = use_texture (1.0 or 0.0)
    pub params: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct StylizedMaterial {
    #[uniform(0)]
    pub uniform: StylizedUniform,
    #[texture(1)]
    #[sampler(2)]
    pub base_tex: Handle<Image>,
}

impl Material for StylizedMaterial {
    fn fragment_shader() -> ShaderRef {
        CEL_SHADER_HANDLE.into()
    }
}

pub struct StylizedShaderPlugin;

impl Plugin for StylizedShaderPlugin {
    fn build(&self, app: &mut App) {
        load_internal_asset!(
            app,
            CEL_SHADER_HANDLE,
            "../assets/shaders/cel_stylized.wgsl",
            Shader::from_wgsl
        );
        app.add_plugins(MaterialPlugin::<StylizedMaterial>::default());
    }
}
