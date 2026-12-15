//! Client-side replicated entity store.
//!
//! This module manages entities replicated from the server via network packets.
//! It maintains a separate store from authoritative simulation entities.

use mclre_core::{EntityType, Vec3};
use mclre_protocol::play::EntityMetadata;
use mclre_render::{
    AnimationController, AnimationState, generate_mob_mesh, mob_model::BoneTransform,
};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

/// Represents a replicated entity on the client.
#[derive(Clone)]
pub struct ReplicatedEntity {
    /// Network entity ID (from server)
    pub entity_id: i32,
    /// Persistent UUID (for players and some entities)
    pub uuid: Option<Uuid>,
    /// Entity type
    pub entity_type: EntityType,
    /// Position in world coordinates (blocks)
    pub position: Vec3<f64>,
    /// Velocity in blocks/tick
    pub velocity: Vec3<f64>,
    /// Yaw rotation (radians)
    pub yaw: f32,
    /// Pitch rotation (radians)
    pub pitch: f32,
    /// Head yaw rotation (radians)
    pub head_yaw: f32,
    /// Whether the entity is on ground
    pub on_ground: bool,
    /// Entity metadata
    pub metadata: EntityMetadata,
    /// Whether this entity has been fully spawned (received spawn packet)
    pub spawned: bool,
    /// Last tick this entity was updated
    pub last_update_tick: u64,
    /// Animation controller for this entity - the single source of truth for animation state
    pub animation_controller: AnimationController,
    /// Model registry reference for animation state synchronization (shared, not per-entity)
    pub model_registry: Arc<mclre_render::MobModelRegistry>,
}

impl std::fmt::Debug for ReplicatedEntity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReplicatedEntity")
            .field("entity_id", &self.entity_id)
            .field("uuid", &self.uuid)
            .field("entity_type", &self.entity_type)
            .field("position", &self.position)
            .field("velocity", &self.velocity)
            .field("yaw", &self.yaw)
            .field("pitch", &self.pitch)
            .field("head_yaw", &self.head_yaw)
            .field("on_ground", &self.on_ground)
            .field("metadata", &self.metadata)
            .field("spawned", &self.spawned)
            .field("last_update_tick", &self.last_update_tick)
            .field("animation_controller", &self.animation_controller)
            .field("model_registry", &"<MobModelRegistry>")
            .finish()
    }
}

impl ReplicatedEntity {
    /// Create a new replicated entity from a spawn packet.
    pub fn from_spawn_living(
        entity_id: i32,
        entity_uuid: Uuid,
        entity_type: EntityType,
        x: i32,
        y: i32,
        z: i32,
        yaw: u8,
        pitch: u8,
        head_yaw: u8,
        velocity_x: i16,
        velocity_y: i16,
        velocity_z: i16,
        metadata: EntityMetadata,
        model_registry: Arc<mclre_render::MobModelRegistry>,
    ) -> Self {
        // Convert from LCE fixed-point (position * 32) to world coordinates
        let position = Vec3::new(x as f64 / 32.0, y as f64 / 32.0, z as f64 / 32.0);
        // Convert velocity from LCE format (velocity * 8000)
        let velocity = Vec3::new(
            velocity_x as f64 / 8000.0,
            velocity_y as f64 / 8000.0,
            velocity_z as f64 / 8000.0,
        );
        // Convert LCE angles (0-255 = 0-360°) to radians
        let yaw = (yaw as f32 / 256.0) * 360.0_f32.to_radians();
        let pitch = (pitch as f32 / 256.0) * 360.0_f32.to_radians();
        let head_yaw = (head_yaw as f32 / 256.0) * 360.0_f32.to_radians();

        let mut animation_controller = AnimationController::new();
        // Initialize with Idle state using the model registry
        let model = model_registry.get_or_default(entity_type);
        animation_controller.set_state(AnimationState::Idle, &model);

        Self {
            entity_id,
            uuid: if entity_uuid.is_nil() {
                None
            } else {
                Some(entity_uuid)
            },
            entity_type,
            position,
            velocity,
            yaw,
            pitch,
            head_yaw,
            on_ground: false,
            metadata,
            spawned: true,
            last_update_tick: 0,
            animation_controller,
            model_registry,
        }
    }

    /// Create a new replicated entity from a player spawn packet.
    pub fn from_spawn_player(
        entity_id: i32,
        player_uuid: Uuid,
        x: i32,
        y: i32,
        z: i32,
        yaw: u8,
        pitch: u8,
        head_yaw: u8,
        metadata: EntityMetadata,
        model_registry: Arc<mclre_render::MobModelRegistry>,
    ) -> Self {
        let position = Vec3::new(x as f64 / 32.0, y as f64 / 32.0, z as f64 / 32.0);
        let yaw = (yaw as f32 / 256.0) * 360.0_f32.to_radians();
        let pitch = (pitch as f32 / 256.0) * 360.0_f32.to_radians();
        let head_yaw = (head_yaw as f32 / 256.0) * 360.0_f32.to_radians();

        let mut animation_controller = AnimationController::new();
        // Initialize with Idle state using the model registry
        let model = model_registry.get_or_default(EntityType::Player);
        animation_controller.set_state(AnimationState::Idle, &model);

        Self {
            entity_id,
            uuid: Some(player_uuid),
            entity_type: EntityType::Player,
            position,
            velocity: Vec3::new(0.0, 0.0, 0.0),
            yaw,
            pitch,
            head_yaw,
            on_ground: false,
            metadata,
            spawned: true,
            last_update_tick: 0,
            animation_controller,
            model_registry,
        }
    }

    /// Apply a relative move packet.
    pub fn apply_relative_move(&mut self, delta_x: i8, delta_y: i8, delta_z: i8, on_ground: bool) {
        // Convert from LCE fixed-point delta (1/32 block) to world coordinates
        self.position.x += delta_x as f64 / 32.0;
        self.position.y += delta_y as f64 / 32.0;
        self.position.z += delta_z as f64 / 32.0;
        self.on_ground = on_ground;
    }

    /// Apply a look packet (rotation only).
    pub fn apply_look(&mut self, yaw: u8, pitch: u8, on_ground: bool) {
        self.yaw = (yaw as f32 / 256.0) * 360.0_f32.to_radians();
        self.pitch = (pitch as f32 / 256.0) * 360.0_f32.to_radians();
        self.on_ground = on_ground;
    }

    /// Apply a look and relative move packet.
    pub fn apply_look_and_relative_move(
        &mut self,
        delta_x: i8,
        delta_y: i8,
        delta_z: i8,
        yaw: u8,
        pitch: u8,
        on_ground: bool,
    ) {
        self.position.x += delta_x as f64 / 32.0;
        self.position.y += delta_y as f64 / 32.0;
        self.position.z += delta_z as f64 / 32.0;
        self.yaw = (yaw as f32 / 256.0) * 360.0_f32.to_radians();
        self.pitch = (pitch as f32 / 256.0) * 360.0_f32.to_radians();
        self.on_ground = on_ground;
    }

    /// Apply a teleport packet (absolute position).
    pub fn apply_teleport(&mut self, x: i32, y: i32, z: i32, yaw: u8, pitch: u8, on_ground: bool) {
        self.position = Vec3::new(x as f64 / 32.0, y as f64 / 32.0, z as f64 / 32.0);
        self.yaw = (yaw as f32 / 256.0) * 360.0_f32.to_radians();
        self.pitch = (pitch as f32 / 256.0) * 360.0_f32.to_radians();
        self.on_ground = on_ground;
    }

    /// Apply a head rotation packet.
    pub fn apply_head_rotation(&mut self, head_yaw: u8) {
        self.head_yaw = (head_yaw as f32 / 256.0) * 360.0_f32.to_radians();
    }

    /// Apply a velocity packet.
    pub fn apply_velocity(&mut self, velocity_x: i32, velocity_y: i32, velocity_z: i32) {
        self.velocity = Vec3::new(
            velocity_x as f64 / 8000.0,
            velocity_y as f64 / 8000.0,
            velocity_z as f64 / 8000.0,
        );
    }

    /// Apply metadata update.
    pub fn apply_metadata(&mut self, metadata: EntityMetadata) {
        self.metadata = metadata;
    }

    /// Get position as f32 for rendering.
    pub fn position_f32(&self) -> Vec3<f32> {
        Vec3::new(
            self.position.x as f32,
            self.position.y as f32,
            self.position.z as f32,
        )
    }

    /// Apply animation state from server packet.
    pub fn apply_animation_state(&mut self, state: mclre_protocol::play::EntityAnimationState) {
        use mclre_render::AnimationState;
        let new_state = match state {
            mclre_protocol::play::EntityAnimationState::Idle => AnimationState::Idle,
            mclre_protocol::play::EntityAnimationState::Walk => AnimationState::Walk,
            mclre_protocol::play::EntityAnimationState::Sprint => AnimationState::Sprint,
            mclre_protocol::play::EntityAnimationState::Attack => AnimationState::Attack,
            mclre_protocol::play::EntityAnimationState::Hurt => AnimationState::Hurt,
            mclre_protocol::play::EntityAnimationState::Death => AnimationState::Death,
            mclre_protocol::play::EntityAnimationState::Swim => AnimationState::Swim,
            mclre_protocol::play::EntityAnimationState::Fly => AnimationState::Fly,
            mclre_protocol::play::EntityAnimationState::Sleep => AnimationState::Sleep,
            mclre_protocol::play::EntityAnimationState::Sit => AnimationState::Sit,
            mclre_protocol::play::EntityAnimationState::Eat => AnimationState::Eat,
            mclre_protocol::play::EntityAnimationState::BowPull => AnimationState::BowPull,
            mclre_protocol::play::EntityAnimationState::ShieldBlock => AnimationState::ShieldBlock,
        };

        // Update the actual animation controller - this is the source of truth
        let model = self.model_registry.get_or_default(self.entity_type);
        self.animation_controller.set_state(new_state, &model);
    }

    /// Apply entity status from server packet (hurt, death, etc.).
    pub fn apply_entity_status(&mut self, status: mclre_protocol::play::EntityStatus) {
        use mclre_protocol::play::EntityStatus;
        use mclre_render::AnimationState;

        // Map entity status to animation state where applicable
        let animation_state = match status {
            EntityStatus::Hurt => Some(AnimationState::Hurt),
            EntityStatus::Death => Some(AnimationState::Death),
            // Other statuses are particle effects or visual effects, not animation states
            _ => None,
        };

        if let Some(state) = animation_state {
            let model = self.model_registry.get_or_default(self.entity_type);
            self.animation_controller.set_state(state, &model);
        }
        // For unsupported statuses, we silently ignore - they're typically particle effects
    }

    /// Tick the animation controller.
    pub fn tick_animation(&mut self, model: &mclre_render::MobModel) {
        self.animation_controller.tick(model);
    }
}

/// Client-side replicated entity store.
/// Maintains entities per-player for split-screen support.
#[derive(Debug)]
pub struct ReplicatedEntityStore {
    /// Entities keyed by player index (for split-screen) and entity ID
    entities: Mutex<HashMap<usize, HashMap<i32, ReplicatedEntity>>>,
    /// Current tick counter
    current_tick: Mutex<u64>,
}

impl Default for ReplicatedEntityStore {
    fn default() -> Self {
        Self::new()
    }
}

impl ReplicatedEntityStore {
    /// Create a new replicated entity store.
    pub fn new() -> Self {
        Self {
            entities: Mutex::new(HashMap::new()),
            current_tick: Mutex::new(0),
        }
    }

    /// Increment the tick counter.
    pub fn next_tick(&self) {
        *self.current_tick.lock() += 1;
    }

    /// Get the current tick.
    pub fn current_tick(&self) -> u64 {
        *self.current_tick.lock()
    }

    /// Get or create the entity map for a player index.
    fn get_player_entities(
        &self,
        player_index: usize,
    ) -> parking_lot::MappedMutexGuard<'_, HashMap<i32, ReplicatedEntity>> {
        let mut entities = self.entities.lock();
        // Ensure the player's map exists
        let _ = entities.entry(player_index).or_default();
        parking_lot::MutexGuard::map(entities, |m| m.get_mut(&player_index).unwrap())
    }

    /// Get a mutable reference to a player's entity map.
    fn get_player_entities_mut(
        &self,
        player_index: usize,
    ) -> parking_lot::MappedMutexGuard<'_, HashMap<i32, ReplicatedEntity>> {
        let mut entities = self.entities.lock();
        let _ = entities.entry(player_index).or_default();
        parking_lot::MutexGuard::map(entities, |m| m.get_mut(&player_index).unwrap())
    }

    /// Add or update a replicated entity from a spawn living entity packet.
    pub fn add_spawn_living(
        &self,
        player_index: usize,
        entity_id: i32,
        entity_uuid: Uuid,
        entity_type: EntityType,
        x: i32,
        y: i32,
        z: i32,
        yaw: u8,
        pitch: u8,
        head_yaw: u8,
        velocity_x: i16,
        velocity_y: i16,
        velocity_z: i16,
        metadata: EntityMetadata,
        model_registry: Arc<mclre_render::MobModelRegistry>,
    ) -> Result<(), ReplicatedEntityError> {
        let mut entities = self.entities.lock();
        let player_entities = entities.entry(player_index).or_default();

        let mut entity = ReplicatedEntity::from_spawn_living(
            entity_id,
            entity_uuid,
            entity_type,
            x,
            y,
            z,
            yaw,
            pitch,
            head_yaw,
            velocity_x,
            velocity_y,
            velocity_z,
            metadata,
            Arc::clone(&model_registry),
        );
        entity.last_update_tick = *self.current_tick.lock();

        // Handle duplicate spawn safely
        if let Some(existing) = player_entities.get(&entity_id) {
            if existing.spawned {
                // Already spawned, update instead
                *player_entities.get_mut(&entity_id).unwrap() = entity;
                return Ok(());
            }
        }

        player_entities.insert(entity_id, entity);
        Ok(())
    }

    /// Add or update a replicated entity from a spawn player packet.
    pub fn add_spawn_player(
        &self,
        player_index: usize,
        entity_id: i32,
        player_uuid: Uuid,
        x: i32,
        y: i32,
        z: i32,
        yaw: u8,
        pitch: u8,
        head_yaw: u8,
        metadata: EntityMetadata,
        model_registry: Arc<mclre_render::MobModelRegistry>,
    ) -> Result<(), ReplicatedEntityError> {
        let mut entities = self.entities.lock();
        let player_entities = entities.entry(player_index).or_default();

        let mut entity = ReplicatedEntity::from_spawn_player(
            entity_id,
            player_uuid,
            x,
            y,
            z,
            yaw,
            pitch,
            head_yaw,
            metadata,
            Arc::clone(&model_registry),
        );
        entity.last_update_tick = *self.current_tick.lock();

        if let Some(existing) = player_entities.get(&entity_id) {
            if existing.spawned {
                *player_entities.get_mut(&entity_id).unwrap() = entity;
                return Ok(());
            }
        }

        player_entities.insert(entity_id, entity);
        Ok(())
    }

    /// Apply a relative move packet.
    pub fn apply_relative_move(
        &self,
        player_index: usize,
        entity_id: i32,
        delta_x: i8,
        delta_y: i8,
        delta_z: i8,
        on_ground: bool,
    ) -> Result<(), ReplicatedEntityError> {
        let mut entities = self.entities.lock();
        let player_entities = entities
            .get_mut(&player_index)
            .ok_or(ReplicatedEntityError::PlayerNotFound)?;
        let entity = player_entities
            .get_mut(&entity_id)
            .ok_or(ReplicatedEntityError::EntityNotFound)?;
        entity.apply_relative_move(delta_x, delta_y, delta_z, on_ground);
        entity.last_update_tick = *self.current_tick.lock();
        Ok(())
    }

    /// Apply a look packet.
    pub fn apply_look(
        &self,
        player_index: usize,
        entity_id: i32,
        yaw: u8,
        pitch: u8,
        on_ground: bool,
    ) -> Result<(), ReplicatedEntityError> {
        let mut entities = self.entities.lock();
        let player_entities = entities
            .get_mut(&player_index)
            .ok_or(ReplicatedEntityError::PlayerNotFound)?;
        let entity = player_entities
            .get_mut(&entity_id)
            .ok_or(ReplicatedEntityError::EntityNotFound)?;
        entity.apply_look(yaw, pitch, on_ground);
        entity.last_update_tick = *self.current_tick.lock();
        Ok(())
    }

    /// Apply a look and relative move packet.
    pub fn apply_look_and_relative_move(
        &self,
        player_index: usize,
        entity_id: i32,
        delta_x: i8,
        delta_y: i8,
        delta_z: i8,
        yaw: u8,
        pitch: u8,
        on_ground: bool,
    ) -> Result<(), ReplicatedEntityError> {
        let mut entities = self.entities.lock();
        let player_entities = entities
            .get_mut(&player_index)
            .ok_or(ReplicatedEntityError::PlayerNotFound)?;
        let entity = player_entities
            .get_mut(&entity_id)
            .ok_or(ReplicatedEntityError::EntityNotFound)?;
        entity.apply_look_and_relative_move(delta_x, delta_y, delta_z, yaw, pitch, on_ground);
        entity.last_update_tick = *self.current_tick.lock();
        Ok(())
    }

    /// Apply a teleport packet.
    pub fn apply_teleport(
        &self,
        player_index: usize,
        entity_id: i32,
        x: i32,
        y: i32,
        z: i32,
        yaw: u8,
        pitch: u8,
        on_ground: bool,
    ) -> Result<(), ReplicatedEntityError> {
        let mut entities = self.entities.lock();
        let player_entities = entities
            .get_mut(&player_index)
            .ok_or(ReplicatedEntityError::PlayerNotFound)?;
        let entity = player_entities
            .get_mut(&entity_id)
            .ok_or(ReplicatedEntityError::EntityNotFound)?;
        entity.apply_teleport(x, y, z, yaw, pitch, on_ground);
        entity.last_update_tick = *self.current_tick.lock();
        Ok(())
    }

    /// Apply a head rotation packet.
    pub fn apply_head_rotation(
        &self,
        player_index: usize,
        entity_id: i32,
        head_yaw: u8,
    ) -> Result<(), ReplicatedEntityError> {
        let mut entities = self.entities.lock();
        let player_entities = entities
            .get_mut(&player_index)
            .ok_or(ReplicatedEntityError::PlayerNotFound)?;
        let entity = player_entities
            .get_mut(&entity_id)
            .ok_or(ReplicatedEntityError::EntityNotFound)?;
        entity.apply_head_rotation(head_yaw);
        entity.last_update_tick = *self.current_tick.lock();
        Ok(())
    }

    /// Apply a velocity packet.
    pub fn apply_velocity(
        &self,
        player_index: usize,
        entity_id: i32,
        velocity_x: i32,
        velocity_y: i32,
        velocity_z: i32,
    ) -> Result<(), ReplicatedEntityError> {
        let mut entities = self.entities.lock();
        let player_entities = entities
            .get_mut(&player_index)
            .ok_or(ReplicatedEntityError::PlayerNotFound)?;
        let entity = player_entities
            .get_mut(&entity_id)
            .ok_or(ReplicatedEntityError::EntityNotFound)?;
        entity.apply_velocity(velocity_x, velocity_y, velocity_z);
        entity.last_update_tick = *self.current_tick.lock();
        Ok(())
    }

    /// Apply a metadata packet.
    pub fn apply_metadata(
        &self,
        player_index: usize,
        entity_id: i32,
        metadata: EntityMetadata,
    ) -> Result<(), ReplicatedEntityError> {
        let mut entities = self.entities.lock();
        let player_entities = entities
            .get_mut(&player_index)
            .ok_or(ReplicatedEntityError::PlayerNotFound)?;
        let entity = player_entities
            .get_mut(&entity_id)
            .ok_or(ReplicatedEntityError::EntityNotFound)?;
        entity.apply_metadata(metadata);
        entity.last_update_tick = *self.current_tick.lock();
        Ok(())
    }

    /// Remove an entity.
    pub fn remove_entity(
        &self,
        player_index: usize,
        entity_id: i32,
    ) -> Result<(), ReplicatedEntityError> {
        let mut entities = self.entities.lock();
        let player_entities = entities
            .get_mut(&player_index)
            .ok_or(ReplicatedEntityError::PlayerNotFound)?;
        if player_entities.remove(&entity_id).is_none() {
            return Err(ReplicatedEntityError::EntityNotFound);
        }
        Ok(())
    }

    /// Remove multiple entities.
    pub fn remove_entities(&self, player_index: usize, entity_ids: &[i32]) {
        let mut entities = self.entities.lock();
        if let Some(player_entities) = entities.get_mut(&player_index) {
            for id in entity_ids {
                player_entities.remove(id);
            }
        }
    }

    /// Get an entity for rendering.
    pub fn get_entity(&self, player_index: usize, entity_id: i32) -> Option<ReplicatedEntity> {
        let entities = self.entities.lock();
        entities.get(&player_index)?.get(&entity_id).cloned()
    }

    /// Get all entities for a player (for rendering).
    pub fn get_all_entities(&self, player_index: usize) -> Vec<ReplicatedEntity> {
        let entities = self.entities.lock();
        entities
            .get(&player_index)
            .map(|m| m.values().cloned().collect())
            .unwrap_or_default()
    }

    /// Get all entities that are spawned and ready for rendering.
    pub fn get_renderable_entities(&self, player_index: usize) -> Vec<ReplicatedEntity> {
        let entities = self.entities.lock();
        entities
            .get(&player_index)
            .map(|m| m.values().filter(|e| e.spawned).cloned().collect())
            .unwrap_or_default()
    }

    /// Clear all entities for a player (on disconnect/world teardown).
    pub fn clear_player_entities(&self, player_index: usize) {
        let mut entities = self.entities.lock();
        entities.remove(&player_index);
    }

    /// Clear all entities for all players.
    pub fn clear_all(&self) {
        let mut entities = self.entities.lock();
        entities.clear();
    }

    /// Apply animation state to an entity from server packet.
    pub fn apply_animation_state(
        &self,
        player_index: usize,
        entity_id: i32,
        state: mclre_protocol::play::EntityAnimationState,
    ) -> Result<(), ReplicatedEntityError> {
        let mut entities = self.entities.lock();
        let player_entities = entities
            .get_mut(&player_index)
            .ok_or(ReplicatedEntityError::PlayerNotFound)?;
        let entity = player_entities
            .get_mut(&entity_id)
            .ok_or(ReplicatedEntityError::EntityNotFound)?;
        entity.apply_animation_state(state);
        Ok(())
    }

    /// Apply entity status to an entity from server packet.
    pub fn apply_entity_status(
        &self,
        player_index: usize,
        entity_id: i32,
        status: mclre_protocol::play::EntityStatus,
    ) -> Result<(), ReplicatedEntityError> {
        let mut entities = self.entities.lock();
        let player_entities = entities
            .get_mut(&player_index)
            .ok_or(ReplicatedEntityError::PlayerNotFound)?;
        let entity = player_entities
            .get_mut(&entity_id)
            .ok_or(ReplicatedEntityError::EntityNotFound)?;
        entity.apply_entity_status(status);
        Ok(())
    }

    /// Tick all animation controllers for a player.
    /// Should be called once per client tick.
    pub fn tick_animations(
        &self,
        player_index: usize,
        model_registry: &mclre_render::MobModelRegistry,
    ) {
        let mut entities = self.entities.lock();
        if let Some(player_entities) = entities.get_mut(&player_index) {
            for entity in player_entities.values_mut() {
                if entity.spawned {
                    let model = model_registry.get_or_default(entity.entity_type);
                    entity.tick_animation(&model);
                }
            }
        }
    }
}

/// Errors for replicated entity operations.
#[derive(Debug, thiserror::Error)]
pub enum ReplicatedEntityError {
    #[error("Player index not found")]
    PlayerNotFound,
    #[error("Entity not found")]
    EntityNotFound,
    #[error("Entity already exists")]
    EntityAlreadyExists,
    #[error("Invalid packet data")]
    InvalidPacket,
}

#[cfg(test)]
mod tests {
    use super::*;
    use mclre_protocol::play::{
        EntityMetadata, EntityMetadataEntry, EntityMetadataType, EntityMetadataValue,
    };
    use mclre_render::MobModelRegistry;
    use std::sync::Arc;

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

    // LCE Silverfish animation constants (from SilverfishModel.cpp lines 103-104)
    const SILVERFISH_AMPLITUDE_FACTORS: [f32; 7] = [3.0, 2.0, 1.0, 2.0, 3.0, 4.0, 5.0];
    const SILVERFISH_Y_ROT_BASE: f32 = std::f32::consts::PI * 0.05;
    const SILVERFISH_X_TRANS_BASE: f32 = std::f32::consts::PI * 0.2;
    const SILVERFISH_PHASE_OFFSET: f32 = 0.15 * std::f32::consts::PI;

    #[test]
    fn test_replicated_entity_store_basic() {
        let store = ReplicatedEntityStore::new();

        // Add a spawn living entity
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                model_registry,
            )
            .unwrap();

        // Get the entity
        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(entity.entity_id, 1);
        assert_eq!(entity.entity_type, EntityType::Zombie);
        assert!((entity.position.x - 100.0).abs() < 0.01);
        assert!((entity.position.y - 64.0).abs() < 0.01);
        assert!((entity.position.z - 100.0).abs() < 0.01);
        assert!(entity.spawned);
    }

    #[test]
    fn test_relative_move() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                model_registry,
            )
            .unwrap();

        // Apply relative move: +1 block in X (32 * 1/32 = 1 block)
        store.apply_relative_move(0, 1, 32, 0, 0, true).unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        assert!((entity.position.x - 101.0).abs() < 0.01);
        assert!(entity.on_ground);
    }

    #[test]
    fn test_teleport() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                model_registry,
            )
            .unwrap();

        // Teleport to new position
        store
            .apply_teleport(0, 1, 200 * 32, 70 * 32, 200 * 32, 64, 0, false)
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        assert!((entity.position.x - 200.0).abs() < 0.01);
        assert!((entity.position.y - 70.0).abs() < 0.01);
        assert!((entity.position.z - 200.0).abs() < 0.01);
    }

    #[test]
    fn test_duplicate_spawn_handling() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata.clone(),
                Arc::clone(&model_registry),
            )
            .unwrap();

        // Add again with different position (should update)
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                200 * 32,
                70 * 32,
                200 * 32,
                64,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        assert!((entity.position.x - 200.0).abs() < 0.01);
    }

    #[test]
    fn test_remove_entity() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                model_registry,
            )
            .unwrap();

        store.remove_entity(0, 1).unwrap();
        assert!(store.get_entity(0, 1).is_none());
    }

    #[test]
    fn test_clear_on_disconnect() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                model_registry,
            )
            .unwrap();

        store.clear_player_entities(0);
        assert!(store.get_all_entities(0).is_empty());
    }

    #[test]
    fn test_velocity_application() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                model_registry,
            )
            .unwrap();

        // Apply velocity: 1 block/tick in X (8000 * 1 = 8000)
        store.apply_velocity(0, 1, 8000, 0, 0).unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        assert!((entity.velocity.x - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_animation_state_idle_to_walk() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        // Initial state should be Idle
        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::Idle
        );

        // Apply Walk state
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Walk)
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::Walk
        );
        assert_eq!(
            entity.animation_controller.previous_state,
            Some(AnimationState::Idle)
        );
    }

    #[test]
    fn test_animation_state_walk_to_idle() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        // Set to Walk first
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Walk)
            .unwrap();

        // Then apply Idle
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Idle)
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::Idle
        );
        assert_eq!(
            entity.animation_controller.previous_state,
            Some(AnimationState::Walk)
        );
    }

    #[test]
    fn test_animation_state_walk_to_attack() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        // Set to Walk first
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Walk)
            .unwrap();

        // Then apply Attack
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Attack)
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::Attack
        );
        assert_eq!(
            entity.animation_controller.previous_state,
            Some(AnimationState::Walk)
        );
    }

    #[test]
    fn test_repeated_animation_state_does_not_restart() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        // Apply Walk state
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Walk)
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        let first_frame = entity.animation_controller.current_frame;
        let first_time_in_state = entity.animation_controller.time_in_state;

        // Apply Walk state again (repeated packet)
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Walk)
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        // Frame and time_in_state should not reset
        assert_eq!(entity.animation_controller.current_frame, first_frame);
        assert_eq!(
            entity.animation_controller.time_in_state,
            first_time_in_state
        );
    }

    #[test]
    fn test_entity_status_hurt() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        // Apply Hurt status
        store
            .apply_entity_status(0, 1, mclre_protocol::play::EntityStatus::Hurt)
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::Hurt
        );
    }

    #[test]
    fn test_entity_status_death() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        // Apply Death status
        store
            .apply_entity_status(0, 1, mclre_protocol::play::EntityStatus::Death)
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::Death
        );
    }

    #[test]
    fn test_entity_status_unknown_ignored() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        // Apply an unknown/unsupported status (e.g., CriticalEffect = 10)
        // This should not change the animation state
        store
            .apply_entity_status(0, 1, mclre_protocol::play::EntityStatus::CriticalEffect)
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        // Should remain Idle
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::Idle
        );
    }

    #[test]
    fn test_split_screen_isolation() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(MobModelRegistry::new());

        // Spawn same entity ID for player 0
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata.clone(),
                Arc::clone(&model_registry),
            )
            .unwrap();

        // Spawn same entity ID for player 1
        store
            .add_spawn_living(
                1,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                200 * 32,
                70 * 32,
                200 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        // Apply Walk to player 0's entity
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Walk)
            .unwrap();

        // Player 0's entity should be Walk
        let entity_p0 = store.get_entity(0, 1).unwrap();
        assert_eq!(
            entity_p0.animation_controller.current_state,
            AnimationState::Walk
        );
        assert!((entity_p0.position.x - 100.0).abs() < 0.01);

        // Player 1's entity should still be Idle
        let entity_p1 = store.get_entity(1, 1).unwrap();
        assert_eq!(
            entity_p1.animation_controller.current_state,
            AnimationState::Idle
        );
        assert!((entity_p1.position.x - 200.0).abs() < 0.01);

        // Apply Hurt to player 1's entity
        store
            .apply_entity_status(1, 1, mclre_protocol::play::EntityStatus::Hurt)
            .unwrap();

        let entity_p1 = store.get_entity(1, 1).unwrap();
        assert_eq!(
            entity_p1.animation_controller.current_state,
            AnimationState::Hurt
        );

        // Player 0's entity should still be Walk
        let entity_p0 = store.get_entity(0, 1).unwrap();
        assert_eq!(
            entity_p0.animation_controller.current_state,
            AnimationState::Walk
        );
    }

    #[test]
    fn test_clear_on_disconnect_cleans_up_state() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        // Apply some animation state
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Walk)
            .unwrap();

        // Clear player entities (simulate disconnect)
        store.clear_player_entities(0);

        // Entities should be gone
        assert!(store.get_entity(0, 1).is_none());
        assert!(store.get_all_entities(0).is_empty());

        // Re-add entity with same ID (simulate reconnect/respawn)
        let metadata2 = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata2,
                Arc::clone(&model_registry),
            )
            .unwrap();

        // New entity should start with clean Idle state
        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::Idle
        );
        assert_eq!(entity.animation_controller.time_in_state, 0);
    }

    #[test]
    fn test_model_registry_reuse() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(MobModelRegistry::new());

        // Spawn with explicit model registry
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata.clone(),
                Arc::clone(&model_registry),
            )
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        // Entity should have the model registry (always present now)
        // Verify it's the same Arc (shared identity)
        assert!(Arc::ptr_eq(&entity.model_registry, &model_registry));

        // Apply animation state - should use the provided registry
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Walk)
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::Walk
        );
    }

    #[test]
    fn test_animation_tick_updates_controller_state() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        // Apply Walk state
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Walk)
            .unwrap();

        // Tick animations
        store.tick_animations(0, &model_registry);

        let entity = store.get_entity(0, 1).unwrap();
        // Controller should have advanced time_in_state
        assert!(entity.animation_controller.time_in_state > 0);
    }

    #[test]
    fn test_teleport_does_not_corrupt_animation_state() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        // Apply Walk state
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Walk)
            .unwrap();

        // Teleport entity
        store
            .apply_teleport(0, 1, 200 * 32, 70 * 32, 200 * 32, 64, 0, false)
            .unwrap();

        // Animation state should be preserved
        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::Walk
        );
        assert!((entity.position.x - 200.0).abs() < 0.01);
        assert!((entity.position.y - 70.0).abs() < 0.01);
        assert!((entity.position.z - 200.0).abs() < 0.01);
    }

    #[test]
    fn test_player_model_created() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(mclre_render::MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Player,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(entity.entity_type, EntityType::Player);
        // Player model should have all required bones
        assert!(entity.animation_controller.current_state == AnimationState::Idle);
        // Verify model registry is set
        assert!(Arc::ptr_eq(&entity.model_registry, &model_registry));
    }

    #[test]
    fn test_player_model_bones() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(mclre_render::MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Player,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        // Verify all expected bones exist
        let model = model_registry.get_or_default(EntityType::Player);
        assert!(model.bones.contains_key("body"));
        assert!(model.bones.contains_key("head"));
        assert!(model.bones.contains_key("left_arm"));
        assert!(model.bones.contains_key("right_arm"));
        assert!(model.bones.contains_key("left_leg"));
        assert!(model.bones.contains_key("right_leg"));
        // Verify parent-child relationships
        assert_eq!(model.bones["head"].parent, Some("body".to_string()));
        assert_eq!(model.bones["left_arm"].parent, Some("body".to_string()));
        assert_eq!(model.bones["right_arm"].parent, Some("body".to_string()));
        assert_eq!(model.bones["left_leg"].parent, Some("body".to_string()));
        assert_eq!(model.bones["right_leg"].parent, Some("body".to_string()));
    }

    #[test]
    fn test_player_model_geometry_and_uvs() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(mclre_render::MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Player,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        let model = model_registry.get_or_default(EntityType::Player);
        // Verify player model has correct geometry (not simple box)
        assert!(model.bones["body"].mesh.is_some());
        assert!(model.bones["head"].mesh.is_some());
        assert!(model.bones["left_arm"].mesh.is_some());
        assert!(model.bones["right_arm"].mesh.is_some());
        assert!(model.bones["left_leg"].mesh.is_some());
        assert!(model.bones["right_leg"].mesh.is_some());
        // Verify texture layer is 0 for player
        assert_eq!(model.texture_layer, 0);
        // Verify UV regions are set for player skin layout
        let body_mesh = model.bones["body"].mesh.as_ref().unwrap();
        assert!(!body_mesh.vertices.is_empty());
        let head_mesh = model.bones["head"].mesh.as_ref().unwrap();
        assert!(!head_mesh.vertices.is_empty());
    }

    #[test]
    fn test_bowpull_animation_exists() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(mclre_render::MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Player,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        let model = model_registry.get_or_default(EntityType::Player);
        // BowPull animation should exist
        assert!(model.animations.contains_key(&AnimationState::BowPull));
        let bow_pull_anim = model.animations.get(&AnimationState::BowPull).unwrap();
        assert_eq!(bow_pull_anim.name, "bow_pull");
        assert!(!bow_pull_anim.loop_animation); // Non-looping
        assert_eq!(bow_pull_anim.transition_ticks, 2);
        assert_eq!(bow_pull_anim.frames.len(), 5); // 5 frames for progressive pull
    }

    #[test]
    fn test_bowpull_animation_pipeline_initial_to_final() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(mclre_render::MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Player,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        let model = model_registry.get_or_default(EntityType::Player);

        // Get idle mesh as baseline
        let entity_idle = store.get_entity(0, 1).unwrap();
        let (idle_vertices, _idle_indices) = generate_mob_mesh(
            &model,
            &entity_idle.animation_controller,
            model.texture_layer,
        );

        // Apply BowPull state
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::BowPull)
            .unwrap();

        // Tick the animation to progress through frames
        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::BowPull
        );

        // Tick to reach the final frame (5 frames * 3 ticks = 12 ticks to start frame 4)
        // Frame 4 has duration 5, so we need to tick 12-16 times to be in frame 4
        for _ in 0..14 {
            store.tick_animations(0, &model_registry);
        }

        let entity = store.get_entity(0, 1).unwrap();
        // Should be in final frame (index 4) - BowPull is non-looping, holds on last frame
        assert!(
            entity.animation_controller.current_frame >= 4,
            "Expected frame >= 4, got {}",
            entity.animation_controller.current_frame
        );

        // Generate mesh with BowPull animation
        let (bow_pull_vertices, _bow_pull_indices) =
            generate_mob_mesh(&model, &entity.animation_controller, model.texture_layer);

        // Mesh should differ from idle (vertices moved) - compare lengths or content
        assert!(
            idle_vertices.len() != bow_pull_vertices.len()
                || !idle_vertices
                    .iter()
                    .zip(bow_pull_vertices.iter())
                    .all(|(a, b)| a.position == b.position
                        && a.tex_coord == b.tex_coord
                        && a.color == b.color)
        );

        // Verify left and right arm local transforms match LCE reference
        // LCE HumanoidModel.cpp (bowAndArrow block, lines 426-443):
        // - arm0 = left arm, arm1 = right arm
        // - Both arms: xRot = -HALF_PI - attack2 * 1.2 (pulled back equally)
        // - Left arm (arm0): yRot = -(0.1 - attack2 * 0.6) (holds bow forward)
        // - Right arm (arm1): yRot = 0.1 - attack2 * 0.6 + 0.4 (pulls string back)
        // - At full draw (attack2 = 1.0): left y = 0.5, right y = -0.1
        // - Quaternion format: [w, x, y, z] where x=index 1 (X-axis), y=index 2 (Y-axis), z=index 3 (Z-axis)
        //
        // Our animation frames represent attack2 = pull_progress progressing from 0 to 1.
        // Frame 4 (index 4) has pull_progress = 1.0 (full draw).
        //
        // Use get_local_bone_transforms to inspect local rotations before parent composition.

        let local_transforms: std::collections::HashMap<String, BoneTransform> = entity
            .animation_controller
            .get_local_bone_transforms(&model);
        let left_arm_local = local_transforms.get("left_arm").unwrap();
        let right_arm_local = local_transforms.get("right_arm").unwrap();

        // Convert quaternion to Euler angles (XYZ order) for assertion
        // quat = [w, x, y, z] where x=index 1 (X), y=index 2 (Y), z=index 3 (Z)
        fn quat_to_euler_xyz(q: &[f32; 4]) -> (f32, f32, f32) {
            let w = q[0];
            let x = q[1];
            let y = q[2];
            let z = q[3];

            // X rotation (roll)
            let sinr_cosp = 2.0 * (w * x + y * z);
            let cosr_cosp = 1.0 - 2.0 * (x * x + y * y);
            let x_rot = sinr_cosp.atan2(cosr_cosp);

            // Y rotation (pitch)
            let sinp = 2.0 * (w * y - z * x);
            let y_rot = if sinp.abs() >= 1.0 {
                std::f32::consts::FRAC_PI_2 * sinp.signum()
            } else {
                sinp.asin()
            };

            // Z rotation (yaw)
            let siny_cosp = 2.0 * (w * z + x * y);
            let cosy_cosp = 1.0 - 2.0 * (y * y + z * z);
            let z_rot = siny_cosp.atan2(cosy_cosp);

            (x_rot, y_rot, z_rot)
        }

        let (left_x, left_y, _left_z) = quat_to_euler_xyz(&left_arm_local.1);
        let (right_x, right_y, _right_z) = quat_to_euler_xyz(&right_arm_local.1);

        // At frame 4 (full draw, attack2 = 1.0):
        // Expected X rotation for both arms: -PI/2 - 1.2 = -2.7708...
        let expected_x = -std::f32::consts::FRAC_PI_2 - 1.2;
        // Expected Y rotations: left = 0.5, right = -0.1
        let expected_left_y = 0.5;
        let expected_right_y = -0.1;

        // Tolerance for floating-point comparison
        const EPS: f32 = 1e-4;

        // 1. Both arms have the expected local X rotation (pulled back equally)
        assert!(
            (left_x - expected_x).abs() < EPS,
            "Left arm X rotation: expected {}, got {}",
            expected_x,
            left_x
        );
        assert!(
            (right_x - expected_x).abs() < EPS,
            "Right arm X rotation: expected {}, got {}",
            expected_x,
            right_x
        );

        // 2. Left and right arm X rotations are equal within tolerance
        assert!(
            (left_x - right_x).abs() < EPS,
            "Left and right arm X rotations differ: left={}, right={}",
            left_x,
            right_x
        );

        // 3. Left arm Y rotation matches LCE formula at full draw: -(0.1 - 1.0 * 0.6) = 0.5
        assert!(
            (left_y - expected_left_y).abs() < EPS,
            "Left arm Y rotation: expected {}, got {}",
            expected_left_y,
            left_y
        );

        // 4. Right arm Y rotation matches LCE formula at full draw: 0.1 - 1.0 * 0.6 + 0.4 = -0.1
        assert!(
            (right_y - expected_right_y).abs() < EPS,
            "Right arm Y rotation: expected {}, got {}",
            expected_right_y,
            right_y
        );

        // 5. Right arm Y rotation is more negative than left at full draw (-0.1 < 0.5)
        assert!(
            right_y < left_y,
            "Right arm Y ({}) should be more negative than left arm Y ({})",
            right_y,
            left_y
        );

        // 6. Both arm poses differ from their idle poses (identity quaternion)
        let idle_quat = [1.0, 0.0, 0.0, 0.0];
        assert_ne!(
            left_arm_local.1, idle_quat,
            "Left arm stuck at idle rotation"
        );
        assert_ne!(
            right_arm_local.1, idle_quat,
            "Right arm stuck at idle rotation"
        );

        // 7. Generated mesh differs from idle (already asserted above)
        assert!(
            idle_vertices.len() != bow_pull_vertices.len()
                || !idle_vertices
                    .iter()
                    .zip(bow_pull_vertices.iter())
                    .all(|(a, b)| a.position == b.position
                        && a.tex_coord == b.tex_coord
                        && a.color == b.color)
        );
    }
    #[test]
    fn test_bowpull_transition_to_idle() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(mclre_render::MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Player,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        let model = model_registry.get_or_default(EntityType::Player);

        // Apply BowPull state
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::BowPull)
            .unwrap();

        // Tick to advance animation to final frame
        for _ in 0..14 {
            store.tick_animations(0, &model_registry);
        }

        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::BowPull
        );
        assert!(entity.animation_controller.current_frame >= 4);

        // Capture BowPull pose before transition
        let bow_pull_transforms: std::collections::HashMap<String, BoneTransform> =
            entity.animation_controller.get_bone_transforms(&model);
        let bow_pull_left_arm = bow_pull_transforms.get("left_arm").unwrap();
        let bow_pull_right_arm = bow_pull_transforms.get("right_arm").unwrap();
        let bow_pull_body = bow_pull_transforms.get("body").unwrap();

        // Transition to Idle
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Idle)
            .unwrap();

        // Tick through the transition (transition_ticks = 2 for Idle)
        for _ in 0..10 {
            store.tick_animations(0, &model_registry);
        }

        let entity = store.get_entity(0, 1).unwrap();
        // Should transition to Idle
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::Idle
        );

        // Verify pose converged to Idle
        let idle_transforms: std::collections::HashMap<String, BoneTransform> =
            entity.animation_controller.get_bone_transforms(&model);
        let idle_left_arm = idle_transforms.get("left_arm").unwrap();
        let idle_right_arm = idle_transforms.get("right_arm").unwrap();
        let idle_body = idle_transforms.get("body").unwrap();

        // Arms should be back at idle pose (identity rotation)
        let idle_quat = [1.0, 0.0, 0.0, 0.0];
        assert_ne!(
            idle_left_arm.1, bow_pull_left_arm.1,
            "Left arm stuck in BowPull rotation"
        );
        assert_ne!(
            idle_right_arm.1, bow_pull_right_arm.1,
            "Right arm stuck in BowPull rotation"
        );
        assert_ne!(
            idle_body.1, bow_pull_body.1,
            "Body stuck in BowPull rotation"
        );

        assert_eq!(idle_left_arm.1, idle_quat, "Left arm not at idle rotation");
        assert_eq!(
            idle_right_arm.1, idle_quat,
            "Right arm not at idle rotation"
        );
        assert_eq!(idle_body.1, idle_quat, "Body not at idle rotation");
    }

    #[test]
    fn test_bowpull_repeated_packets_no_restart() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(mclre_render::MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Player,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        let model = model_registry.get_or_default(EntityType::Player);

        // Apply BowPull state
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::BowPull)
            .unwrap();

        // Advance animation to mid-progress (several ticks)
        for _ in 0..6 {
            store.tick_animations(0, &model_registry);
        }

        let entity = store.get_entity(0, 1).unwrap();
        let first_frame = entity.animation_controller.current_frame;
        let first_time = entity.animation_controller.time_in_state;

        // Animation should have progressed
        assert!(first_frame > 0);
        assert!(first_time > 0);

        // Capture pose before repeated packet
        let pre_repeat_transforms: std::collections::HashMap<String, BoneTransform> =
            entity.animation_controller.get_bone_transforms(&model);
        let pre_left_arm = pre_repeat_transforms.get("left_arm").unwrap();
        let pre_right_arm = pre_repeat_transforms.get("right_arm").unwrap();

        // Apply BowPull state again (repeated packet)
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::BowPull)
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        // Frame and time_in_state should not reset
        assert_eq!(entity.animation_controller.current_frame, first_frame);
        assert_eq!(entity.animation_controller.time_in_state, first_time);

        // Pose should not jump back to initial state
        let post_repeat_transforms: std::collections::HashMap<String, BoneTransform> =
            entity.animation_controller.get_bone_transforms(&model);
        let post_left_arm = post_repeat_transforms.get("left_arm").unwrap();
        let post_right_arm = post_repeat_transforms.get("right_arm").unwrap();

        // Pose should be stable (within floating-point tolerance)
        fn quat_eq(a: &[f32; 4], b: &[f32; 4], eps: f32) -> bool {
            (a[0] - b[0]).abs() < eps
                && (a[1] - b[1]).abs() < eps
                && (a[2] - b[2]).abs() < eps
                && (a[3] - b[3]).abs() < eps
        }
        assert!(
            quat_eq(&post_left_arm.1, &pre_left_arm.1, 1e-5),
            "Left arm pose jumped"
        );
        assert!(
            quat_eq(&post_right_arm.1, &pre_right_arm.1, 1e-5),
            "Right arm pose jumped"
        );

        // Continue ticking - animation should continue normally
        for _ in 0..4 {
            store.tick_animations(0, &model_registry);
        }

        let entity = store.get_entity(0, 1).unwrap();
        // Animation should have continued progressing
        assert!(entity.animation_controller.current_frame > first_frame);
    }

    #[test]
    fn test_shieldblock_animation_exists() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(mclre_render::MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Player,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        let model = model_registry.get_or_default(EntityType::Player);
        // ShieldBlock animation should exist
        assert!(model.animations.contains_key(&AnimationState::ShieldBlock));
        let shield_block_anim = model.animations.get(&AnimationState::ShieldBlock).unwrap();
        assert_eq!(shield_block_anim.name, "shield_block");
        assert!(shield_block_anim.loop_animation); // Held pose
        assert_eq!(shield_block_anim.transition_ticks, 1);
        assert_eq!(shield_block_anim.frames.len(), 1); // Single held frame
    }

    #[test]
    fn test_shieldblock_pose_differs_from_idle() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(mclre_render::MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Player,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        let model = model_registry.get_or_default(EntityType::Player);

        // Get idle mesh as baseline
        let entity_idle = store.get_entity(0, 1).unwrap();
        let (idle_vertices, _idle_indices) = generate_mob_mesh(
            &model,
            &entity_idle.animation_controller,
            model.texture_layer,
        );

        // Apply ShieldBlock animation state directly
        store
            .apply_animation_state(
                0,
                1,
                mclre_protocol::play::EntityAnimationState::ShieldBlock,
            )
            .unwrap();

        // Tick once to activate the animation state
        store.tick_animations(0, &model_registry);

        let entity = store.get_entity(0, 1).unwrap();
        // Controller should be in ShieldBlock state
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::ShieldBlock
        );

        // Generate mesh with ShieldBlock animation
        let (shield_vertices, _shield_indices) =
            generate_mob_mesh(&model, &entity.animation_controller, model.texture_layer);

        // Mesh should differ from idle (vertices moved)
        assert!(
            idle_vertices.len() != shield_vertices.len()
                || !idle_vertices
                    .iter()
                    .zip(shield_vertices.iter())
                    .all(|(a, b)| a.position == b.position
                        && a.tex_coord == b.tex_coord
                        && a.color == b.color)
        );

        // Verify left arm transform changed (raised for shield)
        let transforms: std::collections::HashMap<String, BoneTransform> =
            entity.animation_controller.get_bone_transforms(&model);
        let left_arm_transform = transforms.get("left_arm").unwrap();

        // Left arm should not be in idle pose (rotation differs from identity)
        let idle_quat = [1.0, 0.0, 0.0, 0.0];
        assert_ne!(left_arm_transform.1, idle_quat);

        // Left arm should be raised (negative x rotation = raised up)
        // Quaternion x component (index 1) represents x-axis rotation
        // For -PI/2 - 0.6 rotation, sin(-1.085) approx -0.88
        assert!(left_arm_transform.1[1] < -0.5); // x component significantly negative
    }

    #[test]
    fn test_shieldblock_held_pose_stable() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(mclre_render::MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Player,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        // Apply ShieldBlock state
        store
            .apply_animation_state(
                0,
                1,
                mclre_protocol::play::EntityAnimationState::ShieldBlock,
            )
            .unwrap();

        // Tick multiple times
        for _ in 0..20 {
            store.tick_animations(0, &model_registry);
        }

        let entity = store.get_entity(0, 1).unwrap();
        // ShieldBlock should remain active (looped)
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::ShieldBlock
        );
        // Should be in the same frame (looped single frame)
        assert_eq!(entity.animation_controller.current_frame, 0);
    }

    #[test]
    fn test_shieldblock_mesh_pipeline() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(mclre_render::MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Player,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        let model = model_registry.get_or_default(EntityType::Player);

        // Get idle mesh as baseline
        let entity_idle = store.get_entity(0, 1).unwrap();
        let (idle_vertices, _idle_indices) = generate_mob_mesh(
            &model,
            &entity_idle.animation_controller,
            model.texture_layer,
        );

        // Apply ShieldBlock state
        store
            .apply_animation_state(
                0,
                1,
                mclre_protocol::play::EntityAnimationState::ShieldBlock,
            )
            .unwrap();

        // Tick once to activate the animation
        store.tick_animations(0, &model_registry);

        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::ShieldBlock
        );

        // Capture initial ShieldBlock pose (mesh and transforms)
        let (initial_shield_vertices, _initial_shield_indices) =
            generate_mob_mesh(&model, &entity.animation_controller, model.texture_layer);
        let initial_transforms: std::collections::HashMap<String, BoneTransform> =
            entity.animation_controller.get_bone_transforms(&model);
        let initial_left_arm = initial_transforms.get("left_arm").unwrap();
        let initial_body = initial_transforms.get("body").unwrap();
        let initial_right_arm = initial_transforms.get("right_arm").unwrap();

        // Verify initial pose differs from idle
        assert!(
            idle_vertices.len() != initial_shield_vertices.len()
                || !idle_vertices
                    .iter()
                    .zip(initial_shield_vertices.iter())
                    .all(|(a, b)| a.position == b.position
                        && a.tex_coord == b.tex_coord
                        && a.color == b.color)
        );
        assert!(initial_left_arm.1[1] < -0.5);

        // Tick for an extended period to verify pose stability
        for _ in 0..30 {
            store.tick_animations(0, &model_registry);
        }

        let entity = store.get_entity(0, 1).unwrap();
        // ShieldBlock should remain active (looped)
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::ShieldBlock
        );

        // Capture pose after ticking
        let (final_shield_vertices, _final_shield_indices) =
            generate_mob_mesh(&model, &entity.animation_controller, model.texture_layer);
        let final_transforms: std::collections::HashMap<String, BoneTransform> =
            entity.animation_controller.get_bone_transforms(&model);
        let final_left_arm = final_transforms.get("left_arm").unwrap();
        let final_body = final_transforms.get("body").unwrap();
        let final_right_arm = final_transforms.get("right_arm").unwrap();

        // Verify pose remained stable (transforms unchanged within tolerance)
        fn quat_eq(a: &[f32; 4], b: &[f32; 4], eps: f32) -> bool {
            (a[0] - b[0]).abs() < eps
                && (a[1] - b[1]).abs() < eps
                && (a[2] - b[2]).abs() < eps
                && (a[3] - b[3]).abs() < eps
        }
        fn vec_eq(a: &[f32; 3], b: &[f32; 3], eps: f32) -> bool {
            (a[0] - b[0]).abs() < eps && (a[1] - b[1]).abs() < eps && (a[2] - b[2]).abs() < eps
        }

        assert!(
            quat_eq(&final_left_arm.1, &initial_left_arm.1, 1e-5),
            "Left arm rotation drifted"
        );
        assert!(
            quat_eq(&final_body.1, &initial_body.1, 1e-5),
            "Body rotation drifted"
        );
        assert!(
            quat_eq(&final_right_arm.1, &initial_right_arm.1, 1e-5),
            "Right arm rotation drifted"
        );
        assert!(
            vec_eq(&final_left_arm.0, &initial_left_arm.0, 1e-5),
            "Left arm position drifted"
        );
        assert!(
            vec_eq(&final_body.0, &initial_body.0, 1e-5),
            "Body position drifted"
        );
        assert!(
            vec_eq(&final_right_arm.0, &initial_right_arm.0, 1e-5),
            "Right arm position drifted"
        );

        // Verify mesh positions unchanged
        assert_eq!(initial_shield_vertices.len(), final_shield_vertices.len());
        for (v1, v2) in initial_shield_vertices
            .iter()
            .zip(final_shield_vertices.iter())
        {
            assert_eq!(v1.position, v2.position, "Vertex position drifted");
            assert_eq!(v1.tex_coord, v2.tex_coord, "Vertex tex_coord drifted");
            assert_eq!(v1.color, v2.color, "Vertex color drifted");
        }

        // Continue checking that ShieldBlock pose differs from Idle baseline
        assert!(
            idle_vertices.len() != final_shield_vertices.len()
                || !idle_vertices
                    .iter()
                    .zip(final_shield_vertices.iter())
                    .all(|(a, b)| a.position == b.position
                        && a.tex_coord == b.tex_coord
                        && a.color == b.color)
        );
    }

    #[test]
    fn test_shieldblock_transition_away() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(mclre_render::MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Player,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        // Apply ShieldBlock state
        store
            .apply_animation_state(
                0,
                1,
                mclre_protocol::play::EntityAnimationState::ShieldBlock,
            )
            .unwrap();

        // Transition to Idle
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Idle)
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        // Should transition to Idle
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::Idle
        );
    }

    #[test]
    fn test_zombie_skeleton_regression() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(mclre_render::MobModelRegistry::new());

        // Spawn Zombie
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Zombie,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata.clone(),
                Arc::clone(&model_registry),
            )
            .unwrap();

        // Spawn Skeleton
        store
            .add_spawn_living(
                0,
                2,
                Uuid::nil(),
                EntityType::Skeleton,
                200 * 32,
                64 * 32,
                200 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        // Verify both have correct animations
        let zombie = store.get_entity(0, 1).unwrap();
        let skeleton = store.get_entity(0, 2).unwrap();
        assert_eq!(zombie.entity_type, EntityType::Zombie);
        assert_eq!(skeleton.entity_type, EntityType::Skeleton);
        assert_eq!(
            zombie.animation_controller.current_state,
            AnimationState::Idle
        );
        assert_eq!(
            skeleton.animation_controller.current_state,
            AnimationState::Idle
        );

        // Apply Walk to both
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Walk)
            .unwrap();
        store
            .apply_animation_state(0, 2, mclre_protocol::play::EntityAnimationState::Walk)
            .unwrap();

        let zombie = store.get_entity(0, 1).unwrap();
        let skeleton = store.get_entity(0, 2).unwrap();
        assert_eq!(
            zombie.animation_controller.current_state,
            AnimationState::Walk
        );
        assert_eq!(
            skeleton.animation_controller.current_state,
            AnimationState::Walk
        );
    }

    #[test]
    fn test_silverfish_model_geometry_and_uvs() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(mclre_render::MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Silverfish,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        let model = model_registry.get_or_default(EntityType::Silverfish);

        // LCE Silverfish BODY_SIZES (matching SilverfishModel.cpp lines 7-23)
        const BODY_SIZES: [[f32; 3]; 7] = [
            [3.0, 2.0, 2.0],
            [4.0, 3.0, 2.0],
            [6.0, 4.0, 3.0],
            [3.0, 3.0, 3.0],
            [2.0, 2.0, 3.0],
            [2.0, 1.0, 2.0],
            [1.0, 1.0, 2.0],
        ];

        // Compute zPlacement matching LCE reference (SilverfishModel.cpp lines 46-57)
        let mut z_placement = [0.0; 7];
        let mut placement = -3.5;
        for i in 0..7 {
            z_placement[i] = placement;
            if i < 6 {
                placement += (BODY_SIZES[i][2] + BODY_SIZES[i + 1][2]) * 0.5;
            }
        }

        // Verify 7 body segments exist
        for i in 0..7 {
            let seg_name = format!("segment_{}", i);
            assert!(
                model.bones.contains_key(&seg_name),
                "Missing segment: {}",
                seg_name
            );
        }

        // Verify body layers exist
        assert!(model.bones.contains_key("layer_0"), "Missing layer_0");
        assert!(model.bones.contains_key("layer_1"), "Missing layer_1");
        assert!(model.bones.contains_key("layer_2"), "Missing layer_2");

        // Verify segments are independent siblings (parent: None) per LCE reference
        // LCE bodyParts are all direct children of the model root, positioned via setPos
        for i in 0..7 {
            let seg = model.bones.get(&format!("segment_{}", i)).unwrap();
            assert_eq!(
                seg.parent, None,
                "segment_{} should have no parent (independent sibling)",
                i
            );
        }

        // Verify layers are also independent siblings (parent: None) per LCE reference
        // LCE bodyLayers are separate ModelParts positioned via setPos, not hierarchy children
        for layer in 0..3 {
            let layer_bone = model.bones.get(&format!("layer_{}", layer)).unwrap();
            assert_eq!(
                layer_bone.parent, None,
                "layer_{} should have no parent (independent sibling)",
                layer
            );
        }

        // Verify layers are positioned at their LCE-specified absolute coordinates
        // LCE bodyLayers setPos differs from their reference segments (different heights)
        // Layer 0: setPos(0, 24-8, zPlacement[2]) -> y=1.0, z=zPlacement[2]/16
        // Segment 2: setPos(0, 24-4, zPlacement[2]) -> y=1.25, z=zPlacement[2]/16
        // Layer 1: setPos(0, 24-4, zPlacement[4]) -> y=1.25, z=zPlacement[4]/16
        // Layer 2: setPos(0, 24-5, zPlacement[1]) -> y=1.1875, z=zPlacement[1]/16
        let layer0 = model.bones.get("layer_0").unwrap();
        let layer1 = model.bones.get("layer_1").unwrap();
        let layer2 = model.bones.get("layer_2").unwrap();

        // Layer 0: y = (24-8)/16 = 1.0, z = zPlacement[2]/16
        assert!(
            (layer0.position[1] - 1.0).abs() < 0.001,
            "layer_0 y should be 1.0"
        );
        assert!(
            (layer0.position[2] - z_placement[2] / 16.0).abs() < 0.001,
            "layer_0 z should match zPlacement[2]"
        );

        // Layer 1: y = (24-4)/16 = 1.25, z = zPlacement[4]/16
        assert!(
            (layer1.position[1] - 1.25).abs() < 0.001,
            "layer_1 y should be 1.25"
        );
        assert!(
            (layer1.position[2] - z_placement[4] / 16.0).abs() < 0.001,
            "layer_1 z should match zPlacement[4]"
        );

        // Layer 2: y = (24-5)/16 = 1.1875, z = zPlacement[1]/16
        assert!(
            (layer2.position[1] - 1.1875).abs() < 0.001,
            "layer_2 y should be 1.1875"
        );
        assert!(
            (layer2.position[2] - z_placement[1] / 16.0).abs() < 0.001,
            "layer_2 z should match zPlacement[1]"
        );

        // Verify root bone is segment_0 (tail)
        assert_eq!(model.root_bone, "segment_0");

        // Verify segment dimensions match LCE BODY_SIZES via vertex bounds
        // LCE: {{3,2,2}, {4,3,2}, {6,4,3}, {3,3,3}, {2,2,3}, {2,1,2}, {1,1,2}}
        // MCLRE uses 1/16 block units, so dimensions are in 1/16 blocks
        // Each segment is a cuboid; check vertex positions span expected range
        let expected_sizes = [
            (3.0, 2.0, 2.0),
            (4.0, 3.0, 2.0),
            (6.0, 4.0, 3.0),
            (3.0, 3.0, 3.0),
            (2.0, 2.0, 3.0),
            (2.0, 1.0, 2.0),
            (1.0, 1.0, 2.0),
        ];
        for (i, (exp_w, exp_h, exp_d)) in expected_sizes.iter().enumerate() {
            let seg = model.bones.get(&format!("segment_{}", i)).unwrap();
            if let Some(mesh) = &seg.mesh {
                // Check texture_region UV spans match expected dimensions
                if let Some(tex) = mesh.texture_region {
                    eprintln!(
                        "segment_{} texture_region: u_min={}, u_max={}, v_min={}, v_max={}",
                        i, tex.u_min, tex.u_max, tex.v_min, tex.v_max
                    );
                    let u_span = tex.u_max - tex.u_min;
                    let v_span = tex.v_max - tex.v_min;
                    // UV span should be proportional to width/height in 64x32 texture
                    // u spans width/64, v spans height/32
                    let expected_u = *exp_w / 64.0;
                    let expected_v = *exp_h / 32.0;
                    assert!(
                        (u_span - expected_u).abs() < 0.01,
                        "segment_{} u_span: expected {}, got {}",
                        i,
                        expected_u,
                        u_span
                    );
                    assert!(
                        (v_span - expected_v).abs() < 0.01,
                        "segment_{} v_span: expected {}, got {}",
                        i,
                        expected_v,
                        v_span
                    );
                } else {
                    eprintln!("segment_{} mesh.texture_region is None!", i);
                }
                // Check vertex count (each cuboid has 24 vertices = 6 faces * 4)
                assert_eq!(
                    mesh.vertices.len(),
                    24,
                    "segment_{} should have 24 vertices",
                    i
                );
                // Check vertex positions span expected dimensions (local space, before transform)
                // Vertices are centered at origin with half-extents w/2, h, d/2
                let mut min_x = f32::INFINITY;
                let mut max_x = f32::NEG_INFINITY;
                let mut min_y = f32::INFINITY;
                let mut max_y = f32::NEG_INFINITY;
                let mut min_z = f32::INFINITY;
                let mut max_z = f32::NEG_INFINITY;
                for v in &mesh.vertices {
                    min_x = min_x.min(v.position[0]);
                    max_x = max_x.max(v.position[0]);
                    min_y = min_y.min(v.position[1]);
                    max_y = max_y.max(v.position[1]);
                    min_z = min_z.min(v.position[2]);
                    max_z = max_z.max(v.position[2]);
                }
                let w = max_x - min_x;
                let h = max_y - min_y;
                let d = max_z - min_z;
                assert!(
                    (w - *exp_w).abs() < 0.01,
                    "segment_{} width: expected {}, got {}",
                    i,
                    exp_w,
                    w
                );
                assert!(
                    (h - *exp_h).abs() < 0.01,
                    "segment_{} height: expected {}, got {}",
                    i,
                    exp_h,
                    h
                );
                assert!(
                    (d - *exp_d).abs() < 0.01,
                    "segment_{} depth: expected {}, got {}",
                    i,
                    exp_d,
                    d
                );
            } else {
                panic!("segment_{} missing mesh", i);
            }
        }

        // Verify texture layer is correct (should be 17 for Silverfish per get_texture_layer)
        assert_eq!(model.texture_layer, 17);
    }

    #[test]
    fn test_silverfish_animation_idle_undulation() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(mclre_render::MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Silverfish,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        let model = model_registry.get_or_default(EntityType::Silverfish);

        // Verify Idle animation exists and is static (single frame) per LCE reference
        // LCE setupAnim multiplies movement by r (limbSwingAmount), which is 0 when idle
        assert!(model.animations.contains_key(&AnimationState::Idle));
        let idle_anim = model.animations.get(&AnimationState::Idle).unwrap();
        assert_eq!(idle_anim.name, "idle");
        assert!(idle_anim.loop_animation);
        // Idle is static (r=0), so single frame with identity transforms
        assert_eq!(
            idle_anim.frames.len(),
            1,
            "Idle should have single static frame (r=0 in LCE)"
        );

        // Verify Walk animation exists
        assert!(model.animations.contains_key(&AnimationState::Walk));
        let walk_anim = model.animations.get(&AnimationState::Walk).unwrap();
        assert_eq!(walk_anim.name, "walk");
        assert!(walk_anim.loop_animation);
        assert!(walk_anim.frames.len() >= 4);

        // Verify Hurt and Death animations exist
        assert!(model.animations.contains_key(&AnimationState::Hurt));
        assert!(model.animations.contains_key(&AnimationState::Death));
    }

    #[test]
    fn test_silverfish_idle_animation_progression() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(mclre_render::MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Silverfish,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        let model = model_registry.get_or_default(EntityType::Silverfish);

        // Debug: check if model has Idle animation
        eprintln!(
            "Model has Idle animation: {}",
            model.animations.contains_key(&AnimationState::Idle)
        );
        if let Some(idle_anim) = model.animations.get(&AnimationState::Idle) {
            eprintln!("Idle animation frames: {}", idle_anim.frames.len());
            if let Some(frame) = idle_anim.frames.first() {
                eprintln!(
                    "Frame 0 bone_rotations keys: {:?}",
                    frame.bone_rotations.keys().collect::<Vec<_>>()
                );
                if let Some(rot) = frame.bone_rotations.get("segment_0") {
                    eprintln!("segment_0 rotation in frame: {:?}", rot);
                }
            }
        }

        // Start in Idle state (bob=0, curved resting pose per LCE)
        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::Idle
        );

        // Debug: print animation controller state before tick
        eprintln!(
            "Before tick: current_state={:?}, current_animation={:?}, current_frame={}, frame_time={}, progress={}",
            entity.animation_controller.current_state,
            entity.animation_controller.current_animation,
            entity.animation_controller.current_frame,
            entity.animation_controller.frame_time,
            entity.animation_controller.progress
        );

        // Tick once to apply the first idle animation frame
        store.tick_animations(0, &model_registry);

        // Re-fetch entity after ticking (get_entity returns a clone)
        let entity = store.get_entity(0, 1).unwrap();

        eprintln!(
            "After tick: current_state={:?}, current_animation={:?}, current_frame={}, frame_time={}, progress={}",
            entity.animation_controller.current_state,
            entity.animation_controller.current_animation,
            entity.animation_controller.current_frame,
            entity.animation_controller.frame_time,
            entity.animation_controller.progress
        );

        // Verify idle pose has the correct LCE curved resting pose (bob=0)
        let idle_transforms = entity
            .animation_controller
            .get_local_bone_transforms(&model);

        for seg in 0..7 {
            let phase = seg as f32 * SILVERFISH_PHASE_OFFSET;
            let factor = SILVERFISH_AMPLITUDE_FACTORS[seg];
            let expected_y_rot = phase.cos() * SILVERFISH_Y_ROT_BASE * factor;
            let expected_x_trans = phase.sin() * SILVERFISH_X_TRANS_BASE * factor;
            let expected_quat = quat_from_euler(0.0, expected_y_rot, 0.0);
            let expected_pos = [expected_x_trans, 0.0, 0.0];

            let transform = idle_transforms.get(&format!("segment_{}", seg)).unwrap();
            // Check rotation (quaternion)
            assert!(
                (transform.1[0] - expected_quat[0]).abs() < 1e-4
                    && (transform.1[1] - expected_quat[1]).abs() < 1e-4
                    && (transform.1[2] - expected_quat[2]).abs() < 1e-4
                    && (transform.1[3] - expected_quat[3]).abs() < 1e-4,
                "segment_{} idle rotation mismatch: expected {:?}, got {:?}",
                seg,
                expected_quat,
                transform.1
            );
            // Check position (translation)
            assert!(
                (transform.0[0] - expected_pos[0]).abs() < 1e-4
                    && (transform.0[1] - expected_pos[1]).abs() < 1e-4
                    && (transform.0[2] - expected_pos[2]).abs() < 1e-4,
                "segment_{} idle position mismatch: expected {:?}, got {:?}",
                seg,
                expected_pos,
                transform.0
            );
        }

        // Apply Walk state
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Walk)
            .unwrap();

        // Tick a few times to advance animation
        for _ in 0..10 {
            store.tick_animations(0, &model_registry);
        }

        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::Walk
        );
        assert!(entity.animation_controller.current_frame > 0);

        // Get local transforms - verify segments have non-zero rotations (undulating)
        let local_transforms = entity
            .animation_controller
            .get_local_bone_transforms(&model);

        // At least some segments should have non-identity rotation during walk
        let mut has_rotation = false;
        for seg in 0..7 {
            let transform = local_transforms.get(&format!("segment_{}", seg)).unwrap();
            if transform.1 != [1.0, 0.0, 0.0, 0.0] {
                has_rotation = true;
                break;
            }
        }
        assert!(
            has_rotation,
            "Walk animation should produce non-identity segment rotations"
        );

        // Transition back to Idle
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Idle)
            .unwrap();

        for _ in 0..10 {
            store.tick_animations(0, &model_registry);
        }

        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::Idle
        );

        // Verify idle pose returns to the LCE curved resting pose (bob=0)
        let idle_transforms = entity
            .animation_controller
            .get_local_bone_transforms(&model);

        // Expected idle pose values at bob=0 (LCE SilverfishModel.cpp lines 103-104)
        const AMPLITUDE_FACTORS: [f32; 7] = [3.0, 2.0, 1.0, 2.0, 3.0, 4.0, 5.0];
        const Y_ROT_BASE: f32 = std::f32::consts::PI * 0.05;
        const X_TRANS_BASE: f32 = std::f32::consts::PI * 0.2;
        const PHASE_OFFSET: f32 = 0.15 * std::f32::consts::PI;

        for seg in 0..7 {
            let phase = seg as f32 * PHASE_OFFSET;
            let factor = AMPLITUDE_FACTORS[seg];
            let expected_y_rot = phase.cos() * Y_ROT_BASE * factor;
            let expected_x_trans = phase.sin() * X_TRANS_BASE * factor;
            let expected_quat = quat_from_euler(0.0, expected_y_rot, 0.0);
            let expected_pos = [expected_x_trans, 0.0, 0.0];

            let transform = idle_transforms.get(&format!("segment_{}", seg)).unwrap();
            // Check rotation (quaternion)
            assert!(
                (transform.1[0] - expected_quat[0]).abs() < 1e-4
                    && (transform.1[1] - expected_quat[1]).abs() < 1e-4
                    && (transform.1[2] - expected_quat[2]).abs() < 1e-4
                    && (transform.1[3] - expected_quat[3]).abs() < 1e-4,
                "segment_{} idle rotation mismatch: expected {:?}, got {:?}",
                seg,
                expected_quat,
                transform.1
            );
            // Check position (translation)
            assert!(
                (transform.0[0] - expected_pos[0]).abs() < 1e-4
                    && (transform.0[1] - expected_pos[1]).abs() < 1e-4
                    && (transform.0[2] - expected_pos[2]).abs() < 1e-4,
                "segment_{} idle position mismatch: expected {:?}, got {:?}",
                seg,
                expected_pos,
                transform.0
            );
        }
    }

    #[test]
    fn test_silverfish_mesh_generation() {
        let store = ReplicatedEntityStore::new();
        let metadata = EntityMetadata {
            entity_id: 1,
            metadata: Vec::new(),
        };
        let model_registry = Arc::new(mclre_render::MobModelRegistry::new());
        store
            .add_spawn_living(
                0,
                1,
                Uuid::nil(),
                EntityType::Silverfish,
                100 * 32,
                64 * 32,
                100 * 32,
                0,
                0,
                0,
                0,
                0,
                0,
                metadata,
                Arc::clone(&model_registry),
            )
            .unwrap();

        let model = model_registry.get_or_default(EntityType::Silverfish);
        let entity = store.get_entity(0, 1).unwrap();

        // Generate mesh at idle
        let (vertices, indices) =
            generate_mob_mesh(&model, &entity.animation_controller, model.texture_layer);

        // Should have vertices from all 7 segments + 3 layers = 10 parts
        // Each cuboid has 24 vertices (6 faces * 4), but some may be culled
        // At minimum should have substantial vertex count
        assert!(
            vertices.len() > 100,
            "Silverfish mesh should have substantial vertices, got {}",
            vertices.len()
        );
        assert!(!indices.is_empty(), "Silverfish mesh should have indices");

        // Apply Walk and generate mesh again
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Walk)
            .unwrap();
        for _ in 0..5 {
            store.tick_animations(0, &model_registry);
        }

        let entity = store.get_entity(0, 1).unwrap();
        let (walk_vertices, walk_indices) =
            generate_mob_mesh(&model, &entity.animation_controller, model.texture_layer);

        // Mesh should still be valid
        assert!(walk_vertices.len() > 100);
        assert!(!walk_indices.is_empty());

        // Vertex positions should differ due to animation (undulation)
        let mut differs = false;
        for (a, b) in vertices.iter().zip(walk_vertices.iter()) {
            if a.position != b.position {
                differs = true;
                break;
            }
        }
        assert!(
            differs,
            "Walk mesh should differ from idle mesh due to segment rotation"
        );
    }
}
