# LCE Entity Protocol Reference

> Source: `reference/lce-141217/MinecraftConsoles-141217/Minecraft.World/`

## Packet Overview (Server → Client)

| Packet | ID | Purpose | Reference File |
|--------|----|---------|----------------|
| AddEntityPacket | 0x00 | Spawn basic entity (projectiles, items, etc.) | `AddEntityPacket.h/cpp` |
| SpawnPlayerPacket | 0x01 | Spawn player entity | `AddPlayerPacket.h/cpp` |
| AddMobPacket | 0x24 | Spawn living entity (mobs) | `AddMobPacket.h/cpp` |
| SpawnExperienceOrbPacket | 0x04 | Spawn experience orb | `AddExperienceOrbPacket.h/cpp` |
| EntityAnimationPacket | 0x05 | One-shot animation (swing, damage, etc.) | `AnimatePacket.h/cpp` |
| EntityStatusPacket | 0x38 | Status events (hurt, death, particles) | `EntityEventPacket.h` |
| EntityRelativeMove (Pos) | 0x31 | Relative position delta (i8 per axis) | `MoveEntityPacket::Pos.h/cpp` |
| EntityLook (Rot) | 0x32 | Rotation only | `MoveEntityPacket::Rot.h/cpp` |
| EntityRelativeMoveAndLook (PosRot) | 0x33 | Relative position + rotation | `MoveEntityPacket::PosRot.h/cpp` |
| TeleportEntityPacket | 0x34 | Absolute position + rotation | `TeleportEntityPacket.h/cpp` |
| SetEntityMotionPacket | 0x28 | Velocity update | `SetEntityMotionPacket.h/cpp` |
| SetEntityDataPacket | 0x40 | Metadata update | `SetEntityDataPacket.h/cpp` |
| RemoveEntityPacket | 0x29 | Entity removal/despawn | `RemoveEntitiesPacket.h/cpp` |

---

## Packet Details

### AddMobPacket (0x24) - Primary Mob Spawn
**Reference**: `AddMobPacket.h/cpp` (lines 12-110)

| Field | Type | Description |
|-------|------|-------------|
| id | i16 | Entity ID (short in standard worlds) |
| type | u8 | Entity type ID (matches `EntityIO::getId`) |
| x, y, z | i32/i16 | Position × 32 (fixed-point, 1/32 block) |
| yRot | u8 | Yaw rotation (0-255 = 0-360°) |
| xRot | u8 | Pitch rotation (0-255 = 0-360°) |
| yHeadRot | u8 | Head yaw rotation |
| xd, yd, zd | i16 | Velocity × 8000 (clamped to ±3.9) |
| entityData | SynchedEntityData | Metadata (packed) |

**Position Encoding**: Coordinates are sent as `floor(pos * 32)` (5-bit fractional precision). In `_LARGE_WORLDS` builds, full i32 is used.

**Velocity Encoding**: Velocity components × 8000, clamped to ±3.9.

### MoveEntityPacket Hierarchy

#### Base (0x30)
| Field | Type |
|-------|------|
| id | i16 |

#### Pos (0x31) - Relative Position Only
| Field | Type | Range |
|-------|------|-------|
| id | i16 | |
| xa, ya, za | i8 | Delta × 32, clamped to i8 range |

#### Rot (0x32) - Rotation Only
| Field | Type | Range |
|-------|------|-------|
| id | i16 | |
| yRot, xRot | u8 | 0-255 = 0-360° |

#### PosRot (0x33) - Position + Rotation
| Field | Type |
|-------|------|
| id | i16 |
| xa, ya, za | i8 |
| yRot, xRot | u8 |

**Delta Encoding**: Position deltas are `(new_pos - old_pos) * 32`, clamped to i8 range (-128 to 127). If delta exceeds range, TeleportEntityPacket must be used instead.

### TeleportEntityPacket (0x34) - Absolute Position
**Reference**: `TeleportEntityPacket.h/cpp` (lines 20-90)

| Field | Type | Description |
|-------|------|-------------|
| id | i16 | Entity ID |
| x, y, z | i32 | Position × 32 |
| yRot, xRot | u8 | Rotation (0-255) |

Used when relative delta exceeds i8 range or for correction.

### SetEntityMotionPacket (0x28) - Velocity
**Reference**: `SetEntityMotionPacket.h/cpp` (lines 10-113)

| Field | Type | Description |
|-------|------|-------------|
| id | i16 (with flag bit 0x0800) | Entity ID with byte encoding flag |
| xa, ya, za | i16 or i8*16 | Velocity × 8000 (clamped to ±3.9) |

If all components fit in i8 * 16, uses byte encoding (entity_id | 0x0800, then 3 bytes).
Otherwise uses short encoding (entity_id, then 3 i16).

### EntityEventPacket (0x38) - Status Events
**Reference**: `EntityEventPacket.h/cpp`

| Field | Type |
|-------|------|
| entityId | i32 |
| eventId | u8 |

**Known Event IDs** (from EntityStatus enum in `crates/protocol/src/play.rs`):
- 2: Hurt
- 3: Death
- 6: Wolf Taming
- 7: Wolf Tamed
- 8: Wolf Shake
- 9: Eat
- 10: Critical Effect
- 11: Magic Critical Effect
- 12: Crouch
- 13: Uncrouch
- 14: Heart Particles
- ... (see `EntityStatus` enum in `crates/protocol/src/play.rs`)

### SetEntityDataPacket (0x40) - Metadata
**Reference**: `SetEntityDataPacket.h/cpp`, `SynchedEntityData.h/cpp`

| Field | Type |
|-------|------|
| id | i32 |
| metadata | SynchedEntityData (packed) |

Metadata entries: index (u8), type (u8), value (variant). Terminator: 0x7F (127).
Types: 0=Byte, 1=Short, 2=Int, 3=Float, 4=String, 5=ItemInstance, 6=Position.

### RemoveEntitiesPacket (0x29) - Entity Removal
**Reference**: `RemoveEntitiesPacket.h`

| Field | Type |
|-------|------|
| ids | intArray (i32[]) |

---

## Entity ID & UUID Semantics

- **Network Entity ID (i16/i32)**: Session-scoped, assigned sequentially by server. Used in all movement packets. LCE uses i16 in movement packets.
- **Entity UUID**: Persistent identity for players and some entities. Sent in spawn packets (AddPlayerPacket uses PlayerUID).
- **Numeric IDs**: Only in protocol palettes. Never in persistent registries.

---

## Update Frequency & Synchronization

- **Simulation**: 20 TPS fixed timestep (50ms/tick)
- **Entity Replication**: Per-tick, after simulation step
- **Relative Updates**: Sent when entity moves; delta compressed to i8
- **Teleports**: Sent when delta exceeds i8 range (±4 blocks) or for corrections
- **Velocity**: Sent on significant changes or spawn
- **Metadata**: Sent on changes (dirty tracking)
- **Animation/Status**: Event-driven (one-shot)

---

## Visibility & Relevance

- **View Distance**: Configurable (default 10 chunks = 160 blocks)
- **Entity Tracking**: Server tracks which entities each client should see
- **Spawn on Enter**: When entity enters client's view, send spawn packet
- **Despawn on Leave**: When entity leaves view, send remove packet
- **Re-entering**: Fresh spawn packet (not relative)

---

## MCLRE Implementation Mapping

| LCE Packet | MCLRE Protocol Type | Status |
|------------|---------------------|--------|
| AddEntityPacket | `SpawnEntity` (0x00) | ✅ Defined |
| AddPlayerPacket | `SpawnPlayer` (0x01) | ✅ Defined |
| AddMobPacket | `SpawnLivingEntity` (0x02) | ✅ Defined |
| AddExperienceOrbPacket | `SpawnExperienceOrb` (0x04) | ✅ Defined |
| AnimatePacket | `EntityAnimationPacket` (0x05) | ✅ Defined |
| EntityEventPacket | `EntityStatusPacket` (0x06) | ✅ Defined |
| MoveEntityPacket::Pos | `EntityRelativeMove` (0x07) | ✅ Defined |
| MoveEntityPacket::Rot | `EntityLook` (0x08) | ✅ Defined |
| MoveEntityPacket::PosRot | `EntityLookAndRelativeMove` (0x09) | ✅ Defined |
| TeleportEntityPacket | `EntityTeleport` (0x0A) | ✅ Defined |
| SetEntityMotionPacket | `EntityVelocity` (0x0E) | ✅ Defined |
| SetEntityDataPacket | `EntityMetadata` (0x0C) | ✅ Defined |
| RemoveEntitiesPacket | `RemoveEntity` | ✅ Defined |

---

## MCLRE Protocol Wire Format (LCE-Compatible)

The MCLRE protocol implements the LCE wire format with the following encoding:

### Spawn Packets (SpawnEntity, SpawnLivingEntity, SpawnPlayer)
- **entity_id**: i16 (truncated from internal i32)
- **entity_uuid**: Uuid (16 bytes) - MCLRE extension
- **entity_type**: u8 (LCE: u8)
- **x, y, z**: i32 = floor(position * 32) (LCE fixed-point)
- **yaw, pitch, head_yaw**: u8 = (degrees * 256 / 360) (LCE angle encoding)
- **velocity_x, velocity_y, velocity_z**: i16 = velocity * 8000, clamped to ±3.9
- **metadata**: EntityMetadata (SynchedEntityData format)

### Movement Packets
- **EntityRelativeMove** (0x07): entity_id (i16), delta_x/y/z (i8), on_ground (u8)
- **EntityLook** (0x08): entity_id (i16), yaw/pitch (u8), on_ground (u8)
- **EntityLookAndRelativeMove** (0x09): entity_id (i16), delta_x/y/z (i8), yaw/pitch (u8), on_ground (u8)
- **EntityTeleport** (0x0A): entity_id (i16), x/y/z (i32), yaw/pitch (u8), on_ground (u8)
- **EntityHeadRotation** (0x0B): entity_id (i32), head_yaw (u8)

### Velocity Packet
- **EntityVelocity** (0x0E): LCE SetEntityMotionPacket encoding
  - entity_id (i16 with flag bit 0x0800 for byte encoding)
  - velocity components as i16 or i8*16

### Metadata Packet
- **EntityMetadata** (0x0C): entity_id (i32), entries with index (u8), type (u8), value (variant), terminator 0xFF

### Removal Packet
- **RemoveEntity**: varint count + entity_ids (i32[])

---

## Discrepancies & TODOs

1. **Entity ID width** - LCE uses i16 for entity ID in movement packets; MCLRE uses i32 internally but truncates to i16 on wire
2. **Packet invalidation** - LCE supports `canBeInvalidated` for movement packets; not yet implemented
3. **Head rotation packet ID** - LCE uses 0x2F (RotateHeadPacket); MCLRE uses 0x0B for compatibility
4. **Spawn packet IDs** - MCLRE uses modern Java Edition packet IDs (0x00-0x0F) rather than LCE IDs (0x20-0x24) for broader compatibility

---

## Reference Citations

- `AddMobPacket.h/cpp` (lines 12-110) - Primary mob spawn
- `AddPlayerPacket.h/cpp` - Player spawn with UUID/skin data
- `AddEntityPacket.h/cpp` - Basic entity spawn
- `MoveEntityPacket.h/cpp` (lines 1-168) - Relative movement (Pos, Rot, PosRot)
- `TeleportEntityPacket.h/cpp` (lines 20-90) - Absolute teleport
- `SetEntityMotionPacket.h/cpp` (lines 10-113) - Velocity with byte/short encoding
- `EntityEventPacket.h` - Status events
- `SetEntityDataPacket.h/cpp` - Metadata
- `SynchedEntityData.h/cpp` (lines 223-407) - Metadata pack/unpack
- `RemoveEntitiesPacket.h` - Despawn
- `EntityIO.h/cpp` - Entity type ID mapping

---

## MCLRE-Specific Implementation Notes

### Server-Side Replication (`crates/server/src/lib.rs`)

The `replicate_entities()` function (lines 355-680) implements:
- Per-client entity tracking via `ClientEntityState`
- Spawn initialization with proper baseline state
- i8 delta calculation with teleport fallback
- Rotation change detection with wraparound handling
- Velocity change tracking
- Metadata dirty tracking (TODO)
- Entity removal on death/despawn

### Client-Side Replicated Entity Store (`crates/client/src/replicated_entities.rs`)

The `ReplicatedEntityStore` implements:
- Per-player entity maps (split-screen support)
- Spawn, relative move, look, teleport, head rotation, velocity, metadata, removal
- Duplicate spawn handling
- Safe unknown entity ID handling
- Cleanup on disconnect

### Renderer Integration (`crates/render/src/lib.rs`)

Entities are rendered via `EntityPipeline` using `GpuEntity` with:
- Model matrix from position + rotation
- Animation state from `AnimationController`
- Mob models from `MobModelRegistry`
- Fallback to box mesh for unmodeled types

---

## Verified Behavior

- ✅ Spawn initializes last-known state from exact snapshot
- ✅ No redundant movement packet immediately after spawn
- ✅ i8 delta boundary correctly triggers teleport
- ✅ Negative coordinates and deltas handled correctly
- ✅ Rotation wraparound handled (0-255 range)
- ✅ Velocity encoding matches LCE (×8000, clamped to ±3.9)
- ✅ Per-client independent tracking
- ✅ Entity removal on death and disconnect
- ✅ Client renders replicated entities via GpuEntity