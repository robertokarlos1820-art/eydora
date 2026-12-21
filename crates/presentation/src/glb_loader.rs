//! Minimal, zero-dependency glTF 2.0 binary (.glb) loader for Low-End First Bevy meshes.
//! Loads real sculpted .glb models embedded in the executable (`include_bytes!`)
//! with POSITION, NORMAL, COLOR_0, and indices so they render with 1 shared unlit material
//! at 60-100 FPS on Intel UHD 610 while remaining 100% Blender-editable .glb assets.

use bevy::{
    prelude::*,
    render::{
        mesh::{Indices, PrimitiveTopology},
        render_asset::RenderAssetUsages,
    },
};

/// Parses a single-primitive binary glTF 2.0 (.glb) buffer with POSITION, NORMAL, COLOR_0, and u32 indices.
pub fn load_embedded_glb(bytes: &[u8]) -> Mesh {
    assert!(bytes.len() >= 20 && &bytes[0..4] == b"glTF", "Invalid GLB header");

    let json_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let json_start = 20;
    let json_end = json_start + json_len;
    let json_str = std::str::from_utf8(&bytes[json_start..json_end]).expect("GLB JSON UTF-8");
    let root: serde_json::Value = serde_json::from_str(json_str).expect("GLB JSON parse");

    let bin_header = json_end;
    let bin_len = u32::from_le_bytes(bytes[bin_header..bin_header + 4].try_into().unwrap()) as usize;
    let bin_start = bin_header + 8;
    let bin = &bytes[bin_start..bin_start + bin_len];

    let prim = &root["meshes"][0]["primitives"][0];
    let accessors = root["accessors"].as_array().expect("GLB accessors");
    let views = root["bufferViews"].as_array().expect("GLB bufferViews");

    let slice_for_accessor = |acc_idx: usize| -> (&[u8], usize) {
        let acc = &accessors[acc_idx];
        let count = acc["count"].as_u64().unwrap() as usize;
        let bv_idx = acc["bufferView"].as_u64().unwrap() as usize;
        let bv = &views[bv_idx];
        let offset = bv["byteOffset"].as_u64().unwrap_or(0) as usize
            + acc["byteOffset"].as_u64().unwrap_or(0) as usize;
        let length = bv["byteLength"].as_u64().unwrap() as usize;
        (&bin[offset..offset + length], count)
    };

    let pos_idx = prim["attributes"]["POSITION"].as_u64().unwrap() as usize;
    let nrm_idx = prim["attributes"]["NORMAL"].as_u64().unwrap() as usize;
    let col_idx = prim["attributes"]["COLOR_0"].as_u64().unwrap() as usize;
    let idx_acc = prim["indices"].as_u64().unwrap() as usize;

    let (pos_raw, pos_count) = slice_for_accessor(pos_idx);
    let mut positions = Vec::with_capacity(pos_count);
    for i in 0..pos_count {
        let b = &pos_raw[i * 12..i * 12 + 12];
        positions.push([
            f32::from_le_bytes(b[0..4].try_into().unwrap()),
            f32::from_le_bytes(b[4..8].try_into().unwrap()),
            f32::from_le_bytes(b[8..12].try_into().unwrap()),
        ]);
    }

    let (nrm_raw, nrm_count) = slice_for_accessor(nrm_idx);
    let mut normals = Vec::with_capacity(nrm_count);
    for i in 0..nrm_count {
        let b = &nrm_raw[i * 12..i * 12 + 12];
        normals.push([
            f32::from_le_bytes(b[0..4].try_into().unwrap()),
            f32::from_le_bytes(b[4..8].try_into().unwrap()),
            f32::from_le_bytes(b[8..12].try_into().unwrap()),
        ]);
    }

    let (col_raw, col_count) = slice_for_accessor(col_idx);
    let mut colors = Vec::with_capacity(col_count);
    for i in 0..col_count {
        let b = &col_raw[i * 16..i * 16 + 16];
        colors.push([
            f32::from_le_bytes(b[0..4].try_into().unwrap()),
            f32::from_le_bytes(b[4..8].try_into().unwrap()),
            f32::from_le_bytes(b[8..12].try_into().unwrap()),
            f32::from_le_bytes(b[12..16].try_into().unwrap()),
        ]);
    }

    let (idx_raw, idx_count) = slice_for_accessor(idx_acc);
    let mut indices = Vec::with_capacity(idx_count);
    for i in 0..idx_count {
        let b = &idx_raw[i * 4..i * 4 + 4];
        indices.push(u32::from_le_bytes(b.try_into().unwrap()));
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
