// Entity vertex and fragment shaders with skinned mesh support

struct EntityUniform {
    view_proj: mat4x4<f32>,
    model: mat4x4<f32>,
    color: vec4<f32>,
    time: f32,
    // Animation interpolation data
    animation_state: u32,        // Current animation state
    animation_progress: f32,     // Frame progress (0.0 to 1.0)
    prev_animation_state: u32,   // Previous animation state (for transitions)
    transition_progress: f32,    // Transition progress (0.0 to 1.0)
    // Bone count and padding
    bone_count: u32,
    _padding: array<u32, 3>,
}

struct BoneUniform {
    bones: array<mat4x4<f32>, 64>, // Max 64 bones
}

struct AtlasUVs {
    regions: array<vec4<f32>, 512>, // u_min, v_min, u_max, v_max
}

@group(0) @binding(0)
var<uniform> entity_uniform: EntityUniform;

@group(0) @binding(1)
var<uniform> bone_uniform: BoneUniform;

@group(1) @binding(0)
var atlas_texture: texture_2d<f32>;

@group(1) @binding(1)
var atlas_sampler: sampler;

@group(1) @binding(2)
var<uniform> atlas_uvs: AtlasUVs;

struct VertexInput {
    @location(0) position: u32,
    @location(1) tex_coord: u32,
    @location(2) color: u32,
    @location(3) bone_weights: u32,  // Packed 4x f32 bone weights
    @location(4) bone_indices: u32, // Packed 4x u32 bone indices
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) tex_coord: vec2<f32>,
    @location(1) layer: u32,
    @location(2) color: vec4<f32>,
}

// Unpacks the packed position (10 bits per component)
fn unpack_position(packed: u32) -> vec3<u32> {
    let x = packed & 0x3FFu;
    let y = (packed >> 10) & 0x3FFu;
    let z = (packed >> 20) & 0x3FFu;
    return vec3<u32>(x, y, z);
}

// Unpacks the texture coordinates + layer
fn unpack_tex_coord(packed: u32) -> vec3<u32> {
    let u = packed & 0xFFu;
    let v = (packed >> 8) & 0xFFu;
    let layer = (packed >> 16) & 0xFFFFu;
    return vec3<u32>(u, v, layer);
}

// Unpacks the color
fn unpack_color(packed: u32) -> vec4<f32> {
    let r = f32(packed & 0xFFu) / 255.0;
    let g = f32((packed >> 8) & 0xFFu) / 255.0;
    let b = f32((packed >> 16) & 0xFFu) / 255.0;
    let a = f32((packed >> 24) & 0xFFu) / 255.0;
    return vec4<f32>(r, g, b, a);
}

// Unpack bone weights (4x f32 packed in u32 using bitcast)
fn unpack_bone_weights(packed: u32) -> vec4<f32> {
    // Weights are stored as 4 bytes each (0-255), normalized to 0-1
    let w0 = f32(packed & 0xFFu) / 255.0;
    let w1 = f32((packed >> 8) & 0xFFu) / 255.0;
    let w2 = f32((packed >> 16) & 0xFFu) / 255.0;
    let w3 = f32((packed >> 24) & 0xFFu) / 255.0;
    return vec4<f32>(w0, w1, w2, w3);
}

// Unpack bone indices (4x u8 packed in u32)
fn unpack_bone_indices(packed: u32) -> vec4<u32> {
    let i0 = packed & 0xFFu;
    let i1 = (packed >> 8) & 0xFFu;
    let i2 = (packed >> 16) & 0xFFu;
    let i3 = (packed >> 24) & 0xFFu;
    return vec4<u32>(i0, i1, i2, i3);
}

// Apply skinned mesh vertex transformation
fn apply_bone_transforms(pos: vec3<f32>, weights: vec4<f32>, indices: vec4<u32>) -> vec3<f32> {
    if weights.x == 0.0 && weights.y == 0.0 && weights.z == 0.0 && weights.w == 0.0 {
        // No bone weights, return original position
        return pos;
    }
    
    var final_pos = vec3<f32>(0.0, 0.0, 0.0);
    
    // Apply up to 4 bone influences
    if weights.x > 0.0 {
        let bone_idx = indices.x;
        if bone_idx < entity_uniform.bone_count {
            let bone_matrix = bone_uniform.bones[bone_idx];
            let transformed = bone_matrix * vec4<f32>(pos, 1.0);
            final_pos += transformed.xyz * weights.x;
        }
    }
    if weights.y > 0.0 {
        let bone_idx = indices.y;
        if bone_idx < entity_uniform.bone_count {
            let bone_matrix = bone_uniform.bones[bone_idx];
            let transformed = bone_matrix * vec4<f32>(pos, 1.0);
            final_pos += transformed.xyz * weights.y;
        }
    }
    if weights.z > 0.0 {
        let bone_idx = indices.z;
        if bone_idx < entity_uniform.bone_count {
            let bone_matrix = bone_uniform.bones[bone_idx];
            let transformed = bone_matrix * vec4<f32>(pos, 1.0);
            final_pos += transformed.xyz * weights.z;
        }
    }
    if weights.w > 0.0 {
        let bone_idx = indices.w;
        if bone_idx < entity_uniform.bone_count {
            let bone_matrix = bone_uniform.bones[bone_idx];
            let transformed = bone_matrix * vec4<f32>(pos, 1.0);
            final_pos += transformed.xyz * weights.w;
        }
    }
    
    return final_pos;
}

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;

    // Unpack vertex data
    let pos_u32 = unpack_position(input.position);
    let pos = vec3<f32>(f32(pos_u32.x) / 16.0, f32(pos_u32.y) / 16.0, f32(pos_u32.z) / 16.0);

    let tex = unpack_tex_coord(input.tex_coord);
    output.tex_coord = vec2<f32>(f32(tex.x) / 255.0, f32(tex.y) / 255.0);
    output.layer = tex.z;
    output.color = unpack_color(input.color) * entity_uniform.color;

    // Unpack bone data
    let weights = unpack_bone_weights(input.bone_weights);
    let indices = unpack_bone_indices(input.bone_indices);

    // Apply bone transforms for skinned mesh
    let skinned_pos = apply_bone_transforms(pos, weights, indices);

    // Apply model matrix (entity position + rotation)
    let world_pos = entity_uniform.model * vec4<f32>(skinned_pos, 1.0);
    output.clip_position = entity_uniform.view_proj * world_pos;

    return output;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    // Get the atlas UV region for this texture layer
    let layer = input.layer;
    let uv_region = atlas_uvs.regions[layer];
    let u_min = uv_region.x;
    let v_min = uv_region.y;
    let u_max = uv_region.z;
    let v_max = uv_region.w;

    // Map local UV (0-1) to atlas UV region
    let atlas_u = u_min + input.tex_coord.x * (u_max - u_min);
    let atlas_v = v_min + input.tex_coord.y * (v_max - v_min);
    let atlas_uv = vec2<f32>(atlas_u, atlas_v);

    // Sample texture from atlas (2D texture with atlas UV coordinates)
    let tex_color = textureSample(atlas_texture, atlas_sampler, atlas_uv);

    // Apply entity color (for overlays, health flash, etc.)
    let color = tex_color.rgb * input.color.rgb;

    // Simple alpha test for transparency
    if (tex_color.a < 0.1) {
        discard;
    }

    // Simple ambient lighting for entities
    let ambient = 0.4;
    let lit = color * ambient;

    return vec4<f32>(lit, tex_color.a * input.color.a);
}