# Entity Reference — LCE Baseline (Dec 17, 2014)

> **Status:** Verified from source in `reference/lce-141217/MinecraftConsoles-141217/`.
> **Profile:** `lce:141217`

## 1. Entity Type Registry — VERIFIED

Evidence: `Minecraft.World/Entity.cpp:1-500`, `Minecraft.World/EntityType.h:10-80`

All entities use **namespaced IDs** (`namespace:path`). Default namespace: `minecraft`.

### 1.1 Entity Categories (MobCategory)

| Category | MCLRE Variant | Description |
|---|---|---|
| `Monster` | `MobCategory::Monster` | Hostile mobs, cap 70/player |
| `Creature` | `MobCategory::Creature` | Passive animals, cap 10/player |
| `Ambient` | `MobCategory::Ambient` | Atmospheric mobs (bats), cap 15/player |
| `WaterCreature` | `MobCategory::WaterCreature` | Squid, etc., cap 5/player |
| `WaterAmbient` | `MobCategory::WaterAmbient` | Fish (future), cap 5/player |
| `Misc` | `MobCategory::Misc` | Villagers, golems, uncapped |

### 1.2 Implemented Entity Types (Natural Spawning)

| Entity ID | Category | Biomes | Weight | Min/Max Count | Notes |
|---|---|---|---|---|---|
| `minecraft:zombie` | Monster | Most (not mushroom, ocean) | 100 | 1/4 | |
| `minecraft:creeper` | Monster | Most (not mushroom, ocean) | 100 | 1/4 | |
| `minecraft:skeleton` | Monster | Most (not mushroom, ocean) | 100 | 1/4 | |
| `minecraft:spider` | Monster | Most (not mushroom, ocean) | 100 | 1/4 | |
| `minecraft:enderman` | Monster | Rare (end, some overworld) | 10 | 1/4 | |
| `minecraft:slime` | Monster | Swamp (night), slime chunks | 100 | 1/4 | |
| `minecraft:pig` | Creature | Plains, forest, taiga | 10 | 4/4 | |
| `minecraft:cow` | Creature | Plains, forest, taiga | 8 | 4/4 | |
| `minecraft:sheep` | Creature | Plains, forest, taiga | 8 | 4/4 | |
| `minecraft:chicken` | Creature | Plains, forest, taiga | 10 | 4/4 | |
| `minecraft:bat` | Ambient | Caves (dark) | 10 | 8/8 | |
| `minecraft:squid` | WaterCreature | Ocean, river | 10 | 4/4 | |

### 1.3 Entity Types Not Yet Implemented (Future Milestones)

| Entity ID | Category | Target Milestone |
|---|---|---|
| `minecraft:blaze` | Monster | M7 (Nether) |
| `minecraft:ghast` | Monster | M7 (Nether) |
| `minecraft:magma_cube` | Monster | M7 (Nether) |
| `minecraft:wither_skeleton` | Monster | M7 (Nether) |
| `minecraft:piglin` | Monster | M7 (Nether) |
| `minecraft:hoglin` | Monster | M7 (Nether) |
| `minecraft:villager` | Misc | M8 (Villages) |
| `minecraft:iron_golem` | Misc | M8 (Villages) |
| `minecraft:snow_golem` | Misc | M8 (Utility) |
| `minecraft:cat` | Creature | M8 (Villages) |
| `minecraft:wolf` | Creature | M7 (Mobs) |
| `minecraft:horse` | Creature | M7 (Mobs) |
| `minecraft:donkey` | Creature | M7 (Mobs) |
| `minecraft:mule` | Creature | M7 (Mobs) |
| `minecraft:llama` | Creature | M7 (Mobs) |
| `minecraft:parrot` | Ambient | M7 (Mobs) |
| `minecraft:fox` | Creature | M7 (Mobs) |
| `minecraft:panda` | Creature | M7 (Mobs) |
| `minecraft:bee` | Ambient | M7 (Mobs) |
| `minecraft:turtle` | Creature | M7 (Mobs) |
| `minecraft:dolphin` | WaterCreature | M7 (Mobs) |
| `minecraft:cod` | WaterAmbient | M7 (Mobs) |
| `minecraft:salmon` | WaterAmbient | M7 (Mobs) |
| `minecraft:tropical_fish` | WaterAmbient | M7 (Mobs) |
| `minecraft:pufferfish` | WaterAmbient | M7 (Mobs) |

---

## 2. Entity Properties (LCE Baseline)

### 2.1 Common Properties — VERIFIED

Evidence: `Minecraft.World/Entity.h:100-200`, `Minecraft.World/Mob.cpp:50-150`

| Property | Type | Default | Notes |
|---|---|---|---|
| `position` | `Vec3<f64>` | — | World coordinates |
| `velocity` | `Vec3<f64>` | (0,0,0) | Blocks per tick |
| `yaw` / `pitch` | `f32` | 0 | Rotation (degrees) |
| `on_ground` | `bool` | false | |
| `health` | `f32` | max_health | |
| `max_health` | `f32` | entity-specific | |
| `fire_ticks` | `i16` | 0 | Remaining fire time |
| `air_ticks` | `i16` | 300 | Underwater breathing |
| `is_baby` | `bool` | false | For ageable mobs |
| `age` | `i32` | 0 | Negative = baby, 0+ = adult |

### 2.2 Monster-Specific — VERIFIED

Evidence: `Minecraft.World/Monster.cpp:1-200`

| Property | Type | Default |
|---|---|---|
| `attack_target` | `Option<i32>` | None |
| `attack_time` | `i16` | 0 |
| `can_break_doors` | `bool` | false (zombies only) |
| `conversion_time` | `i32` | 0 (zombie villager cure) |

### 2.3 Animal-Specific — VERIFIED

Evidence: `Minecraft.World/Animal.cpp:1-150`

| Property | Type | Default |
|---|---|---|
| `breed_cooldown` | `i32` | 0 |
| `in_love` | `bool` | false |
| `love_time` | `i32` | 0 |

### 2.4 Villager-Specific — VERIFIED (Future)

Evidence: `Minecraft.World/Villager.cpp:1-500`

| Property | Type | Default |
|---|---|---|
| `profession` | `VillagerProfession` | `None` |
| `level` | `i32` | 1 |
| `trades` | `Vec<VillagerTrade>` | [] |
| `restock_timer` | `i32` | 0 |
| `gossip` | `Vec<VillagerGossip>` | [] |

---

## 3. Spawn Conditions by Entity — VERIFIED

### 3.1 Overworld Monsters

| Entity | Light Level | Block Below | Biome Restrictions | Pack Size |
|---|---|---|---|---|
| Zombie | ≤ 7 | Solid opaque | Not mushroom, not ocean | 1-4 |
| Creeper | ≤ 7 | Solid opaque | Not mushroom, not ocean | 1-4 |
| Skeleton | ≤ 7 | Solid opaque | Not mushroom, not ocean | 1-4 |
| Spider | ≤ 7 | Solid opaque | Not mushroom, not ocean | 1-4 |
| Enderman | ≤ 7 | Solid opaque | End, rare overworld | 1-4 |
| Slime | ≤ 7 | Solid opaque | Swamp (night), slime chunks | 1-4 |

### 3.2 Overworld Creatures

| Entity | Light Level | Block Below | Biome Restrictions | Pack Size |
|---|---|---|---|---|
| Pig | ≥ 9 | Grass | Plains, forest, taiga | 4 |
| Cow | ≥ 9 | Grass | Plains, forest, taiga | 4 |
| Sheep | ≥ 9 | Grass | Plains, forest, taiga | 4 |
| Chicken | ≥ 9 | Grass | Plains, forest, taiga | 4 |

### 3.3 Ambient

| Entity | Light Level | Block Below | Biome Restrictions | Pack Size |
|---|---|---|---|---|
| Bat | Any (dark caves) | Air (flying) | Caves below Y=63 | 8 |

### 3.4 Water

| Entity | Light Level | Block Below | Biome Restrictions | Pack Size |
|---|---|---|---|---|
| Squid | ≤ 7 | Water | Ocean, river | 4 |

---

## 4. Entity NBT Format (Save/Load) — VERIFIED

Evidence: `Minecraft.World/Entity.cpp:1000-1500`, `Minecraft.World/TileEntity.cpp:200-400`

### 4.1 Base Entity NBT (All Entities)

```nbt
{
  "id": "minecraft:zombie",        // EntityType namespaced ID
  "UUID": [int, int, int, int],    // 128-bit UUID (4 ints)
  "Pos": [double, double, double], // X, Y, Z
  "Motion": [double, double, double],
  "Rotation": [float, float],      // yaw, pitch
  "FallDistance": float,
  "Fire": short,                   // Fire ticks remaining
  "Air": short,                    // Air ticks remaining
  "OnGround": byte,                // 0 or 1
  "Health": float,
  "Attributes": [...],             // Attribute modifiers
  "Tags": [...],                   // String tags
}
```

### 4.2 Mob-Specific NBT Extensions

**Monster (additional):**
```nbt
{
  "AttackTarget": int,             // Entity ID
  "CanBreakDoors": byte,           // Zombie only
  "ConversionTime": int,           // Zombie villager cure
}
```

**Animal (additional):**
```nbt
{
  "Age": int,                      // Negative = baby
  "InLove": byte,
  "LoveTime": int,
}
```

**Villager (additional):**
```nbt
{
  "VillagerData": {
    "profession": "minecraft:farmer",
    "level": 1,
    "type": "minecraft:plains"
  },
  "Offers": {
    "Recipes": [...]
  },
  "Gossips": [...],
  "RestocksToday": int,
}
```

### 4.3 MobSpawnerTileEntity NBT

```nbt
{
  "id": "minecraft:mob_spawner",
  "x": int, "y": int, "z": int,
  "Delay": short,                  // Current spawn delay
  "MinSpawnDelay": short,          // Default 200
  "MaxSpawnDelay": short,          // Default 800
  "SpawnCount": short,             // Default 4
  "MaxNearbyEntities": short,      // Default 6
  "RequiredPlayerRange": short,    // Default 16
  "SpawnRange": short,             // Default 4
  "EntityId": "minecraft:pig",     // Legacy fallback
  "SpawnData": { ... },            // Next entity to spawn (compound)
  "SpawnPotentials": [             // Weighted variants
    {
      "Weight": int,
      "Entity": { "id": "minecraft:zombie", ... },
      "NBT": { ... }               // Applied to spawned entity
    }
  ],
  "Spin": float                    // Client animation
}
```

---

## 5. MCLRE Implementation Mapping

| LCE Class | MCLRE Crate | MCLRE Type |
|---|---|---|
| `Entity` | `sim` | `Entity` (entity.rs) |
| `Mob` | `sim` | `MobEntity` |
| `Monster` | `sim` | `MonsterEntity` |
| `Animal` | `sim` | `AnimalEntity` |
| `Villager` | `sim` | `VillagerEntity` |
| `Creeper` | `sim` | `CreeperEntity` |
| `Enderman` | `sim` | `EndermanEntity` |
| `Skeleton` | `sim` | `SkeletonEntity` |
| `Spider` | `sim` | `SpiderEntity` |
| `Zombie` | `sim` | `ZombieEntity` |
| `EntityType` | `core` | `EntityType::from_str()` |
| `MobCategory` | `sim` | `MobCategory` enum |
| `MobSpawnerTileEntity` | `world` | `MobSpawnerTileEntity` |

---

## 6. Determinism Notes

Per SPEC §6:
- Entity UUIDs generated deterministically from world seed + entity counter
- Spawn positions use `GameRandom` in fixed call order
- AI/navigation uses `GameRandom` for pathfinding tie-breaking
- No `rand` crate in gameplay crates

---

## 7. Reference Files

| File | Description |
|---|---|
| `reference/lce-141217/Minecraft.World/Entity.h` | Base entity definition |
| `reference/lce-141217/Minecraft.World/Entity.cpp` | Base entity implementation |
| `reference/lce-141217/Minecraft.World/Mob.h/cpp` | Mob base class |
| `reference/lce-141217/Minecraft.World/Monster.h/cpp` | Monster base class |
| `reference/lce-141217/Minecraft.World/Animal.h/cpp` | Animal base class |
| `reference/lce-141217/Minecraft.World/Villager.h/cpp` | Villager implementation |
| `reference/lce-141217/Minecraft.World/EntityType.h` | Entity type registry |
| `reference/lce-141217/Minecraft.World/Biome.cpp` | Biome spawn tables |
| `reference/lce-141217/Minecraft.World/MobSpawner.cpp/h` | Natural spawning logic |
| `reference/lce-141217/Minecraft.World/BaseMobSpawner.cpp/h` | Spawner tile entity logic |
| `reference/lce-141217/Minecraft.World/MobSpawnerTileEntity.cpp/h` | Spawner NBT persistence |

---

## 8. Discrepancies Logged

See `docs/reference/discrepancies.md` for any known deviations from LCE behavior.