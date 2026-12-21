#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view

struct StylizedUniform {
    sun_dir: vec4<f32>,
    sun_color: vec4<f32>,
    shadow_tint: vec4<f32>,
    fog_color: vec4<f32>,
    params: vec4<f32>, // x = rim_strength, y = fog_start, z = fog_end, w = use_texture
};

@group(2) @binding(0) var<uniform> mat: StylizedUniform;
@group(2) @binding(1) var base_tex: texture_2d<f32>;
@group(2) @binding(2) var base_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var base_col = vec3<f32>(1.0, 1.0, 1.0);
    #ifdef VERTEX_COLORS
        base_col = in.color.rgb;
    #endif

    #ifdef VERTEX_UVS_A
        if (mat.params.w > 0.5) {
            let tex_col = textureSample(base_tex, base_sampler, in.uv).rgb;
            base_col = base_col * tex_col;
        }
    #endif

    let n = normalize(in.world_normal);
    let sun = normalize(mat.sun_dir.xyz);
    let ndl = dot(n, sun);

    // 3-band stylized painterly cel-shading (smooth transitions so Intel UHD 610 looks crisp without MSAA!)
    let band1 = smoothstep(-0.08, 0.08, ndl);
    let band2 = smoothstep(0.42, 0.56, ndl);
    let light_factor = 0.42 + 0.36 * band1 + 0.28 * band2;

    // Warm sunlight on lit side, cool atmospheric tint in shadows
    let lit_tint = mix(mat.shadow_tint.rgb, mat.sun_color.rgb, clamp(band1 * 0.75 + band2 * 0.25, 0.0, 1.0));
    var color = base_col * lit_tint * light_factor;

    // Stylized Fresnel rim-light + subtle metallic glint
    let view_vec = view.world_position.xyz - in.world_position.xyz;
    let dist = length(view_vec);
    let v = view_vec / max(dist, 0.001);
    let rim = pow(1.0 - max(dot(n, v), 0.0), 3.0) * mat.params.x * (0.35 + 0.65 * band1);
    color = color + mat.sun_color.rgb * rim * 0.38;

    let half_vec = normalize(sun + v);
    let spec = pow(max(dot(n, half_vec), 0.0), 24.0) * mat.params.x * 0.22 * band2;
    color = color + mat.sun_color.rgb * spec;

    // Atmospheric distance horizon fog (Warband × Titan Quest depth!)
    let fog_t = clamp((dist - mat.params.y) / max(mat.params.z - mat.params.y, 1.0), 0.0, 1.0);
    color = mix(color, mat.fog_color.rgb, fog_t * fog_t);

    return vec4<f32>(color, 1.0);
}
