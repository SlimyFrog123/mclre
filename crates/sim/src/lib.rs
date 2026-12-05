use bevy_ecs::prelude::*;

/// Shared chunk storage for simulation.
/// This allows SimWorld and SimLevel to share access to chunk data without unsafe pointers.
pub type ChunkStorage = Arc<Mutex<std::collections::HashMap<mclre_world::ChunkPos, mclre_world::ChunkColumn>>>;

use mclre_core::mth::{AABB, Vec3};
use mclre_core::{BlockId, BlockStateId, GameRandom, Identifier};
use mclre_identity::PlayerIdentity;
use crate::entity::SimLevel;
use mclre_protocol::play::{PlayerLook, PlayerPosition, PlayerPositionAndLook};
use mclre_world::{BlockPos, ChunkColumn, ChunkPos};
use mclre_worldgen::biome::BiomeSource;
use mclre_worldgen::layer::GeneratorType;
use parking_lot::Mutex;
use std::sync::Arc;
use std::time::{Duration, Instant};
use thiserror::Error;
use tracing::{info, warn};

pub mod entity;
pub mod faithful_bugs;
pub mod gameplay;

/// Fixed timestep: 20 TPS = 50ms per tick
pub const TICK_RATE: u64 = 20;
pub const TICK_DURATION_MS: u64 = 1000 / TICK_RATE;
pub const TICK_DURATION: Duration = Duration::from_millis(TICK_DURATION_MS);

/// Simulation errors.
#[derive(Debug, Error)]
pub enum SimError {
    #[error("World error: {0}")]
    World(String),

    #[error("Entity error: {0}")]
    Entity(String),

    #[error("Physics error: {0}")]
    Physics(String),

    #[error("Player not found: {0}")]
    PlayerNotFound(String),
}

/// Player entity data for simulation.
#[derive(Debug, Clone, Component)]
pub struct SimPlayer {
    pub identity: PlayerIdentity,
    pub entity_id: i32,
    pub position: Vec3<f32>,
    pub velocity: Vec3<f32>,
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub gamemode: GameMode,
    pub health: f32,
    pub food: f32,
    pub food_saturation: f32,
    pub xp_total: u32,
    pub level: u32,
    /// Player's inventory.
    pub inventory: crate::gameplay::inventory::PlayerInventory,
    /// Current block breaking state.
    pub block_break_state: Option<crate::gameplay::block_breaking::BlockBreakState>,
    /// Whether the player is underwater.
    pub underwater: bool,
    /// Whether the player has Aqua Affinity enchantment.
    pub has_aqua_affinity: bool,
    /// Exhaustion tracker for hunger depletion.
    pub exhaustion: Option<crate::gameplay::health_hunger::Exhaustion>,
    /// Whether the player is on fire.
    pub on_fire: bool,
    /// Remaining fire ticks (0 = not on fire).
    pub fire_ticks: i16,
    /// Whether the player is in lava.
    pub in_lava: bool,
    /// Remaining air supply (ticks, max 300 = 15 seconds).
    pub air: i16,
    /// Whether the player is suffocating (inside solid block).
    pub suffocating: bool,
    /// Wither effect ticks remaining.
    pub wither_ticks: u16,
    /// Poison effect ticks remaining.
    pub poison_ticks: u16,
    /// Regeneration effect ticks remaining.
    pub regen_ticks: u16,
    /// Fire resistance effect ticks remaining.
    pub fire_resistance_ticks: u16,
}

impl SimPlayer {
    /// Get the item in the main hand.
    pub fn held_item(&self) -> &crate::gameplay::inventory::ItemStack {
        self.inventory.main_hand()
    }

    /// Check if the player is underwater.
    pub fn is_underwater(&self) -> bool {
        self.underwater
    }

    /// Check if the player has Aqua Affinity enchantment.
    pub fn has_aqua_affinity(&self) -> bool {
        self.has_aqua_affinity
    }
}

/// Game mode for simulation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    Survival = 0,
    Creative = 1,
    Adventure = 2,
    Spectator = 3,
}

/// Input state for player movement.
#[derive(Debug, Clone, Default)]
pub struct PlayerInput {
    pub forward: bool,
    pub backward: bool,
    pub left: bool,
    pub right: bool,
    pub jump: bool,
    pub sprint: bool,
    pub sneak: bool,
}

/// Physics constants matching LCE reference.
pub mod physics {
    /// Gravity acceleration (blocks/tick²)
    pub const GRAVITY: f32 = 0.08;

    /// Terminal velocity (blocks/tick)
    pub const TERMINAL_VELOCITY: f32 = 78.4;

    /// Drag coefficient for air
    pub const DRAG_AIR: f32 = 0.02;

    /// Drag coefficient for water
    pub const DRAG_WATER: f32 = 0.99;

    /// Drag coefficient for lava
    pub const DRAG_LAVA: f32 = 0.95;

    /// Jump velocity
    pub const JUMP_VELOCITY: f32 = 0.42;

    /// Sprint jump velocity
    pub const SPRINT_JUMP_VELOCITY: f32 = 0.5;

    /// Walk speed (blocks/tick)
    pub const WALK_SPEED: f32 = 0.1;

    /// Sprint speed multiplier
    pub const SPRINT_MULTIPLIER: f32 = 1.3;

    /// Sneak speed multiplier
    pub const SNEAK_MULTIPLIER: f32 = 0.3;

    /// Player bounding box half-extents
    pub const PLAYER_HALF_WIDTH: f32 = 0.3;
    pub const PLAYER_HEIGHT: f32 = 1.8;
    pub const PLAYER_EYE_HEIGHT: f32 = 1.62;
}

/// Chunk storage for simulation (wraps ChunkColumn from world crate).
pub type SimChunk = ChunkColumn;

/// Simulation world containing all server-side state.
pub struct SimWorld {
    pub chunks: Arc<Mutex<std::collections::HashMap<ChunkPos, SimChunk>>>,
    pub ecs_world: bevy_ecs::world::World,
    pub tick_count: u64,
    pub rng: GameRandom,
    /// Pending player position updates from clients
    pub pending_positions: Vec<(PlayerIdentity, PlayerPositionUpdate)>,
    /// Next entity ID to assign
    pub next_entity_id: i32,
    /// XP orb system for managing experience orbs in the world
    pub xp_orb_system: crate::gameplay::xp::XpOrbSystem,
    /// Mob entity level for AI and spawning
    pub entity_level: SimLevel,
    /// Biome source for mob spawning
    pub biome_source: BiomeSource,
}

/// Player position update from client.
#[derive(Debug, Clone)]
pub enum PlayerPositionUpdate {
    Position(PlayerPosition),
    PositionAndLook(PlayerPositionAndLook),
    Look(PlayerLook),
}

impl SimWorld {
    /// Create a new simulation world.
    pub fn new(seed: i64) -> Self {
        let mut ecs_world = bevy_ecs::world::World::new();

        Self {
            chunks: Arc::new(Mutex::new(std::collections::HashMap::new())),
            ecs_world,
            tick_count: 0,
            rng: GameRandom::with_seed(seed),
            pending_positions: Vec::new(),
            next_entity_id: 1,
            xp_orb_system: crate::gameplay::xp::XpOrbSystem::new(),
            entity_level: SimLevel::new(seed),
            biome_source: BiomeSource::new(seed, GeneratorType::Normal),
        }
    }

    /// Run a single simulation tick (20 TPS fixed timestep).
    pub fn tick(&mut self) -> Result<(), SimError> {
        self.tick_count += 1;

        // Process pending player position updates
        self.process_player_updates()?;

        // Run physics for all entities
        self.run_physics()?;

        // Run entity AI
        self.run_ai()?;

        // Update block ticks (redstone, fluids, etc.)
        self.update_block_ticks()?;

        // Run gameplay systems (lighting, fluids, fire, redstone, TNT, block breaking, health/hunger, XP)
        crate::gameplay::tick_all(self)?;

        Ok(())
    }

    /// Process pending player position updates from clients.
    fn process_player_updates(&mut self) -> Result<(), SimError> {
        let updates = std::mem::take(&mut self.pending_positions);
        for (identity, update) in updates {
            if let Some(mut player) = self.get_player_mut(&identity) {
                match update {
                    PlayerPositionUpdate::Position(pos) => {
                        player.position = Vec3::new(pos.x as f32, pos.y as f32, pos.z as f32);
                        player.on_ground = pos.on_ground;
                    }
                    PlayerPositionUpdate::PositionAndLook(pos) => {
                        player.position = Vec3::new(pos.x as f32, pos.y as f32, pos.z as f32);
                        player.yaw = pos.yaw;
                        player.pitch = pos.pitch;
                        player.on_ground = pos.on_ground;
                    }
                    PlayerPositionUpdate::Look(look) => {
                        player.yaw = look.yaw;
                        player.pitch = look.pitch;
                        player.on_ground = look.on_ground;
                    }
                }
            }
        }
        Ok(())
    }

    /// Run physics simulation for all entities.
    fn run_physics(&mut self) -> Result<(), SimError> {
        // Apply gravity to players
        let mut query = self.ecs_world.query::<&mut SimPlayer>();
        for mut player in query.iter_mut(&mut self.ecs_world) {
            // Apply gravity if not on ground
            if !player.on_ground {
                player.velocity.y -= physics::GRAVITY;

                // Clamp to terminal velocity
                if player.velocity.y < -physics::TERMINAL_VELOCITY {
                    player.velocity.y = -physics::TERMINAL_VELOCITY;
                }
            }

            // Apply velocity to position (copy velocity to avoid borrow conflict)
            let velocity = player.velocity;
            player.position += velocity;

            // TODO: Collision detection with blocks
            // For now, simple ground check at Y=64 (flat world ground level)
            if player.position.y <= 64.0 && player.velocity.y <= 0.0 {
                player.position.y = 64.0;
                player.on_ground = true;
                player.velocity.y = 0.0;
            }
        }
        Ok(())
    }

    /// Run entity AI.
    fn run_ai(&mut self) -> Result<(), SimError> {
        // Tick all mob entities (includes goal selectors, pathfinding, movement)
        // Pass chunk storage for block lookups during pathfinding
        let chunk_storage = self.chunks.clone();
        
        // Extract player snapshots before mutably borrowing entity_level
        let player_snapshots: Vec<crate::entity::PlayerSnapshot> = {
            let mut snapshots = Vec::new();
            let mut query = self.ecs_world.query::<&SimPlayer>();
            for player in query.iter(&self.ecs_world) {
                if player.health > 0.0 {
                    let w = 0.6 / 2.0;
                    let min = Vec3::new(
                        (player.position.x - w) as f64,
                        player.position.y as f64,
                        (player.position.z - w) as f64,
                    );
                    let max = Vec3::new(
                        (player.position.x + w) as f64,
                        (player.position.y + 1.8) as f64,
                        (player.position.z + w) as f64,
                    );
                    let bounding_box = AABB::new(min, max);
                    
                    snapshots.push(crate::entity::PlayerSnapshot {
                        id: player.entity_id,
                        position: Vec3::new(player.position.x as f64, player.position.y as f64, player.position.z as f64),
                        velocity: Vec3::new(player.velocity.x as f64, player.velocity.y as f64, player.velocity.z as f64),
                        bounding_box,
                        health: player.health,
                        max_health: 20.0,
                        is_alive: player.health > 0.0,
                        game_mode: player.gamemode as i32,
                        yaw: player.yaw,
                        pitch: player.pitch,
                        on_ground: player.on_ground,
                        width: 0.6,
                        height: 1.8,
                        eye_height: 1.62,
                    });
                }
            }
            snapshots
        };
        
        let entity_level = &mut self.entity_level;
        let chunk_storage = self.chunks.clone();
        let biome_source = self.biome_source.clone();
        run_ai_impl(entity_level, chunk_storage, player_snapshots, biome_source);
        Ok(())
    }

    /// Update block ticks (redstone, fluids, crops, etc.).
    fn update_block_ticks(&mut self) -> Result<(), SimError> {
        // TODO: Implement block ticking
        Ok(())
    }

    /// Add a player to the simulation.
    pub fn add_player(&mut self, identity: PlayerIdentity, entity_id: i32, position: Vec3<f32>) {
        let player = SimPlayer {
            identity: identity.clone(),
            entity_id,
            position,
            velocity: Vec3::new(0.0, 0.0, 0.0),
            yaw: 0.0,
            pitch: 0.0,
            on_ground: true,
            gamemode: GameMode::Survival,
            health: 20.0,
            food: 20.0,
            food_saturation: 5.0,
            xp_total: 0,
            level: 0,
            inventory: crate::gameplay::inventory::PlayerInventory::default(),
            block_break_state: None,
            underwater: false,
            has_aqua_affinity: false,
            exhaustion: Some(crate::gameplay::health_hunger::Exhaustion::default()),
            on_fire: false,
            fire_ticks: 0,
            in_lava: false,
            air: 300,
            suffocating: false,
            wither_ticks: 0,
            poison_ticks: 0,
            regen_ticks: 0,
            fire_resistance_ticks: 0,
        };
        self.ecs_world.spawn(player);
    }

    /// Remove a player from the simulation.
    pub fn remove_player(&mut self, identity: &PlayerIdentity) -> bool {
        let mut query = self
            .ecs_world
            .query::<(bevy_ecs::entity::Entity, &SimPlayer)>();
        let entities: Vec<_> = query
            .iter(&self.ecs_world)
            .filter(|(_, p)| p.identity == *identity)
            .map(|(e, _)| e)
            .collect();

        for entity in &entities {
            self.ecs_world.despawn(*entity);
        }
        !entities.is_empty()
    }

    /// Get a player by identity (mutable).
    fn get_player_mut(&mut self, identity: &PlayerIdentity) -> Option<Mut<SimPlayer>> {
        let mut query = self.ecs_world.query::<&mut SimPlayer>();
        for mut player in query.iter_mut(&mut self.ecs_world) {
            if player.identity == *identity {
                return Some(player);
            }
        }
        None
    }

    /// Get a player by identity.
    pub fn get_player(&mut self, identity: &PlayerIdentity) -> Option<&SimPlayer> {
        let mut query = self.ecs_world.query::<&SimPlayer>();
        for player in query.iter(&self.ecs_world) {
            if player.identity == *identity {
                return Some(player);
            }
        }
        None
    }

    /// Queue a player position update for the next tick.
    pub fn queue_position_update(
        &mut self,
        identity: PlayerIdentity,
        update: PlayerPositionUpdate,
    ) {
        self.pending_positions.push((identity, update));
    }

    /// Get current tick count.
    pub fn tick_count(&self) -> u64 {
        self.tick_count
    }

    /// Get and increment the next entity ID.
    pub fn next_entity_id(&mut self) -> i32 {
        let id = self.next_entity_id;
        self.next_entity_id += 1;
        id
    }

    /// Get block properties for a block state.
    pub fn block_properties(
        &self,
        state: mclre_core::BlockStateId,
    ) -> &mclre_core::block_state::BlockProperties {
        // Get the block state model from the world
        // For now, return a default - in real implementation this would look up from the block state model
        fn default_props() -> mclre_core::block_state::BlockProperties {
            mclre_core::block_state::BlockProperties::none()
        }
        static DEFAULT_PROPS: std::sync::OnceLock<mclre_core::block_state::BlockProperties> =
            std::sync::OnceLock::new();
        DEFAULT_PROPS.get_or_init(|| mclre_core::block_state::BlockProperties::none())
    }

    /// Get mutable reference to RNG.
    pub fn rng_mut(&mut self) -> &mut mclre_core::random::GameRandom {
        &mut self.rng
    }

    /// Get mutable reference to XP orb system.
    pub fn get_xp_orb_system(&mut self) -> &mut crate::gameplay::xp::XpOrbSystem {
        &mut self.xp_orb_system
    }

    /// Collect animation state changes from all entities for network synchronization.
    pub fn collect_animation_changes(&mut self) -> Vec<(i32, mclre_protocol::play::EntityAnimationState)> {
        self.entity_level.collect_animation_changes()
    }

    /// Run a closure with mutable access to the RNG.
    /// This limits the mutable borrow of `self` to the closure scope.
    pub fn with_rng_mut<F, R>(&mut self, f: F) -> R
    where
        F: FnOnce(&mut mclre_core::random::GameRandom) -> R,
    {
        f(&mut self.rng)
    }

    /// Run a closure with mutable access to both the RNG and the ECS world.
    /// This limits the mutable borrow of `self` to the closure scope,
    /// allowing simultaneous access to RNG and ECS world without borrow conflicts.
    pub fn with_rng_and_ecs_mut<F, R>(&mut self, f: F) -> R
    where
        F: FnOnce(&mut mclre_core::random::GameRandom, &mut bevy_ecs::world::World) -> R,
    {
        f(&mut self.rng, &mut self.ecs_world)
    }

    /// Get mutable access to all players.
    pub fn players_mut(&mut self) -> Vec<bevy_ecs::change_detection::Mut<crate::SimPlayer>> {
        let mut query = self.ecs_world.query::<&mut crate::SimPlayer>();
        query.iter_mut(&mut self.ecs_world).collect()
    }

    /// Get block state at position.
    pub fn get_block_state(&self, pos: mclre_world::BlockPos) -> mclre_core::BlockStateId {
        // For now, return AIR - in real implementation this would look up from chunk storage
        mclre_core::BlockStateId(0)
    }

    /// Set block state at position.
    pub fn set_block_state(&mut self, pos: mclre_world::BlockPos, state: mclre_core::BlockStateId) {
        // TODO: Implement block setting
    }

    /// Get chunk at position.
    pub fn get_chunk(&self, chunk_pos: mclre_world::ChunkPos) -> Option<mclre_world::ChunkColumn> {
        let chunks = self.chunks.lock();
        chunks.get(&chunk_pos).cloned()
    }

    /// Get mutable chunk at position.
    pub fn get_chunk_mut(
        &mut self,
        chunk_pos: mclre_world::ChunkPos,
    ) -> Option<mclre_world::ChunkColumn> {
        let mut chunks = self.chunks.lock();
        chunks.get_mut(&chunk_pos).cloned()
    }

    /// Set chunk at position.
    pub fn set_chunk(&mut self, chunk_pos: mclre_world::ChunkPos, chunk: mclre_world::ChunkColumn) {
        let mut chunks = self.chunks.lock();
        chunks.insert(chunk_pos, chunk);
    }

    /// Get current time of day (ticks since start of day, 0-23999).
    pub fn get_time_of_day(&self) -> u32 {
        // 20 minute day cycle = 24000 ticks
        (self.tick_count % 24000) as u32
    }

    /// Get maximum build height.
    pub fn get_max_build_height(&self) -> i32 {
        256 // LCE baseline
    }

    /// Set sky light at position.
    pub fn set_sky_light(&mut self, pos: mclre_world::BlockPos, level: u8) {
        // TODO: Implement sky light setting in chunk
        let _ = (pos, level);
    }

    /// Set block light at position.
    pub fn set_block_light(&mut self, pos: mclre_world::BlockPos, level: u8) {
        // TODO: Implement block light setting in chunk
        let _ = (pos, level);
    }

    /// Get player by entity ID.
    pub fn get_player_by_entity_id(
        &mut self,
        entity_id: i32,
    ) -> Option<bevy_ecs::change_detection::Mut<crate::SimPlayer>> {
        let mut query = self.ecs_world.query::<&mut crate::SimPlayer>();
        for mut player in query.iter_mut(&mut self.ecs_world) {
            if player.entity_id == entity_id {
                return Some(player);
            }
        }
        None
    }
}

use crate::entity::{EntitySnapshot, EntityTickContext, PlayerSnapshot};

/// Standalone function to run entity AI, avoiding borrow conflicts with SimWorld.
fn run_ai_impl(entity_level: &mut SimLevel, chunk_storage: ChunkStorage, player_snapshots: Vec<PlayerSnapshot>, biome_source: BiomeSource) {
    // Create entity snapshots for AI queries
    let entity_snapshots: Vec<EntitySnapshot> = entity_level
        .entities
        .iter()
        .map(|e| EntitySnapshot {
            id: e.entity.id,
            entity_type: e.entity.entity_type,
            position: e.entity.position,
            velocity: e.entity.velocity,
            bounding_box: e.entity.bounding_box,
            health: e.health,
            max_health: e.max_health,
            is_alive: e.is_alive(),
            yaw: e.entity.yaw,
            pitch: e.entity.pitch,
            on_ground: e.entity.on_ground,
            width: e.entity.width,
            height: e.entity.height,
            eye_height: e.entity.eye_height,
        })
        .collect();

    // Create context
    let mut context = EntityTickContext::new(
        entity_snapshots,
        player_snapshots,
        Some(&chunk_storage),
        &mut entity_level.rng,
        biome_source,
    );

    // Update all entities - extract, tick, and reinsert to avoid borrow conflicts
    let mut entities = std::mem::take(&mut entity_level.entities);
    for entity in &mut entities {
        entity.tick_with_world(&mut context);
    }
    
    // Extract deferred commands and drop context to release the rng borrow
    let deferred_commands = std::mem::take(&mut context.deferred_commands);
    drop(context);
    
    // Process deferred commands
    for cmd in deferred_commands {
        match cmd {
            crate::entity::EntityCommand::SpawnEntity(entity) => {
                entity_level.add_entity(*entity);
            }
            crate::entity::EntityCommand::RemoveEntity(id) => {
                entity_level.remove_entity(id);
            }
            crate::entity::EntityCommand::UpdatePosition { id, position } => {
                if let Some(e) = entity_level.get_entity_mut(id) {
                    e.entity.set_position(position);
                }
            }
            crate::entity::EntityCommand::DamageEntity { id, source, amount } => {
                if let Some(e) = entity_level.get_entity_mut(id) {
                    e.hurt(source, amount);
                }
            }
        }
    }
    
    entity_level.entities = entities;
    entity_level.entities.retain(|e| e.is_alive());
    entity_level.tick_spawning();
}

/// Simulation runner that manages the fixed timestep loop.
pub struct SimRunner {
    sim_world: Arc<Mutex<SimWorld>>,
    running: Arc<Mutex<bool>>,
}

impl SimRunner {
    /// Create a new simulation runner.
    pub fn new(sim_world: SimWorld) -> Self {
        Self {
            sim_world: Arc::new(Mutex::new(sim_world)),
            running: Arc::new(Mutex::new(false)),
        }
    }

    /// Run the simulation loop (blocks until stopped).
    pub fn run(&self) {
        *self.running.lock() = true;
        info!("Starting simulation loop at {} TPS", TICK_RATE);

        while *self.running.lock() {
            let tick_start = Instant::now();

            // Run simulation tick
            if let Err(e) = self.sim_world.lock().tick() {
                warn!("Simulation tick error: {}", e);
            }

            // Calculate sleep time to maintain 20 TPS
            let elapsed = tick_start.elapsed();
            if elapsed < TICK_DURATION {
                let sleep_time = TICK_DURATION - elapsed;
                std::thread::sleep(sleep_time);
            } else {
                // Tick took too long, log warning
                warn!(
                    "Tick took {}ms (budget: {}ms)",
                    elapsed.as_millis(),
                    TICK_DURATION_MS
                );
            }
        }

        info!("Simulation loop stopped");
    }

    /// Stop the simulation loop.
    pub fn stop(&self) {
        *self.running.lock() = false;
    }

    /// Get a reference to the simulation world.
    pub fn world(&self) -> Arc<Mutex<SimWorld>> {
        self.sim_world.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mclre_core::Vec3;

    #[test]
    fn test_sim_world_creation() {
        let sim = SimWorld::new(12345);
        assert_eq!(sim.tick_count, 0);
    }

    #[test]
    fn test_sim_tick() {
        let mut sim = SimWorld::new(12345);

        let identity = PlayerIdentity::new(uuid::Uuid::now_v7(), "TestPlayer".to_string());
        sim.add_player(identity.clone(), 1, Vec3::new(0.0, 64.0, 0.0));

        sim.tick().unwrap();
        assert_eq!(sim.tick_count, 1);

        let player = sim.get_player(&identity).unwrap();
        assert_eq!(player.entity_id, 1);
    }

    #[test]
    fn test_player_position_update() {
        let mut sim = SimWorld::new(12345);

        let identity = PlayerIdentity::new(uuid::Uuid::now_v7(), "TestPlayer".to_string());
        sim.add_player(identity.clone(), 1, Vec3::new(0.0, 64.0, 0.0));

        let update = PlayerPosition {
            x: 10.0,
            y: 65.0,
            z: 5.0,
            on_ground: true,
        };
        sim.queue_position_update(identity.clone(), PlayerPositionUpdate::Position(update));
        sim.tick().unwrap();

        let player = sim.get_player(&identity).unwrap();
        assert!((player.position.x - 10.0).abs() < 0.001);
        assert!((player.position.y - 65.0).abs() < 0.001);
        assert!((player.position.z - 5.0).abs() < 0.001);
    }

    #[test]
    fn test_gravity() {
        let mut sim = SimWorld::new(12345);

        let identity = PlayerIdentity::new(uuid::Uuid::now_v7(), "TestPlayer".to_string());
        sim.add_player(identity.clone(), 1, Vec3::new(0.0, 100.0, 0.0));

        // Player starts in air
        {
            let mut query = sim.ecs_world.query::<&mut SimPlayer>();
            for mut player in query.iter_mut(&mut sim.ecs_world) {
                player.on_ground = false;
            }
        }

        sim.tick().unwrap();

        let player = sim.get_player(&identity).unwrap();
        // Should have fallen due to gravity
        assert!(player.velocity.y < 0.0);
        assert!(player.position.y < 100.0);
    }
}

// Re-export entity module
pub use entity::{
    AnimalEntity, ControlFlag, ControlFlags, CreeperEntity, EndermanEntity, Entity,
    Goal, GoalSelector, GossipType, JumpControl, MobCategory, MobEntity, MobSpawnInfo, MobSpawner,
    MonsterEntity, MoveControl, MoveOperation, Sensing, SkeletonEntity, SpiderEntity,
    VillagerEntity, VillagerGossip, VillagerProfession, VillagerTrade, ZombieEntity,
};
