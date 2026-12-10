//! Mob model and animation system matching LCE reference.
//!
//! This module provides 3D models and animations for mobs matching
//! the Minecraft Legacy Console Edition reference implementation.

use crate::entity_mesh::{EntityMeshBuffers, EntityVertex, GpuEntity, create_entity_mesh_buffers};
use cgmath::{InnerSpace, Matrix3, Matrix4, Quaternion, Rad, Rotation3, SquareMatrix, Vector3};
use mclre_core::{EntityType, Vec3};
use std::collections::HashMap;
use std::sync::Arc;

/// A bone transform consisting of position, rotation, and scale.
/// - Position: [f32; 3] (x, y, z)
/// - Rotation: [f32; 4] (quaternion x, y, z, w)
/// - Scale: [f32; 3] (x, y, z)
type BoneTransform = ([f32; 3], [f32; 4], [f32; 3]);

/// Animation state for a mob.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnimationState {
    /// Standing still
    Idle,
    /// Walking
    Walk,
    /// Sprinting
    Sprint,
    /// Attacking
    Attack,
    /// Taking damage
    Hurt,
    /// Dying
    Death,
    /// Swimming
    Swim,
    /// Flying
    Fly,
    /// Sleeping
    Sleep,
    /// Sitting
    Sit,
    /// Eating/Drinking
    Eat,
    /// Bow pulling
    BowPull,
    /// Shield blocking
    ShieldBlock,
    /// Custom state
    Custom(u8),
}

impl AnimationState {
    /// Get the default priority for this animation state.
    pub fn priority(&self) -> u8 {
        match self {
            AnimationState::Death => 100,
            AnimationState::Hurt => 90,
            AnimationState::Attack => 80,
            AnimationState::Eat => 70,
            AnimationState::BowPull => 60,
            AnimationState::ShieldBlock => 60,
            AnimationState::Sleep => 50,
            AnimationState::Sit => 50,
            AnimationState::Swim => 40,
            AnimationState::Fly => 40,
            AnimationState::Sprint => 30,
            AnimationState::Walk => 20,
            AnimationState::Idle => 10,
            AnimationState::Custom(_) => 5,
        }
    }
}

/// Animation frame data.
#[derive(Debug, Clone)]
pub struct AnimationFrame {
    /// Duration of this frame in ticks (1/20 second)
    pub duration: u16,
    /// Bone rotations for this frame (bone name -> rotation quaternion)
    pub bone_rotations: HashMap<String, [f32; 4]>, // w, x, y, z
    /// Bone positions (for models with moving parts)
    pub bone_positions: HashMap<String, [f32; 3]>,
    /// Scale factors
    pub bone_scales: HashMap<String, [f32; 3]>,
}

/// Animation definition.
#[derive(Debug, Clone)]
pub struct Animation {
    /// Name of this animation
    pub name: String,
    /// Frames in this animation
    pub frames: Vec<AnimationFrame>,
    /// Whether this animation loops
    pub loop_animation: bool,
    /// Transition time to/from this animation (ticks)
    pub transition_ticks: u16,
}

/// Bone definition for a model.
#[derive(Debug, Clone)]
pub struct Bone {
    /// Name of this bone
    pub name: String,
    /// Parent bone name (None for root)
    pub parent: Option<String>,
    /// Local position relative to parent
    pub position: [f32; 3],
    /// Local rotation (quaternion w, x, y, z)
    pub rotation: [f32; 4],
    /// Scale
    pub scale: [f32; 3],
    /// Mesh data for this bone (vertices and indices)
    pub mesh: Option<MeshData>,
    /// Children bone names
    pub children: Vec<String>,
}

impl Default for Bone {
    fn default() -> Self {
        Self {
            name: String::new(),
            parent: None,
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: None,
            children: Vec::new(),
        }
    }
}

/// Mesh data for a bone.
#[derive(Debug, Clone)]
pub struct MeshData {
    pub vertices: Vec<ModelVertex>,
    pub indices: Vec<u32>,
    pub texture_region: Option<TextureRegion>,
}

/// Model vertex with position, normal, UV, and bone weights.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ModelVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub bone_weights: [f32; 4],
    pub bone_indices: [u32; 4],
}

/// Texture region in the atlas.
#[derive(Debug, Clone, Copy)]
pub struct TextureRegion {
    pub u_min: f32,
    pub v_min: f32,
    pub u_max: f32,
    pub v_max: f32,
}

/// Mob model definition.
#[derive(Debug, Clone)]
pub struct MobModel {
    /// Entity type this model is for
    pub entity_type: EntityType,
    /// All bones in this model
    pub bones: HashMap<String, Bone>,
    /// Root bone name
    pub root_bone: String,
    /// Available animations
    pub animations: HashMap<AnimationState, Animation>,
    /// Default texture layer
    pub texture_layer: u16,
    /// Model scale factor
    pub scale: f32,
    /// Shadow size
    pub shadow_size: f32,
    /// Shadow Y offset
    pub shadow_y_offset: f32,
}

/// Animation controller for a mob.
#[derive(Debug, Clone)]
pub struct AnimationController {
    /// Current animation state
    pub current_state: AnimationState,
    /// Current animation (if any)
    pub current_animation: Option<AnimationState>,
    /// Current frame index
    pub current_frame: usize,
    /// Time in current frame (ticks)
    pub frame_time: u16,
    /// Animation progress (0.0 to 1.0)
    pub progress: f32,
    /// Previous animation state (for transitions)
    pub previous_state: Option<AnimationState>,
    /// Transition progress (0.0 to 1.0)
    pub transition_progress: f32,
    /// Transition duration (ticks)
    pub transition_duration: u16,
    /// Time since last state change (ticks)
    pub time_in_state: u32,
}

impl Default for AnimationController {
    fn default() -> Self {
        Self {
            current_state: AnimationState::Idle,
            current_animation: None,
            current_frame: 0,
            frame_time: 0,
            progress: 0.0,
            previous_state: None,
            transition_progress: 0.0,
            transition_duration: 0,
            time_in_state: 0,
        }
    }
}

impl AnimationController {
    /// Create a new animation controller.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the desired animation state.
    pub fn set_state(&mut self, state: AnimationState, model: &MobModel) {
        if self.current_state == state {
            return;
        }

        // Check if animation exists for this state
        if !model.animations.contains_key(&state) {
            // Fall back to idle if animation doesn't exist
            if state != AnimationState::Idle && model.animations.contains_key(&AnimationState::Idle)
            {
                self.set_state(AnimationState::Idle, model);
            }
            return;
        }

        // Start transition
        self.previous_state = Some(self.current_state);
        self.current_state = state;
        self.current_animation = Some(state);
        self.current_frame = 0;
        self.frame_time = 0;
        self.progress = 0.0;
        self.transition_progress = 0.0;
        self.transition_duration = model
            .animations
            .get(&state)
            .map(|a| a.transition_ticks)
            .unwrap_or(5);
        self.time_in_state = 0;
    }

    /// Update the animation controller (call every tick).
    pub fn tick(&mut self, model: &MobModel) {
        self.time_in_state += 1;

        // Handle transition
        if self.transition_progress < 1.0 && self.transition_duration > 0 {
            self.transition_progress += 1.0 / self.transition_duration as f32;
            if self.transition_progress >= 1.0 {
                self.transition_progress = 1.0;
            }
        }

        // Update current animation
        if let Some(anim_state) = self.current_animation {
            if let Some(animation) = model.animations.get(&anim_state) {
                if animation.frames.is_empty() {
                    return;
                }

                let frame = &animation.frames[self.current_frame];
                self.frame_time += 1;

                if self.frame_time >= frame.duration {
                    self.frame_time = 0;
                    self.current_frame += 1;

                    if self.current_frame >= animation.frames.len() {
                        if animation.loop_animation {
                            self.current_frame = 0;
                        } else {
                            // Animation finished, return to idle
                            if anim_state != AnimationState::Idle {
                                self.set_state(AnimationState::Idle, model);
                            } else {
                                self.current_frame = animation.frames.len() - 1;
                            }
                        }
                    }

                    // Update progress
                    self.progress = self.current_frame as f32 / animation.frames.len() as f32;
                }
            }
        }
    }

    /// Get the current bone transforms (with interpolation).
    /// Returns world-space transforms (composed with parent hierarchy).
    pub fn get_bone_transforms(&self, model: &MobModel) -> HashMap<String, BoneTransform> {
        use cgmath::{Matrix4, Quaternion, Vector3};

        // Step 1: Compute local transforms for all bones (interpolated from animation or default)
        let mut local_transforms: HashMap<String, BoneTransform> = HashMap::new();

        if let Some(anim_state) = self.current_animation {
            if let Some(animation) = model.animations.get(&anim_state) {
                if !animation.frames.is_empty() {
                    let frame =
                        &animation.frames[self.current_frame.min(animation.frames.len() - 1)];
                    let next_frame_idx = (self.current_frame + 1).min(animation.frames.len() - 1);
                    let next_frame = &animation.frames[next_frame_idx];

                    for (bone_name, bone) in &model.bones {
                        let pos = interpolate_vec3(
                            frame
                                .bone_positions
                                .get(bone_name)
                                .copied()
                                .unwrap_or(bone.position),
                            next_frame
                                .bone_positions
                                .get(bone_name)
                                .copied()
                                .unwrap_or(bone.position),
                            self.progress,
                        );
                        let rot = interpolate_quat(
                            frame
                                .bone_rotations
                                .get(bone_name)
                                .copied()
                                .unwrap_or(bone.rotation),
                            next_frame
                                .bone_rotations
                                .get(bone_name)
                                .copied()
                                .unwrap_or(bone.rotation),
                            self.progress,
                        );
                        let scale = interpolate_vec3(
                            frame
                                .bone_scales
                                .get(bone_name)
                                .copied()
                                .unwrap_or(bone.scale),
                            next_frame
                                .bone_scales
                                .get(bone_name)
                                .copied()
                                .unwrap_or(bone.scale),
                            self.progress,
                        );

                        // Handle transition from previous animation
                        if let Some(prev_state) = self.previous_state {
                            if self.transition_progress < 1.0 {
                                if let Some(prev_animation) = model.animations.get(&prev_state) {
                                    if !prev_animation.frames.is_empty() {
                                        let prev_frame = &prev_animation.frames[0]; // Simplified

                                        let prev_pos = prev_frame
                                            .bone_positions
                                            .get(bone_name)
                                            .copied()
                                            .unwrap_or(bone.position);
                                        let prev_rot = prev_frame
                                            .bone_rotations
                                            .get(bone_name)
                                            .copied()
                                            .unwrap_or(bone.rotation);
                                        let prev_scale = prev_frame
                                            .bone_scales
                                            .get(bone_name)
                                            .copied()
                                            .unwrap_or(bone.scale);

                                        let pos =
                                            lerp_vec3(prev_pos, pos, self.transition_progress);
                                        let rot =
                                            slerp_quat(prev_rot, rot, self.transition_progress);
                                        let scale =
                                            lerp_vec3(prev_scale, scale, self.transition_progress);

                                        local_transforms
                                            .insert(bone_name.clone(), (pos, rot, scale));
                                        continue;
                                    }
                                }
                            }
                        }

                        local_transforms.insert(bone_name.clone(), (pos, rot, scale));
                    }
                }
            }
        }

        // If no animation, use default pose (local transforms = bind pose)
        if local_transforms.is_empty() {
            for (bone_name, bone) in &model.bones {
                local_transforms.insert(
                    bone_name.clone(),
                    (bone.position, bone.rotation, bone.scale),
                );
            }
        }

        // Step 2: Compose world transforms from local transforms using parent hierarchy
        // Build children adjacency for topological traversal
        let mut children: HashMap<String, Vec<String>> = HashMap::new();
        for (name, bone) in &model.bones {
            if let Some(parent) = &bone.parent {
                children
                    .entry(parent.clone())
                    .or_default()
                    .push(name.clone());
            }
        }

        // Find root bones (no parent)
        let roots: Vec<String> = model
            .bones
            .iter()
            .filter(|(_, bone)| bone.parent.is_none())
            .map(|(name, _)| name.clone())
            .collect();

        // Recursively compute world transforms
        let mut world_transforms = HashMap::new();
        for root in roots {
            Self::compute_world_transforms(
                &root,
                &local_transforms,
                &children,
                &model.bones,
                Matrix4::identity(),
                &mut world_transforms,
            );
        }

        world_transforms
    }

    /// Recursively compute world transforms for a bone and its children.
    fn compute_world_transforms(
        bone_name: &str,
        local_transforms: &HashMap<String, BoneTransform>,
        children: &HashMap<String, Vec<String>>,
        bones: &HashMap<String, Bone>,
        parent_world: Matrix4<f32>,
        world_transforms: &mut HashMap<String, BoneTransform>,
    ) {
        use cgmath::{Matrix4, Quaternion, Vector3};

        let (local_pos, local_rot, local_scale) =
            local_transforms.get(bone_name).copied().unwrap_or_else(|| {
                bones
                    .get(bone_name)
                    .map(|b| (b.position, b.rotation, b.scale))
                    .unwrap_or(([0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0], [1.0, 1.0, 1.0]))
            });

        // Build local matrix
        let local_translation =
            Matrix4::from_translation(Vector3::new(local_pos[0], local_pos[1], local_pos[2]));
        let local_rotation =
            Quaternion::new(local_rot[0], local_rot[1], local_rot[2], local_rot[3]);
        let local_rotation_matrix = Matrix4::from(local_rotation);
        let local_scale_matrix =
            Matrix4::from_nonuniform_scale(local_scale[0], local_scale[1], local_scale[2]);

        let local_matrix = local_translation * local_rotation_matrix * local_scale_matrix;

        // World matrix = parent_world * local_matrix
        let world_matrix = parent_world * local_matrix;

        // Decompose world matrix back to pos/rot/scale for return
        // Extract translation (position)
        let world_pos = [world_matrix.w.x, world_matrix.w.y, world_matrix.w.z];

        // Extract rotation (from upper 3x3, removing scale)
        let scale_x =
            Vector3::new(world_matrix.x.x, world_matrix.x.y, world_matrix.x.z).magnitude();
        let scale_y =
            Vector3::new(world_matrix.y.x, world_matrix.y.y, world_matrix.y.z).magnitude();
        let scale_z =
            Vector3::new(world_matrix.z.x, world_matrix.z.y, world_matrix.z.z).magnitude();

        // Remove scale from rotation matrix (extract upper 3x3)
        let rot_matrix3 = Matrix3::new(
            world_matrix.x.x / scale_x,
            world_matrix.x.y / scale_x,
            world_matrix.x.z / scale_x,
            world_matrix.y.x / scale_y,
            world_matrix.y.y / scale_y,
            world_matrix.y.z / scale_y,
            world_matrix.z.x / scale_z,
            world_matrix.z.y / scale_z,
            world_matrix.z.z / scale_z,
        );

        let world_rot = Quaternion::from(rot_matrix3);
        let world_rot_arr = [world_rot.s, world_rot.v.x, world_rot.v.y, world_rot.v.z];

        let world_scale = [scale_x, scale_y, scale_z];

        world_transforms.insert(
            bone_name.to_string(),
            (world_pos, world_rot_arr, world_scale),
        );

        // Recurse to children
        if let Some(child_names) = children.get(bone_name) {
            for child_name in child_names {
                Self::compute_world_transforms(
                    child_name,
                    local_transforms,
                    children,
                    bones,
                    world_matrix,
                    world_transforms,
                );
            }
        }
    }

    /// Get the current animation progress (0.0 to 1.0).
    pub fn get_progress(&self) -> f32 {
        self.progress
    }

    /// Check if currently in a transition.
    pub fn is_transitioning(&self) -> bool {
        self.transition_progress < 1.0
    }
}

/// Interpolate between two 3D vectors.
fn lerp_vec3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Interpolate between two quaternions using SLERP.
fn slerp_quat(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    // Quaternion SLERP
    let mut dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];

    let mut b = b;
    if dot < 0.0 {
        dot = -dot;
        b = [-b[0], -b[1], -b[2], -b[3]];
    }

    if dot > 0.9995 {
        // Close enough, use linear interpolation
        return [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
            a[3] + (b[3] - a[3]) * t,
        ];
    }

    let theta_0 = dot.acos();
    let sin_theta_0 = theta_0.sin();
    let theta = theta_0 * t;
    let sin_theta = theta.sin();

    let s0 = (theta_0 - theta).sin() / sin_theta_0;
    let s1 = sin_theta / sin_theta_0;

    [
        a[0] * s0 + b[0] * s1,
        a[1] * s0 + b[1] * s1,
        a[2] * s0 + b[2] * s1,
        a[3] * s0 + b[3] * s1,
    ]
}

/// Interpolate between two quaternions using linear interpolation (simpler).
fn interpolate_quat(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];

    // Ensure shortest path
    if dot < 0.0 {
        return [
            a[0] + (-b[0] - a[0]) * t,
            a[1] + (-b[1] - a[1]) * t,
            a[2] + (-b[2] - a[2]) * t,
            a[3] + (-b[3] - a[3]) * t,
        ];
    }

    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

/// Interpolate between two 3D vectors.
fn interpolate_vec3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    lerp_vec3(a, b, t)
}

/// Create a standard quad mesh for a body part.
pub fn create_quad_mesh(
    width: f32,
    height: f32,
    depth: f32,
    texture_region: TextureRegion,
) -> MeshData {
    let w = width / 2.0;
    let h = height;
    let d = depth / 2.0;

    let vertices = vec![
        // Front face
        ModelVertex {
            position: [-w, 0.0, -d],
            normal: [0.0, 0.0, -1.0],
            uv: [texture_region.u_min, texture_region.v_max],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, 0.0, -d],
            normal: [0.0, 0.0, -1.0],
            uv: [texture_region.u_max, texture_region.v_max],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, height, -d],
            normal: [0.0, 0.0, -1.0],
            uv: [texture_region.u_max, texture_region.v_min],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, height, -d],
            normal: [0.0, 0.0, -1.0],
            uv: [texture_region.u_min, texture_region.v_min],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        // Back face
        ModelVertex {
            position: [-w, 0.0, d],
            normal: [0.0, 0.0, 1.0],
            uv: [texture_region.u_max, texture_region.v_max],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, 0.0, d],
            normal: [0.0, 0.0, 1.0],
            uv: [texture_region.u_min, texture_region.v_max],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, height, d],
            normal: [0.0, 0.0, 1.0],
            uv: [texture_region.u_min, texture_region.v_min],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, height, d],
            normal: [0.0, 0.0, 1.0],
            uv: [texture_region.u_max, texture_region.v_min],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
    ];

    let indices = [
        0, 1, 2, 2, 3, 0, 5, 4, 7, 7, 6, 5, 3, 2, 6, 6, 7, 3, 0, 4, 5, 5, 1, 0, 3, 7, 4, 4, 0, 3,
        1, 5, 6, 6, 2, 1,
    ];

    MeshData {
        vertices,
        indices: indices.to_vec(),
        texture_region: Some(texture_region),
    }
}

/// Create a cuboid mesh with proper per-face UV mapping for mob textures.
/// Dimensions are in 1/16 block units (LCE model coordinates).
/// texture_region specifies the base UV region on the 64x32 or 64x64 texture atlas.
pub fn create_cuboid_mesh(
    width: f32,
    height: f32,
    depth: f32,
    texture_region: TextureRegion,
) -> MeshData {
    let w = width / 2.0;
    let h = height;
    let d = depth / 2.0;

    // UV coordinates are in texture atlas space (0.0 to 1.0)
    // texture_region defines the base region for this model part
    let u0 = texture_region.u_min;
    let u1 = texture_region.u_max;
    let v0 = texture_region.v_min;
    let v1 = texture_region.v_max;

    // Calculate UV spans for each face based on the texture region dimensions
    // For standard 64x32 texture: u spans 8/64 per 1 unit width, v spans 8/32 per 1 unit height
    let du = (u1 - u0) / width;
    let dv = (v1 - v0) / height;
    let dd = (u1 - u0) / depth; // Depth uses U axis for sides

    let vertices = vec![
        // Bottom face (y=0)
        ModelVertex {
            position: [-w, 0.0, -d],
            normal: [0.0, -1.0, 0.0],
            uv: [u0 + w * du, v0 + d * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, 0.0, -d],
            normal: [0.0, -1.0, 0.0],
            uv: [u1 - w * du, v0 + d * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, 0.0, d],
            normal: [0.0, -1.0, 0.0],
            uv: [u1 - w * du, v1 - d * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, 0.0, d],
            normal: [0.0, -1.0, 0.0],
            uv: [u0 + w * du, v1 - d * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        // Top face (y=h)
        ModelVertex {
            position: [-w, h, -d],
            normal: [0.0, 1.0, 0.0],
            uv: [u0 + w * du, v0 + d * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, h, -d],
            normal: [0.0, 1.0, 0.0],
            uv: [u1 - w * du, v0 + d * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, h, d],
            normal: [0.0, 1.0, 0.0],
            uv: [u1 - w * du, v1 - d * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, h, d],
            normal: [0.0, 1.0, 0.0],
            uv: [u0 + w * du, v1 - d * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        // Front face (z = -d)
        ModelVertex {
            position: [-w, 0.0, -d],
            normal: [0.0, 0.0, -1.0],
            uv: [u0 + w * du, v1],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, 0.0, -d],
            normal: [0.0, 0.0, -1.0],
            uv: [u1 - w * du, v1],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, h, -d],
            normal: [0.0, 0.0, -1.0],
            uv: [u1 - w * du, v1 - h * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, h, -d],
            normal: [0.0, 0.0, -1.0],
            uv: [u0 + w * du, v1 - h * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        // Back face (z = d)
        ModelVertex {
            position: [-w, 0.0, d],
            normal: [0.0, 0.0, 1.0],
            uv: [u1 - w * du, v1],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, 0.0, d],
            normal: [0.0, 0.0, 1.0],
            uv: [u0 + w * du, v1],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, h, d],
            normal: [0.0, 0.0, 1.0],
            uv: [u0 + w * du, v1 - h * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, h, d],
            normal: [0.0, 0.0, 1.0],
            uv: [u1 - w * du, v1 - h * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        // Left face (x = -w)
        ModelVertex {
            position: [-w, 0.0, -d],
            normal: [-1.0, 0.0, 0.0],
            uv: [u0, v1 - d * dd],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, 0.0, d],
            normal: [-1.0, 0.0, 0.0],
            uv: [u0 + d * dd, v1 - d * dd],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, h, d],
            normal: [-1.0, 0.0, 0.0],
            uv: [u0 + d * dd, v1 - h * dv - d * dd],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, h, -d],
            normal: [-1.0, 0.0, 0.0],
            uv: [u0, v1 - h * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        // Right face (x = w)
        ModelVertex {
            position: [w, 0.0, -d],
            normal: [1.0, 0.0, 0.0],
            uv: [u0 + d * dd, v1 - d * dd],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, 0.0, d],
            normal: [1.0, 0.0, 0.0],
            uv: [u0, v1 - d * dd],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, h, d],
            normal: [1.0, 0.0, 0.0],
            uv: [u0, v1 - h * dv - d * dd],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, h, -d],
            normal: [1.0, 0.0, 0.0],
            uv: [u0 + d * dd, v1 - h * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
    ];

    let indices = [
        // Bottom
        0, 2, 1, 2, 0, 3, // Top
        4, 5, 6, 6, 7, 4, // Front
        8, 9, 10, 10, 11, 8, // Back
        11, 10, 15, 15, 14, 11, // Left
        12, 13, 14, 14, 15, 12, // Right
        9, 8, 12, 12, 13, 9,
    ];

    let w = width / 2.0;
    let h = height;
    let d = depth / 2.0;

    let u_min = texture_region.u_min;
    let u_max = texture_region.u_max;
    let v_min = texture_region.v_min;
    let v_max = texture_region.v_max;

    let vertices = vec![
        // Bottom face
        ModelVertex {
            position: [-w, 0.0, -d],
            normal: [0.0, -1.0, 0.0],
            uv: [u_min, v_max],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, 0.0, -d],
            normal: [0.0, -1.0, 0.0],
            uv: [u_max, v_max],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, 0.0, d],
            normal: [0.0, -1.0, 0.0],
            uv: [u_max, v_min],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, 0.0, d],
            normal: [0.0, -1.0, 0.0],
            uv: [u_min, v_min],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        // Top face
        ModelVertex {
            position: [-w, h, -d],
            normal: [0.0, 1.0, 0.0],
            uv: [u_min, v_min],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, h, -d],
            normal: [0.0, 1.0, 0.0],
            uv: [u_max, v_min],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, h, d],
            normal: [0.0, 1.0, 0.0],
            uv: [u_max, v_max],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, h, d],
            normal: [0.0, 1.0, 0.0],
            uv: [u_min, v_max],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        // Front face
        ModelVertex {
            position: [-w, 0.0, -d],
            normal: [0.0, 0.0, -1.0],
            uv: [u_min, v_max],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, 0.0, -d],
            normal: [0.0, 0.0, -1.0],
            uv: [u_max, v_max],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, h, -d],
            normal: [0.0, 0.0, -1.0],
            uv: [u_max, v_min],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, h, -d],
            normal: [0.0, 0.0, -1.0],
            uv: [u_min, v_min],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        // Back face
        ModelVertex {
            position: [-w, 0.0, d],
            normal: [0.0, 0.0, 1.0],
            uv: [u_min, v_max],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, 0.0, d],
            normal: [0.0, 0.0, 1.0],
            uv: [u_max, v_max],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, h, d],
            normal: [0.0, 0.0, 1.0],
            uv: [u_max, v_min],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, h, d],
            normal: [0.0, 0.0, 1.0],
            uv: [u_min, v_min],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        // Left face
        ModelVertex {
            position: [-w, 0.0, -d],
            normal: [-1.0, 0.0, 0.0],
            uv: [u_max, v_max],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, 0.0, d],
            normal: [-1.0, 0.0, 0.0],
            uv: [u_min, v_max],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, h, d],
            normal: [-1.0, 0.0, 0.0],
            uv: [u_min, v_min],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, h, -d],
            normal: [-1.0, 0.0, 0.0],
            uv: [u_max, v_min],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        // Right face
        ModelVertex {
            position: [w, 0.0, -d],
            normal: [1.0, 0.0, 0.0],
            uv: [u_min, v_max],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, 0.0, d],
            normal: [1.0, 0.0, 0.0],
            uv: [u_max, v_max],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, h, d],
            normal: [1.0, 0.0, 0.0],
            uv: [u_max, v_min],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, h, -d],
            normal: [1.0, 0.0, 0.0],
            uv: [u_min, v_min],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
    ];

    let indices = [
        0, 2, 1, 2, 0, 3, 4, 5, 6, 6, 7, 4, 8, 9, 10, 10, 11, 8, 11, 10, 15, 15, 14, 11, 12, 13,
        14, 14, 15, 12, 9, 8, 12, 12, 13, 9,
    ];

    MeshData {
        vertices,
        indices: indices.to_vec(),
        texture_region: Some(TextureRegion {
            u_min: 0.0,
            v_min: 0.0,
            u_max: 1.0,
            v_max: 1.0,
        }),
    }
}

/// Generate entity mesh data from a MobModel with animation transforms.
/// This combines all bone meshes into a single mesh with animated transforms applied.
pub fn generate_mob_mesh(
    model: &MobModel,
    animation_controller: &AnimationController,
    texture_layer: u16,
) -> (Vec<EntityVertex>, Vec<u32>) {
    use cgmath::{InnerSpace, Matrix4, Quaternion, Vector3, Vector4};

    let transforms = animation_controller.get_bone_transforms(model);
    let mut all_vertices = Vec::new();
    let mut all_indices = Vec::new();
    let mut vertex_offset = 0u32;

    // Process each bone in the model
    for (bone_name, bone) in &model.bones {
        if let Some(mesh) = &bone.mesh {
            // Get the transform for this bone
            let (pos, rot, scale) = transforms.get(bone_name).copied().unwrap_or((
                bone.position,
                bone.rotation,
                bone.scale,
            ));

            // Build model matrix for this bone
            let translation = Matrix4::from_translation(Vector3::new(pos[0], pos[1], pos[2]));
            let rotation = Quaternion::new(rot[0], rot[1], rot[2], rot[3]);
            let rotation_matrix = Matrix4::from(rotation);
            let scale_matrix = Matrix4::from_nonuniform_scale(scale[0], scale[1], scale[2]);

            let bone_matrix = translation * rotation_matrix * scale_matrix;

            // Transform all vertices in this mesh
            for vertex in &mesh.vertices {
                // Use Vector4 with w=1 for position (points)
                let local_pos = Vector4::new(
                    vertex.position[0],
                    vertex.position[1],
                    vertex.position[2],
                    1.0,
                );
                let world_pos = bone_matrix * local_pos;

                // Transform normal (use Vector4 with w=0 for direction vectors)
                let normal =
                    Vector4::new(vertex.normal[0], vertex.normal[1], vertex.normal[2], 0.0);
                let _world_normal = rotation_matrix * normal;
                // Normal calculated for future lighting use
                let _ = Vector3::new(_world_normal.x, _world_normal.y, _world_normal.z).normalize();

                // Create EntityVertex
                let entity_vertex = EntityVertex::new(
                    (world_pos.x * 16.0) as i32,
                    (world_pos.y * 16.0) as i32,
                    (world_pos.z * 16.0) as i32,
                    // UV: use the first texture region or default
                    (vertex.uv[0] * 255.0) as u8,
                    (vertex.uv[1] * 255.0) as u8,
                    texture_layer,
                    0xFFFFFFFF,
                );
                all_vertices.push(entity_vertex);
            }

            // Add indices with offset
            for idx in &mesh.indices {
                all_indices.push(idx + vertex_offset);
            }

            vertex_offset += mesh.vertices.len() as u32;
        }
    }

    (all_vertices, all_indices)
}

/// Create a GpuEntity from a MobModel with animation.
pub fn create_mob_gpu_entity(
    device: &wgpu::Device,
    entity_id: i32,
    entity_type: EntityType,
    position: mclre_core::Vec3<f64>,
    yaw: f32,
    pitch: f32,
    model: &MobModel,
    animation_controller: &AnimationController,
) -> GpuEntity {
    let texture_layer = model.texture_layer;
    let (vertices, indices) = generate_mob_mesh(model, animation_controller, texture_layer);
    let mesh = create_entity_mesh_buffers(device, &vertices, &indices);

    GpuEntity::new(
        entity_id,
        entity_type,
        position,
        yaw,
        pitch,
        mesh,
        indices.len() as u32,
    )
}

/// Standard mob model generator for common mob types.
pub fn create_standard_mob_model(entity_type: EntityType) -> MobModel {
    let mut model = MobModel {
        entity_type,
        bones: HashMap::new(),
        root_bone: "body".to_string(),
        animations: HashMap::new(),
        texture_layer: get_texture_layer(entity_type),
        scale: 1.0,
        shadow_size: get_shadow_size(entity_type),
        shadow_y_offset: 0.0,
    };

    // Create basic body parts based on entity type
    match entity_type {
        EntityType::Zombie
        | EntityType::Skeleton
        | EntityType::ZombiePigman
        | EntityType::WitherSkeleton => {
            create_humanoid_model(&mut model);
        }
        EntityType::Creeper => {
            create_creeper_model(&mut model);
        }
        EntityType::Spider | EntityType::CaveSpider => {
            create_spider_model(&mut model);
        }
        EntityType::Enderman => {
            create_enderman_model(&mut model);
        }
        EntityType::Cow | EntityType::Mooshroom => {
            create_cow_model(&mut model);
        }
        EntityType::Pig => {
            create_pig_model(&mut model);
        }
        EntityType::Sheep => {
            create_sheep_model(&mut model);
        }
        EntityType::Chicken => {
            create_chicken_model(&mut model);
        }
        EntityType::Wolf => {
            create_wolf_model(&mut model);
        }
        EntityType::Villager => {
            create_villager_model(&mut model);
        }
        EntityType::Ghast => {
            create_ghast_model(&mut model);
        }
        EntityType::Blaze => {
            create_blaze_model(&mut model);
        }
        EntityType::Slime | EntityType::MagmaCube => {
            create_slime_model(&mut model);
        }
        EntityType::EnderDragon => {
            create_dragon_model(&mut model);
        }
        EntityType::Wither => {
            create_wither_model(&mut model);
        }
        _ => {
            // Default to simple box
            create_simple_box_model(&mut model);
        }
    }

    // Add standard animations
    add_standard_animations(&mut model);

    model
}

fn get_texture_layer(entity_type: EntityType) -> u16 {
    match entity_type {
        EntityType::Player => 0,
        EntityType::Chicken => 1,
        EntityType::Cow => 2,
        EntityType::Pig => 3,
        EntityType::Sheep => 4,
        EntityType::Wolf => 5,
        EntityType::Villager => 6,
        EntityType::Mooshroom => 7,
        EntityType::Squid => 8,
        EntityType::Bat => 9,
        EntityType::Zombie => 10,
        EntityType::Creeper => 11,
        EntityType::Skeleton => 12,
        EntityType::Spider => 13,
        EntityType::ZombiePigman => 14,
        EntityType::Slime => 15,
        EntityType::Enderman => 16,
        EntityType::Silverfish => 17,
        EntityType::CaveSpider => 18,
        EntityType::Ghast => 19,
        EntityType::MagmaCube => 20,
        EntityType::Blaze => 21,
        EntityType::WitherSkeleton => 22,
        EntityType::Witch => 23,
        EntityType::EnderDragon => 24,
        EntityType::Wither => 25,
        _ => 0,
    }
}

fn get_shadow_size(entity_type: EntityType) -> f32 {
    match entity_type {
        EntityType::EnderDragon => 4.0,
        EntityType::Wither => 2.0,
        EntityType::Ghast => 1.5,
        EntityType::Enderman => 0.5,
        EntityType::Blaze => 0.5,
        _ => 0.5,
    }
}

// Helper functions to create specific mob models
fn create_humanoid_model(model: &mut MobModel) {
    // LCE HumanoidModel (base for Zombie, Skeleton, Player)
    // Texture: 64x32
    // Body parts in 1/16 block units (LCE model coordinates)

    // Body (root)
    model.bones.insert(
        "body".to_string(),
        Bone {
            name: "body".to_string(),
            parent: None,
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                8.0,
                12.0,
                4.0, // width, height, depth in 1/16 blocks
                TextureRegion {
                    u_min: 16.0 / 64.0,
                    v_min: 16.0 / 32.0,
                    u_max: 24.0 / 64.0,
                    v_max: 28.0 / 32.0,
                },
            )),
            children: vec![
                "head".to_string(),
                "left_arm".to_string(),
                "right_arm".to_string(),
                "left_leg".to_string(),
                "right_leg".to_string(),
            ],
        },
    );

    // Head
    model.bones.insert(
        "head".to_string(),
        Bone {
            name: "head".to_string(),
            parent: Some("body".to_string()),
            position: [0.0, 0.0, 0.0], // Relative to body
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                8.0,
                8.0,
                8.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 0.0 / 32.0,
                    u_max: 8.0 / 64.0,
                    v_max: 8.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    // Left arm (arm0)
    model.bones.insert(
        "left_arm".to_string(),
        Bone {
            name: "left_arm".to_string(),
            parent: Some("body".to_string()),
            position: [-5.0 / 16.0, 2.0 / 16.0, 0.0], // LCE: setPos(-5, 2, 0) in 1/16 units
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                4.0,
                12.0,
                4.0,
                TextureRegion {
                    u_min: 40.0 / 64.0,
                    v_min: 16.0 / 32.0,
                    u_max: 44.0 / 64.0,
                    v_max: 28.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    // Right arm (arm1) - mirrored
    model.bones.insert(
        "right_arm".to_string(),
        Bone {
            name: "right_arm".to_string(),
            parent: Some("body".to_string()),
            position: [5.0 / 16.0, 2.0 / 16.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                4.0,
                12.0,
                4.0,
                TextureRegion {
                    u_min: 44.0 / 64.0,
                    v_min: 16.0 / 32.0,
                    u_max: 48.0 / 64.0,
                    v_max: 28.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    // Left leg (leg0)
    model.bones.insert(
        "left_leg".to_string(),
        Bone {
            name: "left_leg".to_string(),
            parent: Some("body".to_string()),
            position: [-1.9 / 16.0, 12.0 / 16.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                4.0,
                12.0,
                4.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 16.0 / 32.0,
                    u_max: 4.0 / 64.0,
                    v_max: 28.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    // Right leg (leg1) - mirrored
    model.bones.insert(
        "right_leg".to_string(),
        Bone {
            name: "right_leg".to_string(),
            parent: Some("body".to_string()),
            position: [1.9 / 16.0, 12.0 / 16.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                4.0,
                12.0,
                4.0,
                TextureRegion {
                    u_min: 4.0 / 64.0,
                    v_min: 16.0 / 32.0,
                    u_max: 8.0 / 64.0,
                    v_max: 28.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );
}

fn create_creeper_model(model: &mut MobModel) {
    // LCE CreeperModel - Texture: 64x32
    // Body parts in 1/16 block units

    // Body (root) - LCE: body at y=4 offset
    model.bones.insert(
        "body".to_string(),
        Bone {
            name: "body".to_string(),
            parent: None,
            position: [0.0, 4.0 / 16.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                8.0,
                12.0,
                4.0,
                TextureRegion {
                    u_min: 16.0 / 64.0,
                    v_min: 16.0 / 32.0,
                    u_max: 24.0 / 64.0,
                    v_max: 28.0 / 32.0,
                },
            )),
            children: vec![
                "head".to_string(),
                "left_leg".to_string(),
                "right_leg".to_string(),
                "left_leg2".to_string(),
                "right_leg2".to_string(),
            ],
        },
    );

    // Head - LCE: head at y=4 offset
    model.bones.insert(
        "head".to_string(),
        Bone {
            name: "head".to_string(),
            parent: Some("body".to_string()),
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                8.0,
                8.0,
                8.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 0.0 / 32.0,
                    u_max: 8.0 / 64.0,
                    v_max: 8.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    // Four legs - LCE positions
    // Leg0: setPos(-2, 16, 4) -> relative to body at y=4
    model.bones.insert(
        "left_leg".to_string(),
        Bone {
            name: "left_leg".to_string(),
            parent: Some("body".to_string()),
            position: [-2.0 / 16.0, (16.0 - 4.0) / 16.0, 4.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                4.0,
                6.0,
                4.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 16.0 / 32.0,
                    u_max: 4.0 / 64.0,
                    v_max: 22.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    model.bones.insert(
        "right_leg".to_string(),
        Bone {
            name: "right_leg".to_string(),
            parent: Some("body".to_string()),
            position: [2.0 / 16.0, (16.0 - 4.0) / 16.0, 4.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                4.0,
                6.0,
                4.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 16.0 / 32.0,
                    u_max: 4.0 / 64.0,
                    v_max: 22.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    model.bones.insert(
        "left_leg2".to_string(),
        Bone {
            name: "left_leg2".to_string(),
            parent: Some("body".to_string()),
            position: [-2.0 / 16.0, (16.0 - 4.0) / 16.0, -4.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                4.0,
                6.0,
                4.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 16.0 / 32.0,
                    u_max: 4.0 / 64.0,
                    v_max: 22.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    model.bones.insert(
        "right_leg2".to_string(),
        Bone {
            name: "right_leg2".to_string(),
            parent: Some("body".to_string()),
            position: [2.0 / 16.0, (16.0 - 4.0) / 16.0, -4.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                4.0,
                6.0,
                4.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 16.0 / 32.0,
                    u_max: 4.0 / 64.0,
                    v_max: 22.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );
}

fn create_spider_model(model: &mut MobModel) {
    // LCE SpiderModel - Texture: 64x32
    // Body parts in 1/16 block units
    // LCE uses yo = 18+6-9 = 15 for vertical offset
    let yo = 15.0 / 16.0;

    // Body0 (small upper body) - LCE: setPos(0, yo, 0)
    model.bones.insert(
        "body0".to_string(),
        Bone {
            name: "body0".to_string(),
            parent: None,
            position: [0.0, yo, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                6.0,
                6.0,
                6.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 0.0 / 32.0,
                    u_max: 6.0 / 64.0,
                    v_max: 6.0 / 32.0,
                },
            )),
            children: vec!["head".to_string()],
        },
    );

    // Body1 (main body) - LCE: setPos(0, yo, 9)
    model.bones.insert(
        "body1".to_string(),
        Bone {
            name: "body1".to_string(),
            parent: None,
            position: [0.0, yo, 9.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                10.0,
                8.0,
                12.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 12.0 / 32.0,
                    u_max: 10.0 / 64.0,
                    v_max: 24.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    // Head - LCE: setPos(0, yo, -3)
    model.bones.insert(
        "head".to_string(),
        Bone {
            name: "head".to_string(),
            parent: Some("body0".to_string()),
            position: [0.0, 0.0, -3.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                8.0,
                8.0,
                8.0,
                TextureRegion {
                    u_min: 32.0 / 64.0,
                    v_min: 4.0 / 32.0,
                    u_max: 40.0 / 64.0,
                    v_max: 12.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    // Eight legs - LCE positions
    // leg0: setPos(-4, yo, 2), leg1: setPos(4, yo, 2)
    // leg2: setPos(-4, yo, 1), leg3: setPos(4, yo, 1)
    // leg4: setPos(-4, yo, 0), leg5: setPos(4, yo, 0)
    // leg6: setPos(-4, yo, -1), leg7: setPos(4, yo, -1)
    let leg_positions = [
        (-4.0 / 16.0, yo, 2.0 / 16.0),
        (4.0 / 16.0, yo, 2.0 / 16.0),
        (-4.0 / 16.0, yo, 1.0 / 16.0),
        (4.0 / 16.0, yo, 1.0 / 16.0),
        (-4.0 / 16.0, yo, 0.0),
        (4.0 / 16.0, yo, 0.0),
        (-4.0 / 16.0, yo, -1.0 / 16.0),
        (4.0 / 16.0, yo, -1.0 / 16.0),
    ];

    for (i, pos) in leg_positions.iter().enumerate() {
        model.bones.insert(
            format!("leg_{}", i),
            Bone {
                name: format!("leg_{}", i),
                parent: None, // LCE: legs are direct children of root
                position: [pos.0, pos.1, pos.2],
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: Some(create_cuboid_mesh(
                    16.0,
                    2.0,
                    2.0,
                    TextureRegion {
                        u_min: 18.0 / 64.0,
                        v_min: 0.0 / 32.0,
                        u_max: 34.0 / 64.0,
                        v_max: 2.0 / 32.0,
                    },
                )),
                children: vec![],
            },
        );
    }
}

fn create_enderman_model(model: &mut MobModel) {
    // Similar to humanoid but taller and thinner
    create_humanoid_model(model);

    // Adjust body parts for enderman proportions
    if let Some(body) = model.bones.get_mut("body") {
        body.scale = [0.8, 2.5, 0.8];
        body.mesh = Some(create_cuboid_mesh(
            0.48,
            2.5,
            0.48,
            TextureRegion {
                u_min: 18.0 / 64.0,
                v_min: 4.0 / 32.0,
                u_max: 24.0 / 64.0,
                v_max: 22.0 / 32.0,
            },
        ));
    }
    if let Some(head) = model.bones.get_mut("head") {
        head.position = [0.0, 2.0, 0.0];
    }
    if let Some(left_arm) = model.bones.get_mut("left_arm") {
        left_arm.position = [-0.3, 2.0, 0.0];
        left_arm.scale = [0.8, 2.5, 0.8];
    }
    if let Some(right_arm) = model.bones.get_mut("right_arm") {
        right_arm.position = [0.3, 2.0, 0.0];
        right_arm.scale = [0.8, 2.5, 0.8];
    }
    if let Some(left_leg) = model.bones.get_mut("left_leg") {
        left_leg.position = [-0.12, -0.3, 0.0];
        left_leg.scale = [0.8, 2.5, 0.8];
    }
    if let Some(right_leg) = model.bones.get_mut("right_leg") {
        right_leg.position = [0.12, -0.3, 0.0];
        right_leg.scale = [0.8, 2.5, 0.8];
    }
}

fn create_cow_model(model: &mut MobModel) {
    // LCE CowModel - Texture: 64x32
    // Inherits from QuadrupedModel with legSize=12, grow=0
    // LCE: CowModel() : QuadrupedModel(12, 0)
    // Then overrides head, body, adjusts legs

    let leg_size = 12.0;
    let y_offset = (18.0 + 6.0 - leg_size) / 16.0; // LCE: 18 + 6 - legSize

    // Body (root) - LCE CowModel overrides body
    model.bones.insert(
        "body".to_string(),
        Bone {
            name: "body".to_string(),
            parent: None,
            position: [0.0, y_offset, 2.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                12.0,
                18.0,
                10.0,
                TextureRegion {
                    u_min: 18.0 / 64.0,
                    v_min: 4.0 / 32.0,
                    u_max: 30.0 / 64.0,
                    v_max: 22.0 / 32.0,
                },
            )),
            children: vec![
                "head".to_string(),
                "left_front_leg".to_string(),
                "right_front_leg".to_string(),
                "left_back_leg".to_string(),
                "right_back_leg".to_string(),
                "tail".to_string(),
            ],
        },
    );

    // Head - LCE CowModel: head->addBox(-4, -4, -6, 8, 8, 6) at (0, 12-6-2, -8)
    // Then horns at (22,0)
    model.bones.insert(
        "head".to_string(),
        Bone {
            name: "head".to_string(),
            parent: Some("body".to_string()),
            position: [0.0, (12.0 - 6.0 - 2.0) / 16.0, -8.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                8.0,
                8.0,
                6.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 0.0 / 32.0,
                    u_max: 8.0 / 64.0,
                    v_max: 8.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    // Legs - LCE CowModel adjusts leg positions
    // leg0->x -= 1; leg1->x += 1; leg2->x -= 1; leg3->x += 1
    // leg0->z += 0; leg1->z += 0; leg2->z -= 1; leg3->z -= 1
    let leg_positions = [
        (
            "left_front_leg",
            [
                (-3.0 - 1.0) / 16.0,
                (18.0 + 6.0 - leg_size) / 16.0,
                (7.0 + 0.0) / 16.0,
            ],
        ),
        (
            "right_front_leg",
            [
                (3.0 + 1.0) / 16.0,
                (18.0 + 6.0 - leg_size) / 16.0,
                (7.0 + 0.0) / 16.0,
            ],
        ),
        (
            "left_back_leg",
            [
                (-3.0 - 1.0) / 16.0,
                (18.0 + 6.0 - leg_size) / 16.0,
                (-5.0 - 1.0) / 16.0,
            ],
        ),
        (
            "right_back_leg",
            [
                (3.0 + 1.0) / 16.0,
                (18.0 + 6.0 - leg_size) / 16.0,
                (-5.0 - 1.0) / 16.0,
            ],
        ),
    ];

    for (name, pos) in leg_positions {
        model.bones.insert(
            name.to_string(),
            Bone {
                name: name.to_string(),
                parent: Some("body".to_string()),
                position: pos,
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: Some(create_cuboid_mesh(
                    4.0,
                    leg_size,
                    4.0,
                    TextureRegion {
                        u_min: 0.0 / 64.0,
                        v_min: 16.0 / 32.0,
                        u_max: 4.0 / 64.0,
                        v_max: 28.0 / 32.0,
                    },
                )),
                children: vec![],
            },
        );
    }

    // Tail - LCE uses default quadruped tail
    model.bones.insert(
        "tail".to_string(),
        Bone {
            name: "tail".to_string(),
            parent: Some("body".to_string()),
            position: [0.0, (0.65 * 16.0) / 16.0, 0.9],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                1.0,
                12.0,
                2.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 16.0 / 32.0,
                    u_max: 1.0 / 64.0,
                    v_max: 28.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );
}

fn create_pig_model(model: &mut MobModel) {
    // LCE PigModel - Texture: 64x32
    // Inherits from QuadrupedModel with legSize=6, grow=0
    let leg_size = 6.0;
    let y_offset = (18.0 + 6.0 - leg_size) / 16.0;

    // Body
    model.bones.insert(
        "body".to_string(),
        Bone {
            name: "body".to_string(),
            parent: None,
            position: [0.0, y_offset, 2.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                10.0,
                16.0,
                8.0,
                TextureRegion {
                    u_min: 28.0 / 64.0,
                    v_min: 8.0 / 32.0,
                    u_max: 38.0 / 64.0,
                    v_max: 24.0 / 32.0,
                },
            )),
            children: vec![
                "head".to_string(),
                "left_front_leg".to_string(),
                "right_front_leg".to_string(),
                "left_back_leg".to_string(),
                "right_back_leg".to_string(),
                "tail".to_string(),
            ],
        },
    );

    // Head - LCE PigModel adds snout at (16,16) extending to -9 Z
    // Head base from QuadrupedModel: addBox(-4, -4, -8, 8, 8, 8) at (0, 12-6, -6) = (0, 6, -6)
    // Then snout: addBox(-2, 0, -9, 4, 3, 1) at (0, 0, -9) relative to head
    model.bones.insert(
        "head".to_string(),
        Bone {
            name: "head".to_string(),
            parent: Some("body".to_string()),
            position: [0.0, (12.0 - 6.0) / 16.0, -6.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                8.0,
                8.0,
                8.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 0.0 / 32.0,
                    u_max: 8.0 / 64.0,
                    v_max: 8.0 / 32.0,
                },
            )),
            children: vec!["snout".to_string()],
        },
    );

    // Snout - separate bone for proper UV
    model.bones.insert(
        "snout".to_string(),
        Bone {
            name: "snout".to_string(),
            parent: Some("head".to_string()),
            position: [0.0, 0.0, -9.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                4.0,
                3.0,
                1.0,
                TextureRegion {
                    u_min: 16.0 / 64.0,
                    v_min: 16.0 / 32.0,
                    u_max: 20.0 / 64.0,
                    v_max: 19.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    // Legs - use default quadruped leg positions with legSize=6
    let leg_positions = [
        ("left_front_leg", [-3.0 / 16.0, y_offset, 7.0 / 16.0]),
        ("right_front_leg", [3.0 / 16.0, y_offset, 7.0 / 16.0]),
        ("left_back_leg", [-3.0 / 16.0, y_offset, -5.0 / 16.0]),
        ("right_back_leg", [3.0 / 16.0, y_offset, -5.0 / 16.0]),
    ];

    for (name, pos) in leg_positions {
        model.bones.insert(
            name.to_string(),
            Bone {
                name: name.to_string(),
                parent: Some("body".to_string()),
                position: pos,
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: Some(create_cuboid_mesh(
                    4.0,
                    leg_size,
                    4.0,
                    TextureRegion {
                        u_min: 0.0 / 64.0,
                        v_min: 16.0 / 32.0,
                        u_max: 4.0 / 64.0,
                        v_max: 22.0 / 32.0,
                    },
                )),
                children: vec![],
            },
        );
    }

    // Tail
    model.bones.insert(
        "tail".to_string(),
        Bone {
            name: "tail".to_string(),
            parent: Some("body".to_string()),
            position: [0.0, 0.65, 0.9],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                1.0,
                12.0,
                2.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 16.0 / 32.0,
                    u_max: 1.0 / 64.0,
                    v_max: 28.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );
}

fn create_sheep_model(model: &mut MobModel) {
    // LCE SheepModel - Texture: 64x32
    // Inherits from QuadrupedModel with legSize=12, grow=0
    let leg_size = 12.0;
    let y_offset = (18.0 + 6.0 - leg_size) / 16.0;

    // Body - LCE SheepModel overrides body
    model.bones.insert(
        "body".to_string(),
        Bone {
            name: "body".to_string(),
            parent: None,
            position: [0.0, y_offset, 2.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                8.0,
                16.0,
                6.0,
                TextureRegion {
                    u_min: 28.0 / 64.0,
                    v_min: 8.0 / 32.0,
                    u_max: 36.0 / 64.0,
                    v_max: 24.0 / 32.0,
                },
            )),
            children: vec![
                "head".to_string(),
                "left_front_leg".to_string(),
                "right_front_leg".to_string(),
                "left_back_leg".to_string(),
                "right_back_leg".to_string(),
                "tail".to_string(),
            ],
        },
    );

    // Head - LCE SheepModel: head->addBox(-3, -4, -6, 6, 6, 8) at (0, 12-6, -8) = (0, 6, -8)
    // Wool body is separate in LCE (SheepFurModel), we'll handle via metadata
    model.bones.insert(
        "head".to_string(),
        Bone {
            name: "head".to_string(),
            parent: Some("body".to_string()),
            position: [0.0, (12.0 - 6.0) / 16.0, -8.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                6.0,
                6.0,
                8.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 0.0 / 32.0,
                    u_max: 6.0 / 64.0,
                    v_max: 6.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    // Legs - use default quadruped leg positions
    let leg_positions = [
        ("left_front_leg", [-3.0 / 16.0, y_offset, 7.0 / 16.0]),
        ("right_front_leg", [3.0 / 16.0, y_offset, 7.0 / 16.0]),
        ("left_back_leg", [-3.0 / 16.0, y_offset, -5.0 / 16.0]),
        ("right_back_leg", [3.0 / 16.0, y_offset, -5.0 / 16.0]),
    ];

    for (name, pos) in leg_positions {
        model.bones.insert(
            name.to_string(),
            Bone {
                name: name.to_string(),
                parent: Some("body".to_string()),
                position: pos,
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: Some(create_cuboid_mesh(
                    4.0,
                    leg_size,
                    4.0,
                    TextureRegion {
                        u_min: 0.0 / 64.0,
                        v_min: 16.0 / 32.0,
                        u_max: 4.0 / 64.0,
                        v_max: 28.0 / 32.0,
                    },
                )),
                children: vec![],
            },
        );
    }

    // Tail
    model.bones.insert(
        "tail".to_string(),
        Bone {
            name: "tail".to_string(),
            parent: Some("body".to_string()),
            position: [0.0, 0.65, 0.9],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                1.0,
                12.0,
                2.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 16.0 / 32.0,
                    u_max: 1.0 / 64.0,
                    v_max: 28.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );
}

fn create_chicken_model(model: &mut MobModel) {
    // LCE ChickenModel - Texture: 64x32
    // LCE uses yo = 16 for vertical offset (1.0 in block units)
    let yo = 1.0;

    // Body - LCE: addBox(-3, -4, -3, 6, 8, 6) at (0, yo, 0)
    model.bones.insert(
        "body".to_string(),
        Bone {
            name: "body".to_string(),
            parent: None,
            position: [0.0, yo, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                6.0,
                8.0,
                6.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 9.0 / 32.0,
                    u_max: 6.0 / 64.0,
                    v_max: 17.0 / 32.0,
                },
            )),
            children: vec![
                "head".to_string(),
                "left_leg".to_string(),
                "right_leg".to_string(),
                "left_wing".to_string(),
                "right_wing".to_string(),
            ],
        },
    );

    // Head - LCE: addBox(-2, -6, -2, 4, 6, 3) at (0, -1+yo, -4)
    model.bones.insert(
        "head".to_string(),
        Bone {
            name: "head".to_string(),
            parent: Some("body".to_string()),
            position: [0.0, (-1.0 + 16.0) / 16.0 - yo, -4.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                4.0,
                6.0,
                3.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 0.0 / 32.0,
                    u_max: 4.0 / 64.0,
                    v_max: 6.0 / 32.0,
                },
            )),
            children: vec!["beak".to_string(), "red_thing".to_string()],
        },
    );

    // Beak - LCE: addBox(-2, -4, -4, 4, 2, 2) at (0, -1+yo, -4)
    model.bones.insert(
        "beak".to_string(),
        Bone {
            name: "beak".to_string(),
            parent: Some("head".to_string()),
            position: [0.0, 0.0, -4.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                4.0,
                2.0,
                2.0,
                TextureRegion {
                    u_min: 14.0 / 64.0,
                    v_min: 0.0 / 32.0,
                    u_max: 18.0 / 64.0,
                    v_max: 2.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    // Red thing (wattle) - LCE: addBox(-1, -2, -3, 2, 2, 2) at (0, -1+yo, -4)
    model.bones.insert(
        "red_thing".to_string(),
        Bone {
            name: "red_thing".to_string(),
            parent: Some("head".to_string()),
            position: [0.0, 0.0, -4.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                2.0,
                2.0,
                2.0,
                TextureRegion {
                    u_min: 14.0 / 64.0,
                    v_min: 4.0 / 32.0,
                    u_max: 16.0 / 64.0,
                    v_max: 6.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    // Legs - LCE: leg0 at (-2, 3+yo, 1), leg1 at (1, 3+yo, 1)
    // Leg size: 3x5x3 in LCE units
    model.bones.insert(
        "left_leg".to_string(),
        Bone {
            name: "left_leg".to_string(),
            parent: Some("body".to_string()),
            position: [-2.0 / 16.0, (3.0 + 16.0) / 16.0 - yo, 1.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                3.0,
                5.0,
                3.0,
                TextureRegion {
                    u_min: 26.0 / 64.0,
                    v_min: 0.0 / 32.0,
                    u_max: 29.0 / 64.0,
                    v_max: 5.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    model.bones.insert(
        "right_leg".to_string(),
        Bone {
            name: "right_leg".to_string(),
            parent: Some("body".to_string()),
            position: [1.0 / 16.0, (3.0 + 16.0) / 16.0 - yo, 1.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                3.0,
                5.0,
                3.0,
                TextureRegion {
                    u_min: 26.0 / 64.0,
                    v_min: 0.0 / 32.0,
                    u_max: 29.0 / 64.0,
                    v_max: 5.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    // Wings - LCE: wing0 at (-4, -3+yo, 0), wing1 at (4, -3+yo, 0)
    // Wing size: 1x4x6
    model.bones.insert(
        "left_wing".to_string(),
        Bone {
            name: "left_wing".to_string(),
            parent: Some("body".to_string()),
            position: [-4.0 / 16.0, (-3.0 + 16.0) / 16.0 - yo, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                1.0,
                4.0,
                6.0,
                TextureRegion {
                    u_min: 24.0 / 64.0,
                    v_min: 13.0 / 32.0,
                    u_max: 25.0 / 64.0,
                    v_max: 19.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    model.bones.insert(
        "right_wing".to_string(),
        Bone {
            name: "right_wing".to_string(),
            parent: Some("body".to_string()),
            position: [4.0 / 16.0, (-3.0 + 16.0) / 16.0 - yo, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                1.0,
                4.0,
                6.0,
                TextureRegion {
                    u_min: 24.0 / 64.0,
                    v_min: 13.0 / 32.0,
                    u_max: 25.0 / 64.0,
                    v_max: 19.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );
}

fn create_wolf_model(model: &mut MobModel) {
    // LCE WolfModel - Texture: 64x32
    // LCE WolfModel has legSize = 8
    // Body parts in 1/16 block units
    let leg_size = 8.0;
    let head_height = (12.0 + 9.5 - leg_size) / 16.0;
    let body_y = (11.0 + 11.0 - leg_size) / 16.0;
    let leg_y = (18.0 + 6.0 - leg_size) / 16.0;
    let tail_y = (2.0 + 18.0 - leg_size) / 16.0;

    // Head - LCE: addBox(-3, -3, -2, 6, 6, 4) at (-1, headHeight, -7)
    model.bones.insert(
        "head".to_string(),
        Bone {
            name: "head".to_string(),
            parent: None, // LCE WolfModel has head as root
            position: [-1.0 / 16.0, head_height, -7.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                6.0,
                6.0,
                4.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 0.0 / 32.0,
                    u_max: 6.0 / 64.0,
                    v_max: 6.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    // Body - LCE: addBox(-4, -2, -3, 6, 9, 6) at (0, 11+11-legSize, 2)
    model.bones.insert(
        "body".to_string(),
        Bone {
            name: "body".to_string(),
            parent: None,
            position: [0.0, body_y, 2.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                6.0,
                9.0,
                6.0,
                TextureRegion {
                    u_min: 18.0 / 64.0,
                    v_min: 14.0 / 32.0,
                    u_max: 24.0 / 64.0,
                    v_max: 23.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    // UpperBody - LCE: addBox(-4, -3, -3, 8, 6, 7) at (-1, 11+11-legSize, 2)
    model.bones.insert(
        "upper_body".to_string(),
        Bone {
            name: "upper_body".to_string(),
            parent: None,
            position: [-1.0 / 16.0, (11.0 + 11.0 - leg_size) / 16.0, 2.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                8.0,
                6.0,
                7.0,
                TextureRegion {
                    u_min: 21.0 / 64.0,
                    v_min: 0.0 / 32.0,
                    u_max: 29.0 / 64.0,
                    v_max: 6.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    // Legs - LCE: legs are 2x8x2
    // leg0: setPos(-2.5, 18+6-legSize, 7)
    model.bones.insert(
        "left_front_leg".to_string(),
        Bone {
            name: "left_front_leg".to_string(),
            parent: None,
            position: [-2.5 / 16.0, leg_y, 7.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                2.0,
                leg_size,
                2.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 18.0 / 32.0,
                    u_max: 2.0 / 64.0,
                    v_max: 26.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    model.bones.insert(
        "right_front_leg".to_string(),
        Bone {
            name: "right_front_leg".to_string(),
            parent: None,
            position: [0.5 / 16.0, leg_y, 7.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                2.0,
                leg_size,
                2.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 18.0 / 32.0,
                    u_max: 2.0 / 64.0,
                    v_max: 26.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    model.bones.insert(
        "left_back_leg".to_string(),
        Bone {
            name: "left_back_leg".to_string(),
            parent: None,
            position: [-2.5 / 16.0, leg_y, -4.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                2.0,
                leg_size,
                2.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 18.0 / 32.0,
                    u_max: 2.0 / 64.0,
                    v_max: 26.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    model.bones.insert(
        "right_back_leg".to_string(),
        Bone {
            name: "right_back_leg".to_string(),
            parent: None,
            position: [0.5 / 16.0, leg_y, -4.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                2.0,
                leg_size,
                2.0,
                TextureRegion {
                    u_min: 0.0 / 64.0,
                    v_min: 18.0 / 32.0,
                    u_max: 2.0 / 64.0,
                    v_max: 26.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    // Tail - LCE: addBox(-1, 0, -1, 2, 8, 2) at (-1, 2+18-legSize, 8)
    model.bones.insert(
        "tail".to_string(),
        Bone {
            name: "tail".to_string(),
            parent: None,
            position: [-1.0 / 16.0, (2.0 + 18.0 - leg_size) / 16.0, 8.0 / 16.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                2.0,
                8.0,
                2.0,
                TextureRegion {
                    u_min: 9.0 / 64.0,
                    v_min: 18.0 / 32.0,
                    u_max: 11.0 / 64.0,
                    v_max: 26.0 / 32.0,
                },
            )),
            children: vec![],
        },
    );

    // UpperBody is separate from body in LCE WolfModel
    // The upper_body is used for sitting animation
}

fn create_villager_model(model: &mut MobModel) {
    // Similar to humanoid but with different proportions
    create_humanoid_model(model);

    if let Some(body) = model.bones.get_mut("body") {
        body.scale = [0.6, 1.5, 0.6];
    }
    if let Some(head) = model.bones.get_mut("head") {
        head.scale = [1.0, 1.2, 1.0];
    }
}

fn create_ghast_model(model: &mut MobModel) {
    // Body (large floating body)
    model.bones.insert(
        "body".to_string(),
        Bone {
            name: "body".to_string(),
            parent: None,
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                4.0,
                4.0,
                4.0,
                TextureRegion {
                    u_min: 0.0,
                    v_min: 0.0,
                    u_max: 1.0,
                    v_max: 1.0,
                },
            )),
            children: vec![
                "tentacle_1".to_string(),
                "tentacle_2".to_string(),
                "tentacle_3".to_string(),
                "tentacle_4".to_string(),
                "tentacle_5".to_string(),
                "tentacle_6".to_string(),
                "tentacle_7".to_string(),
                "tentacle_8".to_string(),
                "tentacle_9".to_string(),
            ],
        },
    );

    // Tentacles
    for i in 0..9 {
        let angle = (i as f32 / 9.0) * 2.0 * std::f32::consts::PI;
        let x = 2.0 * angle.cos();
        let z = 2.0 * angle.sin();

        model.bones.insert(
            format!("tentacle_{}", i + 1),
            Bone {
                name: format!("tentacle_{}", i + 1),
                parent: Some("body".to_string()),
                position: [x, -2.0, z],
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: Some(create_cuboid_mesh(
                    0.3,
                    3.0,
                    0.3,
                    TextureRegion {
                        u_min: 0.0,
                        v_min: 0.0,
                        u_max: 1.0,
                        v_max: 1.0,
                    },
                )),
                children: vec![],
            },
        );
    }
}

fn create_blaze_model(model: &mut MobModel) {
    // Body (head + rods)
    model.bones.insert(
        "body".to_string(),
        Bone {
            name: "body".to_string(),
            parent: None,
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                0.6,
                0.6,
                0.6,
                TextureRegion {
                    u_min: 0.0,
                    v_min: 0.0,
                    u_max: 1.0,
                    v_max: 1.0,
                },
            )),
            children: vec![
                "rod_1".to_string(),
                "rod_2".to_string(),
                "rod_3".to_string(),
                "rod_4".to_string(),
                "rod_5".to_string(),
                "rod_6".to_string(),
                "rod_7".to_string(),
                "rod_8".to_string(),
                "rod_9".to_string(),
                "rod_10".to_string(),
                "rod_11".to_string(),
                "rod_12".to_string(),
            ],
        },
    );

    // Blaze rods
    for i in 0..12 {
        let angle = (i as f32 / 12.0) * 2.0 * std::f32::consts::PI;
        let y = 0.0;
        let x = 0.8 * angle.cos();
        let z = 0.8 * angle.sin();

        model.bones.insert(
            format!("rod_{}", i + 1),
            Bone {
                name: format!("rod_{}", i + 1),
                parent: Some("body".to_string()),
                position: [x, y, z],
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: Some(create_cuboid_mesh(
                    0.1,
                    1.2,
                    0.1,
                    TextureRegion {
                        u_min: 0.0,
                        v_min: 0.0,
                        u_max: 1.0,
                        v_max: 1.0,
                    },
                )),
                children: vec![],
            },
        );
    }
}

fn create_slime_model(model: &mut MobModel) {
    // Simple cube body
    model.bones.insert(
        "body".to_string(),
        Bone {
            name: "body".to_string(),
            parent: None,
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                2.0,
                2.0,
                2.0,
                TextureRegion {
                    u_min: 0.0,
                    v_min: 0.0,
                    u_max: 1.0,
                    v_max: 1.0,
                },
            )),
            children: vec![],
        },
    );
}

fn create_dragon_model(model: &mut MobModel) {
    // Body
    model.bones.insert(
        "body".to_string(),
        Bone {
            name: "body".to_string(),
            parent: None,
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                16.0,
                8.0,
                16.0,
                TextureRegion {
                    u_min: 0.0,
                    v_min: 0.0,
                    u_max: 1.0,
                    v_max: 1.0,
                },
            )),
            children: vec![
                "head".to_string(),
                "left_wing".to_string(),
                "right_wing".to_string(),
                "tail_1".to_string(),
                "tail_2".to_string(),
                "tail_3".to_string(),
            ],
        },
    );

    // Head
    model.bones.insert(
        "head".to_string(),
        Bone {
            name: "head".to_string(),
            parent: Some("body".to_string()),
            position: [0.0, 4.0, -12.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                4.0,
                4.0,
                4.0,
                TextureRegion {
                    u_min: 0.0,
                    v_min: 0.0,
                    u_max: 1.0,
                    v_max: 1.0,
                },
            )),
            children: vec![],
        },
    );

    // Wings
    for (name, pos) in [
        ("left_wing", [-8.0, 4.0, 0.0]),
        ("right_wing", [8.0, 4.0, 0.0]),
    ] {
        model.bones.insert(
            name.to_string(),
            Bone {
                name: name.to_string(),
                parent: Some("body".to_string()),
                position: pos,
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: Some(create_quad_mesh(
                    8.0,
                    6.0,
                    0.5,
                    TextureRegion {
                        u_min: 0.0,
                        v_min: 0.0,
                        u_max: 1.0,
                        v_max: 1.0,
                    },
                )),
                children: vec![],
            },
        );
    }

    // Tail segments
    for (i, pos) in [
        ("tail_1", [0.0, 3.0, 12.0]),
        ("tail_2", [0.0, 2.0, 18.0]),
        ("tail_3", [0.0, 1.0, 24.0]),
    ]
    .iter()
    .enumerate()
    {
        model.bones.insert(
            pos.0.to_string(),
            Bone {
                name: pos.0.to_string(),
                parent: if i == 0 {
                    Some("body".to_string())
                } else {
                    Some(format!("tail_{}", i))
                },
                position: pos.1,
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [
                    1.0 - i as f32 * 0.1,
                    1.0 - i as f32 * 0.1,
                    1.0 - i as f32 * 0.1,
                ],
                mesh: Some(create_cuboid_mesh(
                    6.0 - i as f32 * 1.0,
                    6.0 - i as f32 * 1.0,
                    6.0 - i as f32 * 1.0,
                    TextureRegion {
                        u_min: 0.0,
                        v_min: 0.0,
                        u_max: 1.0,
                        v_max: 1.0,
                    },
                )),
                children: vec![],
            },
        );
    }
}

fn create_wither_model(model: &mut MobModel) {
    // Central body
    model.bones.insert(
        "body".to_string(),
        Bone {
            name: "body".to_string(),
            parent: None,
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                0.9,
                0.9,
                0.9,
                TextureRegion {
                    u_min: 0.0,
                    v_min: 0.0,
                    u_max: 1.0,
                    v_max: 1.0,
                },
            )),
            children: vec![
                "head_center".to_string(),
                "head_left".to_string(),
                "head_right".to_string(),
                "rib_1".to_string(),
                "rib_2".to_string(),
                "rib_3".to_string(),
            ],
        },
    );

    // Three heads
    for (name, pos) in [
        ("head_center", [0.0, 1.2, 0.0]),
        ("head_left", [-1.0, 1.2, 0.0]),
        ("head_right", [1.0, 1.2, 0.0]),
    ] {
        model.bones.insert(
            name.to_string(),
            Bone {
                name: name.to_string(),
                parent: Some("body".to_string()),
                position: pos,
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: Some(create_cuboid_mesh(
                    0.7,
                    0.7,
                    0.7,
                    TextureRegion {
                        u_min: 0.0,
                        v_min: 0.0,
                        u_max: 1.0,
                        v_max: 1.0,
                    },
                )),
                children: vec![],
            },
        );
    }

    // Ribs
    for (name, pos) in [
        ("rib_1", [0.0, -0.5, -1.5]),
        ("rib_2", [0.0, -0.5, 0.0]),
        ("rib_3", [0.0, -0.5, 1.5]),
    ] {
        model.bones.insert(
            name.to_string(),
            Bone {
                name: name.to_string(),
                parent: Some("body".to_string()),
                position: pos,
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: Some(create_cuboid_mesh(
                    2.0,
                    0.3,
                    0.3,
                    TextureRegion {
                        u_min: 0.0,
                        v_min: 0.0,
                        u_max: 1.0,
                        v_max: 1.0,
                    },
                )),
                children: vec![],
            },
        );
    }
}

fn create_simple_box_model(model: &mut MobModel) {
    model.bones.insert(
        "body".to_string(),
        Bone {
            name: "body".to_string(),
            parent: None,
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh(
                1.0,
                1.0,
                1.0,
                TextureRegion {
                    u_min: 0.0,
                    v_min: 0.0,
                    u_max: 1.0,
                    v_max: 1.0,
                },
            )),
            children: vec![],
        },
    );
}

fn add_standard_animations(model: &mut MobModel) {
    // Idle animation
    model.animations.insert(
        AnimationState::Idle,
        Animation {
            name: "idle".to_string(),
            frames: vec![AnimationFrame {
                duration: 20,
                bone_rotations: HashMap::new(),
                bone_positions: HashMap::new(),
                bone_scales: HashMap::new(),
            }],
            loop_animation: true,
            transition_ticks: 5,
        },
    );

    // Walk animation
    model.animations.insert(
        AnimationState::Walk,
        Animation {
            name: "walk".to_string(),
            frames: vec![
                AnimationFrame {
                    duration: 5,
                    bone_rotations: HashMap::new(),
                    bone_positions: HashMap::new(),
                    bone_scales: HashMap::new(),
                },
                AnimationFrame {
                    duration: 5,
                    bone_rotations: HashMap::new(),
                    bone_positions: HashMap::new(),
                    bone_scales: HashMap::new(),
                },
                AnimationFrame {
                    duration: 5,
                    bone_rotations: HashMap::new(),
                    bone_positions: HashMap::new(),
                    bone_scales: HashMap::new(),
                },
                AnimationFrame {
                    duration: 5,
                    bone_rotations: HashMap::new(),
                    bone_positions: HashMap::new(),
                    bone_scales: HashMap::new(),
                },
            ],
            loop_animation: true,
            transition_ticks: 3,
        },
    );

    // Attack animation
    model.animations.insert(
        AnimationState::Attack,
        Animation {
            name: "attack".to_string(),
            frames: vec![
                AnimationFrame {
                    duration: 3,
                    bone_rotations: HashMap::new(),
                    bone_positions: HashMap::new(),
                    bone_scales: HashMap::new(),
                },
                AnimationFrame {
                    duration: 3,
                    bone_rotations: HashMap::new(),
                    bone_positions: HashMap::new(),
                    bone_scales: HashMap::new(),
                },
                AnimationFrame {
                    duration: 3,
                    bone_rotations: HashMap::new(),
                    bone_positions: HashMap::new(),
                    bone_scales: HashMap::new(),
                },
                AnimationFrame {
                    duration: 3,
                    bone_rotations: HashMap::new(),
                    bone_positions: HashMap::new(),
                    bone_scales: HashMap::new(),
                },
                AnimationFrame {
                    duration: 5,
                    bone_rotations: HashMap::new(),
                    bone_positions: HashMap::new(),
                    bone_scales: HashMap::new(),
                },
            ],
            loop_animation: false,
            transition_ticks: 2,
        },
    );

    // Hurt animation
    model.animations.insert(
        AnimationState::Hurt,
        Animation {
            name: "hurt".to_string(),
            frames: vec![
                AnimationFrame {
                    duration: 2,
                    bone_rotations: HashMap::new(),
                    bone_positions: HashMap::new(),
                    bone_scales: HashMap::new(),
                },
                AnimationFrame {
                    duration: 3,
                    bone_rotations: HashMap::new(),
                    bone_positions: HashMap::new(),
                    bone_scales: HashMap::new(),
                },
                AnimationFrame {
                    duration: 3,
                    bone_rotations: HashMap::new(),
                    bone_positions: HashMap::new(),
                    bone_scales: HashMap::new(),
                },
            ],
            loop_animation: false,
            transition_ticks: 1,
        },
    );

    // Death animation
    model.animations.insert(
        AnimationState::Death,
        Animation {
            name: "death".to_string(),
            frames: vec![
                AnimationFrame {
                    duration: 5,
                    bone_rotations: HashMap::new(),
                    bone_positions: HashMap::new(),
                    bone_scales: HashMap::new(),
                },
                AnimationFrame {
                    duration: 5,
                    bone_rotations: HashMap::new(),
                    bone_positions: HashMap::new(),
                    bone_scales: HashMap::new(),
                },
                AnimationFrame {
                    duration: 5,
                    bone_rotations: HashMap::new(),
                    bone_positions: HashMap::new(),
                    bone_scales: HashMap::new(),
                },
                AnimationFrame {
                    duration: 10,
                    bone_rotations: HashMap::new(),
                    bone_positions: HashMap::new(),
                    bone_scales: HashMap::new(),
                },
            ],
            loop_animation: false,
            transition_ticks: 1,
        },
    );
}

/// Registry for mob models.
pub struct MobModelRegistry {
    models: HashMap<EntityType, Arc<MobModel>>,
}

impl MobModelRegistry {
    pub fn new() -> Self {
        let mut registry = Self {
            models: HashMap::new(),
        };
        registry.register_all();
        registry
    }

    fn register_all(&mut self) {
        let entity_types = [
            EntityType::Player,
            EntityType::Chicken,
            EntityType::Cow,
            EntityType::Pig,
            EntityType::Sheep,
            EntityType::Wolf,
            EntityType::Villager,
            EntityType::Mooshroom,
            EntityType::Squid,
            EntityType::Bat,
            EntityType::Zombie,
            EntityType::Creeper,
            EntityType::Skeleton,
            EntityType::Spider,
            EntityType::ZombiePigman,
            EntityType::Slime,
            EntityType::Enderman,
            EntityType::Silverfish,
            EntityType::CaveSpider,
            EntityType::Ghast,
            EntityType::MagmaCube,
            EntityType::Blaze,
            EntityType::WitherSkeleton,
            EntityType::Witch,
            EntityType::EnderDragon,
            EntityType::Wither,
        ];

        for entity_type in entity_types {
            let model = create_standard_mob_model(entity_type);
            self.models.insert(entity_type, Arc::new(model));
        }
    }

    pub fn get(&self, entity_type: EntityType) -> Option<Arc<MobModel>> {
        self.models.get(&entity_type).cloned()
    }

    pub fn get_or_default(&self, entity_type: EntityType) -> Arc<MobModel> {
        self.models
            .get(&entity_type)
            .cloned()
            .unwrap_or_else(|| Arc::new(create_simple_box_model_for_type(entity_type)))
    }
}

fn create_simple_box_model_for_type(entity_type: EntityType) -> MobModel {
    let mut model = MobModel {
        entity_type,
        bones: HashMap::new(),
        root_bone: "body".to_string(),
        animations: HashMap::new(),
        texture_layer: get_texture_layer(entity_type),
        scale: 1.0,
        shadow_size: get_shadow_size(entity_type),
        shadow_y_offset: 0.0,
    };
    create_simple_box_model(&mut model);
    add_standard_animations(&mut model);
    model
}

#[cfg(test)]
mod tests {
    use super::*;
    use cgmath::{Matrix4, Quaternion, Vector3};

    /// Test that parent-child transform composition works correctly.
    /// A child bone at local position (1, 0, 0) relative to a parent at (0, 1, 0)
    /// should have world position (1, 1, 0).
    #[test]
    fn test_parent_child_transform_composition() {
        let mut model = MobModel {
            entity_type: EntityType::Zombie,
            bones: HashMap::new(),
            root_bone: "body".to_string(),
            animations: HashMap::new(),
            texture_layer: 0,
            scale: 1.0,
            shadow_size: 0.5,
            shadow_y_offset: 0.0,
        };

        // Create parent bone at (0, 1, 0)
        model.bones.insert(
            "body".to_string(),
            Bone {
                name: "body".to_string(),
                parent: None,
                position: [0.0, 1.0, 0.0],
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: None,
                children: vec!["head".to_string()],
            },
        );

        // Create child bone at (1, 0, 0) relative to parent
        model.bones.insert(
            "head".to_string(),
            Bone {
                name: "head".to_string(),
                parent: Some("body".to_string()),
                position: [1.0, 0.0, 0.0],
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: None,
                children: vec![],
            },
        );

        // Create animation controller with no animation (uses default pose)
        let controller = AnimationController::new();

        // Get world transforms
        let transforms = controller.get_bone_transforms(&model);

        // Body should be at its local position (0, 1, 0) since it has no parent
        let body_transform = transforms.get("body").expect("body transform missing");
        assert!(
            (body_transform.0[0] - 0.0).abs() < 0.001,
            "body x pos: {}",
            body_transform.0[0]
        );
        assert!(
            (body_transform.0[1] - 1.0).abs() < 0.001,
            "body y pos: {}",
            body_transform.0[1]
        );
        assert!(
            (body_transform.0[2] - 0.0).abs() < 0.001,
            "body z pos: {}",
            body_transform.0[2]
        );

        // Head should be at world position (1, 1, 0) = parent(0,1,0) + local(1,0,0)
        let head_transform = transforms.get("head").expect("head transform missing");
        assert!(
            (head_transform.0[0] - 1.0).abs() < 0.001,
            "head x pos: {}",
            head_transform.0[0]
        );
        assert!(
            (head_transform.0[1] - 1.0).abs() < 0.001,
            "head y pos: {}",
            head_transform.0[1]
        );
        assert!(
            (head_transform.0[2] - 0.0).abs() < 0.001,
            "head z pos: {}",
            head_transform.0[2]
        );
    }

    /// Test that rotation is composed correctly through hierarchy.
    #[test]
    fn test_rotation_composition() {
        let mut model = MobModel {
            entity_type: EntityType::Zombie,
            bones: HashMap::new(),
            root_bone: "body".to_string(),
            animations: HashMap::new(),
            texture_layer: 0,
            scale: 1.0,
            shadow_size: 0.5,
            shadow_y_offset: 0.0,
        };

        // Parent rotated 90 degrees around Y
        let rot_90_y =
            Quaternion::from_axis_angle(Vector3::unit_y(), Rad(std::f32::consts::PI / 2.0));
        model.bones.insert(
            "body".to_string(),
            Bone {
                name: "body".to_string(),
                parent: None,
                position: [0.0, 0.0, 0.0],
                rotation: [rot_90_y.s, rot_90_y.v.x, rot_90_y.v.y, rot_90_y.v.z],
                scale: [1.0, 1.0, 1.0],
                mesh: None,
                children: vec!["head".to_string()],
            },
        );

        // Child at local position (1, 0, 0) - should be rotated to (0, 0, -1) in world
        model.bones.insert(
            "head".to_string(),
            Bone {
                name: "head".to_string(),
                parent: Some("body".to_string()),
                position: [1.0, 0.0, 0.0],
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: None,
                children: vec![],
            },
        );

        let controller = AnimationController::new();
        let transforms = controller.get_bone_transforms(&model);

        let head_transform = transforms.get("head").expect("head transform missing");
        // After 90° Y rotation, (1, 0, 0) becomes (0, 0, -1)
        assert!(
            (head_transform.0[0] - 0.0).abs() < 0.001,
            "head x pos: {}",
            head_transform.0[0]
        );
        assert!(
            (head_transform.0[1] - 0.0).abs() < 0.001,
            "head y pos: {}",
            head_transform.0[1]
        );
        assert!(
            (head_transform.0[2] - (-1.0)).abs() < 0.001,
            "head z pos: {}",
            head_transform.0[2]
        );
    }

    /// Test that scale is composed correctly through hierarchy.
    #[test]
    fn test_scale_composition() {
        let mut model = MobModel {
            entity_type: EntityType::Zombie,
            bones: HashMap::new(),
            root_bone: "body".to_string(),
            animations: HashMap::new(),
            texture_layer: 0,
            scale: 1.0,
            shadow_size: 0.5,
            shadow_y_offset: 0.0,
        };

        // Parent scaled by 2
        model.bones.insert(
            "body".to_string(),
            Bone {
                name: "body".to_string(),
                parent: None,
                position: [0.0, 0.0, 0.0],
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [2.0, 2.0, 2.0],
                mesh: None,
                children: vec!["head".to_string()],
            },
        );

        // Child at local position (1, 0, 0) with scale 1
        // World position should be (2, 0, 0) and world scale (2, 2, 2)
        model.bones.insert(
            "head".to_string(),
            Bone {
                name: "head".to_string(),
                parent: Some("body".to_string()),
                position: [1.0, 0.0, 0.0],
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: None,
                children: vec![],
            },
        );

        let controller = AnimationController::new();
        let transforms = controller.get_bone_transforms(&model);

        let head_transform = transforms.get("head").expect("head transform missing");
        assert!(
            (head_transform.0[0] - 2.0).abs() < 0.001,
            "head x pos: {}",
            head_transform.0[0]
        );
        assert!(
            (head_transform.2[0] - 2.0).abs() < 0.001,
            "head scale x: {}",
            head_transform.2[0]
        );
        assert!(
            (head_transform.2[1] - 2.0).abs() < 0.001,
            "head scale y: {}",
            head_transform.2[1]
        );
        assert!(
            (head_transform.2[2] - 2.0).abs() < 0.001,
            "head scale z: {}",
            head_transform.2[2]
        );
    }

    /// Test three-level hierarchy (grandparent -> parent -> child)
    #[test]
    fn test_three_level_hierarchy() {
        let mut model = MobModel {
            entity_type: EntityType::Zombie,
            bones: HashMap::new(),
            root_bone: "body".to_string(),
            animations: HashMap::new(),
            texture_layer: 0,
            scale: 1.0,
            shadow_size: 0.5,
            shadow_y_offset: 0.0,
        };

        // Body at (0, 2, 0)
        model.bones.insert(
            "body".to_string(),
            Bone {
                name: "body".to_string(),
                parent: None,
                position: [0.0, 2.0, 0.0],
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: None,
                children: vec!["head".to_string()],
            },
        );

        // Head at (0, 1, 0) relative to body
        model.bones.insert(
            "head".to_string(),
            Bone {
                name: "head".to_string(),
                parent: Some("body".to_string()),
                position: [0.0, 1.0, 0.0],
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: None,
                children: vec!["hat".to_string()],
            },
        );

        // Hat at (0, 1, 0) relative to head
        model.bones.insert(
            "hat".to_string(),
            Bone {
                name: "hat".to_string(),
                parent: Some("head".to_string()),
                position: [0.0, 1.0, 0.0],
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: None,
                children: vec![],
            },
        );

        let controller = AnimationController::new();
        let transforms = controller.get_bone_transforms(&model);

        let hat_transform = transforms.get("hat").expect("hat transform missing");
        // Hat world position = body(0,2,0) + head(0,1,0) + hat(0,1,0) = (0, 4, 0)
        assert!(
            (hat_transform.0[0] - 0.0).abs() < 0.001,
            "hat x pos: {}",
            hat_transform.0[0]
        );
        assert!(
            (hat_transform.0[1] - 4.0).abs() < 0.001,
            "hat y pos: {}",
            hat_transform.0[1]
        );
        assert!(
            (hat_transform.0[2] - 0.0).abs() < 0.001,
            "hat z pos: {}",
            hat_transform.0[2]
        );
    }
}
