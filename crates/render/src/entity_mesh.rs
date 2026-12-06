//! Entity mesh generation for mobs, players, and other entities.

use std::collections::HashMap;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use mclre_core::{EntityType, Vec3};
use mclre_sim::entity::Entity;
use wgpu::util::DeviceExt;
use wgpu::{Buffer, BufferUsages, Device};

/// Vertex format for entity meshes (billboard or model-based).
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct EntityVertex {
    /// Packed position: 10 bits x, 10 bits y, 10 bits z, 2 bits unused (local to entity).
    pub position: u32,
    /// Packed normal + UV: 8 bits u, 8 bits v, 16 bits texture layer.
    pub tex_coord: u32,
    /// Color/overlay (RGBA8).
    pub color: u32,
    /// Packed bone weights: 4x u8 (0-255 normalized to 0-1).
    pub bone_weights: u32,
    /// Packed bone indices: 4x u8.
    pub bone_indices: u32,
}

impl EntityVertex {
    pub fn new(x: i32, y: i32, z: i32, u: u8, v: u8, layer: u16, color: u32) -> Self {
        Self {
            position: ((x as u32) & 0x3FF)
                | (((y as u32) & 0x3FF) << 10)
                | (((z as u32) & 0x3FF) << 20),
            tex_coord: (u as u32) | ((v as u32) << 8) | ((layer as u32) << 16),
            color,
            bone_weights: 0,
            bone_indices: 0,
        }
    }

    pub fn new_skinned(
        x: i32,
        y: i32,
        z: i32,
        u: u8,
        v: u8,
        layer: u16,
        color: u32,
        bone_weights: [f32; 4],
        bone_indices: [u32; 4],
    ) -> Self {
        let weights_packed = ((bone_weights[0] * 255.0) as u32 & 0xFF)
            | (((bone_weights[1] * 255.0) as u32 & 0xFF) << 8)
            | (((bone_weights[2] * 255.0) as u32 & 0xFF) << 16)
            | (((bone_weights[3] * 255.0) as u32 & 0xFF) << 24);

        let indices_packed = (bone_indices[0] & 0xFF)
            | ((bone_indices[1] & 0xFF) << 8)
            | ((bone_indices[2] & 0xFF) << 16)
            | ((bone_indices[3] & 0xFF) << 24);

        Self {
            position: ((x as u32) & 0x3FF)
                | (((y as u32) & 0x3FF) << 10)
                | (((z as u32) & 0x3FF) << 20),
            tex_coord: (u as u32) | ((v as u32) << 8) | ((layer as u32) << 16),
            color,
            bone_weights: weights_packed,
            bone_indices: indices_packed,
        }
    }
}

/// Mesh buffers for entity rendering.
#[derive(Debug, Clone)]
pub struct EntityMeshBuffers {
    pub vertices: Arc<Buffer>,
    pub indices: Arc<Buffer>,
    pub index_count: u32,
}

impl EntityMeshBuffers {
    pub fn empty(device: &Device) -> Self {
        let vertices = Arc::new(device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("empty entity vertex buffer"),
            size: std::mem::size_of::<EntityVertex>() as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
        let indices = Arc::new(device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("empty entity index buffer"),
            size: std::mem::size_of::<u32>() as u64,
            usage: BufferUsages::INDEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
        Self {
            vertices,
            indices,
            index_count: 0,
        }
    }
}

/// GPU entity for rendering.
#[derive(Debug, Clone)]
pub struct GpuEntity {
    pub entity_id: i32,
    pub entity_type: EntityType,
    pub position: Vec3<f64>,
    pub yaw: f32,
    pub pitch: f32,
    pub mesh: EntityMeshBuffers,
    pub index_count: u32,
    /// Current animation state (for shader)
    pub animation_state: u32,
    /// Animation progress (0.0 to 1.0)
    pub animation_progress: f32,
    /// Previous animation state (for transitions)
    pub prev_animation_state: u32,
    /// Transition progress (0.0 to 1.0)
    pub transition_progress: f32,
}

impl GpuEntity {
    pub fn new(
        entity_id: i32,
        entity_type: EntityType,
        position: Vec3<f64>,
        yaw: f32,
        pitch: f32,
        mesh: EntityMeshBuffers,
        index_count: u32,
    ) -> Self {
        Self {
            entity_id,
            entity_type,
            position,
            yaw,
            pitch,
            mesh,
            index_count,
            animation_state: 0,
            animation_progress: 0.0,
            prev_animation_state: 0,
            transition_progress: 1.0,
        }
    }
}

/// Entity model definition (size, texture coordinates).
#[derive(Debug, Clone)]
pub struct EntityModel {
    pub width: f32,
    pub height: f32,
    pub texture_layer: u16,
    /// Custom UV coordinates for the entity model (for non-billboard entities).
    pub uvs: Option<HashMap<String, [f32; 4]>>,
}

impl EntityModel {
    /// Get the default model for an entity type.
    pub fn for_type(entity_type: EntityType) -> Self {
        let (width, height, layer) = match entity_type {
            EntityType::Player => (0.6, 1.8, 0),
            EntityType::Chicken => (0.4, 0.7, 1),
            EntityType::Cow => (0.9, 1.3, 2),
            EntityType::Pig => (0.9, 0.9, 3),
            EntityType::Sheep => (0.9, 1.3, 4),
            EntityType::Wolf => (0.6, 0.85, 5),
            EntityType::Villager => (0.6, 1.95, 6),
            EntityType::Mooshroom => (0.9, 1.3, 7),
            EntityType::Squid => (0.8, 0.8, 8),
            EntityType::Bat => (0.5, 0.9, 9),
            EntityType::Zombie => (0.6, 1.95, 10),
            EntityType::Creeper => (0.6, 1.7, 11),
            EntityType::Skeleton => (0.6, 1.99, 12),
            EntityType::Spider => (1.4, 0.9, 13),
            EntityType::ZombiePigman => (0.6, 1.95, 14),
            EntityType::Slime => (2.04, 2.04, 15),
            EntityType::Enderman => (0.6, 2.9, 16),
            EntityType::Silverfish => (0.4, 0.3, 17),
            EntityType::CaveSpider => (0.7, 0.5, 18),
            EntityType::Ghast => (4.0, 4.0, 19),
            EntityType::MagmaCube => (2.04, 2.04, 20),
            EntityType::Blaze => (0.6, 1.8, 21),
            EntityType::WitherSkeleton => (0.72, 2.4, 22),
            EntityType::Witch => (0.6, 1.95, 23),
            EntityType::EnderDragon => (16.0, 8.0, 24),
            EntityType::Wither => (0.9, 3.5, 25),
            EntityType::Arrow => (0.5, 0.5, 50),
            EntityType::Snowball => (0.25, 0.25, 51),
            EntityType::Fireball => (1.0, 1.0, 52),
            EntityType::EnderPearl => (0.25, 0.25, 53),
            EntityType::Egg => (0.25, 0.25, 54),
            EntityType::EyeOfEnder => (0.25, 0.25, 55),
            EntityType::Potion => (0.25, 0.25, 56),
            EntityType::ExperienceBottle => (0.25, 0.25, 57),
            EntityType::FireworkRocket => (0.25, 0.25, 58),
            EntityType::Boat => (1.375, 0.5625, 60),
            EntityType::Minecart => (0.98, 0.7, 61),
            EntityType::ChestMinecart => (0.98, 0.7, 62),
            EntityType::FurnaceMinecart => (0.98, 0.7, 63),
            EntityType::TNTMinecart => (0.98, 0.7, 64),
            EntityType::HopperMinecart => (0.98, 0.7, 65),
            EntityType::ItemEntity => (0.25, 0.25, 70),
            EntityType::ExperienceOrb => (0.25, 0.25, 71),
            EntityType::LightningBolt => (0.0, 0.0, 72),
            EntityType::FallingBlock => (1.0, 1.0, 73),
            EntityType::ArmorStand => (0.5, 1.975, 74),
            EntityType::EndCrystal => (2.0, 2.0, 75),
            EntityType::LeashKnot => (0.5, 0.5, 76),
            EntityType::Painting => (1.0, 1.0, 77),
            EntityType::ItemFrame => (1.0, 1.0, 78),
        };
        Self {
            width,
            height,
            texture_layer: layer as u16,
            uvs: None,
        }
    }
}

/// Generate a simple billboard mesh for an entity (used for particles, items, etc.).
pub fn generate_billboard_mesh(
    entity: &Entity,
    model: &EntityModel,
) -> (Vec<EntityVertex>, Vec<u32>) {
    let w = model.width / 2.0;
    let h = model.height;

    // Create a billboard quad (always faces camera)
    // We'll generate 4 vertices for a quad
    let vertices = vec![
        // Bottom-left
        EntityVertex::new(
            -(w * 16.0) as i32,
            0,
            0,
            0,
            1,
            model.texture_layer,
            0xFFFFFFFF,
        ),
        // Bottom-right
        EntityVertex::new(
            (w * 16.0) as i32,
            0,
            0,
            1,
            1,
            model.texture_layer,
            0xFFFFFFFF,
        ),
        // Top-right
        EntityVertex::new(
            (w * 16.0) as i32,
            (h * 16.0) as i32,
            0,
            1,
            0,
            model.texture_layer,
            0xFFFFFFFF,
        ),
        // Top-left
        EntityVertex::new(
            -(w * 16.0) as i32,
            (h * 16.0) as i32,
            0,
            0,
            0,
            model.texture_layer,
            0xFFFFFFFF,
        ),
    ];

    // Two triangles (6 indices)
    let indices = vec![0, 1, 2, 2, 3, 0];

    (vertices, indices)
}

/// Generate a simple box mesh for an entity (used for mobs with basic models).
pub fn generate_box_mesh(entity: &Entity, model: &EntityModel) -> (Vec<EntityVertex>, Vec<u32>) {
    let w = model.width / 2.0;
    let h = model.height;
    let d = model.width / 2.0; // Assume cubic for simplicity

    let layer = model.texture_layer;

    // 8 vertices of a box
    let vertices = vec![
        // Bottom face (y=0)
        EntityVertex::new(
            -(w * 16.0) as i32,
            0,
            -(d * 16.0) as i32,
            0,
            0,
            layer,
            0xFFFFFFFF,
        ), // 0
        EntityVertex::new(
            (w * 16.0) as i32,
            0,
            -(d * 16.0) as i32,
            1,
            0,
            layer,
            0xFFFFFFFF,
        ), // 1
        EntityVertex::new(
            (w * 16.0) as i32,
            0,
            (d * 16.0) as i32,
            1,
            1,
            layer,
            0xFFFFFFFF,
        ), // 2
        EntityVertex::new(
            -(w * 16.0) as i32,
            0,
            (d * 16.0) as i32,
            0,
            1,
            layer,
            0xFFFFFFFF,
        ), // 3
        // Top face (y=h)
        EntityVertex::new(
            -(w * 16.0) as i32,
            (h * 16.0) as i32,
            -(d * 16.0) as i32,
            0,
            0,
            layer,
            0xFFFFFFFF,
        ), // 4
        EntityVertex::new(
            (w * 16.0) as i32,
            (h * 16.0) as i32,
            -(d * 16.0) as i32,
            1,
            0,
            layer,
            0xFFFFFFFF,
        ), // 5
        EntityVertex::new(
            (w * 16.0) as i32,
            (h * 16.0) as i32,
            (d * 16.0) as i32,
            1,
            1,
            layer,
            0xFFFFFFFF,
        ), // 6
        EntityVertex::new(
            -(w * 16.0) as i32,
            (h * 16.0) as i32,
            (d * 16.0) as i32,
            0,
            1,
            layer,
            0xFFFFFFFF,
        ), // 7
    ];

    // 12 triangles (6 faces * 2 triangles each)
    let indices = vec![
        // Bottom
        0, 2, 1, 2, 0, 3, // Top
        4, 5, 6, 6, 7, 4, // Front (z = -d)
        0, 1, 5, 5, 4, 0, // Back (z = d)
        2, 3, 7, 7, 6, 2, // Left (x = -w)
        3, 0, 4, 4, 7, 3, // Right (x = w)
        1, 2, 6, 6, 5, 1,
    ];

    (vertices, indices)
}

/// Create GPU buffers from generated mesh data.
pub fn create_entity_mesh_buffers(
    device: &Device,
    vertices: &[EntityVertex],
    indices: &[u32],
) -> EntityMeshBuffers {
    let vertex_buffer = Arc::new(
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("entity vertex buffer"),
            contents: bytemuck::cast_slice(vertices),
            usage: BufferUsages::VERTEX,
        }),
    );

    let index_buffer = Arc::new(
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("entity index buffer"),
            contents: bytemuck::cast_slice(indices),
            usage: BufferUsages::INDEX,
        }),
    );

    EntityMeshBuffers {
        vertices: vertex_buffer,
        indices: index_buffer,
        index_count: indices.len() as u32,
    }
}
