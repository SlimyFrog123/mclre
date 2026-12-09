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
| RemoveEntityPacket | (varies) | Entity removal/despawn | `RemoveEntityPacket.h` (cpp snapshot) |

---

## Packet Details

### AddMobPacket (0x24) - Primary Mob Spawn
**Reference**: `AddMobPacket.h/cpp`

| Field | Type | Description |
|-------|------|-------------|
| id | i16 | Entity ID (short in standard worlds) |
| type | u8 | Entity type ID (matches `EntityIO::getId`) |
| x, y, z | i32/i16 | Position × 32 (fixed-point, 1/32 block) |
| yRot | i8 | Yaw rotation (0-255 = 0-360°) |
| xRot | i8 | Pitch rotation (0-255 = 0-360°) |
| yHeadRot | i8 | Head yaw rotation |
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
| yRot, xRot | i8 | 0-255 = 0-360° |

#### PosRot (0x33) - Position + Rotation
| Field | Type |
|-------|------|
| id | i16 |
| xa, ya, za | i8 |
| yRot, xRot | i8 |

**Delta Encoding**: Position deltas are `(new_pos - old_pos) * 32`, clamped to i8 range (-128 to 127). If delta exceeds range, TeleportEntityPacket must be used instead.

### TeleportEntityPacket (0x34) - Absolute Position
| Field | Type | Description |
|-------|------|-------------|
| id | i16 | Entity ID |
| x, y, z | i32 | Position × 32 |
| yRot, xRot | u8 | Rotation (0-255) |

Used when relative delta exceeds i8 range or for correction.

### SetEntityMotionPacket (0x28) - Velocity
| Field | Type | Description |
|-------|------|-------------|
| id | i16 | Entity ID |
| xa, ya, za | i32 | Velocity × 8000 (double precision) |

### EntityEventPacket (0x38) - Status Events
| Field | Type |
|-------|------|
| entityId | i32 |
| eventId | u8 |

**Known Event IDs** (from EntityStatus enum in current protocol):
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
| Field | Type |
|-------|------|
| id | i32 |
| metadata | SynchedEntityData (packed) |

Metadata entries: index (u8), type (u8), value (variant). Terminator: 0xFF.

### RemoveEntityPacket
| Field | Type |
|-------|------|
| entityId | i32 |

---

## Entity ID & UUID Semantics

- **Network Entity ID (i16/i32)**: Session-scoped, assigned sequentially by server. Used in all movement packets.
- **Entity UUID**: Persistent identity for players and some entities. Sent in spawn packets.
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
| AddEntityPacket | `SpawnEntity` | ✅ Defined |
| AddPlayerPacket | `SpawnPlayer` | ✅ Defined |
| AddMobPacket | `SpawnLivingEntity` | ✅ Defined |
| AddExperienceOrbPacket | `SpawnExperienceOrb` | ✅ Defined |
| AnimatePacket | `EntityAnimationPacket` | ✅ Defined |
| EntityEventPacket | `EntityStatusPacket` | ✅ Defined |
| MoveEntityPacket::Pos | `EntityRelativeMove` | ✅ Defined |
| MoveEntityPacket::Rot | `EntityLook` | ✅ Defined |
| MoveEntityPacket::PosRot | `EntityLookAndRelativeMove` | ✅ Defined |
| TeleportEntityPacket | `EntityTeleport` | ✅ Defined |
| SetEntityMotionPacket | `EntityVelocity` | ❌ Missing |
| SetEntityDataPacket | `EntityMetadata` | ✅ Defined (partial) |
| RemoveEntityPacket | `RemoveEntity` | ✅ Defined |

---

## Discrepancies & TODOs

1. **EntityVelocity packet missing** - Need to add `EntityVelocity` with i32 velocity × 8000
2. **EntityMetadata encoding incomplete** - Full SynchedEntityData encoding needed
3. **Entity ID width** - LCE uses i16 for entity ID in movement packets; MCLRE uses i32
4. **Coordinate precision** - LCE uses ×32 fixed-point; MCLRE uses f64/f32 internally
5. **Velocity clamping** - LCE clamps to ±3.9 × 8000
6. **Packet invalidation** - LCE supports `canBeInvalidated` for movement packets

---

## Reference Citations

- `AddMobPacket.h/cpp` - Primary mob spawn
- `MoveEntityPacket.h/cpp` - Relative movement (Pos, Rot, PosRot)
- `TeleportEntityPacket.h/cpp` - Absolute teleport
- `SetEntityMotionPacket.h/cpp` - Velocity
- `EntityEventPacket.h` - Status events
- `SetEntityDataPacket.h/cpp` - Metadata
- `RemoveEntityPacket.h` (cpp snapshot) - Despawn
- `SynchedEntityData.h/cpp` - Metadata system
- `EntityIO.h/cpp` - Entity type ID mapping
