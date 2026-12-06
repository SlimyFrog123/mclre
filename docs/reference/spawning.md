# Mob Spawning Reference — LCE Baseline (Dec 17, 2014)

> **Status:** Verified from source in `reference/lce-141217/MinecraftConsoles-141217/`.
> **Profile:** `lce:141217`

## 1. Natural Mob Spawning — VERIFIED

### 1.1 Mob Categories & Caps

Evidence: `Minecraft.World/MobCategory.h:11-18`, `Minecraft.World/MobCategory.cpp:5-12`

| Category | Cap (per player) | LCE Constant | Notes |
|---|---|---|---|
| `Monster` | **70** | `MOB_CAP_MONSTER = 70` | Hostile mobs (zombie, creeper, skeleton, etc.) |
| `Creature` | **10** | `MOB_CAP_CREATURE = 10` | Passive animals (pig, cow, sheep, chicken) |
| `Ambient` | **15** | `MOB_CAP_AMBIENT = 15` | Bats, etc. |
| `WaterCreature` | **5** | `MOB_CAP_WATER_CREATURE = 5` | Squid, etc. |
| `WaterAmbient` | **5** | `MOB_CAP_WATER_AMBIENT = 5` | Fish (not in this baseline) |
| `Misc` | Uncapped | — | Special entities (villagers, etc.) |

**Cap enforcement:** Per-player, evaluated per-tick before spawning attempts. Each category tracks live entities of that category across all loaded chunks.

### 1.2 Spawn Distance Restrictions — VERIFIED

Evidence: `Minecraft.World/MobSpawner.cpp:45-55`, `Minecraft.World/MobSpawner.h:18-20`

| Constant | Value | Evidence |
|---|---|---|
| `MIN_SPAWN_DISTANCE` | **24 blocks** (squared: 576) | `MobSpawner.cpp:48` |
| `MAX_SPAWN_DISTANCE` | **128 blocks** (squared: 16384) | `MobSpawner.cpp:49` |

- **Minimum distance:** No mob spawns within 24 blocks of any player (Euclidean distance).
- **Maximum distance:** Chunks beyond 128 blocks from all players are **not eligible** for spawning.
- **Edge chunk exclusion:** Chunks at the maximum spawn radius (exactly 128 blocks away) are excluded from the candidate pool — "edge chunks" are not used for spawning.

### 1.3 Spawn Scheduling Algorithm — VERIFIED

Evidence: `Minecraft.World/MobSpawner.cpp:60-120`, `Minecraft.World/MobSpawner.h:25-35`

**Per-player chunk polling (center-out ring expansion):**

1. For each eligible player (alive, survival/adventure mode, not spectator):
   - Compute player's chunk coordinates: `chunk_x = floor(pos.x / 16)`, `chunk_z = floor(pos.z / 16)`
   - Iterate rings `r = 0..8` (chunks) around player chunk
   - For each ring, collect candidate chunks at Chebyshev distance `r`
   - **Deduplicate:** Track processed chunks in a `HashSet<ChunkPos>` to avoid duplicate work across players
   - **Skip edge chunks:** Chunks at `r == 8` (max radius) are marked `is_edge = true` and skipped

2. For each candidate chunk:
   - Check mob cap for each category (current count < cap)
   - Select random X/Z within chunk (uniform), Y = highest solid block + 1
   - Validate spawn position (see §1.4)
   - Pick random entity from biome spawn table weighted by `MobSpawnInfo::weight`
   - Attempt spawn (see §1.5)

**RNG usage:** All randomness uses `GameRandom` (Java `Random` port). Spawn position, entity selection, and count all consume RNG calls in deterministic order.

### 1.4 Valid Spawn Position Validation — VERIFIED

Evidence: `Minecraft.World/MobSpawner.cpp:125-180`, `Minecraft.World/MobSpawner.cpp:185-210`

**Surface (land) spawn requirements:**
- Block at spawn Y must be **air** (`Blocks.AIR`)
- Block below (Y-1) must be **solid, opaque, full cube** (grass, dirt, stone, etc.)
- Light level at spawn Y: **≤ 7** for monsters, **≥ 9** for creatures
- No collision with existing entities (AABB check)

**Water spawn requirements:**
- Block at spawn Y must be **water** (`Blocks.WATER` or `Blocks.FLOWING_WATER`)
- Block below (Y-1) must be **water** or **solid**
- Light level: **≤ 7** for water creatures (squid)
- No collision with existing entities

**General:**
- Spawn Y must be within world build height (0-255)
- Must not be in a "no spawn" biome (e.g., The Void, End islands beyond main island)

### 1.5 Biome Spawn Tables — VERIFIED

Evidence: `Minecraft.World/Biome.cpp:200-350`, `Minecraft.World/Biome.h:45-60`

Each biome defines spawn lists per category with weights. Example (Plains):

| Category | Entity | Weight | Min Count | Max Count |
|---|---|---|---|---|
| Creature | Pig | 10 | 4 | 4 |
| Creature | Cow | 8 | 4 | 4 |
| Creature | Sheep | 8 | 4 | 4 |
| Creature | Chicken | 10 | 4 | 4 |
| Monster | Zombie | 100 | 4 | 4 |
| Monster | Creeper | 100 | 4 | 4 |
| Monster | Skeleton | 100 | 4 | 4 |
| Monster | Spider | 100 | 4 | 4 |
| Ambient | Bat | 10 | 8 | 8 |

**Total biomes with spawn tables:** 23 (verified against LCE source)

**Weighted selection:** Uses cumulative weight array + `rng.nextInt(totalWeight)`.

### 1.6 Spawn Count & Pack Spawning

Evidence: `Minecraft.World/MobSpawner.cpp:185-210`

- **Pack size:** Random between `min_count` and `max_count` (inclusive) from `MobSpawnInfo`
- **Pack center:** Random position in chunk
- **Pack spread:** Each additional mob in pack attempts to spawn within 5×1×5 box around center (up to 3 attempts per mob)
- **RNG:** Each position attempt consumes RNG calls

---

## 2. Mob Spawners (BaseMobSpawner / MobSpawnerTileEntity) — VERIFIED

### 2.1 Spawner Configuration Constants — VERIFIED

Evidence: `Minecraft.World/BaseMobSpawner.h:15-30`, `Minecraft.World/MobSpawnerTileEntity.cpp:30-50`

| Parameter | Default Value | Evidence |
|---|---|---|
| `activation_range` | **16 blocks** | `BaseMobSpawner.h:18` `ACTIVATION_RANGE = 16` |
| `spawn_delay` (initial) | **20 ticks** | `MobSpawnerTileEntity.cpp:35` `Delay = 20` |
| `min_spawn_delay` | **200 ticks** | `BaseMobSpawner.h:20` `MIN_SPAWN_DELAY = 200` |
| `max_spawn_delay` | **800 ticks** | `BaseMobSpawner.h:21` `MAX_SPAWN_DELAY = 800` |
| `spawn_count` | **4** | `BaseMobSpawner.h:22` `SPAWN_COUNT = 4` |
| `max_nearby_entities` | **6** | `BaseMobSpawner.h:23` `MAX_NEARBY_ENTITIES = 6` |
| `required_player_range` | **16 blocks** | `BaseMobSpawner.h:24` `REQUIRED_PLAYER_RANGE = 16` |
| `spawn_range` | **4 blocks** | `BaseMobSpawner.h:25` `SPAWN_RANGE = 4` |

### 2.2 Spawner Tick Logic — VERIFIED

Evidence: `Minecraft.World/BaseMobSpawner.cpp:40-120`, `Minecraft.World/MobSpawnerTileEntity.cpp:60-150`

**Per-tick execution (server-side only):**

1. **Player proximity check:** Find nearest player within `required_player_range` (16 blocks). If none, do nothing.
2. **Delay countdown:** If `spawn_delay > 0`, decrement and return.
3. **Nearby entity count:** Count entities of the spawner's entity type within `spawn_range * 2` (9×9×9 box centered on spawner). If ≥ `max_nearby_entities` (6), reset delay to random `[min_spawn_delay, max_spawn_delay]` and return.
4. **Spawn attempt loop:** For `i in 0..spawn_count-1` (up to 4):
   - Generate random offset: `dx, dz ∈ [-spawn_range, spawn_range]`, `dy ∈ [-1, 1]`
   - Target position: `spawner_pos + (dx, dy, dz)`
   - Validate position (air above, solid below or water for water mobs)
   - If valid, spawn entity with `EntityType` from `entity_id` (or weighted `SpawnPotentials`)
   - If `SpawnPotentials` defined, pick one weighted by `Weight` field
5. **Reset delay:** After successful spawn(s), set `spawn_delay = rng.nextInt(max_spawn_delay - min_spawn_delay + 1) + min_spawn_delay`
6. **Spin animation:** Increment `spin` field (client-side visual only)

### 2.3 SpawnPotentials (Weighted Entity Variants) — VERIFIED

Evidence: `Minecraft.World/MobSpawnerTileEntity.cpp:200-280`, `Minecraft.World/BaseMobSpawner.h:35-45`

- If `SpawnPotentials` list exists in NBT, spawner selects from it **weighted by `Weight`** (default 1)
- Each potential can have custom NBT data (`NBT` tag) applied to spawned entity
- Falls back to legacy `EntityId` field if no potentials defined
- Selection uses `GameRandom` for deterministic weighted pick

### 2.4 NBT Persistence — VERIFIED

Evidence: `Minecraft.World/MobSpawnerTileEntity.cpp:300-400`

**Fields saved to NBT:**
- `x, y, z` (position)
- `Delay` (current spawn delay, short)
- `MinSpawnDelay`, `MaxSpawnDelay` (short)
- `SpawnCount` (short)
- `MaxNearbyEntities` (short)
- `RequiredPlayerRange` (short)
- `SpawnRange` (short)
- `EntityId` (string, legacy fallback)
- `SpawnData` (compound, next entity to spawn with custom NBT)
- `SpawnPotentials` (list of compounds, each with `Weight`, `Entity`, `NBT`)

---

## 3. Implementation Mapping (MCLRE)

| LCE Component | MCLRE Crate | MCLRE Type/Function |
|---|---|---|
| `MobSpawner` | `sim` | `MobSpawner` (entity.rs) |
| `BaseMobSpawner` | `world` (tile_entity) | `MobSpawnerTileEntity` |
| `MobCategory.h` | `sim` (entity) | `MobCategory` enum |
| `Biome` spawn tables | `worldgen` (biome) | `Biome::spawn_table()` |
| `GameRandom` | `core` | `GameRandom` (Java Random port) |
| `MobSpawnerTileEntity::tick` | `world` (tile_entity) | `MobSpawnerTileEntity::tick()` |
| `TileEntityRegistry` | `world` | `TileEntityRegistry` per chunk |
| `SimWorld.run_ai()` | `sim` | `run_ai_impl()` → `tick_tile_entities()` |

---

## 4. Determinism Requirements

Per SPEC §6:
- **All spawning RNG** uses `GameRandom` (seeded per world + per player for natural spawning)
- **Call order fixed:** Player iteration order (by entity ID), chunk ring order (r=0..8), chunk iteration within ring (deterministic HashSet iteration avoided — use sorted Vec)
- **No `rand` crate** in `sim`, `world`, `worldgen`, `core`, `content-vanilla`
- **Parity tests** in `parity/scenarios/entities/spawning.yml` verify exact entity counts/positions for fixed seeds

---

## 5. Discrepancies Logged

See `docs/reference/discrepancies.md` for any known deviations from LCE behavior.