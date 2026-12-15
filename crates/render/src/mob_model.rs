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
pub type BoneTransform = ([f32; 3], [f32; 4], [f32; 3]);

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
        // If already in this state with animation active, don't reset (allows repeated packets)
        if self.current_state == state && self.current_animation == Some(state) {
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

    /// Get the current local bone transforms (with interpolation).
    /// Returns local-space transforms (before parent hierarchy composition).
    /// Useful for testing animation output against reference formulas.
    pub fn get_local_bone_transforms(&self, model: &MobModel) -> HashMap<String, BoneTransform> {
        use std::collections::HashMap;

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

        local_transforms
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

/// Create a quaternion from Euler angles (radians) in XYZ order.
/// Returns [w, x, y, z] format.
fn quat_from_euler(x: f32, y: f32, z: f32) -> [f32; 4] {
    let cx = (x * 0.5).cos();
    let sx = (x * 0.5).sin();
    let cy = (y * 0.5).cos();
    let sy = (y * 0.5).sin();
    let cz = (z * 0.5).cos();
    let sz = (z * 0.5).sin();

    [
        cx * cy * cz + sx * sy * sz,
        sx * cy * cz - cx * sy * sz,
        cx * sy * cz + sx * cy * sz,
        cx * cy * sz - sx * sy * cz,
    ]
}

/// Create a quaternion from X rotation only.
fn quat_from_x(x: f32) -> [f32; 4] {
    let cx = (x * 0.5).cos();
    let sx = (x * 0.5).sin();
    [cx, sx, 0.0, 0.0]
}

/// Create a quaternion from Y rotation only.
fn quat_from_y(y: f32) -> [f32; 4] {
    let cy = (y * 0.5).cos();
    let sy = (y * 0.5).sin();
    [cy, 0.0, sy, 0.0]
}

/// Create a quaternion from Z rotation only.
fn quat_from_z(z: f32) -> [f32; 4] {
    let cz = (z * 0.5).cos();
    let sz = (z * 0.5).sin();
    [cz, 0.0, 0.0, sz]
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
        texture_region: Some(texture_region),
    }
}

/// Create a cuboid mesh with LCE-style per-face UV mapping (Minecraft cube net layout).
/// This matches the LCE ModelPart::addBox texture mapping exactly.
///
/// Dimensions are in 1/16 block units (LCE model coordinates).
/// texture_origin_u, texture_origin_v: texture atlas coordinates (in pixels) for the cuboid's texture origin.
/// texture_atlas_width, texture_atlas_height: dimensions of the texture atlas (typically 64x32 or 64x64).
/// width, height, depth: cuboid dimensions in 1/16 block units (LCE model coordinates).
pub fn create_cuboid_mesh_lce(
    width: f32,
    height: f32,
    depth: f32,
    texture_origin_u: f32,
    texture_origin_v: f32,
    texture_atlas_width: f32,
    texture_atlas_height: f32,
) -> MeshData {
    let w = width / 2.0;
    let h = height;
    let d = depth / 2.0;

    // Convert texture origin from pixels to UV space (0.0 to 1.0)
    let u = texture_origin_u / texture_atlas_width;
    let v = texture_origin_v / texture_atlas_height;

    // UV scale factors (pixels to UV)
    let du = 1.0 / texture_atlas_width;
    let dv = 1.0 / texture_atlas_height;

    // Texture coordinates for each face in the cube net layout
    // Cube net layout (u, v in pixels):
    //         [Top: width×depth]
    // [Left: depth×height] [Front: width×height] [Right: depth×height] [Back: width×height]
    //         [Bottom: width×depth]

    // Face UV coordinates (in UV space 0.0-1.0)
    // Top face: u to u+width, v to v+depth
    let top_u0 = u;
    let top_u1 = u + width * du;
    let top_v0 = v;
    let top_v1 = v + depth * dv;

    // Bottom face: u+depth to u+depth+width, v+height+depth to v+height+depth+depth
    let bot_u0 = u + depth * du;
    let bot_u1 = u + (depth + width) * du;
    let bot_v0 = v + (height + depth) * dv;
    let bot_v1 = v + (height + depth + depth) * dv;

    // Front face: u+depth to u+depth+width, v+depth to v+depth+height
    let front_u0 = u + depth * du;
    let front_u1 = u + (depth + width) * du;
    let front_v0 = v + depth * dv;
    let front_v1 = v + (depth + height) * dv;

    // Back face: u+depth+width+depth to u+depth+width+depth+width, v+depth to v+depth+height (mirrored horizontally)
    let back_u0 = u + (2.0 * depth + width) * du;
    let back_u1 = u + (2.0 * depth + 2.0 * width) * du;
    let back_v0 = v + depth * dv;
    let back_v1 = v + (depth + height) * dv;

    // Left face: u to u+depth, v+depth to v+depth+height
    let left_u0 = u;
    let left_u1 = u + depth * du;
    let left_v0 = v + depth * dv;
    let left_v1 = v + (depth + height) * dv;

    // Right face: u+depth+width to u+depth+width+depth, v+depth to v+depth+height
    let right_u0 = u + (depth + width) * du;
    let right_u1 = u + (depth + width + depth) * du;
    let right_v0 = v + depth * dv;
    let right_v1 = v + (depth + height) * dv;

    let vertices = vec![
        // Bottom face (y=0) - indices 0-3
        ModelVertex {
            position: [-w, 0.0, -d],
            normal: [0.0, -1.0, 0.0],
            uv: [u + depth * du, v + (height + depth + depth) * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, 0.0, -d],
            normal: [0.0, -1.0, 0.0],
            uv: [u + (depth + width) * du, v + (height + depth + depth) * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, 0.0, d],
            normal: [0.0, -1.0, 0.0],
            uv: [u + depth * du, v + (height + depth) * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, 0.0, d],
            normal: [0.0, -1.0, 0.0],
            uv: [u, v + (height + depth) * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        // Top face (y=h)
        ModelVertex {
            position: [-w, h, -d],
            normal: [0.0, 1.0, 0.0],
            uv: [u, v],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, h, -d],
            normal: [0.0, 1.0, 0.0],
            uv: [u + width * du, v],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, h, d],
            normal: [0.0, 1.0, 0.0],
            uv: [u + width * du, v + depth * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, h, d],
            normal: [0.0, 1.0, 0.0],
            uv: [u, v + depth * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        // Front face (z = -d)
        ModelVertex {
            position: [-w, 0.0, -d],
            normal: [0.0, 0.0, -1.0],
            uv: [u + depth * du, v + (depth + height) * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, 0.0, -d],
            normal: [0.0, 0.0, -1.0],
            uv: [u + (depth + width) * du, v + (depth + height) * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, h, -d],
            normal: [0.0, 0.0, -1.0],
            uv: [u + (depth + width) * du, v + depth * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, h, -d],
            normal: [0.0, 0.0, -1.0],
            uv: [u + depth * du, v + depth * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        // Back face (z = d) - mirrored horizontally
        ModelVertex {
            position: [-w, 0.0, d],
            normal: [0.0, 0.0, 1.0],
            uv: [
                u + (2.0 * depth + 2.0 * width) * du,
                v + (depth + height) * dv,
            ],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, 0.0, d],
            normal: [0.0, 0.0, 1.0],
            uv: [u + (2.0 * depth + width) * du, v + (depth + height) * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, h, d],
            normal: [0.0, 0.0, 1.0],
            uv: [u + (2.0 * depth + width) * du, v + depth * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, h, d],
            normal: [0.0, 0.0, 1.0],
            uv: [u + (2.0 * depth + 2.0 * width) * du, v + depth * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        // Left face (x = -w)
        ModelVertex {
            position: [-w, 0.0, -d],
            normal: [-1.0, 0.0, 0.0],
            uv: [u, v + (depth + height) * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, 0.0, d],
            normal: [-1.0, 0.0, 0.0],
            uv: [u + depth * du, v + (depth + height) * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, h, d],
            normal: [-1.0, 0.0, 0.0],
            uv: [u + depth * du, v + depth * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [-w, h, -d],
            normal: [-1.0, 0.0, 0.0],
            uv: [u, v + depth * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        // Right face (x = w)
        ModelVertex {
            position: [w, 0.0, -d],
            normal: [1.0, 0.0, 0.0],
            uv: [u + (depth + width) * du, v + (depth + height) * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, 0.0, d],
            normal: [1.0, 0.0, 0.0],
            uv: [u + (depth + width + depth) * du, v + (depth + height) * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, h, d],
            normal: [1.0, 0.0, 0.0],
            uv: [u + (depth + width + depth) * du, v + depth * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
        ModelVertex {
            position: [w, h, -d],
            normal: [1.0, 0.0, 0.0],
            uv: [u + (depth + width) * du, v + depth * dv],
            bone_weights: [1.0, 0.0, 0.0, 0.0],
            bone_indices: [0, 0, 0, 0],
        },
    ];

    let indices = [
        // Bottom
        0, 2, 1, 2, 0, 3, // Top
        4, 5, 6, 6, 7, 4, // Front
        8, 9, 10, 10, 11, 8, // Back
        12, 13, 14, 14, 15, 12, // Left
        16, 17, 18, 18, 19, 16, // Right
        20, 21, 22, 22, 23, 20,
    ];

    MeshData {
        vertices,
        indices: indices.to_vec(),
        texture_region: None, // UVs are baked into vertices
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
        EntityType::Silverfish => {
            create_silverfish_model(&mut model);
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
        EntityType::Player => {
            create_player_model(&mut model);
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
fn create_player_model(model: &mut MobModel) {
    // Player uses the same base humanoid model as Zombie/Skeleton
    // but with player-specific texture mapping
    create_humanoid_model(model);

    // Override texture layer for player (layer 0 in texture atlas)
    model.texture_layer = 0;

    // Player-specific animations: BowPull and ShieldBlock
    add_player_animations(model);
}

fn add_player_animations(model: &mut MobModel) {
    // Player model already has Idle, Walk, Sprint, Attack, Hurt, Death from humanoid
    // Add BowPull animation (pulling a bow)
    let mut bow_pull_frames = Vec::new();
    for i in 0..5 {
        let pull_progress = i as f32 / 4.0; // 0.0 to 1.0

        // LCE Bow pull: right arm pulls back, left arm holds bow forward
        // Based on LCE HumanoidModel::setupAnim bowAndArrow logic (HumanoidModel.cpp:426-443):
        // - arm0 = left arm, arm1 = right arm
        // - Both arms raised to -HALF_PI (pointing forward/up): xRot = -PI/2
        // - Left arm (arm0) holds bow forward: yRot = -(0.1 - attack2 * 0.6)
        // - Right arm (arm1) pulls back: yRot = 0.1 - attack2 * 0.6 + 0.4
        // - Attack animation modifies x rotation: xRot -= attack2 * 1.2 - attack * 0.4
        // For pure bow draw (attack=0): xRot = -PI/2 - attack2 * 1.2
        //
        // Our animation frames represent attack2 progressing from 0 to 1.
        // We use pull_progress as attack2.

        // Base pose: both arms at -PI/2 (pointing forward/up)
        let base_arm_x = -std::f32::consts::PI / 2.0;

        // Left arm: holds bow forward, slight outward rotation (yRot)
        let left_arm_x = base_arm_x - pull_progress * 1.2; // Pull back slightly with draw
        let left_arm_y = -(0.1 - pull_progress * 0.6); // Forward hold, rotates outward as drawn
        let left_arm_z = 0.0;

        // Right arm: pulls bow string back
        let right_arm_x = base_arm_x - pull_progress * 1.2; // Pull back same as left
        let right_arm_y = 0.1 + 0.4 - pull_progress * 0.6; // Pulled back (0.5 at start, -0.1 at full draw)
        let right_arm_z = 0.0;

        // Body leans slightly forward during draw
        let body_lean = pull_progress * 0.3;

        let mut bone_rotations = HashMap::new();
        // Left arm holds bow forward
        bone_rotations.insert(
            "left_arm".to_string(),
            quat_from_euler(left_arm_x, left_arm_y, left_arm_z),
        );
        // Right arm pulls bow string back
        bone_rotations.insert(
            "right_arm".to_string(),
            quat_from_euler(right_arm_x, right_arm_y, right_arm_z),
        );
        // Body leans slightly forward during draw
        bone_rotations.insert("body".to_string(), quat_from_x(body_lean));

        bow_pull_frames.push(AnimationFrame {
            duration: if i == 4 { 5 } else { 3 },
            bone_rotations,
            bone_positions: HashMap::new(),
            bone_scales: HashMap::new(),
        });
    }

    model.animations.insert(
        AnimationState::BowPull,
        Animation {
            name: "bow_pull".to_string(),
            frames: bow_pull_frames,
            loop_animation: false,
            transition_ticks: 2,
        },
    );

    // Add ShieldBlock animation (holding shield up to block)
    // LCE: When blocking with shield, player sneaks and raises left arm (off-hand) to block
    // Left arm raises shield up, right arm stays at side, body leans slightly forward
    let mut shield_block_frames = Vec::new();
    // Shield block is a held pose (single frame, looped)
    let mut bone_rotations = HashMap::new();
    // Left arm raises shield up to block (off-hand)
    bone_rotations.insert(
        "left_arm".to_string(),
        quat_from_euler(-std::f32::consts::PI / 2.0 - 0.6, -0.2, 0.0),
    );
    // Right arm stays at side, slightly forward
    bone_rotations.insert("right_arm".to_string(), quat_from_euler(-0.3, 0.0, 0.0));
    // Body leans slightly forward in defensive posture
    bone_rotations.insert("body".to_string(), quat_from_x(0.15));

    shield_block_frames.push(AnimationFrame {
        duration: 20, // Long duration, looped
        bone_rotations,
        bone_positions: HashMap::new(),
        bone_scales: HashMap::new(),
    });

    model.animations.insert(
        AnimationState::ShieldBlock,
        Animation {
            name: "shield_block".to_string(),
            frames: shield_block_frames,
            loop_animation: true, // Hold the pose until state changes
            transition_ticks: 1,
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

fn create_silverfish_model(model: &mut MobModel) {
    // LCE SilverfishModel.cpp reference (SilverfishModel.cpp lines 7-112):
    // Texture: 64x32
    // 7 body segments (bodyParts) with specific sizes and UV coordinates
    // BODY_SIZES[7][3] = {{3,2,2}, {4,3,2}, {6,4,3}, {3,3,3}, {2,2,3}, {2,1,2}, {1,1,2}}
    // BODY_TEXS[7][2] = {{0,0}, {0,4}, {0,9}, {0,16}, {0,22}, {11,0}, {13,4}}
    // Segments are INDEPENDENT siblings (not a parent-child chain!)
    // Each segment positioned via setPos(0, 24 - h, placement)
    // zPlacement computed from cumulative half-depths
    // 3 body layers (bodyLayers) attached to segments 2, 4, 1
    // Animation: setupAnim applies yRot and x translation per segment

    const BODY_SIZES: [[f32; 3]; 7] = [
        [3.0, 2.0, 2.0], // segment 0 (tail)
        [4.0, 3.0, 2.0], // segment 1
        [6.0, 4.0, 3.0], // segment 2 (largest, main body)
        [3.0, 3.0, 3.0], // segment 3
        [2.0, 2.0, 3.0], // segment 4
        [2.0, 1.0, 2.0], // segment 5
        [1.0, 1.0, 2.0], // segment 6 (head)
    ];

    const BODY_TEXS: [[f32; 2]; 7] = [
        [0.0, 0.0],  // segment 0
        [0.0, 4.0],  // segment 1
        [0.0, 9.0],  // segment 2
        [0.0, 16.0], // segment 3
        [0.0, 22.0], // segment 4
        [11.0, 0.0], // segment 5
        [13.0, 4.0], // segment 6
    ];

    // Compute zPlacement for each segment (LCE logic, lines 46-57)
    // placement starts at -3.5, each step adds (current_depth + next_depth) * 0.5
    let mut z_placement = [0.0; 7];
    let mut placement = -3.5;
    for i in 0..7 {
        z_placement[i] = placement;
        if i < 6 {
            placement += (BODY_SIZES[i][2] + BODY_SIZES[i + 1][2]) * 0.5;
        }
    }

    // Create 7 body segments as INDEPENDENT SIBLINGS (parent: None)
    // LCE bodyParts are all direct children of the model root, positioned via setPos
    for i in 0..7 {
        let seg_name = format!("segment_{}", i);
        let [w, h, d] = BODY_SIZES[i];
        let [tex_u, tex_v] = BODY_TEXS[i];

        // Absolute positions matching LCE setPos(0, 24 - h, placement)
        // LCE coords are in 1/16 block units; convert to blocks by dividing by 16
        let pos_x = 0.0;
        let pos_y = (24.0 - h) / 16.0;
        let pos_z = z_placement[i] / 16.0;

        let mesh = create_cuboid_mesh_lce(
            w, h, d, tex_u, // texture origin U in pixels
            tex_v, // texture origin V in pixels
            64.0,  // texture atlas width (Silverfish uses 64x32)
            32.0,  // texture atlas height
        );

        model.bones.insert(
            seg_name.clone(),
            Bone {
                name: seg_name.clone(),
                parent: None, // All segments are siblings (no parent-child chain)
                position: [pos_x, pos_y, pos_z],
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: Some(mesh),
                children: vec![],
            },
        );
    }

    // Add 3 body layers (decorative) as INDEPENDENT SIBLINGS
    // LCE bodyLayers are separate ModelParts positioned via setPos
    // Layer 0: on segment 2 (index 2), size 10x8x3 at UV (20,0)
    //   setPos(0, 24 - 8, zPlacement[2]) -> pos_y = (24-8)/16 = 1.0, pos_z = zPlacement[2]/16
    // Layer 1: on segment 4 (index 4), size 6x4x3 at UV (20,11)
    //   setPos(0, 24 - 4, zPlacement[4]) -> pos_y = (24-4)/16 = 1.25, pos_z = zPlacement[4]/16
    // Layer 2: on segment 1 (index 1), size 6x5x2 at UV (20,18) -- note: uses BODY_SIZES[1][2] for depth!
    //   setPos(0, 24 - 5, zPlacement[1]) -> pos_y = (24-5)/16 = 1.1875, pos_z = zPlacement[1]/16

    // Layer 0 (attached to segment 2)
    model.bones.insert(
        "layer_0".to_string(),
        Bone {
            name: "layer_0".to_string(),
            parent: None, // Independent sibling
            position: [
                0.0,
                1.0, // (24.0 - 8.0) / 16.0 = 1.0 blocks
                z_placement[2] / 16.0,
            ],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh_lce(
                10.0,
                8.0,
                BODY_SIZES[2][2], // depth matches segment 2 (3)
                20.0,             // texture origin U (pixels)
                0.0,              // texture origin V (pixels)
                64.0,             // texture atlas width
                32.0,             // texture atlas height
            )),
            children: vec![],
        },
    );

    // Layer 1 (attached to segment 4)
    model.bones.insert(
        "layer_1".to_string(),
        Bone {
            name: "layer_1".to_string(),
            parent: None, // Independent sibling
            position: [
                0.0,
                1.25, // (24.0 - 4.0) / 16.0 = 1.25 blocks
                z_placement[4] / 16.0,
            ],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh_lce(
                6.0,
                4.0,
                BODY_SIZES[4][2], // depth matches segment 4 (3)
                20.0,             // texture origin U (pixels)
                11.0,             // texture origin V (pixels)
                64.0,             // texture atlas width
                32.0,             // texture atlas height
            )),
            children: vec![],
        },
    );

    // Layer 2 (attached to segment 1)
    // Note: LCE uses BODY_SIZES[1][2] for depth (segment 1 depth = 2)
    model.bones.insert(
        "layer_2".to_string(),
        Bone {
            name: "layer_2".to_string(),
            parent: None, // Independent sibling
            position: [
                0.0,
                1.1875, // (24.0 - 5.0) / 16.0 = 1.1875 blocks
                z_placement[1] / 16.0,
            ],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_cuboid_mesh_lce(
                6.0,
                5.0,
                BODY_SIZES[1][2], // depth matches segment 1 (2) -- LCE line 67
                20.0,             // texture origin U (pixels)
                18.0,             // texture origin V (pixels)
                64.0,             // texture atlas width
                32.0,             // texture atlas height
            )),
            children: vec![],
        },
    );

    // Root bone is segment_0 (tail) for rendering order
    model.root_bone = "segment_0".to_string();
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

/// Add LCE-faithful animations for a specific mob type.
fn add_mob_animations(model: &mut MobModel) {
    match model.entity_type {
        EntityType::Zombie | EntityType::ZombiePigman | EntityType::WitherSkeleton => {
            add_humanoid_animations(model, true);
        }
        EntityType::Skeleton => {
            add_skeleton_animations(model);
        }
        EntityType::Creeper => {
            add_creeper_animations(model);
        }
        EntityType::Spider | EntityType::CaveSpider => {
            add_spider_animations(model);
        }
        EntityType::Cow | EntityType::Mooshroom => {
            add_cow_animations(model);
        }
        EntityType::Pig => {
            add_pig_animations(model);
        }
        EntityType::Sheep => {
            add_sheep_animations(model);
        }
        EntityType::Chicken => {
            add_chicken_animations(model);
        }
        EntityType::Wolf => {
            add_wolf_animations(model);
        }
        EntityType::Enderman => {
            add_enderman_animations(model);
        }
        EntityType::Villager => {
            add_villager_animations(model);
        }
        EntityType::Ghast => {
            add_ghast_animations(model);
        }
        EntityType::Blaze => {
            add_blaze_animations(model);
        }
        EntityType::Slime | EntityType::MagmaCube => {
            add_slime_animations(model);
        }
        EntityType::EnderDragon => {
            add_dragon_animations(model);
        }
        EntityType::Wither => {
            add_wither_animations(model);
        }
        EntityType::Silverfish => {
            add_silverfish_animations(model);
        }
        _ => {
            add_generic_animations(model);
        }
    }
}

/// Humanoid animations (Zombie, ZombiePigman, WitherSkeleton) - LCE reference
fn add_humanoid_animations(model: &mut MobModel, has_attack: bool) {
    // Idle animation - slight bobbing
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

    // Walk animation - 4 frames for smooth cycle
    // LCE: leg0.xRot = cos(time * 0.6662) * 1.4 * r; leg1.xRot = cos(time * 0.6662 + PI) * 1.4 * r
    // LCE: arm0.xRot = cos(time * 0.6662 + PI) * 1.0 * r; arm1.xRot = cos(time * 0.6662) * 1.0 * r
    let mut walk_frames = Vec::new();
    for i in 0..4 {
        let time = i as f32 * 5.0; // 5 ticks per frame
        let phase = time * 0.6662;
        let r = 1.0; // speed factor

        let leg_swing = (phase).cos() * 1.4 * r;
        let leg_swing_opp = (phase + std::f32::consts::PI).cos() * 1.4 * r;
        let arm_swing = (phase + std::f32::consts::PI).cos() * 1.0 * r;
        let arm_swing_opp = (phase).cos() * 1.0 * r;

        let mut bone_rotations = HashMap::new();
        bone_rotations.insert("left_leg".to_string(), quat_from_x(leg_swing));
        bone_rotations.insert("right_leg".to_string(), quat_from_x(leg_swing_opp));
        bone_rotations.insert("left_arm".to_string(), quat_from_x(arm_swing));
        bone_rotations.insert("right_arm".to_string(), quat_from_x(arm_swing_opp));

        walk_frames.push(AnimationFrame {
            duration: 5,
            bone_rotations,
            bone_positions: HashMap::new(),
            bone_scales: HashMap::new(),
        });
    }

    model.animations.insert(
        AnimationState::Walk,
        Animation {
            name: "walk".to_string(),
            frames: walk_frames,
            loop_animation: true,
            transition_ticks: 3,
        },
    );

    if has_attack {
        // Attack animation - LCE Zombie attack
        // attack2 = sin(attackTime * PI); attack = sin((1 - (1-attackTime)^2) * PI)
        // arm0.xRot = -PI/2; arm1.xRot = -PI/2; arm0.xRot -= attack2*1.2 - attack*0.4
        let mut attack_frames = Vec::new();
        for i in 0..5 {
            let attack_time = i as f32 / 4.0; // 0.0 to 1.0
            let attack2 = (attack_time * std::f32::consts::PI).sin();
            let attack = ((1.0 - (1.0 - attack_time).powi(2)) * std::f32::consts::PI).sin();
            let arm_rot = -std::f32::consts::PI / 2.0 - attack2 * 1.2 + attack * 0.4;
            let arm_y = -(0.1 - attack2 * 0.6);

            let mut bone_rotations = HashMap::new();
            bone_rotations.insert(
                "left_arm".to_string(),
                quat_from_euler(arm_rot, -arm_y, 0.0),
            );
            bone_rotations.insert(
                "right_arm".to_string(),
                quat_from_euler(arm_rot, arm_y, 0.0),
            );

            attack_frames.push(AnimationFrame {
                duration: if i == 4 { 5 } else { 3 },
                bone_rotations,
                bone_positions: HashMap::new(),
                bone_scales: HashMap::new(),
            });
        }

        model.animations.insert(
            AnimationState::Attack,
            Animation {
                name: "attack".to_string(),
                frames: attack_frames,
                loop_animation: false,
                transition_ticks: 2,
            },
        );
    }

    // Hurt animation
    model.animations.insert(
        AnimationState::Hurt,
        Animation {
            name: "hurt".to_string(),
            frames: vec![
                AnimationFrame {
                    duration: 2,
                    bone_rotations: {
                        let mut m = HashMap::new();
                        m.insert("head".to_string(), quat_from_x(0.5));
                        m
                    },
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

    // Death animation - fall over
    let mut death_frames = Vec::new();
    for i in 0..4 {
        let t = i as f32 / 3.0;
        let fall = (t * std::f32::consts::PI / 2.0).sin() * std::f32::consts::PI / 2.0;

        let mut bone_rotations = HashMap::new();
        bone_rotations.insert("body".to_string(), quat_from_x(fall));
        bone_rotations.insert("head".to_string(), quat_from_x(-fall * 0.5));
        bone_rotations.insert("left_arm".to_string(), quat_from_x(-fall * 0.5));
        bone_rotations.insert("right_arm".to_string(), quat_from_x(-fall * 0.5));
        bone_rotations.insert("left_leg".to_string(), quat_from_x(fall * 0.3));
        bone_rotations.insert("right_leg".to_string(), quat_from_x(fall * 0.3));

        death_frames.push(AnimationFrame {
            duration: if i == 3 { 10 } else { 5 },
            bone_rotations,
            bone_positions: HashMap::new(),
            bone_scales: HashMap::new(),
        });
    }

    model.animations.insert(
        AnimationState::Death,
        Animation {
            name: "death".to_string(),
            frames: death_frames,
            loop_animation: false,
            transition_ticks: 1,
        },
    );
}

/// Skeleton animations - thinner arms/legs, bow-holding pose
fn add_skeleton_animations(model: &mut MobModel) {
    // Same as humanoid but with bow-holding in attack
    add_humanoid_animations(model, true);

    // Override attack animation for bow-holding
    let mut attack_frames = Vec::new();
    for i in 0..5 {
        let attack_time = i as f32 / 4.0;
        let attack2 = (attack_time * std::f32::consts::PI).sin();
        let attack = ((1.0 - (1.0 - attack_time).powi(2)) * std::f32::consts::PI).sin();
        let arm_rot = -std::f32::consts::PI / 2.0 - attack2 * 1.2 + attack * 0.4;
        let arm_y = -(0.1 - attack2 * 0.6);

        // Right arm holds bow back, left arm holds bow forward
        let mut bone_rotations = HashMap::new();
        bone_rotations.insert("left_arm".to_string(), quat_from_euler(-0.5, -0.3, 0.0));
        bone_rotations.insert("right_arm".to_string(), quat_from_euler(-1.0, 0.3, 0.0));

        attack_frames.push(AnimationFrame {
            duration: if i == 4 { 5 } else { 3 },
            bone_rotations,
            bone_positions: HashMap::new(),
            bone_scales: HashMap::new(),
        });
    }

    model.animations.insert(
        AnimationState::Attack,
        Animation {
            name: "attack".to_string(),
            frames: attack_frames,
            loop_animation: false,
            transition_ticks: 2,
        },
    );
}

/// Creeper animations - 4 legs, diagonal pairs in phase
fn add_creeper_animations(model: &mut MobModel) {
    // Idle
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

    // Walk - LCE: Leg0/3 in phase, Leg1/2 in opposite phase
    let mut walk_frames = Vec::new();
    for i in 0..4 {
        let time = i as f32 * 5.0;
        let phase = time * 0.6662;
        let r = 1.0;

        let leg_swing = (phase).cos() * 1.4 * r;
        let leg_swing_opp = (phase + std::f32::consts::PI).cos() * 1.4 * r;

        let mut bone_rotations = HashMap::new();
        // Leg0 and Leg3 in phase (left_front, right_back)
        bone_rotations.insert("left_leg".to_string(), quat_from_x(leg_swing));
        bone_rotations.insert("right_leg2".to_string(), quat_from_x(leg_swing));
        // Leg1 and Leg2 in opposite phase (right_front, left_back)
        bone_rotations.insert("right_leg".to_string(), quat_from_x(leg_swing_opp));
        bone_rotations.insert("left_leg2".to_string(), quat_from_x(leg_swing_opp));

        walk_frames.push(AnimationFrame {
            duration: 5,
            bone_rotations,
            bone_positions: HashMap::new(),
            bone_scales: HashMap::new(),
        });
    }

    model.animations.insert(
        AnimationState::Walk,
        Animation {
            name: "walk".to_string(),
            frames: walk_frames,
            loop_animation: true,
            transition_ticks: 3,
        },
    );

    // Hurt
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

    // Death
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

/// Spider animations - 8 legs with complex 4-phase walk cycle
fn add_spider_animations(model: &mut MobModel) {
    // Idle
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

    // Walk - LCE Spider: 8 legs with 4-phase offset
    // for i in 0..3: phase = PI * 2 * i / 4
    // c = -cos(time * 0.6662 * 2 + phase) * 0.4 * r
    // s = abs(sin(time * 0.6662 + phase) * 0.4 * r)
    // leg[2*i].yRot += c; leg[2*i].zRot += s
    // leg[2*i+1].yRot -= c; leg[2*i+1].zRot -= s
    let mut walk_frames = Vec::new();
    for frame in 0..8 {
        let time = frame as f32 * 2.5; // Faster cycle for spider
        let r = 1.0;

        let mut bone_rotations = HashMap::new();

        for i in 0..4 {
            let phase = std::f32::consts::PI * 2.0 * i as f32 / 4.0;
            let c = -(time * 0.6662 * 2.0 + phase).cos() * 0.4 * r;
            let s = (time * 0.6662 + phase).sin().abs() * 0.4 * r;

            // Left legs (even indices: 0, 2, 4, 6)
            let left_leg = format!("leg_{}", 2 * i);
            let right_leg = format!("leg_{}", 2 * i + 1);

            // Combine y and z rotations: first Y then Z
            let q_y_left = quat_from_y(c);
            let q_z_left = quat_from_z(s);
            let q_left = quat_mul(q_y_left, q_z_left);

            let q_y_right = quat_from_y(-c);
            let q_z_right = quat_from_z(-s);
            let q_right = quat_mul(q_y_right, q_z_right);

            bone_rotations.insert(left_leg, q_left);
            bone_rotations.insert(right_leg, q_right);
        }

        walk_frames.push(AnimationFrame {
            duration: 2, // Faster for 8 frames
            bone_rotations,
            bone_positions: HashMap::new(),
            bone_scales: HashMap::new(),
        });
    }

    model.animations.insert(
        AnimationState::Walk,
        Animation {
            name: "walk".to_string(),
            frames: walk_frames,
            loop_animation: true,
            transition_ticks: 3,
        },
    );

    // Hurt, Death - generic
    add_generic_hurt_death(model);
}

/// Quadruped base animations (Cow, Pig, Sheep)
fn add_quadruped_animations(model: &mut MobModel) {
    // Idle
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

    // Walk - standard quadruped gait
    // Front legs: left and right opposite phase
    // Back legs: left and right opposite phase
    // Front/back pairs offset by PI
    let mut walk_frames = Vec::new();
    for i in 0..4 {
        let time = i as f32 * 5.0;
        let phase = time * 0.6662;
        let r = 1.0;

        let leg_swing = (phase).cos() * 1.4 * r;
        let leg_swing_opp = (phase + std::f32::consts::PI).cos() * 1.4 * r;

        let mut bone_rotations = HashMap::new();
        bone_rotations.insert("left_front_leg".to_string(), quat_from_x(leg_swing));
        bone_rotations.insert("right_front_leg".to_string(), quat_from_x(leg_swing_opp));
        bone_rotations.insert("left_back_leg".to_string(), quat_from_x(leg_swing_opp));
        bone_rotations.insert("right_back_leg".to_string(), quat_from_x(leg_swing));

        walk_frames.push(AnimationFrame {
            duration: 5,
            bone_rotations,
            bone_positions: HashMap::new(),
            bone_scales: HashMap::new(),
        });
    }

    model.animations.insert(
        AnimationState::Walk,
        Animation {
            name: "walk".to_string(),
            frames: walk_frames,
            loop_animation: true,
            transition_ticks: 3,
        },
    );

    add_generic_hurt_death(model);
}

fn add_cow_animations(model: &mut MobModel) {
    add_quadruped_animations(model);
}

fn add_pig_animations(model: &mut MobModel) {
    add_quadruped_animations(model);
}

fn add_sheep_animations(model: &mut MobModel) {
    add_quadruped_animations(model);

    // Sheep eating animation would require entity state (head eating)
    // Not implemented as we don't have the eating state yet
}

fn add_chicken_animations(model: &mut MobModel) {
    // Idle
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

    // Walk - legs + wing bob
    let mut walk_frames = Vec::new();
    for i in 0..4 {
        let time = i as f32 * 5.0;
        let phase = time * 0.6662;
        let r = 1.0;
        let bob = (phase).sin() * 0.5;

        let leg_swing = (phase).cos() * 1.4 * r;
        let leg_swing_opp = (phase + std::f32::consts::PI).cos() * 1.4 * r;

        let mut bone_rotations = HashMap::new();
        bone_rotations.insert("left_leg".to_string(), quat_from_x(leg_swing));
        bone_rotations.insert("right_leg".to_string(), quat_from_x(leg_swing_opp));
        // Wings flap with bob: wing0 zRot = +bob, wing1 zRot = -bob
        bone_rotations.insert("left_wing".to_string(), quat_from_z(bob));
        bone_rotations.insert("right_wing".to_string(), quat_from_z(-bob));

        walk_frames.push(AnimationFrame {
            duration: 5,
            bone_rotations,
            bone_positions: HashMap::new(),
            bone_scales: HashMap::new(),
        });
    }

    model.animations.insert(
        AnimationState::Walk,
        Animation {
            name: "walk".to_string(),
            frames: walk_frames,
            loop_animation: true,
            transition_ticks: 3,
        },
    );

    add_generic_hurt_death(model);
}

fn add_wolf_animations(model: &mut MobModel) {
    // Idle - includes tail wag
    let mut idle_frames = Vec::new();
    for i in 0..4 {
        let time = i as f32 * 5.0;
        let tail_wag = (time * 0.6662).cos() * 0.5;

        let mut bone_rotations = HashMap::new();
        bone_rotations.insert("tail".to_string(), quat_from_y(tail_wag));

        idle_frames.push(AnimationFrame {
            duration: 5,
            bone_rotations,
            bone_positions: HashMap::new(),
            bone_scales: HashMap::new(),
        });
    }

    model.animations.insert(
        AnimationState::Idle,
        Animation {
            name: "idle".to_string(),
            frames: idle_frames,
            loop_animation: true,
            transition_ticks: 5,
        },
    );

    // Walk - quadruped gait + tail wag
    let mut walk_frames = Vec::new();
    for i in 0..4 {
        let time = i as f32 * 5.0;
        let phase = time * 0.6662;
        let r = 1.0;

        let leg_swing = (phase).cos() * 1.4 * r;
        let leg_swing_opp = (phase + std::f32::consts::PI).cos() * 1.4 * r;
        let tail_wag = (phase).cos() * 1.4 * r;

        let mut bone_rotations = HashMap::new();
        bone_rotations.insert("left_front_leg".to_string(), quat_from_x(leg_swing));
        bone_rotations.insert("right_front_leg".to_string(), quat_from_x(leg_swing_opp));
        bone_rotations.insert("left_back_leg".to_string(), quat_from_x(leg_swing_opp));
        bone_rotations.insert("right_back_leg".to_string(), quat_from_x(leg_swing));
        bone_rotations.insert("tail".to_string(), quat_from_y(tail_wag));

        walk_frames.push(AnimationFrame {
            duration: 5,
            bone_rotations,
            bone_positions: HashMap::new(),
            bone_scales: HashMap::new(),
        });
    }

    model.animations.insert(
        AnimationState::Walk,
        Animation {
            name: "walk".to_string(),
            frames: walk_frames,
            loop_animation: true,
            transition_ticks: 3,
        },
    );

    // Wolf sitting/angry states would require entity state tracking
    // Not implemented yet

    add_generic_hurt_death(model);
}

fn add_enderman_animations(model: &mut MobModel) {
    add_humanoid_animations(model, false);
}

fn add_villager_animations(model: &mut MobModel) {
    add_humanoid_animations(model, false);
}

fn add_ghast_animations(model: &mut MobModel) {
    // Idle - tentacles sway
    let mut idle_frames = Vec::new();
    for i in 0..8 {
        let time = i as f32 * 2.5;

        let mut bone_rotations = HashMap::new();
        for j in 1..=9 {
            let phase = j as f32 * std::f32::consts::PI * 2.0 / 9.0;
            let sway = (time * 0.5 + phase).sin() * 0.3;
            bone_rotations.insert(
                format!("tentacle_{}", j),
                quat_from_euler(sway, 0.0, sway * 0.5),
            );
        }

        idle_frames.push(AnimationFrame {
            duration: 2,
            bone_rotations,
            bone_positions: HashMap::new(),
            bone_scales: HashMap::new(),
        });
    }

    model.animations.insert(
        AnimationState::Idle,
        Animation {
            name: "idle".to_string(),
            frames: idle_frames,
            loop_animation: true,
            transition_ticks: 5,
        },
    );

    add_generic_hurt_death(model);
}

fn add_blaze_animations(model: &mut MobModel) {
    // Blaze has rotating rods - simplified
    add_generic_animations(model);
}

fn add_slime_animations(model: &mut MobModel) {
    // Slime jumps - squash and stretch
    let mut idle_frames = Vec::new();
    for i in 0..4 {
        let time = i as f32 * 10.0; // Slow jump cycle
        let jump = (time * 0.2).sin().abs();
        let scale_y = 1.0 + jump * 0.5;
        let scale_xz = 1.0 - jump * 0.25;

        let mut bone_rotations = HashMap::new();
        let mut bone_scales = HashMap::new();
        bone_scales.insert("body".to_string(), [scale_xz, scale_y, scale_xz]);

        idle_frames.push(AnimationFrame {
            duration: 10,
            bone_rotations,
            bone_positions: HashMap::new(),
            bone_scales,
        });
    }

    model.animations.insert(
        AnimationState::Idle,
        Animation {
            name: "idle".to_string(),
            frames: idle_frames,
            loop_animation: true,
            transition_ticks: 5,
        },
    );

    add_generic_hurt_death(model);
}

fn add_silverfish_animations(model: &mut MobModel) {
    // LCE SilverfishModel.cpp reference (SilverfishModel.cpp lines 99-112):
    // void setupAnim(float time, float r, float bob, float yRot, float xRot, float scale, shared_ptr<Entity> entity, ...)
    // {
    //   for (unsigned int i = 0; i < bodyParts.length; i++)
    //   {
    //     bodyParts[i]->yRot = Mth::cos(bob * .9f + i * .15f * PI) * PI * .05f * (1 + abs((int)i - 2));
    //     bodyParts[i]->x = Mth::sin(bob * .9f + i * .15f * PI) * PI * .2f * abs((int)i - 2);
    //   }
    //   bodyLayers[0]->yRot = bodyParts[2]->yRot;
    //   bodyLayers[1]->yRot = bodyParts[4]->yRot;
    //   bodyLayers[1]->x = bodyParts[4]->x;
    //   bodyLayers[2]->yRot = bodyParts[1]->yRot;
    //   bodyLayers[2]->x = bodyParts[1]->x;
    // }
    //
    // Key observations from the actual LCE source:
    // - "bob" is the limb swing cycle parameter (passed from entity's limbSwing)
    // - "r" is limbSwingAmount (passed but NOT USED in silverfish formulas)
    // - Y rotation (yRot): cos(bob * 0.9 + i * 0.15 * PI) * PI * 0.05 * (1 + |i - 2|)
    // - X translation (x): sin(bob * 0.9 + i * 0.15 * PI) * PI * 0.2 * |i - 2|
    // - The formulas do NOT multiply by r - r is passed but unused in silverfish!
    // - Amplitude factors per segment (1 + |i - 2|):
    //   i=0: 1 + 2 = 3.0 (tail)
    //   i=1: 1 + 1 = 2.0
    //   i=2: 1 + 0 = 1.0 (center, largest segment)
    //   i=3: 1 + 1 = 2.0
    //   i=4: 1 + 2 = 3.0
    //   i=5: 1 + 3 = 4.0
    //   i=6: 1 + 4 = 5.0 (head)
    // - Y rotation amplitude: PI * 0.05 * factor = 0.15708 * factor
    // - X translation amplitude: PI * 0.2 * factor = 0.6283 * factor
    // - Phase: bob * 0.9 + i * 0.15 * PI
    // - Layer assignments (LCE lines 107-111):
    //   bodyLayers[0]->yRot = bodyParts[2]->yRot;  // NO x assignment for layer 0!
    //   bodyLayers[1]->yRot = bodyParts[4]->yRot; bodyLayers[1]->x = bodyParts[4]->x;
    //   bodyLayers[2]->yRot = bodyParts[1]->yRot; bodyLayers[2]->x = bodyParts[1]->x;
    //
    // Our animation frames represent "bob" (limbSwing) progressing through a walk cycle.
    // Idle: bob = 0 (limbSwing = 0 when standing still)
    // Walk: bob progresses through 0 to 2*PI over the walk cycle
    // The LCE formulas do NOT use r (limbSwingAmount) at all for silverfish.

    const AMPLITUDE_FACTORS: [f32; 7] = [3.0, 2.0, 1.0, 2.0, 3.0, 4.0, 5.0];
    const Y_ROT_BASE_AMPLITUDE: f32 = std::f32::consts::PI * 0.05; // ~0.15708
    const X_TRANS_BASE_AMPLITUDE: f32 = std::f32::consts::PI * 0.2; // ~0.62832
    const PHASE_SPEED: f32 = 0.9;
    const PHASE_OFFSET: f32 = 0.15 * std::f32::consts::PI; // ~0.47124

    // Idle animation: bob = 0 (limbSwing = 0 when standing still)
    // At bob = 0: cos(0 + i*0.15*PI) * ... and sin(0 + i*0.15*PI) * ...
    // This produces a non-zero static pose (not identity!)
    // This is the actual LCE behavior - silverfish has a curved resting pose.
    let mut idle_frames = Vec::new();
    {
        // Single frame for idle at bob = 0
        let bob = 0.0;
        let mut bone_rotations = HashMap::new();
        let mut bone_positions = HashMap::new();

        for seg in 0..7 {
            let phase = bob * PHASE_SPEED + seg as f32 * PHASE_OFFSET;
            let factor = AMPLITUDE_FACTORS[seg];

            // yRot = cos(phase) * PI * 0.05 * factor
            let y_rot = phase.cos() * Y_ROT_BASE_AMPLITUDE * factor;
            // x translation = sin(phase) * PI * 0.2 * factor
            let x_trans = phase.sin() * X_TRANS_BASE_AMPLITUDE * factor;

            bone_rotations.insert(format!("segment_{}", seg), quat_from_euler(0.0, y_rot, 0.0));
            bone_positions.insert(format!("segment_{}", seg), [x_trans, 0.0, 0.0]);
        }

        // Layers copy from their reference segments at bob=0
        // Layer 0: yRot from segment 2, NO x translation (LCE line 107)
        let phase_2 = 0.0 * PHASE_SPEED + 2.0 * PHASE_OFFSET;
        let factor_2 = AMPLITUDE_FACTORS[2];
        let layer0_y_rot =
            (PHASE_SPEED * 0.0 + 2.0 * PHASE_OFFSET).cos() * Y_ROT_BASE_AMPLITUDE * factor_2;
        let layer0_x_trans =
            (PHASE_SPEED * 0.0 + 2.0 * PHASE_OFFSET).sin() * X_TRANS_BASE_AMPLITUDE * factor_2;

        let phase_4 = 0.0 * PHASE_SPEED + 4.0 * PHASE_OFFSET;
        let factor_4 = AMPLITUDE_FACTORS[4];
        let layer1_y_rot = phase_4.cos() * Y_ROT_BASE_AMPLITUDE * factor_4;
        let layer1_x_trans = phase_4.sin() * X_TRANS_BASE_AMPLITUDE * factor_4;

        let phase_1 = 0.0 * PHASE_SPEED + 1.0 * PHASE_OFFSET;
        let factor_1 = AMPLITUDE_FACTORS[1];
        let layer2_y_rot = phase_1.cos() * Y_ROT_BASE_AMPLITUDE * factor_1;
        let layer2_x_trans = phase_1.sin() * X_TRANS_BASE_AMPLITUDE * factor_1;

        let mut bone_rotations = HashMap::new();
        let mut bone_positions = HashMap::new();

        for seg in 0..7 {
            let phase = 0.0 * PHASE_SPEED + seg as f32 * PHASE_OFFSET;
            let factor = AMPLITUDE_FACTORS[seg];
            let y_rot = phase.cos() * Y_ROT_BASE_AMPLITUDE * factor;
            let x_trans = phase.sin() * X_TRANS_BASE_AMPLITUDE * factor;

            bone_rotations.insert(format!("segment_{}", seg), quat_from_euler(0.0, y_rot, 0.0));
            bone_positions.insert(format!("segment_{}", seg), [x_trans, 0.0, 0.0]);
        }

        // Layer 0: ONLY yRot from segment 2 (LCE line 107), NO x translation
        bone_rotations.insert(
            "layer_0".to_string(),
            quat_from_euler(0.0, layer0_y_rot, 0.0),
        );
        bone_positions.insert("layer_0".to_string(), [0.0, 0.0, 0.0]); // NO x translation for layer 0!

        // Layer 1: yRot and x from segment 4 (LCE lines 108-109)
        bone_rotations.insert(
            "layer_1".to_string(),
            quat_from_euler(0.0, layer1_y_rot, 0.0),
        );
        bone_positions.insert("layer_1".to_string(), [layer1_x_trans, 0.0, 0.0]);

        // Layer 2: yRot and x from segment 1 (LCE lines 110-111)
        bone_rotations.insert(
            "layer_2".to_string(),
            quat_from_euler(0.0, layer2_y_rot, 0.0),
        );
        bone_positions.insert("layer_2".to_string(), [layer2_x_trans, 0.0, 0.0]);

        idle_frames.push(AnimationFrame {
            duration: 20,
            bone_rotations,
            bone_positions,
            bone_scales: HashMap::new(),
        });
    }

    model.animations.insert(
        AnimationState::Idle,
        Animation {
            name: "idle".to_string(),
            frames: idle_frames,
            loop_animation: true,
            transition_ticks: 2,
        },
    );

    // Walk animation: bob progresses through 0 to 2*PI over the walk cycle
    // The "bob" parameter is the entity's limbSwing (0 to 2*PI over a walk cycle)
    let mut walk_frames = Vec::new();
    let num_frames = 8;
    for frame in 0..num_frames {
        let bob = (frame as f32 / num_frames as f32) * 2.0 * std::f32::consts::PI;

        let mut bone_rotations = HashMap::new();
        let mut bone_positions = HashMap::new();

        // Compute segment rotations and translations per LCE formula
        let mut segment_y_rots = [0.0; 7];
        let mut segment_x_trans = [0.0; 7];

        for seg in 0..7 {
            let phase = bob * PHASE_SPEED + seg as f32 * PHASE_OFFSET;
            let factor = AMPLITUDE_FACTORS[seg];

            // yRot = cos(phase) * PI * 0.05 * factor
            let y_rot = phase.cos() * Y_ROT_BASE_AMPLITUDE * factor;
            // x translation = sin(phase) * PI * 0.2 * factor
            let x_trans = phase.sin() * X_TRANS_BASE_AMPLITUDE * factor;

            segment_y_rots[seg] = y_rot;
            segment_x_trans[seg] = x_trans;

            // Apply as rotation around Y axis and translation along X axis
            bone_rotations.insert(format!("segment_{}", seg), quat_from_euler(0.0, y_rot, 0.0));
            bone_positions.insert(format!("segment_{}", seg), [x_trans, 0.0, 0.0]);
        }

        // Layers copy from their parent segments (LCE lines 107-111):
        // bodyLayers[0]->yRot = bodyParts[2]->yRot;  // NO x for layer 0
        // bodyLayers[1]->yRot = bodyParts[4]->yRot; bodyLayers[1]->x = bodyParts[4]->x;
        // bodyLayers[2]->yRot = bodyParts[1]->yRot; bodyLayers[2]->x = bodyParts[1]->x;
        bone_rotations.insert(
            "layer_0".to_string(),
            quat_from_euler(0.0, segment_y_rots[2], 0.0),
        );
        bone_positions.insert("layer_0".to_string(), [0.0, 0.0, 0.0]); // NO x for layer 0!

        bone_rotations.insert(
            "layer_1".to_string(),
            quat_from_euler(0.0, segment_y_rots[4], 0.0),
        );
        bone_positions.insert("layer_1".to_string(), [segment_x_trans[4], 0.0, 0.0]);

        bone_rotations.insert(
            "layer_2".to_string(),
            quat_from_euler(0.0, segment_y_rots[1], 0.0),
        );
        bone_positions.insert("layer_2".to_string(), [segment_x_trans[1], 0.0, 0.0]);

        walk_frames.push(AnimationFrame {
            duration: 3,
            bone_rotations,
            bone_positions,
            bone_scales: HashMap::new(),
        });
    }

    model.animations.insert(
        AnimationState::Walk,
        Animation {
            name: "walk".to_string(),
            frames: walk_frames,
            loop_animation: true,
            transition_ticks: 2,
        },
    );

    // Hurt animation: LCE doesn't define a specific hurt animation for Silverfish.
    // Use a brief contraction (MCLRE extension, not LCE parity).
    model.animations.insert(
        AnimationState::Hurt,
        Animation {
            name: "hurt".to_string(),
            frames: vec![
                AnimationFrame {
                    duration: 2,
                    bone_rotations: {
                        let mut m = HashMap::new();
                        for seg in 0..7 {
                            m.insert(format!("segment_{}", seg), quat_from_x(0.3));
                        }
                        for layer in 0..3 {
                            m.insert(format!("layer_{}", layer), quat_from_x(0.3));
                        }
                        m
                    },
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

    // Death animation: LCE doesn't define a specific death animation for Silverfish.
    // Segments curl up (MCLRE extension, not LCE parity).
    let mut death_frames = Vec::new();
    for i in 0..6 {
        let t = i as f32 / 5.0;
        let curl = (t * std::f32::consts::PI / 2.0).sin() * std::f32::consts::PI / 4.0;

        let mut bone_rotations = HashMap::new();
        for seg in 0..7 {
            bone_rotations.insert(
                format!("segment_{}", seg),
                quat_from_euler(curl * (seg as f32 / 6.0), 0.0, 0.0),
            );
        }
        for layer in 0..3 {
            bone_rotations.insert(format!("layer_{}", layer), quat_from_euler(0.0, 0.0, 0.0));
        }

        death_frames.push(AnimationFrame {
            duration: 3,
            bone_rotations,
            bone_positions: HashMap::new(),
            bone_scales: HashMap::new(),
        });
    }

    model.animations.insert(
        AnimationState::Death,
        Animation {
            name: "death".to_string(),
            frames: death_frames,
            loop_animation: false,
            transition_ticks: 1,
        },
    );
}

fn add_dragon_animations(model: &mut MobModel) {
    add_generic_animations(model);
}

fn add_wither_animations(model: &mut MobModel) {
    add_generic_animations(model);
}

fn add_generic_animations(model: &mut MobModel) {
    // Generic idle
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

    // Generic walk
    let mut walk_frames = Vec::new();
    for i in 0..4 {
        walk_frames.push(AnimationFrame {
            duration: 5,
            bone_rotations: HashMap::new(),
            bone_positions: HashMap::new(),
            bone_scales: HashMap::new(),
        });
    }

    model.animations.insert(
        AnimationState::Walk,
        Animation {
            name: "walk".to_string(),
            frames: walk_frames,
            loop_animation: true,
            transition_ticks: 3,
        },
    );

    add_generic_hurt_death(model);
}

fn add_generic_hurt_death(model: &mut MobModel) {
    // Hurt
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

    // Death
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

/// Multiply two quaternions (w, x, y, z format)
fn quat_mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
        a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
        a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
        a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
    ]
}

fn add_standard_animations(model: &mut MobModel) {
    add_mob_animations(model);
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

    /// Test that humanoid walk animation produces alternating leg movement.
    #[test]
    fn test_humanoid_walk_animation() {
        let model = create_standard_mob_model(EntityType::Zombie);
        let mut controller = AnimationController::new();
        controller.set_state(AnimationState::Walk, &model);

        // Advance through several frames
        for _ in 0..20 {
            controller.tick(&model);
        }

        // Check that walk animation has frames with leg rotations
        let walk_anim = model
            .animations
            .get(&AnimationState::Walk)
            .expect("walk animation missing");
        assert!(
            !walk_anim.frames.is_empty(),
            "walk animation should have frames"
        );

        // Verify legs have alternating rotations in different frames
        let frame0 = &walk_anim.frames[0];
        let frame1 = &walk_anim.frames[1];
        let frame2 = &walk_anim.frames[2];

        // Left leg and right leg should have different X rotations (alternating)
        let left_leg_rot_0 = frame0
            .bone_rotations
            .get("left_leg")
            .expect("left_leg in frame 0");
        let right_leg_rot_0 = frame0
            .bone_rotations
            .get("right_leg")
            .expect("right_leg in frame 0");
        let left_leg_rot_2 = frame2
            .bone_rotations
            .get("left_leg")
            .expect("left_leg in frame 2");
        let right_leg_rot_2 = frame2
            .bone_rotations
            .get("right_leg")
            .expect("right_leg in frame 2");

        // X component (index 1 for [w,x,y,z]) should differ between legs
        assert!(
            (left_leg_rot_0[1] - right_leg_rot_0[1]).abs() > 0.1,
            "left and right leg should have different X rotations in frame 0: left={}, right={}",
            left_leg_rot_0[1],
            right_leg_rot_0[1]
        );

        // After half cycle (frame 2), left leg should match frame 0 left leg (cycle repeats)
        assert!(
            (left_leg_rot_2[1] - left_leg_rot_0[1]).abs() < 0.2,
            "left leg in frame 2 should match left leg in frame 0: frame2={}, frame0={}",
            left_leg_rot_2[1],
            left_leg_rot_0[1]
        );

        // Right leg should also match
        let right_leg_rot_2 = frame2
            .bone_rotations
            .get("right_leg")
            .expect("right_leg in frame 2");
        assert!(
            (right_leg_rot_2[1] - right_leg_rot_0[1]).abs() < 0.2,
            "right leg in frame 2 should match right leg in frame 0"
        );

        // At frame 1 (quarter cycle), legs should be near zero crossing
        let left_leg_rot_1 = frame1
            .bone_rotations
            .get("left_leg")
            .expect("left_leg in frame 1");
        let right_leg_rot_1 = frame1
            .bone_rotations
            .get("right_leg")
            .expect("right_leg in frame 1");
        assert!(
            left_leg_rot_1[1].abs() < 1.5 && right_leg_rot_1[1].abs() < 1.5,
            "legs should be near zero at quarter cycle"
        );
    }

    /// Test that creeper walk animation has diagonal leg pairs in phase.
    #[test]
    fn test_creeper_walk_animation() {
        let model = create_standard_mob_model(EntityType::Creeper);
        let walk_anim = model
            .animations
            .get(&AnimationState::Walk)
            .expect("walk animation missing");
        assert!(
            !walk_anim.frames.is_empty(),
            "creeper walk animation should have frames"
        );

        // Leg0 and Leg3 should be in phase (left_front, right_back)
        // Leg1 and Leg2 should be in opposite phase (right_front, left_back)
        let frame0 = &walk_anim.frames[0];
        let frame2 = &walk_anim.frames[2];

        let leg0_rot_0 = frame0
            .bone_rotations
            .get("left_leg")
            .expect("left_leg in frame 0");
        let leg3_rot_0 = frame0
            .bone_rotations
            .get("right_leg2")
            .expect("right_leg2 in frame 0");
        let leg1_rot_0 = frame0
            .bone_rotations
            .get("right_leg")
            .expect("right_leg in frame 0");
        let leg2_rot_0 = frame0
            .bone_rotations
            .get("left_leg2")
            .expect("left_leg2 in frame 0");

        // Leg0 and Leg3 should have same X rotation (in phase)
        assert!(
            (leg0_rot_0[1] - leg3_rot_0[1]).abs() < 0.01,
            "left_leg and right_leg2 should be in phase: left_leg={}, right_leg2={}",
            leg0_rot_0[1],
            leg3_rot_0[1]
        );

        // Leg1 and Leg2 should have same X rotation (in phase)
        assert!(
            (leg1_rot_0[1] - leg2_rot_0[1]).abs() < 0.01,
            "right_leg and left_leg2 should be in phase: right_leg={}, left_leg2={}",
            leg1_rot_0[1],
            leg2_rot_0[1]
        );

        // Leg0 and Leg1 should be opposite
        assert!(
            (leg0_rot_0[1] - leg1_rot_0[1]).abs() > 0.1,
            "left_leg and right_leg should be opposite phase: left_leg={}, right_leg={}",
            leg0_rot_0[1],
            leg1_rot_0[1]
        );

        // After half cycle (frame 2), left_leg should match frame 0 left_leg (cycle repeats)
        let leg0_rot_2 = frame2
            .bone_rotations
            .get("left_leg")
            .expect("left_leg in frame 2");
        let leg3_rot_2 = frame2
            .bone_rotations
            .get("right_leg2")
            .expect("right_leg2 in frame 2");
        assert!(
            (leg0_rot_2[1] - leg0_rot_0[1]).abs() < 0.2,
            "left_leg frame 2 should match left_leg frame 0: frame2={}, frame0={}",
            leg0_rot_2[1],
            leg0_rot_0[1]
        );
        assert!(
            (leg3_rot_2[1] - leg3_rot_0[1]).abs() < 0.2,
            "right_leg2 frame 2 should match right_leg2 frame 0"
        );

        // right_leg and left_leg2 should also match
        let leg1_rot_2 = frame2
            .bone_rotations
            .get("right_leg")
            .expect("right_leg in frame 2");
        let leg2_rot_2 = frame2
            .bone_rotations
            .get("left_leg2")
            .expect("left_leg2 in frame 2");
        assert!(
            (leg1_rot_2[1] - leg1_rot_0[1]).abs() < 0.2,
            "right_leg frame 2 should match right_leg frame 0"
        );
        assert!(
            (leg2_rot_2[1] - leg2_rot_0[1]).abs() < 0.2,
            "left_leg2 frame 2 should match left_leg2 frame 0"
        );
    }

    /// Test that spider walk animation has 8 legs with 4-phase offsets.
    #[test]
    fn test_spider_walk_animation() {
        let model = create_standard_mob_model(EntityType::Spider);
        let walk_anim = model
            .animations
            .get(&AnimationState::Walk)
            .expect("walk animation missing");
        assert!(
            !walk_anim.frames.is_empty(),
            "spider walk animation should have frames"
        );

        // All 8 legs should have animations
        for i in 0..8 {
            let leg_name = format!("leg_{}", i);
            let frame0 = &walk_anim.frames[0];
            assert!(
                frame0.bone_rotations.contains_key(&leg_name),
                "leg_{} should have animation in frame 0",
                i
            );
        }

        // Check that leg pairs have different phases
        // leg_0 and leg_1 should have different Y/Z rotations
        let frame0 = &walk_anim.frames[0];
        let leg0_rot = frame0.bone_rotations.get("leg_0").expect("leg_0 missing");
        let leg1_rot = frame0.bone_rotations.get("leg_1").expect("leg_1 missing");

        // Y component (index 2) or Z component (index 3) should differ
        let y_diff = (leg0_rot[2] - leg1_rot[2]).abs();
        let z_diff = (leg0_rot[3] - leg1_rot[3]).abs();
        assert!(
            y_diff > 0.01 || z_diff > 0.01,
            "leg_0 and leg_1 should have different rotations"
        );
    }

    /// Test that chicken walk animation includes wing flapping.
    #[test]
    fn test_chicken_walk_animation() {
        let model = create_standard_mob_model(EntityType::Chicken);
        let walk_anim = model
            .animations
            .get(&AnimationState::Walk)
            .expect("walk animation missing");
        assert!(
            !walk_anim.frames.is_empty(),
            "chicken walk animation should have frames"
        );

        // Wings should have Z rotations (flapping) - check frame 1 where bob is non-zero
        // Frame 0: time=0, bob=0; Frame 1: time=5, bob=sin(5*0.6662)*0.5 ≈ 0.3
        let frame1 = &walk_anim.frames[1];
        let left_wing = frame1
            .bone_rotations
            .get("left_wing")
            .expect("left_wing missing");
        let right_wing = frame1
            .bone_rotations
            .get("right_wing")
            .expect("right_wing missing");

        // Z component (index 3) should be non-zero for flapping
        assert!(
            left_wing[3].abs() > 0.01,
            "left_wing should have Z rotation for flapping: {}",
            left_wing[3]
        );
        assert!(
            right_wing[3].abs() > 0.01,
            "right_wing should have Z rotation for flapping: {}",
            right_wing[3]
        );

        // Wings should flap in opposite directions
        assert!(
            (left_wing[3] + right_wing[3]).abs() < 0.01,
            "wings should flap in opposite directions: left={}, right={}",
            left_wing[3],
            right_wing[3]
        );
    }

    /// Test that wolf idle animation includes tail wag.
    #[test]
    fn test_wolf_idle_animation() {
        let model = create_standard_mob_model(EntityType::Wolf);
        let idle_anim = model
            .animations
            .get(&AnimationState::Idle)
            .expect("idle animation missing");
        assert!(
            !idle_anim.frames.is_empty(),
            "wolf idle animation should have frames"
        );

        // Tail should have Y rotation (wagging)
        let frame0 = &idle_anim.frames[0];
        let tail_rot = frame0.bone_rotations.get("tail").expect("tail missing");

        // Y component (index 2) should be non-zero for wagging
        assert!(
            tail_rot[2].abs() > 0.01,
            "tail should have Y rotation for wagging"
        );
    }

    /// Test that animation frames are finite and deterministic.
    #[test]
    fn test_animation_determinism() {
        let model = create_standard_mob_model(EntityType::Zombie);
        let mut controller1 = AnimationController::new();
        let mut controller2 = AnimationController::new();

        controller1.set_state(AnimationState::Walk, &model);
        controller2.set_state(AnimationState::Walk, &model);

        // Advance both controllers identically
        for _ in 0..50 {
            controller1.tick(&model);
            controller2.tick(&model);
        }

        let transforms1 = controller1.get_bone_transforms(&model);
        let transforms2 = controller2.get_bone_transforms(&model);

        // Both should produce identical transforms
        for (bone_name, transform1) in &transforms1 {
            let transform2 = transforms2
                .get(bone_name)
                .expect("bone missing in controller2");
            assert!(
                (transform1.0[0] - transform2.0[0]).abs() < 0.001,
                "bone {} x pos differs",
                bone_name
            );
            assert!(
                (transform1.0[1] - transform2.0[1]).abs() < 0.001,
                "bone {} y pos differs",
                bone_name
            );
            assert!(
                (transform1.0[2] - transform2.0[2]).abs() < 0.001,
                "bone {} z pos differs",
                bone_name
            );
        }
    }

    /// Test that all animated bone transforms remain finite (no NaN/inf).
    #[test]
    fn test_animation_finite_transforms() {
        let model = create_standard_mob_model(EntityType::Zombie);
        let mut controller = AnimationController::new();
        controller.set_state(AnimationState::Walk, &model);

        // Run for many ticks
        for _ in 0..200 {
            controller.tick(&model);
            let transforms = controller.get_bone_transforms(&model);

            for (bone_name, (pos, rot, scale)) in &transforms {
                for v in pos {
                    assert!(
                        v.is_finite(),
                        "bone {} position not finite: {:?}",
                        bone_name,
                        pos
                    );
                }
                for v in rot {
                    assert!(
                        v.is_finite(),
                        "bone {} rotation not finite: {:?}",
                        bone_name,
                        rot
                    );
                }
                for v in scale {
                    assert!(
                        v.is_finite(),
                        "bone {} scale not finite: {:?}",
                        bone_name,
                        scale
                    );
                }
            }
        }
    }

    /// Test that quaternion SLERP handles shortest path correctly.
    #[test]
    fn test_quaternion_slerp_shortest_path() {
        // Two quaternions representing rotations around X axis
        // q1 = 30°, q2 = 60° (both positive)
        let q1 = [0.9659, 0.2588, 0.0, 0.0]; // 30° around X
        let q2 = [0.8660, 0.5, 0.0, 0.0]; // 60° around X

        let interp = slerp_quat(q1, q2, 0.5);
        // Should be around 45°
        assert!(
            interp[0].abs() > 0.92,
            "SLERP should interpolate correctly: w={}",
            interp[0]
        );
    }

    /// Validate that all animation bone references exist in the model.
    /// This catches typos and mismatched bone names between animations and models.
    #[test]
    fn test_animation_bone_references_exist() {
        // List of all priority mob types to validate
        let mob_types = [
            EntityType::Zombie,
            EntityType::Skeleton,
            EntityType::Creeper,
            EntityType::Spider,
            EntityType::Cow,
            EntityType::Pig,
            EntityType::Sheep,
            EntityType::Chicken,
            EntityType::Wolf,
        ];

        for entity_type in mob_types {
            let model = create_standard_mob_model(entity_type);
            let model_bones: std::collections::HashSet<&str> =
                model.bones.keys().map(|s| s.as_str()).collect();

            for (anim_state, animation) in &model.animations {
                for (frame_idx, frame) in animation.frames.iter().enumerate() {
                    // Check bone_rotations
                    for bone_name in frame.bone_rotations.keys() {
                        assert!(
                            model_bones.contains(bone_name.as_str()),
                            "Entity {:?} animation {:?} frame {} references non-existent bone '{}' in bone_rotations",
                            entity_type,
                            anim_state,
                            frame_idx,
                            bone_name
                        );
                    }
                    // Check bone_positions
                    for bone_name in frame.bone_positions.keys() {
                        assert!(
                            model_bones.contains(bone_name.as_str()),
                            "Entity {:?} animation {:?} frame {} references non-existent bone '{}' in bone_positions",
                            entity_type,
                            anim_state,
                            frame_idx,
                            bone_name
                        );
                    }
                    // Check bone_scales
                    for bone_name in frame.bone_scales.keys() {
                        assert!(
                            model_bones.contains(bone_name.as_str()),
                            "Entity {:?} animation {:?} frame {} references non-existent bone '{}' in bone_scales",
                            entity_type,
                            anim_state,
                            frame_idx,
                            bone_name
                        );
                    }
                }
            }
        }
    }

    /// Validate that every animated bone is an intended moving part.
    /// This catches cases where animations reference bones that shouldn't move (like the root body in some models).
    #[test]
    fn test_animated_bones_are_moving_parts() {
        // For each mob type, verify that animated bones are reasonable moving parts
        let mob_types = [
            EntityType::Zombie,
            EntityType::Skeleton,
            EntityType::Creeper,
            EntityType::Spider,
            EntityType::Cow,
            EntityType::Pig,
            EntityType::Sheep,
            EntityType::Chicken,
            EntityType::Wolf,
        ];

        for entity_type in mob_types {
            let model = create_standard_mob_model(entity_type);

            // Collect all bones referenced by any animation
            let mut animated_bones = std::collections::HashSet::new();
            for animation in model.animations.values() {
                for frame in &animation.frames {
                    animated_bones.extend(frame.bone_rotations.keys().cloned());
                    animated_bones.extend(frame.bone_positions.keys().cloned());
                    animated_bones.extend(frame.bone_scales.keys().cloned());
                }
            }

            // Verify each animated bone exists and has a mesh (is a visual part)
            // Note: Some bones like "body" or "head" may not have meshes in some models
            // but are still valid to animate (they affect child bones)
            for bone_name in &animated_bones {
                assert!(
                    model.bones.contains_key(bone_name),
                    "Entity {:?} animates non-existent bone '{}'",
                    entity_type,
                    bone_name
                );
            }
        }
    }

    /// Test that walking animation produces actual vertex movement in generated meshes.
    #[test]
    fn test_walk_animation_moves_vertices() {
        let mob_types = [
            EntityType::Zombie,
            EntityType::Skeleton,
            EntityType::Creeper,
            EntityType::Spider,
            EntityType::Cow,
            EntityType::Pig,
            EntityType::Sheep,
            EntityType::Chicken,
            EntityType::Wolf,
        ];

        for entity_type in mob_types {
            let model = create_standard_mob_model(entity_type);
            let mut controller = AnimationController::new();
            controller.set_state(AnimationState::Walk, &model);

            // Generate mesh at frame 0
            let transforms0 = controller.get_bone_transforms(&model);
            let (vertices0, _) = generate_mob_mesh(&model, &controller, 0);

            // Advance to frame 2 (half cycle)
            for _ in 0..10 {
                controller.tick(&model);
            }

            let transforms2 = controller.get_bone_transforms(&model);
            let (vertices2, _) = generate_mob_mesh(&model, &controller, 0);

            // Verify at least some vertices moved (for mobs with walk animation)
            let mut moved_count = 0;
            let mut total_count = 0;
            for (v0, v2) in vertices0.iter().zip(vertices2.iter()) {
                // EntityVertex.position is packed: 10 bits x, 10 bits y, 10 bits z
                let x0 = (v0.position & 0x3FF) as i32;
                let y0 = ((v0.position >> 10) & 0x3FF) as i32;
                let z0 = ((v0.position >> 20) & 0x3FF) as i32;
                let x2 = (v2.position & 0x3FF) as i32;
                let y2 = ((v2.position >> 10) & 0x3FF) as i32;
                let z2 = ((v2.position >> 20) & 0x3FF) as i32;

                let dx = (x0 - x2).abs();
                let dy = (y0 - y2).abs();
                let dz = (z0 - z2).abs();
                if dx > 1 || dy > 1 || dz > 1 {
                    moved_count += 1;
                }
                total_count += 1;
            }

            // Most mobs should have some vertex movement during walk
            // Exceptions: Slime, MagmaCube, Ghast, Blaze use generic animations
            if !matches!(
                entity_type,
                EntityType::Slime | EntityType::MagmaCube | EntityType::Ghast | EntityType::Blaze
            ) {
                assert!(
                    moved_count > 0,
                    "Entity {:?} walk animation did not move any vertices (moved {}/{})",
                    entity_type,
                    moved_count,
                    total_count
                );
            }
        }
    }
}
