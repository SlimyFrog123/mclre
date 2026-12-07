//! Mob model and animation system matching LCE reference.
//!
//! This module provides 3D models and animations for mobs matching
//! the Minecraft Legacy Console Edition reference implementation.

use crate::entity_mesh::{EntityMeshBuffers, EntityVertex, GpuEntity, create_entity_mesh_buffers};
use cgmath::{Matrix4, Quaternion, Rad, Rotation3, Vector3};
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
    pub fn get_bone_transforms(&self, model: &MobModel) -> HashMap<String, BoneTransform> {
        let mut transforms = HashMap::new();

        if let Some(anim_state) = self.current_animation {
            if let Some(animation) = model.animations.get(&anim_state) {
                if animation.frames.is_empty() {
                    return transforms;
                }

                let frame = &animation.frames[self.current_frame.min(animation.frames.len() - 1)];
                let next_frame_idx = (self.current_frame + 1).min(animation.frames.len() - 1);
                let next_frame = &animation.frames[next_frame_idx];

                // Interpolate between current and next frame
                let t = self.progress; // Simplified - could use frame_time / frame_duration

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

                                    let pos = lerp_vec3(prev_pos, pos, self.transition_progress);
                                    let rot = slerp_quat(prev_rot, rot, self.transition_progress);
                                    let scale =
                                        lerp_vec3(prev_scale, scale, self.transition_progress);

                                    transforms.insert(bone_name.clone(), (pos, rot, scale));
                                    continue;
                                }
                            }
                        }
                    }

                    transforms.insert(bone_name.clone(), (pos, rot, scale));
                }
            }
        }

        // If no animation, use default pose
        if transforms.is_empty() {
            for (bone_name, bone) in &model.bones {
                transforms.insert(
                    bone_name.clone(),
                    (bone.position, bone.rotation, bone.scale),
                );
            }
        }

        transforms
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

    let indices = vec![
        // Front
        0, 1, 2, 2, 3, 0, // Back
        5, 4, 7, 7, 6, 5, // Top
        3, 2, 6, 6, 7, 3, // Bottom
        0, 4, 5, 5, 1, 0, // Left
        3, 7, 4, 4, 0, 3, // Right
        1, 5, 6, 6, 2, 1,
    ];

    MeshData {
        vertices,
        indices,
        texture_region: Some(texture_region),
    }
}

/// Create a standard box mesh.
pub fn create_box_mesh(
    width: f32,
    height: f32,
    depth: f32,
    texture_region: TextureRegion,
) -> MeshData {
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

    let indices = vec![
        // Bottom
        0, 2, 1, 2, 0, 3, // Top
        4, 5, 6, 6, 7, 4, // Front
        8, 9, 10, 10, 11, 8, // Back
        11, 10, 15, 15, 14, 11, // Left
        12, 13, 14, 14, 15, 12, // Right
        9, 8, 12, 12, 13, 9,
    ];

    MeshData {
        vertices,
        indices,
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
            create_quadruped_model(&mut model, "cow");
        }
        EntityType::Pig => {
            create_quadruped_model(&mut model, "pig");
        }
        EntityType::Sheep => {
            create_quadruped_model(&mut model, "sheep");
        }
        EntityType::Chicken => {
            create_chicken_model(&mut model);
        }
        EntityType::Wolf => {
            create_quadruped_model(&mut model, "wolf");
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
    // Body
    model.bones.insert(
        "body".to_string(),
        Bone {
            name: "body".to_string(),
            parent: None,
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_box_mesh(
                0.6,
                1.2,
                0.25,
                TextureRegion {
                    u_min: 0.0,
                    v_min: 0.0,
                    u_max: 1.0,
                    v_max: 1.0,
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
            position: [0.0, 0.9, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_box_mesh(
                0.5,
                0.5,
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

    // Left arm
    model.bones.insert(
        "left_arm".to_string(),
        Bone {
            name: "left_arm".to_string(),
            parent: Some("body".to_string()),
            position: [-0.35, 0.7, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_box_mesh(
                0.2,
                0.8,
                0.2,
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

    // Right arm
    model.bones.insert(
        "right_arm".to_string(),
        Bone {
            name: "right_arm".to_string(),
            parent: Some("body".to_string()),
            position: [0.35, 0.7, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_box_mesh(
                0.2,
                0.8,
                0.2,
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

    // Left leg
    model.bones.insert(
        "left_leg".to_string(),
        Bone {
            name: "left_leg".to_string(),
            parent: Some("body".to_string()),
            position: [-0.15, -0.3, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_box_mesh(
                0.2,
                0.8,
                0.2,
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

    // Right leg
    model.bones.insert(
        "right_leg".to_string(),
        Bone {
            name: "right_leg".to_string(),
            parent: Some("body".to_string()),
            position: [0.15, -0.3, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_box_mesh(
                0.2,
                0.8,
                0.2,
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

fn create_creeper_model(model: &mut MobModel) {
    // Body
    model.bones.insert(
        "body".to_string(),
        Bone {
            name: "body".to_string(),
            parent: None,
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_box_mesh(
                0.6,
                1.5,
                0.6,
                TextureRegion {
                    u_min: 0.0,
                    v_min: 0.0,
                    u_max: 1.0,
                    v_max: 1.0,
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

    // Head
    model.bones.insert(
        "head".to_string(),
        Bone {
            name: "head".to_string(),
            parent: Some("body".to_string()),
            position: [0.0, 1.5, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_box_mesh(
                0.5,
                0.5,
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

    // Four legs
    for (name, pos) in [
        ("left_leg", [-0.2, -0.5, -0.2]),
        ("right_leg", [0.2, -0.5, -0.2]),
        ("left_leg2", [-0.2, -0.5, 0.2]),
        ("right_leg2", [0.2, -0.5, 0.2]),
    ] {
        model.bones.insert(
            name.to_string(),
            Bone {
                name: name.to_string(),
                parent: Some("body".to_string()),
                position: pos,
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: Some(create_box_mesh(
                    0.2,
                    0.8,
                    0.2,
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

fn create_spider_model(model: &mut MobModel) {
    // Body
    model.bones.insert(
        "body".to_string(),
        Bone {
            name: "body".to_string(),
            parent: None,
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_box_mesh(
                1.4,
                0.9,
                1.4,
                TextureRegion {
                    u_min: 0.0,
                    v_min: 0.0,
                    u_max: 1.0,
                    v_max: 1.0,
                },
            )),
            children: vec!["head".to_string()],
        },
    );

    // Head
    model.bones.insert(
        "head".to_string(),
        Bone {
            name: "head".to_string(),
            parent: Some("body".to_string()),
            position: [0.0, 0.45, 0.8],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_box_mesh(
                0.8,
                0.6,
                0.8,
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

    // Eight legs
    let leg_positions = [
        (-0.7, 0.0, -0.7),
        (0.7, 0.0, -0.7),
        (-0.7, 0.0, 0.7),
        (0.7, 0.0, 0.7),
        (-0.7, 0.0, -0.7),
        (0.7, 0.0, -0.7),
        (-0.7, 0.0, 0.7),
        (0.7, 0.0, 0.7),
    ];

    for (i, pos) in leg_positions.iter().enumerate() {
        model.bones.insert(
            format!("leg_{}", i),
            Bone {
                name: format!("leg_{}", i),
                parent: Some("body".to_string()),
                position: [pos.0, 0.0, pos.2],
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: Some(create_box_mesh(
                    0.15,
                    1.5,
                    0.15,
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

fn create_enderman_model(model: &mut MobModel) {
    // Similar to humanoid but taller and thinner
    create_humanoid_model(model);

    // Adjust body parts for enderman proportions
    if let Some(body) = model.bones.get_mut("body") {
        body.scale = [0.8, 2.5, 0.8];
        body.mesh = Some(create_box_mesh(
            0.48,
            2.5,
            0.48,
            TextureRegion {
                u_min: 0.0,
                v_min: 0.0,
                u_max: 1.0,
                v_max: 1.0,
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

fn create_quadruped_model(model: &mut MobModel, _type: &str) {
    // Body
    model.bones.insert(
        "body".to_string(),
        Bone {
            name: "body".to_string(),
            parent: None,
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_box_mesh(
                0.9,
                1.3,
                0.9,
                TextureRegion {
                    u_min: 0.0,
                    v_min: 0.0,
                    u_max: 1.0,
                    v_max: 1.0,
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

    // Head
    model.bones.insert(
        "head".to_string(),
        Bone {
            name: "head".to_string(),
            parent: Some("body".to_string()),
            position: [0.0, 0.9, -0.7],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_box_mesh(
                0.5,
                0.5,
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

    // Legs
    for (name, pos) in [
        ("left_front_leg", [-0.25, 0.0, -0.5]),
        ("right_front_leg", [0.25, 0.0, -0.5]),
        ("left_back_leg", [-0.25, 0.0, 0.5]),
        ("right_back_leg", [0.25, 0.0, 0.5]),
    ] {
        model.bones.insert(
            name.to_string(),
            Bone {
                name: name.to_string(),
                parent: Some("body".to_string()),
                position: pos,
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: Some(create_box_mesh(
                    0.2,
                    0.8,
                    0.2,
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

    // Tail
    model.bones.insert(
        "tail".to_string(),
        Bone {
            name: "tail".to_string(),
            parent: Some("body".to_string()),
            position: [0.0, 0.65, 0.9],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_box_mesh(
                0.1,
                0.6,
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

fn create_chicken_model(model: &mut MobModel) {
    // Body
    model.bones.insert(
        "body".to_string(),
        Bone {
            name: "body".to_string(),
            parent: None,
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_box_mesh(
                0.4,
                0.5,
                0.4,
                TextureRegion {
                    u_min: 0.0,
                    v_min: 0.0,
                    u_max: 1.0,
                    v_max: 1.0,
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

    // Head
    model.bones.insert(
        "head".to_string(),
        Bone {
            name: "head".to_string(),
            parent: Some("body".to_string()),
            position: [0.0, 0.3, -0.3],
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            mesh: Some(create_box_mesh(
                0.25,
                0.25,
                0.25,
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

    // Legs
    for (name, pos) in [
        ("left_leg", [-0.1, -0.3, 0.0]),
        ("right_leg", [0.1, -0.3, 0.0]),
    ] {
        model.bones.insert(
            name.to_string(),
            Bone {
                name: name.to_string(),
                parent: Some("body".to_string()),
                position: pos,
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                mesh: Some(create_box_mesh(
                    0.1,
                    0.4,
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

    // Wings
    for (name, pos) in [
        ("left_wing", [-0.3, 0.1, 0.0]),
        ("right_wing", [0.3, 0.1, 0.0]),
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
                    0.5,
                    0.3,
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
            mesh: Some(create_box_mesh(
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
                mesh: Some(create_box_mesh(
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
            mesh: Some(create_box_mesh(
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
                mesh: Some(create_box_mesh(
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
            mesh: Some(create_box_mesh(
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
            mesh: Some(create_box_mesh(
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
            mesh: Some(create_box_mesh(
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
                mesh: Some(create_box_mesh(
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
            mesh: Some(create_box_mesh(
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
                mesh: Some(create_box_mesh(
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
                mesh: Some(create_box_mesh(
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
            mesh: Some(create_box_mesh(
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
