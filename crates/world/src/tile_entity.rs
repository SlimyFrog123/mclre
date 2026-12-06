//! Tile entity model for block entities like mob spawners, chests, furnaces, etc.

use crate::pos::{BlockPos, ChunkPos};
use mclre_core::{BlockStateId, GameRandom, Identifier};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::Arc;

/// A reference to an entity type that can be created by the simulation.
/// This avoids a direct dependency on mclre_sim::entity::MobEntity.
pub type EntityTypeRef = mclre_core::EntityType;

/// Entity spawn data passed from tile entities to the simulation.
#[derive(Debug, Clone)]
pub struct EntitySpawnData {
    pub entity_type: mclre_core::EntityType,
    pub position: mclre_core::mth::Vec3<f64>,
    pub yaw: f32,
    /// Optional custom NBT data to apply to the spawned entity (from SpawnData/SpawnPotentials).
    pub custom_nbt: Option<std::collections::HashMap<String, fastnbt::Value>>,
}

/// A function that queues an entity for spawning in the world.
pub type AddEntityFn = parking_lot::Mutex<dyn FnMut(EntitySpawnData) + Send + Sync>;

/// A function that sends a level event.
pub type LevelEventFn = parking_lot::Mutex<dyn FnMut(u32, i32, i32, i32, i32) + Send + Sync>;

/// Context provided to tile entities during ticking for world access.
pub struct TileEntityTickContext<'a> {
    pub rng: &'a mut GameRandom,
    pub get_block: &'a dyn Fn(BlockPos) -> Option<BlockStateId>,
    pub get_sky_light: &'a dyn Fn(BlockPos) -> Option<u8>,
    pub get_nearest_player: &'a dyn Fn(f64, f64, f64, f64) -> Option<PlayerRef>,
    pub count_nearby_entities: &'a dyn Fn(BlockPos, f64, mclre_core::EntityType) -> usize,
    pub add_entity: &'a AddEntityFn,
    pub level_event: &'a LevelEventFn,
}

pub struct PlayerRef {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// Base trait for all tile entities
pub trait TileEntity: Send + Sync {
    /// Get the block position of this tile entity
    fn pos(&self) -> BlockPos;

    /// Get the block state at this position (for validation)
    fn block_state(&self) -> BlockStateId;

    /// Get the tile entity type identifier
    fn type_id(&self) -> Identifier;

    /// Called every tick for tile entities that need periodic updates
    fn tick(&mut self, _context: TileEntityTickContext) {}

    /// Serialize to NBT for saving
    fn to_nbt(&self) -> fastnbt::error::Result<std::collections::HashMap<String, fastnbt::Value>>;

    /// Deserialize from NBT
    fn from_nbt(
        tag: std::collections::HashMap<String, fastnbt::Value>,
    ) -> fastnbt::error::Result<Self>
    where
        Self: Sized;
}

/// Tile entity type identifiers
pub mod tile_entity_type {
    use mclre_core::Identifier;

    pub const MOB_SPAWNER: &str = "minecraft:mob_spawner";
    pub const CHEST: &str = "minecraft:chest";
    pub const FURNACE: &str = "minecraft:furnace";
    pub const HOPPER: &str = "minecraft:hopper";
    pub const DISPENSER: &str = "minecraft:dispenser";
    pub const DROPPER: &str = "minecraft:dropper";
    pub const SIGN: &str = "minecraft:sign";
    pub const BEACON: &str = "minecraft:beacon";
    pub const COMMAND_BLOCK: &str = "minecraft:command_block";
    pub const STRUCTURE_BLOCK: &str = "minecraft:structure_block";
    pub const END_PORTAL: &str = "minecraft:end_portal";
    pub const END_GATEWAY: &str = "minecraft:end_gateway";
    pub const CONDUIT: &str = "minecraft:conduit";
    pub const BARREL: &str = "minecraft:barrel";
    pub const BLAST_FURNACE: &str = "minecraft:blast_furnace";
    pub const SMOKER: &str = "minecraft:smoker";
    pub const LECTERN: &str = "minecraft:lectern";
    pub const BELL: &str = "minecraft:bell";
    pub const JIGSAW: &str = "minecraft:jigsaw";
    pub const CAMPFIRE: &str = "minecraft:campfire";
}

/// Mob Spawner Tile Entity matching LCE BaseMobSpawner
#[derive(Debug, Clone)]
pub struct MobSpawnerTileEntity {
    pub pos: BlockPos,
    pub spawn_delay: i16,
    pub entity_id: String,
    pub spawn_potentials: Vec<MobSpawnerPotential>,
    pub next_spawn_data: Option<MobSpawnerPotential>,
    pub spin: f64,
    pub o_spin: f64,
    pub min_spawn_delay: i16,
    pub max_spawn_delay: i16,
    pub spawn_count: i16,
    pub max_nearby_entities: i16,
    pub required_player_range: i16,
    pub spawn_range: i16,
}

impl MobSpawnerTileEntity {
    /// Get the entity type from the entity_id string.
    /// Returns None if the entity type is unknown/invalid.
    fn get_entity_type_from_id(entity_id: &str) -> Option<mclre_core::EntityType> {
        // Parse the entity ID to get the entity type
        // Remove "minecraft:" prefix if present
        let id = entity_id.strip_prefix("minecraft:").unwrap_or(entity_id);
        id.parse::<mclre_core::EntityType>().ok().or_else(|| {
            tracing::warn!(
                "MobSpawner: Unknown entity type '{}', spawn will be skipped",
                entity_id
            );
            None
        })
    }
}

#[derive(Debug, Clone)]
pub struct MobSpawnerPotential {
    pub weight: i32,
    pub entity_type: String,
    pub nbt_data: std::collections::HashMap<String, fastnbt::Value>,
}

impl MobSpawnerTileEntity {
    pub fn new(pos: BlockPos) -> Self {
        Self {
            pos,
            spawn_delay: 20,
            entity_id: "minecraft:pig".to_string(),
            spawn_potentials: Vec::new(),
            next_spawn_data: None,
            spin: 0.0,
            o_spin: 0.0,
            min_spawn_delay: 200, // 10 seconds (20 ticks/sec * 10)
            max_spawn_delay: 800, // 40 seconds (20 ticks/sec * 40)
            spawn_count: 4,
            max_nearby_entities: 6,
            required_player_range: 16,
            spawn_range: 4,
        }
    }

    pub fn get_entity_id(&self) -> String {
        if let Some(next) = &self.next_spawn_data {
            next.entity_type.clone()
        } else if self.entity_id == "Minecart" {
            "minecraft:minecart".to_string()
        } else {
            self.entity_id.clone()
        }
    }

    pub fn set_entity_id(&mut self, entity_id: String) {
        self.entity_id = entity_id;
    }

    pub fn delay(&mut self, rng: &mut mclre_core::GameRandom) {
        if self.max_spawn_delay <= self.min_spawn_delay {
            self.spawn_delay = self.min_spawn_delay;
        } else {
            let range = i32::from(self.max_spawn_delay - self.min_spawn_delay);
            let delay = rng.next_int_bound(range);
            self.spawn_delay = self.min_spawn_delay + i16::try_from(delay).unwrap_or(i16::MAX);
        }

        if !self.spawn_potentials.is_empty() {
            // Select next spawn data using weighted random
            let total_weight: i32 = self.spawn_potentials.iter().map(|p| p.weight).sum();
            if total_weight > 0 {
                let mut roll = rng.next_int_bound(total_weight) + 1;
                for potential in &self.spawn_potentials {
                    roll -= potential.weight;
                    if roll <= 0 {
                        self.next_spawn_data = Some(potential.clone());
                        break;
                    }
                }
            }
        }
    }
}

impl TileEntity for MobSpawnerTileEntity {
    fn pos(&self) -> BlockPos {
        self.pos
    }

    fn block_state(&self) -> BlockStateId {
        // This would be looked up from the world
        BlockStateId(0)
    }

    fn type_id(&self) -> Identifier {
        Identifier::new("minecraft", "mob_spawner").unwrap()
    }

    fn tick(&mut self, context: TileEntityTickContext) {
        // Server-side logic (not client-side)
        // Check if a player is within the required range
        let player_nearby = (context.get_nearest_player)(
            f64::from(self.pos.x()) + 0.5,
            f64::from(self.pos.y()) + 0.5,
            f64::from(self.pos.z()) + 0.5,
            f64::from(self.required_player_range),
        )
        .is_some();

        if !player_nearby {
            return;
        }

        // Initialize spawn delay if -1
        if self.spawn_delay == -1 {
            self.delay(context.rng);
        }

        // Count down spawn delay
        if self.spawn_delay > 0 {
            self.spawn_delay -= 1;
            return;
        }

        // Check nearby entities of the same type before attempting to spawn
        let entity_id_str = self.get_entity_id();
        let Some(entity_type) = Self::get_entity_type_from_id(&entity_id_str) else {
            // Unknown entity type, skip spawn but reset delay
            self.delay(context.rng);
            return;
        };

        let spawner_pos = BlockPos::new(self.pos.x(), self.pos.y(), self.pos.z());

        let mut did_spawn = false;

        // Try to spawn up to spawn_count entities
        // Reference: nearby entity check is performed PER SPAWN ATTEMPT
        for _ in 0..self.spawn_count {
            // Count nearby entities of the same type before each spawn attempt
            // Reference: AABB grown by (spawnRange*2, 4, spawnRange*2) around the spawner
            let nearby_count = (context.count_nearby_entities)(
                spawner_pos,
                f64::from(self.spawn_range), // Pass raw spawn_range; closure multiplies by 2
                entity_type,
            );
            if nearby_count >= usize::try_from(self.max_nearby_entities).unwrap_or(usize::MAX) {
                self.delay(context.rng);
                return;
            }
            // Generate random spawn position within spawn_range
            let xp = f64::from(self.pos.x())
                + ((context.rng).next_double() - (context.rng).next_double())
                    * f64::from(self.spawn_range);
            let yp = f64::from(self.pos.y()) + f64::from((context.rng).next_int_bound(3)) - 1.0;
            let zp = f64::from(self.pos.z())
                + ((context.rng).next_double() - (context.rng).next_double())
                    * f64::from(self.spawn_range);

            // Validate spawn position before creating entity
            let spawn_pos = BlockPos::new(xp as i32, yp as i32, zp as i32);
            let below_pos = BlockPos::new(xp as i32, (yp - 1.0) as i32, zp as i32);
            let head_pos = BlockPos::new(xp as i32, (yp + 1.0) as i32, zp as i32);

            // Position must be air - reject if world data unavailable
            let block = (context.get_block)(spawn_pos);
            let Some(block) = block else {
                continue;
            };
            if block != mclre_core::BlockStateId(0) {
                continue;
            }

            // Head space must be air - reject if world data unavailable
            let head_block = (context.get_block)(head_pos);
            let Some(head_block) = head_block else {
                continue;
            };
            if head_block != mclre_core::BlockStateId(0) {
                continue;
            }

            // Block below must be solid - reject if world data unavailable
            let below_block = (context.get_block)(below_pos);
            let Some(below_block) = below_block else {
                continue;
            };
            if below_block == mclre_core::BlockStateId(0) {
                continue;
            }
            if below_block == mclre_core::BlockStateId(7) {
                // Bedrock - don't spawn on bedrock
                continue;
            }

            // Check light level for monsters (sky light < 8)
            // We can't easily determine entity category here, so we check based on entity type
            let is_monster = matches!(
                entity_type,
                mclre_core::EntityType::Zombie
                    | mclre_core::EntityType::Creeper
                    | mclre_core::EntityType::Skeleton
                    | mclre_core::EntityType::Spider
                    | mclre_core::EntityType::Enderman
                    | mclre_core::EntityType::Slime
                    | mclre_core::EntityType::Witch
                    | mclre_core::EntityType::Silverfish
                    | mclre_core::EntityType::CaveSpider
                    | mclre_core::EntityType::Ghast
                    | mclre_core::EntityType::MagmaCube
                    | mclre_core::EntityType::Blaze
                    | mclre_core::EntityType::ZombiePigman
                    | mclre_core::EntityType::WitherSkeleton
            );

            if is_monster {
                let sky_light = (context.get_sky_light)(spawn_pos);
                let Some(sky_light) = sky_light else {
                    continue;
                };
                if sky_light >= 8 {
                    continue; // Too bright for monster spawn
                }
            }

            // For creatures, check sky light >= 9
            let is_creature = matches!(
                entity_type,
                mclre_core::EntityType::Cow
                    | mclre_core::EntityType::Pig
                    | mclre_core::EntityType::Sheep
                    | mclre_core::EntityType::Chicken
                    | mclre_core::EntityType::Wolf
                    | mclre_core::EntityType::Mooshroom
            );

            if is_creature {
                let sky_light = (context.get_sky_light)(spawn_pos);
                let Some(sky_light) = sky_light else {
                    continue;
                };
                if sky_light < 9 {
                    continue; // Too dark for creature spawn
                }
                // Creatures need grass block below
                if !matches!(
                    below_block,
                    mclre_core::BlockStateId(2)   // grass
                        | mclre_core::BlockStateId(110) // mycelium
                        | mclre_core::BlockStateId(243) // podzol
                ) {
                    continue;
                }
            }

            // Create the entity
            let yaw = (context.rng).next_float() * 360.0;

            // Apply spawn data if available
            if let Some(next_spawn) = &self.next_spawn_data {
                // The entity will be created with custom NBT in the simulation
                // We pass the spawn data through EntitySpawnData
            }

            // Queue entity for spawning with spawn data for NBT application
            let mut spawn_data = EntitySpawnData {
                entity_type,
                position: mclre_core::mth::Vec3::new(xp, yp, zp),
                yaw,
                custom_nbt: None,
            };

            // Store spawn potential data for NBT application
            if let Some(next_spawn) = &self.next_spawn_data {
                spawn_data.custom_nbt = Some(next_spawn.nbt_data.clone());
            }

            context.add_entity.lock()(spawn_data);

            // Emit spawn particle event (PARTICLES_MOBTILE_SPAWN = 1)
            context.level_event.lock()(1, self.pos.x(), self.pos.y(), self.pos.z(), 0);

            did_spawn = true;
        }

        // If we spawned anything, reset the delay and pick next spawn data
        if did_spawn {
            self.delay(context.rng);
        }
    }

    fn to_nbt(&self) -> fastnbt::error::Result<std::collections::HashMap<String, fastnbt::Value>> {
        let mut tag = std::collections::HashMap::new();
        tag.insert(
            "id".to_string(),
            fastnbt::Value::String(self.type_id().to_string()),
        );
        tag.insert("x".to_string(), fastnbt::Value::Int(self.pos.x()));
        tag.insert("y".to_string(), fastnbt::Value::Int(self.pos.y()));
        tag.insert("z".to_string(), fastnbt::Value::Int(self.pos.z()));
        tag.insert("Delay".to_string(), fastnbt::Value::Short(self.spawn_delay));
        tag.insert(
            "EntityId".to_string(),
            fastnbt::Value::String(self.entity_id.clone()),
        );

        // Save spawn potentials
        if !self.spawn_potentials.is_empty() {
            let mut list = Vec::new();
            for potential in &self.spawn_potentials {
                let mut compound = std::collections::HashMap::new();
                compound.insert(
                    "Properties".to_string(),
                    fastnbt::Value::Compound(potential.nbt_data.clone()),
                );
                compound.insert(
                    "Type".to_string(),
                    fastnbt::Value::String(potential.entity_type.clone()),
                );
                compound.insert("Weight".to_string(), fastnbt::Value::Int(potential.weight));
                list.push(fastnbt::Value::Compound(compound));
            }
            tag.insert("SpawnPotentials".to_string(), fastnbt::Value::List(list));
        }

        if let Some(next) = &self.next_spawn_data {
            let mut compound = std::collections::HashMap::new();
            compound.insert(
                "Properties".to_string(),
                fastnbt::Value::Compound(next.nbt_data.clone()),
            );
            compound.insert(
                "Type".to_string(),
                fastnbt::Value::String(next.entity_type.clone()),
            );
            compound.insert("Weight".to_string(), fastnbt::Value::Int(next.weight));
            tag.insert("SpawnData".to_string(), fastnbt::Value::Compound(compound));
        }

        tag.insert(
            "MinSpawnDelay".to_string(),
            fastnbt::Value::Short(self.min_spawn_delay),
        );
        tag.insert(
            "MaxSpawnDelay".to_string(),
            fastnbt::Value::Short(self.max_spawn_delay),
        );
        tag.insert(
            "SpawnCount".to_string(),
            fastnbt::Value::Short(self.spawn_count),
        );
        tag.insert(
            "MaxNearbyEntities".to_string(),
            fastnbt::Value::Short(self.max_nearby_entities),
        );
        tag.insert(
            "RequiredPlayerRange".to_string(),
            fastnbt::Value::Short(self.required_player_range),
        );
        tag.insert(
            "SpawnRange".to_string(),
            fastnbt::Value::Short(self.spawn_range),
        );

        Ok(tag)
    }

    fn from_nbt(
        tag: std::collections::HashMap<String, fastnbt::Value>,
    ) -> fastnbt::error::Result<Self> {
        let pos = BlockPos::new(
            match tag.get("x") {
                Some(fastnbt::Value::Int(i)) => *i,
                _ => 0,
            },
            match tag.get("y") {
                Some(fastnbt::Value::Int(i)) => *i,
                _ => 0,
            },
            match tag.get("z") {
                Some(fastnbt::Value::Int(i)) => *i,
                _ => 0,
            },
        );

        let mut spawner = Self::new(pos);
        spawner.spawn_delay = match tag.get("Delay") {
            Some(fastnbt::Value::Short(s)) => *s,
            _ => 20,
        };
        spawner.entity_id = match tag.get("EntityId") {
            Some(fastnbt::Value::String(s)) => s.clone(),
            _ => "minecraft:pig".to_string(),
        };

        if let Some(fastnbt::Value::List(list)) = tag.get("SpawnPotentials") {
            for item in list {
                if let fastnbt::Value::Compound(compound) = item {
                    let properties = match compound.get("Properties") {
                        Some(fastnbt::Value::Compound(c)) => Some(c.clone()),
                        _ => None,
                    };
                    let entity_type = match compound.get("Type") {
                        Some(fastnbt::Value::String(s)) => s.clone(),
                        _ => "minecraft:pig".to_string(),
                    };
                    let weight = match compound.get("Weight") {
                        Some(fastnbt::Value::Int(w)) => *w,
                        _ => 1,
                    };

                    spawner.spawn_potentials.push(MobSpawnerPotential {
                        weight,
                        entity_type,
                        nbt_data: properties.unwrap_or_default(),
                    });
                }
            }
        }

        if let Some(fastnbt::Value::Compound(compound)) = tag.get("SpawnData") {
            let properties = match compound.get("Properties") {
                Some(fastnbt::Value::Compound(c)) => Some(c.clone()),
                _ => None,
            };
            let entity_type = match compound.get("Type") {
                Some(fastnbt::Value::String(s)) => s.clone(),
                _ => "minecraft:pig".to_string(),
            };
            let weight = match compound.get("Weight") {
                Some(fastnbt::Value::Int(w)) => *w,
                _ => 1,
            };

            spawner.next_spawn_data = Some(MobSpawnerPotential {
                weight,
                entity_type,
                nbt_data: properties.unwrap_or_default(),
            });
        }

        spawner.min_spawn_delay = match tag.get("MinSpawnDelay") {
            Some(fastnbt::Value::Short(s)) => *s,
            _ => 200,
        };
        spawner.max_spawn_delay = match tag.get("MaxSpawnDelay") {
            Some(fastnbt::Value::Short(s)) => *s,
            _ => 800,
        };
        spawner.spawn_count = match tag.get("SpawnCount") {
            Some(fastnbt::Value::Short(s)) => *s,
            _ => 4,
        };
        spawner.max_nearby_entities = match tag.get("MaxNearbyEntities") {
            Some(fastnbt::Value::Short(s)) => *s,
            _ => 6,
        };
        spawner.required_player_range = match tag.get("RequiredPlayerRange") {
            Some(fastnbt::Value::Short(s)) => *s,
            _ => 16,
        };
        spawner.spawn_range = match tag.get("SpawnRange") {
            Some(fastnbt::Value::Short(s)) => *s,
            _ => 4,
        };

        Ok(spawner)
    }
}

/// Tile entity registry for a chunk
pub struct TileEntityRegistry {
    pub entities: HashMap<BlockPos, Box<dyn TileEntity>>,
}

impl Default for TileEntityRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl TileEntityRegistry {
    pub fn new() -> Self {
        Self {
            entities: HashMap::new(),
        }
    }

    pub fn insert(&mut self, entity: Box<dyn TileEntity>) {
        self.entities.insert(entity.pos(), entity);
    }

    pub fn remove(&mut self, pos: BlockPos) -> Option<Box<dyn TileEntity>> {
        self.entities.remove(&pos)
    }

    /// Gets a tile entity by position.
    ///
    /// # Panics
    /// Never panics.
    pub fn get(&self, pos: BlockPos) -> Option<&dyn TileEntity> {
        self.entities.get(&pos).map(std::convert::AsRef::as_ref)
    }

    /// Gets a mutable reference to a tile entity by position.
    ///
    /// # Panics
    /// Never panics.
    pub fn get_mut(&mut self, pos: BlockPos) -> Option<&mut dyn TileEntity> {
        // We need to use a workaround since we can't return a reference with a proper lifetime
        // from a HashMap lookup. We'll return a reference by using a two-step approach.
        if self.entities.contains_key(&pos) {
            // We know the key exists, so we can safely get a mutable reference
            let entity = self.entities.get_mut(&pos).unwrap();
            Some(entity.as_mut())
        } else {
            None
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &dyn TileEntity> {
        self.entities.values().map(std::convert::AsRef::as_ref)
    }

    pub fn for_each_mut<F>(&mut self, mut f: F)
    where
        F: FnMut(&mut dyn TileEntity),
    {
        for e in self.entities.values_mut() {
            f(e.as_mut());
        }
    }

    /// Tick all tile entities with the given context.
    /// This is a low-level method; prefer using the world's tick_tile_entities.
    pub fn tick_all(&mut self, _context: TileEntityTickContext) {
        // In a real implementation, this would iterate and tick each entity with the context
        // For now, this is a placeholder since the actual ticking is done by SimWorld
    }

    pub fn len(&self) -> usize {
        self.entities.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }
}

/// Global tile entity storage for the world
pub type TileEntityStorage = Arc<Mutex<HashMap<ChunkPos, Arc<Mutex<TileEntityRegistry>>>>>;

/// Get or create tile entity registry for a chunk.
///
/// # Panics
/// Panics if the storage lock is poisoned or if the entry was not created.
pub fn get_tile_entity_registry(
    storage: &TileEntityStorage,
    chunk_pos: ChunkPos,
) -> Arc<Mutex<TileEntityRegistry>> {
    let mut map = storage.lock();
    map.entry(chunk_pos)
        .or_insert_with(|| Arc::new(Mutex::new(TileEntityRegistry::new())));
    map.get(&chunk_pos).unwrap().clone()
}
