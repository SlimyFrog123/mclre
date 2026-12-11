//! Client-side replicated entity store.
//!
//! This module manages entities replicated from the server via network packets.
//! It maintains a separate store from authoritative simulation entities.

use mclre_core::{EntityType, Vec3};
use mclre_protocol::play::EntityMetadata;
use mclre_render::{AnimationController, AnimationState};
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
    /// Animation controller for this entity
    pub animation_controller: AnimationController,
    /// Current animation state (from server) - the AnimationController is the source of truth
    pub animation_state: AnimationState,
    /// Previous animation state (for transitions)
    pub prev_animation_state: AnimationState,
    /// Model registry reference for animation state synchronization
    pub model_registry: Option<Arc<mclre_render::MobModelRegistry>>,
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
            .field("animation_state", &self.animation_state)
            .field("prev_animation_state", &self.prev_animation_state)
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
            animation_controller: AnimationController::new(),
            animation_state: AnimationState::Idle,
            prev_animation_state: AnimationState::Idle,
            model_registry: None,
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
    ) -> Self {
        let position = Vec3::new(x as f64 / 32.0, y as f64 / 32.0, z as f64 / 32.0);
        let yaw = (yaw as f32 / 256.0) * 360.0_f32.to_radians();
        let pitch = (pitch as f32 / 256.0) * 360.0_f32.to_radians();
        let head_yaw = (head_yaw as f32 / 256.0) * 360.0_f32.to_radians();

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
            animation_controller: AnimationController::new(),
            animation_state: AnimationState::Idle,
            prev_animation_state: AnimationState::Idle,
            model_registry: None,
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
            mclre_protocol::play::EntityAnimationState::BowPull => AnimationState::Attack,
            mclre_protocol::play::EntityAnimationState::ShieldBlock => AnimationState::Hurt,
        };

        // Update the actual animation controller - this is the source of truth
        if let Some(model_registry) = self.model_registry.clone() {
            let model = model_registry.get_or_default(self.entity_type);
            self.animation_controller.set_state(new_state, &model);
        } else {
            // Fallback if model registry not available yet - just update local state
            // The controller will be synced on next tick
            self.animation_state = new_state;
        }

        // Update local state tracking
        self.animation_state = new_state;
        if self.animation_state != self.prev_animation_state {
            self.prev_animation_state = self.animation_state;
            // Don't reset transition_progress here - let AnimationController manage it
        }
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
            if let Some(model_registry) = self.model_registry.clone() {
                let model = model_registry.get_or_default(self.entity_type);
                self.animation_controller.set_state(state, &model);
            } else {
                // Fallback if model registry not available yet
                self.animation_state = state;
            }
            // Update local state tracking
            self.animation_state = state;
            if self.animation_state != self.prev_animation_state {
                self.prev_animation_state = self.animation_state;
            }
        }
        // For unsupported statuses, we silently ignore - they're typically particle effects
    }

    /// Tick the animation controller.
    pub fn tick_animation(&mut self, model: &mclre_render::MobModel) {
        self.animation_controller.tick(model);

        // Sync local state with controller
        self.animation_state = self.animation_controller.current_state;
        if self.animation_controller.current_state != self.prev_animation_state {
            self.prev_animation_state = self.animation_controller.current_state;
        }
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
    ) -> parking_lot::MutexGuard<'_, HashMap<usize, HashMap<i32, ReplicatedEntity>>> {
        self.entities.lock()
    }

    /// Get a mutable reference to a player's entity map.
    fn get_player_entities_mut(
        &self,
        player_index: usize,
    ) -> parking_lot::MutexGuard<'_, HashMap<usize, HashMap<i32, ReplicatedEntity>>> {
        self.entities.lock()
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
        model_registry: Option<Arc<mclre_render::MobModelRegistry>>,
    ) -> Result<(), ReplicatedEntityError> {
        let mut entities = self.entities.lock();
        let player_entities = entities.entry(player_index).or_default();

        let model_registry =
            model_registry.unwrap_or_else(|| Arc::new(mclre_render::MobModelRegistry::new()));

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
        );
        entity.last_update_tick = *self.current_tick.lock();
        entity.model_registry = Some(model_registry.clone());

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
        model_registry: Option<Arc<mclre_render::MobModelRegistry>>,
    ) -> Result<(), ReplicatedEntityError> {
        let model_registry =
            model_registry.unwrap_or_else(|| Arc::new(mclre_render::MobModelRegistry::new()));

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
        );
        entity.last_update_tick = *self.current_tick.lock();
        entity.model_registry = Some(model_registry.clone());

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

    #[test]
    fn test_replicated_entity_store_basic() {
        let store = ReplicatedEntityStore::new();

        // Add a spawn living entity
        let metadata = EntityMetadata {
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
                metadata,
                None,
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
                None,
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
                None,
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
                None,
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
                None,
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
                None,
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
                None,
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
                None,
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
                None,
            )
            .unwrap();

        // Initial state should be Idle
        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(entity.animation_state, AnimationState::Idle);
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::Idle
        );

        // Apply Walk state
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Walk)
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(entity.animation_state, AnimationState::Walk);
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
                None,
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
        assert_eq!(entity.animation_state, AnimationState::Idle);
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
                None,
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
        assert_eq!(entity.animation_state, AnimationState::Attack);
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
                None,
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
                None,
            )
            .unwrap();

        // Apply Hurt status
        store
            .apply_entity_status(0, 1, mclre_protocol::play::EntityStatus::Hurt)
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(entity.animation_state, AnimationState::Hurt);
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
                None,
            )
            .unwrap();

        // Apply Death status
        store
            .apply_entity_status(0, 1, mclre_protocol::play::EntityStatus::Death)
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(entity.animation_state, AnimationState::Death);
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
                None,
            )
            .unwrap();

        // Apply an unknown/unsupported status (e.g., CriticalEffect = 10)
        // This should not change the animation state
        store
            .apply_entity_status(0, 1, mclre_protocol::play::EntityStatus::CriticalEffect)
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        // Should remain Idle
        assert_eq!(entity.animation_state, AnimationState::Idle);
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
                None,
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
                None,
            )
            .unwrap();

        // Apply Walk to player 0's entity
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Walk)
            .unwrap();

        // Player 0's entity should be Walk
        let entity_p0 = store.get_entity(0, 1).unwrap();
        assert_eq!(entity_p0.animation_state, AnimationState::Walk);
        assert_eq!(
            entity_p0.animation_controller.current_state,
            AnimationState::Walk
        );
        assert!((entity_p0.position.x - 100.0).abs() < 0.01);

        // Player 1's entity should still be Idle
        let entity_p1 = store.get_entity(1, 1).unwrap();
        assert_eq!(entity_p1.animation_state, AnimationState::Idle);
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
        assert_eq!(entity_p1.animation_state, AnimationState::Hurt);
        assert_eq!(
            entity_p1.animation_controller.current_state,
            AnimationState::Hurt
        );

        // Player 0's entity should still be Walk
        let entity_p0 = store.get_entity(0, 1).unwrap();
        assert_eq!(entity_p0.animation_state, AnimationState::Walk);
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
                None,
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
                None,
            )
            .unwrap();

        // New entity should start with clean Idle state
        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(entity.animation_state, AnimationState::Idle);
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
        let model_registry = Arc::new(mclre_render::MobModelRegistry::new());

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
                Some(Arc::clone(&model_registry)),
            )
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        // Entity should have the model registry
        assert!(entity.model_registry.is_some());

        // Apply animation state - should use the provided registry
        store
            .apply_animation_state(0, 1, mclre_protocol::play::EntityAnimationState::Walk)
            .unwrap();

        let entity = store.get_entity(0, 1).unwrap();
        assert_eq!(entity.animation_state, AnimationState::Walk);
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
        let model_registry = Arc::new(mclre_render::MobModelRegistry::new());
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
                Some(Arc::clone(&model_registry)),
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
        // Local state should sync with controller
        assert_eq!(
            entity.animation_state,
            entity.animation_controller.current_state
        );
    }

    #[test]
    fn test_teleport_does_not_corrupt_animation_state() {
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
                Some(Arc::clone(&model_registry)),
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
        assert_eq!(entity.animation_state, AnimationState::Walk);
        assert_eq!(
            entity.animation_controller.current_state,
            AnimationState::Walk
        );
        assert!((entity.position.x - 200.0).abs() < 0.01);
        assert!((entity.position.y - 70.0).abs() < 0.01);
        assert!((entity.position.z - 200.0).abs() < 0.01);
    }
}
