// Entity vertex and fragment shaders

struct EntityUniform {
    view_proj: mat4x4<f32>,
    model: mat4x4<f32>,
    color: vec4<f32>,
    time: f32,
}

struct AtlasUVs {
    regions: array<vec4<f32>, 512>, // u_min, v_min, u_max, v_max
}

@group(0) @binding(0)
var<uniform> entity_uniform: EntityUniform;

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

    // Apply model matrix (entity position + rotation)
    let world_pos = entity_uniform.model * vec4<f32>(pos, 1.0);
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