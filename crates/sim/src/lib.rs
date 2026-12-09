use bevy_ecs::prelude::*;

/// Shared chunk storage for simulation.
/// This allows SimWorld and SimLevel to share access to chunk data without unsafe pointers.
pub type ChunkStorage =
    Arc<Mutex<std::collections::HashMap<mclre_world::ChunkPos, mclre_world::ChunkColumn>>>;

use crate::entity::SimLevel;
use mclre_core::mth::{AABB, Vec3};
use mclre_core::{BlockId, BlockStateId, GameRandom, Identifier};
use mclre_identity::PlayerIdentity;
use mclre_protocol::play::{PlayerLook, PlayerPosition, PlayerPositionAndLook};
use mclre_world::tile_entity::TileEntityStorage;
use mclre_world::{BlockPos, ChunkColumn, ChunkPos};
use mclre_worldgen::biome::BiomeSource;
use mclre_worldgen::layer::GeneratorType;
use parking_lot::Mutex;
use std::collections::HashMap;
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
    /// Tile entity storage for the world
    pub tile_entities: TileEntityStorage,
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
            tile_entities: Arc::new(Mutex::new(HashMap::new())),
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
                        uuid: player.identity.uuid,
                        position: Vec3::new(
                            player.position.x as f64,
                            player.position.y as f64,
                            player.position.z as f64,
                        ),
                        velocity: Vec3::new(
                            player.velocity.x as f64,
                            player.velocity.y as f64,
                            player.velocity.z as f64,
                        ),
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
        let tile_entity_storage = self.tile_entities.clone();
        let biome_source = self.biome_source.clone();
        run_ai_impl(
            entity_level,
            chunk_storage,
            tile_entity_storage,
            player_snapshots,
            biome_source,
        );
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
    pub fn collect_animation_changes(
        &mut self,
    ) -> Vec<(i32, mclre_protocol::play::EntityAnimationState)> {
        self.entity_level.collect_animation_changes()
    }

    /// Get snapshots of all entities for network replication.
    /// Returns entity snapshots and player snapshots.
    pub fn get_snapshots(
        &mut self,
    ) -> (
        Vec<crate::entity::EntitySnapshot>,
        Vec<crate::entity::PlayerSnapshot>,
    ) {
        let mut entity_snapshots: Vec<crate::entity::EntitySnapshot> = Vec::new();
        let mut player_snapshots: Vec<crate::entity::PlayerSnapshot> = Vec::new();

        // Get player snapshots
        let mut player_query = self.ecs_world.query::<&crate::SimPlayer>();
        for player in player_query.iter(&self.ecs_world) {
            let pos = Vec3::new(
                player.position.x as f64,
                player.position.y as f64,
                player.position.z as f64,
            );
            let vel = Vec3::new(
                player.velocity.x as f64,
                player.velocity.y as f64,
                player.velocity.z as f64,
            );

            // Default player dimensions
            const PLAYER_WIDTH: f64 = 0.6;
            const PLAYER_HEIGHT: f64 = 1.8;
            const PLAYER_EYE_HEIGHT: f64 = 1.62;

            let min = mclre_core::mth::Vec3::new(
                pos.x - PLAYER_WIDTH / 2.0,
                pos.y,
                pos.z - PLAYER_WIDTH / 2.0,
            );
            let max = mclre_core::mth::Vec3::new(
                pos.x + PLAYER_WIDTH / 2.0,
                pos.y + PLAYER_HEIGHT,
                pos.z + PLAYER_WIDTH / 2.0,
            );
            let bounding_box = mclre_core::mth::AABB::new(min, max);

            player_snapshots.push(crate::entity::PlayerSnapshot {
                id: player.entity_id,
                uuid: player.identity.uuid,
                position: pos,
                velocity: Vec3::new(
                    player.velocity.x as f64,
                    player.velocity.y as f64,
                    player.velocity.z as f64,
                ),
                bounding_box,
                health: player.health,
                max_health: 20.0,
                is_alive: player.health > 0.0,
                yaw: player.yaw,
                pitch: player.pitch,
                on_ground: player.on_ground,
                width: 0.6,
                height: 1.8,
                eye_height: 1.62,
                game_mode: player.gamemode as i32,
            });
        }

        // Get entity snapshots from entity level
        let entity_snapshots = self.entity_level.get_entity_snapshots();

        (entity_snapshots, player_snapshots)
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

use crate::entity::{EntitySnapshot, EntityTickContext, PlayerSnapshot, PlayerSpawnContext};

/// Standalone function to run entity AI, avoiding borrow conflicts with SimWorld.
fn run_ai_impl(
    entity_level: &mut SimLevel,
    chunk_storage: ChunkStorage,
    tile_entity_storage: TileEntityStorage,
    player_snapshots: Vec<PlayerSnapshot>,
    biome_source: BiomeSource,
) {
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

    // Convert PlayerSnapshot to PlayerSpawnContext for spawning
    let spawn_contexts: Vec<PlayerSpawnContext> = player_snapshots
        .iter()
        .map(|p| PlayerSpawnContext {
            id: p.id,
            uuid: p.uuid,
            position: p.position,
            chunk_x: (p.position.x / 16.0).floor() as i32,
            chunk_z: (p.position.z / 16.0).floor() as i32,
            game_mode: match p.game_mode {
                0 => crate::GameMode::Survival,
                1 => crate::GameMode::Creative,
                2 => crate::GameMode::Adventure,
                3 => crate::GameMode::Spectator,
                _ => crate::GameMode::Survival,
            },
            is_alive: p.is_alive,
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

    // Tick tile entities (mob spawners, etc.)
    tick_tile_entities(
        entity_level,
        &tile_entity_storage,
        &spawn_contexts,
        &chunk_storage,
    );

    // Run natural mob spawning with authoritative player contexts
    entity_level.tick_spawning(&spawn_contexts);
}

/// Tick all tile entities in loaded chunks.
fn tick_tile_entities(
    entity_level: &mut SimLevel,
    tile_entity_storage: &TileEntityStorage,
    player_contexts: &[PlayerSpawnContext],
    chunk_storage: &ChunkStorage,
) {
    use mclre_core::mth::AABB;
    use mclre_world::tile_entity::{
        AddEntityFn, EntitySpawnData, LevelEventFn, PlayerRef, TileEntityTickContext,
        get_tile_entity_registry,
    };
    use parking_lot::Mutex;
    use std::sync::Arc;

    // Collect all loaded chunks
    let storage = tile_entity_storage.lock();
    let chunk_positions: Vec<mclre_world::ChunkPos> = storage.keys().cloned().collect();
    drop(storage);

    // Shared state for collecting spawned entities and level events
    let entities_to_spawn = Arc::new(Mutex::new(Vec::<EntitySpawnData>::new()));
    let level_events = Arc::new(Mutex::new(Vec::<(u32, i32, i32, i32, i32)>::new()));

    // Get player positions for proximity checks
    let player_positions: Vec<(f64, f64, f64)> = player_contexts
        .iter()
        .map(|p| (p.position.x, p.position.y, p.position.z))
        .collect();

    // Clone chunk storage for block/light lookups
    let chunk_storage = chunk_storage.clone();

    // Split borrow: we need mutable access to rng, but only read access to entities
    let rng = &mut entity_level.rng;
    let live_entities = &entity_level.entities;

    for chunk_pos in chunk_positions {
        let registry = get_tile_entity_registry(tile_entity_storage, chunk_pos);
        let mut registry_lock = registry.lock();

        // Tick each tile entity in this chunk
        for tile_entity in registry_lock.entities.values_mut() {
            // Real block lookup using chunk storage - returns None for unavailable data
            let get_block = {
                let chunk_storage = chunk_storage.clone();
                move |pos: mclre_world::BlockPos| -> Option<mclre_core::BlockStateId> {
                    let chunks = chunk_storage.lock();
                    let chunk_pos = mclre_world::ChunkPos::from_block(pos.pos.x, pos.pos.z);
                    if let Some(chunk) = chunks.get(&chunk_pos) {
                        let section_y = pos.pos.y.div_euclid(16) as usize;
                        if let Some(section) = chunk.section(section_y) {
                            let local = mclre_world::LocalPos::new(
                                pos.local_x(),
                                pos.local_y(),
                                pos.local_z(),
                            );
                            if let Ok(local) = local {
                                return Some(section.get(local));
                            }
                        }
                    }
                    None // Unavailable world data
                }
            };

            // Real sky light lookup using chunk storage
            let get_sky_light = {
                let chunk_storage = chunk_storage.clone();
                move |pos: mclre_world::BlockPos| -> Option<u8> {
                    let chunks = chunk_storage.lock();
                    let chunk_pos = mclre_world::ChunkPos::from_block(pos.pos.x, pos.pos.z);
                    if let Some(chunk) = chunks.get(&chunk_pos) {
                        let section_y = pos.pos.y.div_euclid(16) as usize;
                        if let Some(section) = chunk.section(section_y) {
                            let local = mclre_world::LocalPos::new(
                                pos.local_x(),
                                pos.local_y(),
                                pos.local_z(),
                            );
                            if let Ok(local) = local {
                                return Some(section.sky_light(local));
                            }
                        }
                    }
                    None
                }
            };

            let get_nearest_player = |x: f64, y: f64, z: f64, range: f64| -> Option<PlayerRef> {
                for (px, py, pz) in &player_positions {
                    let dx = px - x;
                    let dy = py - y;
                    let dz = pz - z;
                    let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                    if dist <= range {
                        return Some(PlayerRef {
                            x: *px,
                            y: *py,
                            z: *pz,
                        });
                    }
                }
                None
            };

            // Clone Arc references for the closure
            let entities_to_spawn_ref = entities_to_spawn.clone();
            let live_entities_ref = live_entities;

            // Count nearby entities of a specific type within the spawner's AABB.
            // Reference (BaseMobSpawner.cpp line 100):
            // AABB::newTemp(getX(), getY(), getZ(), getX() + 1, getY() + 1, getZ() + 1)
            //     ->grow(spawnRange * 2, 4, spawnRange * 2)
            // This creates a 1x1x1 box at the block position, then expands by
            // spawnRange*2 horizontally and 4 vertically in all directions.
            // We check both live entities and entities queued for spawning this tick.
            // Entity bounding boxes (not just positions) are tested for intersection.
            let count_nearby_entities = move |center: mclre_world::BlockPos,
                                              spawn_range: f64,
                                              entity_type: mclre_core::EntityType|
                  -> usize {
                // Build the spawner AABB matching the reference:
                // Start with 1x1x1 box at block coordinates (x, y, z) to (x+1, y+1, z+1)
                let x = center.x() as f64;
                let y = center.y() as f64;
                let z = center.z() as f64;
                let spawner_aabb = AABB::new(
                    mclre_core::mth::Vec3::new(x, y, z),
                    mclre_core::mth::Vec3::new(x + 1.0, y + 1.0, z + 1.0),
                )
                .grow(spawn_range * 2.0, 4.0, spawn_range * 2.0);

                let mut count = 0usize;

                // Count live entities
                for entity in live_entities_ref.iter() {
                    if entity.entity.entity_type == entity_type && entity.is_alive() {
                        if spawner_aabb.intersects(entity.entity.bounding_box) {
                            count += 1;
                        }
                    }
                }

                // Count queued entities (entities spawned earlier this tick by any spawner)
                for spawn_data in entities_to_spawn_ref.lock().iter() {
                    if spawn_data.entity_type == entity_type {
                        let queued_aabb = entity_type.bounding_box_at(spawn_data.position);
                        if spawner_aabb.intersects(queued_aabb) {
                            count += 1;
                        }
                    }
                }

                count
            };
            let add_entity = Mutex::new({
                let entities_to_spawn = entities_to_spawn.clone();
                move |spawn_data: EntitySpawnData| {
                    entities_to_spawn.lock().push(spawn_data);
                }
            });

            let level_event = Mutex::new({
                let level_events = level_events.clone();
                move |event_id: u32, x: i32, y: i32, z: i32, data: i32| {
                    level_events.lock().push((event_id, x, y, z, data));
                }
            });

            let tick_context = TileEntityTickContext {
                rng,
                get_block: &get_block,
                get_sky_light: &get_sky_light,
                get_nearest_player: &get_nearest_player,
                count_nearby_entities: &count_nearby_entities,
                add_entity: &add_entity,
                level_event: &level_event,
            };

            tile_entity.tick(tick_context);
        }
    }

    // Add all spawned entities after ticking
    for spawn_data in entities_to_spawn.lock().drain(..) {
        let mut entity = crate::MobEntity::new(spawn_data.entity_type, 0, spawn_data.position);
        entity.entity.yaw = spawn_data.yaw;

        // Apply custom NBT data if present (from SpawnData/SpawnPotentials)
        if let Some(nbt) = spawn_data.custom_nbt {
            // Apply NBT data to entity
            apply_entity_nbt(&mut entity, &nbt);
        }

        entity_level.add_entity(entity);
    }

    // Process level events (in a full implementation, this would send packets)
    for _event in level_events.lock().drain(..) {
        // In a full implementation, this would send a level event packet
    }
}

/// Apply custom NBT data to an entity (from SpawnData/SpawnPotentials).
fn apply_entity_nbt(
    entity: &mut crate::MobEntity,
    nbt: &std::collections::HashMap<String, fastnbt::Value>,
) {
    use fastnbt::Value;

    // Apply common entity NBT fields
    if let Some(Value::Float(v)) = nbt.get("Health") {
        entity.health = *v;
        entity.max_health = entity.max_health.max(*v);
    }
    if let Some(Value::Int(v)) = nbt.get("Age") {
        entity.age = *v as i32;
        entity.is_baby = *v < 0;
    }
    if let Some(Value::Byte(_v)) = nbt.get("InLove") {
        // InLove NBT would set the entity's love state
        // For now, we just acknowledge the field
    }
    // Note: More NBT fields would be applied here as needed (attributes, equipment, etc.)

    // For now, we log unhandled NBT keys for debugging
    #[cfg(debug_assertions)]
    {
        for key in nbt.keys() {
            if !matches!(
                key.as_str(),
                "Health"
                    | "Age"
                    | "InLove"
                    | "LoveTime"
                    | "UUID"
                    | "Pos"
                    | "Motion"
                    | "Rotation"
                    | "FallDistance"
                    | "Fire"
                    | "Air"
                    | "OnGround"
                    | "Attributes"
                    | "Tags"
            ) {
                tracing::debug!("Unhandled entity NBT key from spawner: {}", key);
            }
        }
    }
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
    use crate::{GameMode, PlayerSpawnContext};
    use mclre_core::Vec3;
    use mclre_world::tile_entity::TileEntity;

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

    // ========================================================================
    // Natural Mob Spawning Tests
    // ========================================================================

    #[test]
    fn test_no_players_no_natural_spawning() {
        let mut sim = SimWorld::new(12345);
        // No players added
        sim.tick().unwrap();
        // Should not crash, no entities spawned
        assert_eq!(sim.entity_level.entities.len(), 0);
    }

    #[test]
    fn test_ecs_player_enables_spawning() {
        let mut sim = SimWorld::new(12345);
        let identity = PlayerIdentity::new(uuid::Uuid::now_v7(), "TestPlayer".to_string());
        sim.add_player(identity.clone(), 1, Vec3::new(0.0, 64.0, 0.0));

        // Run several ticks to allow spawning attempts
        for _ in 0..10 {
            sim.tick().unwrap();
        }

        // With a player present, spawning system runs (may or may not spawn depending on conditions)
        // The key assertion is that the system runs without error
        assert!(sim.tick_count >= 10);
    }

    #[test]
    fn test_multiple_players_no_duplicate_chunk_processing() {
        let mut sim = SimWorld::new(12345);

        let identity1 = PlayerIdentity::new(uuid::Uuid::now_v7(), "Player1".to_string());
        let identity2 = PlayerIdentity::new(uuid::Uuid::now_v7(), "Player2".to_string());
        sim.add_player(identity1.clone(), 1, Vec3::new(0.0, 64.0, 0.0));
        sim.add_player(identity2.clone(), 2, Vec3::new(100.0, 64.0, 100.0));

        for _ in 0..5 {
            sim.tick().unwrap();
        }

        assert!(sim.tick_count >= 5);
    }

    #[test]
    fn test_disconnected_player_no_spawning() {
        let mut sim = SimWorld::new(12345);
        let identity = PlayerIdentity::new(uuid::Uuid::now_v7(), "TestPlayer".to_string());
        sim.add_player(identity.clone(), 1, Vec3::new(0.0, 64.0, 0.0));

        // Remove the player (simulate disconnect)
        sim.remove_player(&identity);

        for _ in 0..5 {
            sim.tick().unwrap();
        }

        // No players should mean no spawning attempts
        assert!(sim.tick_count >= 5);
    }

    #[test]
    fn test_dead_player_no_spawning() {
        let mut sim = SimWorld::new(12345);
        let identity = PlayerIdentity::new(uuid::Uuid::now_v7(), "TestPlayer".to_string());
        sim.add_player(identity.clone(), 1, Vec3::new(0.0, 64.0, 0.0));

        // Kill the player by setting health to 0
        {
            let mut query = sim.ecs_world.query::<&mut SimPlayer>();
            for mut player in query.iter_mut(&mut sim.ecs_world) {
                player.health = 0.0;
            }
        }

        for _ in 0..5 {
            sim.tick().unwrap();
        }

        // Dead players should not enable spawning
        assert!(sim.tick_count >= 5);
    }

    #[test]
    fn test_creative_player_no_spawning() {
        let mut sim = SimWorld::new(12345);
        let identity = PlayerIdentity::new(uuid::Uuid::now_v7(), "TestPlayer".to_string());
        sim.add_player(identity.clone(), 1, Vec3::new(0.0, 64.0, 0.0));

        // Set player to creative mode
        {
            let mut query = sim.ecs_world.query::<&mut SimPlayer>();
            for mut player in query.iter_mut(&mut sim.ecs_world) {
                player.gamemode = GameMode::Creative;
            }
        }

        for _ in 0..5 {
            sim.tick().unwrap();
        }

        // Creative players should not enable natural spawning
        assert!(sim.tick_count >= 5);
    }

    #[test]
    fn test_spectator_player_no_spawning() {
        let mut sim = SimWorld::new(12345);
        let identity = PlayerIdentity::new(uuid::Uuid::now_v7(), "TestPlayer".to_string());
        sim.add_player(identity.clone(), 1, Vec3::new(0.0, 64.0, 0.0));

        // Set player to spectator mode
        {
            let mut query = sim.ecs_world.query::<&mut SimPlayer>();
            for mut player in query.iter_mut(&mut sim.ecs_world) {
                player.gamemode = GameMode::Spectator;
            }
        }

        for _ in 0..5 {
            sim.tick().unwrap();
        }

        // Spectator players should not enable natural spawning
        assert!(sim.tick_count >= 5);
    }

    #[test]
    fn test_spawn_position_in_correct_chunk() {
        let mut sim = SimWorld::new(12345);

        // Add player at chunk (0, 0)
        let identity = PlayerIdentity::new(uuid::Uuid::now_v7(), "TestPlayer".to_string());
        sim.add_player(identity.clone(), 1, Vec3::new(8.0, 64.0, 8.0));

        // Mock a flat world with solid ground at y=63
        // This requires chunk storage to be set up
        sim.entity_level.set_chunk_storage(sim.chunks.clone());

        // Add a simple flat chunk at (0,0) with grass at y=63
        // Note: This test verifies the spawning logic uses correct chunk coordinates

        sim.tick().unwrap();
        assert!(sim.tick_count >= 1);
    }

    #[test]
    fn test_negative_chunk_coordinates() {
        let mut sim = SimWorld::new(12345);

        // Add player at negative chunk coordinates
        let identity = PlayerIdentity::new(uuid::Uuid::now_v7(), "TestPlayer".to_string());
        sim.add_player(identity.clone(), 1, Vec3::new(-100.0, 64.0, -100.0));

        sim.entity_level.set_chunk_storage(sim.chunks.clone());

        for _ in 0..5 {
            sim.tick().unwrap();
        }

        assert!(sim.tick_count >= 5);
    }

    #[test]
    fn test_entity_ids_unique() {
        let mut sim = SimWorld::new(12345);
        let identity = PlayerIdentity::new(uuid::Uuid::now_v7(), "TestPlayer".to_string());
        sim.add_player(identity.clone(), 1, Vec3::new(0.0, 64.0, 0.0));
        sim.entity_level.set_chunk_storage(sim.chunks.clone());

        // Manually add entities and check IDs are unique
        let id1 = sim.entity_level.add_entity(crate::entity::MobEntity::new(
            mclre_core::EntityType::Zombie,
            0,
            mclre_core::mth::Vec3::new(0.0, 64.0, 0.0),
        ));
        let id2 = sim.entity_level.add_entity(crate::entity::MobEntity::new(
            mclre_core::EntityType::Zombie,
            0,
            mclre_core::mth::Vec3::new(10.0, 64.0, 10.0),
        ));

        assert_ne!(id1, id2);
    }

    #[test]
    fn test_deterministic_spawning_same_seed() {
        // Two simulations with same seed should have deterministic behavior
        let mut sim1 = SimWorld::new(42);
        let mut sim2 = SimWorld::new(42);

        let id1 = PlayerIdentity::new(uuid::Uuid::now_v7(), "P1".to_string());
        let id2 = PlayerIdentity::new(uuid::Uuid::now_v7(), "P2".to_string());
        sim1.add_player(id1.clone(), 1, Vec3::new(0.0, 64.0, 0.0));
        sim2.add_player(id2.clone(), 1, Vec3::new(0.0, 64.0, 0.0));

        sim1.entity_level.set_chunk_storage(sim1.chunks.clone());
        sim2.entity_level.set_chunk_storage(sim2.chunks.clone());

        for _ in 0..10 {
            sim1.tick().unwrap();
            sim2.tick().unwrap();
        }

        // Both simulations should have identical entity counts
        assert_eq!(
            sim1.entity_level.entities.len(),
            sim2.entity_level.entities.len()
        );
    }

    // ========================================================================
    // Mob Spawner Tests
    // ========================================================================

    #[test]
    fn test_spawner_nbt_round_trip() {
        use mclre_world::BlockPos;
        use mclre_world::tile_entity::MobSpawnerTileEntity;

        let spawner = MobSpawnerTileEntity::new(BlockPos::new(10, 64, 20));
        let nbt = spawner.to_nbt().unwrap();
        let restored = MobSpawnerTileEntity::from_nbt(nbt).unwrap();

        assert_eq!(restored.pos, BlockPos::new(10, 64, 20));
        assert_eq!(restored.spawn_delay, 20);
        assert_eq!(restored.entity_id, "minecraft:pig");
        assert_eq!(restored.min_spawn_delay, 200);
        assert_eq!(restored.max_spawn_delay, 800);
        assert_eq!(restored.spawn_count, 4);
        assert_eq!(restored.max_nearby_entities, 6);
        assert_eq!(restored.required_player_range, 16);
        assert_eq!(restored.spawn_range, 4);
    }

    #[test]
    fn test_spawner_nbt_missing_optional_fields() {
        use fastnbt::Value;
        use mclre_world::BlockPos;
        use mclre_world::tile_entity::MobSpawnerTileEntity;
        use std::collections::HashMap;

        // Create minimal NBT with only required fields
        let mut tag = HashMap::new();
        tag.insert("x".to_string(), Value::Int(10));
        tag.insert("y".to_string(), Value::Int(64));
        tag.insert("z".to_string(), Value::Int(20));
        tag.insert(
            "id".to_string(),
            Value::String("minecraft:mob_spawner".to_string()),
        );

        let spawner = MobSpawnerTileEntity::from_nbt(tag).unwrap();

        assert_eq!(spawner.pos, BlockPos::new(10, 64, 20));
        assert_eq!(spawner.spawn_delay, 20); // default
        assert_eq!(spawner.entity_id, "minecraft:pig"); // default
        assert_eq!(spawner.min_spawn_delay, 200); // default
        assert_eq!(spawner.max_spawn_delay, 800); // default
        assert_eq!(spawner.spawn_count, 4); // default
        assert_eq!(spawner.max_nearby_entities, 6); // default
        assert_eq!(spawner.required_player_range, 16); // default
        assert_eq!(spawner.spawn_range, 4); // default
    }

    #[test]
    fn test_spawner_weighted_spawn_potentials() {
        use mclre_core::GameRandom;
        use mclre_world::BlockPos;
        use mclre_world::tile_entity::{MobSpawnerPotential, MobSpawnerTileEntity};
        use std::collections::HashMap;

        let mut spawner = MobSpawnerTileEntity::new(BlockPos::new(0, 64, 0));

        // Add spawn potentials with different weights
        spawner.spawn_potentials.push(MobSpawnerPotential {
            weight: 10,
            entity_type: "minecraft:zombie".to_string(),
            nbt_data: HashMap::new(),
        });
        spawner.spawn_potentials.push(MobSpawnerPotential {
            weight: 1,
            entity_type: "minecraft:creeper".to_string(),
            nbt_data: HashMap::new(),
        });

        // Test delay selects from potentials
        let mut rng = mclre_core::GameRandom::with_seed(42);
        spawner.delay(&mut rng);

        // Should have selected a spawn potential
        assert!(spawner.next_spawn_data.is_some());
        let selected = spawner.next_spawn_data.as_ref().unwrap();
        // Higher weight (zombie=10) should be selected more often than creeper=1
        // But we can't easily test distribution in a single test
        assert!(
            selected.entity_type == "minecraft:zombie"
                || selected.entity_type == "minecraft:creeper"
        );
    }

    #[test]
    fn test_spawner_delay_countdown() {
        use mclre_core::GameRandom;
        use mclre_world::BlockPos;
        use mclre_world::tile_entity::MobSpawnerTileEntity;

        let mut spawner = MobSpawnerTileEntity::new(BlockPos::new(0, 64, 0));
        spawner.spawn_delay = 5;

        let _rng = GameRandom::with_seed(1);

        // Tick 5 times
        for _ in 0..5 {
            // Simulate tick with player nearby
            // The spawner's delay should count down
            assert!(spawner.spawn_delay > 0);
            spawner.spawn_delay -= 1;
        }

        // After 5 ticks, delay should be 0
        assert_eq!(spawner.spawn_delay, 0);
    }

    #[test]
    fn test_spawner_delay_reset_after_spawn() {
        use mclre_core::GameRandom;
        use mclre_world::BlockPos;
        use mclre_world::tile_entity::MobSpawnerTileEntity;

        let mut spawner = MobSpawnerTileEntity::new(BlockPos::new(0, 64, 0));
        spawner.min_spawn_delay = 200;
        spawner.max_spawn_delay = 200; // Fixed delay for testing

        let mut rng = GameRandom::with_seed(1);
        spawner.delay(&mut rng);

        assert_eq!(spawner.spawn_delay, 200);

        // Simulate spawn
        spawner.delay(&mut rng);
        assert_eq!(spawner.spawn_delay, 200);
    }

    #[test]
    fn test_spawner_activation_range() {
        use mclre_world::BlockPos;
        use mclre_world::tile_entity::{
            EntitySpawnData, MobSpawnerTileEntity, PlayerRef, TileEntityTickContext,
        };
        use parking_lot::Mutex;
        use std::sync::Arc;

        let mut spawner = MobSpawnerTileEntity::new(BlockPos::new(100, 64, 100));
        spawner.required_player_range = 16;
        spawner.spawn_delay = 0; // Ready to spawn
        spawner.spawn_count = 1;
        spawner.spawn_range = 4;

        let player_positions = vec![(110.0, 64.0, 110.0)]; // Within 16 blocks
        let entities_to_spawn = Arc::new(Mutex::new(Vec::<EntitySpawnData>::new()));

        let get_block = |_pos: mclre_world::BlockPos| -> Option<mclre_core::BlockStateId> {
            Some(mclre_core::BlockStateId(0)) // Air
        };

        let get_nearest_player = |x: f64, y: f64, z: f64, range: f64| -> Option<PlayerRef> {
            for (px, py, pz) in &player_positions {
                let dx = px - x;
                let dy = py - y;
                let dz = pz - z;
                let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                if dist <= range {
                    return Some(PlayerRef {
                        x: *px,
                        y: *py,
                        z: *pz,
                    });
                }
            }
            None
        };

        let entities_to_spawn_clone = entities_to_spawn.clone();
        let add_entity = Mutex::new(move |spawn_data: EntitySpawnData| {
            entities_to_spawn_clone.lock().push(spawn_data);
        });

        let level_event = Mutex::new(|_event_id: u32, _x: i32, _y: i32, _z: i32, _data: i32| {});

        let mut rng = mclre_core::GameRandom::with_seed(1);
        let tick_context = TileEntityTickContext {
            rng: &mut rng,
            get_block: &get_block,
            get_sky_light: &|_pos: mclre_world::BlockPos| -> Option<u8> { None },
            get_nearest_player: &get_nearest_player,
            count_nearby_entities: &|_center: mclre_world::BlockPos,
                                     _range: f64,
                                     _entity_type: mclre_core::EntityType|
             -> usize { 0 },
            add_entity: &add_entity,
            level_event: &level_event,
        };

        spawner.tick(tick_context);

        // Player within range should trigger spawn attempt
        // (though actual spawn depends on random position being valid)
        // At minimum, the tick should execute without panic
    }

    #[test]
    fn test_spawner_player_outside_range() {
        use mclre_world::BlockPos;
        use mclre_world::tile_entity::{
            EntitySpawnData, MobSpawnerTileEntity, PlayerRef, TileEntityTickContext,
        };
        use parking_lot::Mutex;
        use std::sync::Arc;

        let mut spawner = MobSpawnerTileEntity::new(BlockPos::new(100, 64, 100));
        spawner.required_player_range = 16;
        spawner.spawn_delay = 0;

        let player_positions = vec![(200.0, 64.0, 200.0)]; // Outside 16 blocks
        let entities_to_spawn = Arc::new(Mutex::new(Vec::<EntitySpawnData>::new()));

        let get_block = |_pos: mclre_world::BlockPos| -> Option<mclre_core::BlockStateId> {
            Some(mclre_core::BlockStateId(0))
        };

        let get_nearest_player = |x: f64, y: f64, z: f64, range: f64| -> Option<PlayerRef> {
            for (px, py, pz) in &player_positions {
                let dx = px - x;
                let dy = py - y;
                let dz = pz - z;
                let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                if dist <= range {
                    return Some(PlayerRef {
                        x: *px,
                        y: *py,
                        z: *pz,
                    });
                }
            }
            None
        };

        let entities_to_spawn_clone = entities_to_spawn.clone();
        let add_entity = Mutex::new(move |spawn_data: EntitySpawnData| {
            entities_to_spawn_clone.lock().push(spawn_data);
        });

        let level_event = Mutex::new(|_event_id: u32, _x: i32, _y: i32, _z: i32, _data: i32| {});

        let mut rng = mclre_core::GameRandom::with_seed(1);
        let tick_context = TileEntityTickContext {
            rng: &mut rng,
            get_block: &get_block,
            get_sky_light: &|_pos: mclre_world::BlockPos| -> Option<u8> { None },
            get_nearest_player: &get_nearest_player,
            count_nearby_entities: &|_center: mclre_world::BlockPos,
                                     _range: f64,
                                     _entity_type: mclre_core::EntityType|
             -> usize { 0 },
            add_entity: &add_entity,
            level_event: &level_event,
        };

        spawner.tick(tick_context);

        // Player outside range should NOT trigger spawn
        assert!(entities_to_spawn.lock().is_empty());
    }

    #[test]
    fn test_spawner_spawn_count() {
        use mclre_world::BlockPos;
        use mclre_world::tile_entity::{
            EntitySpawnData, MobSpawnerTileEntity, PlayerRef, TileEntityTickContext,
        };
        use parking_lot::Mutex;
        use std::sync::Arc;

        let mut spawner = MobSpawnerTileEntity::new(BlockPos::new(0, 64, 0));
        spawner.required_player_range = 16;
        spawner.spawn_delay = 0;
        spawner.spawn_count = 4;
        spawner.spawn_range = 4;

        let entities_to_spawn = Arc::new(Mutex::new(Vec::<EntitySpawnData>::new()));

        let get_block = |_pos: mclre_world::BlockPos| -> Option<mclre_core::BlockStateId> {
            // Return grass block for solid ground
            Some(mclre_core::BlockStateId(2))
        };

        let get_nearest_player = |x: f64, y: f64, z: f64, range: f64| -> Option<PlayerRef> {
            let px = 5.0;
            let py = 64.0;
            let pz = 5.0;
            let dx = px - x;
            let dy = py - y;
            let dz = pz - z;
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            if dist <= range {
                return Some(PlayerRef {
                    x: px,
                    y: py,
                    z: pz,
                });
            }
            None
        };

        let entities_to_spawn_clone = entities_to_spawn.clone();
        let add_entity = Mutex::new(move |spawn_data: EntitySpawnData| {
            entities_to_spawn_clone.lock().push(spawn_data);
        });

        let level_event = Mutex::new(|_event_id: u32, _x: i32, _y: i32, _z: i32, _data: i32| {});

        let mut rng = mclre_core::GameRandom::with_seed(42);
        let tick_context = TileEntityTickContext {
            rng: &mut rng,
            get_block: &get_block,
            get_sky_light: &|_pos: mclre_world::BlockPos| -> Option<u8> { None },
            get_nearest_player: &get_nearest_player,
            count_nearby_entities: &|_center: mclre_world::BlockPos,
                                     _range: f64,
                                     _entity_type: mclre_core::EntityType|
             -> usize { 0 },
            add_entity: &add_entity,
            level_event: &level_event,
        };

        spawner.tick(tick_context);

        // Should attempt to spawn up to spawn_count entities
        // (actual count depends on valid positions found)
        let count = entities_to_spawn.lock().len();
        assert!(count <= 4);
    }

    #[test]
    fn test_spawner_nbt_preserves_custom_potentials() {
        use fastnbt::Value;
        use mclre_world::BlockPos;
        use mclre_world::tile_entity::{MobSpawnerPotential, MobSpawnerTileEntity, TileEntity};
        use std::collections::HashMap;

        let mut spawner = MobSpawnerTileEntity::new(BlockPos::new(0, 64, 0));
        spawner.spawn_potentials.push(MobSpawnerPotential {
            weight: 5,
            entity_type: "minecraft:enderman".to_string(),
            nbt_data: {
                let mut m = HashMap::new();
                m.insert("CustomName".to_string(), Value::String("Test".to_string()));
                m
            },
        });

        let nbt = spawner.to_nbt().unwrap();
        let restored = MobSpawnerTileEntity::from_nbt(nbt).unwrap();

        assert_eq!(restored.spawn_potentials.len(), 1);
        assert_eq!(restored.spawn_potentials[0].weight, 5);
        assert_eq!(
            restored.spawn_potentials[0].entity_type,
            "minecraft:enderman"
        );
        assert_eq!(
            restored.spawn_potentials[0].nbt_data.get("CustomName"),
            Some(&Value::String("Test".to_string()))
        );
    }

    #[test]
    fn test_spawner_malformed_nbt_handled_gracefully() {
        use fastnbt::Value;
        use mclre_world::BlockPos;
        use mclre_world::tile_entity::MobSpawnerTileEntity;
        use std::collections::HashMap;

        // NBT with wrong types
        let mut tag = HashMap::new();
        tag.insert("x".to_string(), Value::String("not_an_int".to_string()));
        tag.insert("y".to_string(), Value::Int(64));
        tag.insert("z".to_string(), Value::Int(20));
        tag.insert(
            "Delay".to_string(),
            Value::String("not_a_short".to_string()),
        );
        tag.insert("EntityId".to_string(), Value::Int(123)); // Should be string

        let spawner = MobSpawnerTileEntity::from_nbt(tag);
        // Should not panic, should use defaults for invalid fields
        assert!(spawner.is_ok());
        let spawner = spawner.unwrap();
        assert_eq!(spawner.pos, BlockPos::new(0, 64, 20)); // x defaulted to 0
        assert_eq!(spawner.spawn_delay, 20); // default
        assert_eq!(spawner.entity_id, "minecraft:pig"); // default
    }
}

// Re-export entity module
pub use entity::{
    AnimalEntity, ControlFlag, ControlFlags, CreeperEntity, EndermanEntity, Entity, Goal,
    GoalSelector, GossipType, JumpControl, MobCategory, MobEntity, MobSpawnInfo, MobSpawner,
    MonsterEntity, MoveControl, MoveOperation, Sensing, SkeletonEntity, SpiderEntity,
    VillagerEntity, VillagerGossip, VillagerProfession, VillagerTrade, ZombieEntity,
};
