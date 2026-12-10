# LCE Mob Models Reference

> Source: `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/`

## Overview

This document records the exact LCE model definitions for each mob, including model-part hierarchy, dimensions, pivot points, texture coordinates, and animation formulas. All measurements are in the LCE model coordinate system (1 unit = 1/16 block = 0.0625m).

## Model Hierarchy & Coordinate System

### LCE Model Coordinate System
- Origin at entity center, Y=0 at feet
- Model parts use local coordinates relative to parent
- Rotation in radians
- Texture coordinates in pixels (0-63 for 64x32 textures, 0-63 for 64x64)

### Texture Layout Conventions
- 64x32 textures: Standard mobs (zombie, skeleton, creeper, etc.)
- 64x64 textures: Larger mobs (enderman, ghast, etc.)
- UV coordinates reference specific pixel regions on the texture atlas

---

## 1. Humanoid Model (Base for Zombie, Skeleton, Player)

**Reference**: `HumanoidModel.h/cpp` (lines 61-126), `ZombieModel.h/cpp`, `SkeletonModel.h/cpp`

### Model Parts
| Part | Parent | Dimensions (w,h,d) | Pivot Offset | Texture UV |
|------|--------|-------------------|--------------|------------|
| Head | Body | 8×8×8 | (0, 0, 0) | (0,0) |
| Hair/Hat | Head | 8×8×8 (+0.5) | (0, 0, 0) | (32,0) |
| Body | Root | 8×12×4 | (0, 0, 0) | (16,16) |
| Arm0 (Left) | Body | 4×12×4 | (-5, 2, 0) | (40,16) |
| Arm1 (Right) | Body | 4×12×4 | (5, 2, 0) | (40,16) mirror |
| Leg0 (Left) | Body | 4×12×4 | (-1.9, 12, 0) | (0,16) |
| Leg1 (Right) | Body | 4×12×4 | (1.9, 12, 0) | (0,16) mirror |
| Ear | Head | 6×6×1 | (0, -6, -1) | (24,0) |
| Cloak | Root | 10×16×1 | (-5, 0, -1) | (0,0) |

### ZombieModel
- Inherits HumanoidModel with default texture 64×32
- Attack animation overrides arms to hold out front (see `ZombieModel.cpp` lines 18-36)

### SkeletonModel
- Inherits ZombieModel
- Overrides arms/legs to be thinner (2×12×2 arms, 2×12×2 legs)
- Arm/leg pivots adjusted: arms at (-5,2,0)/(5,2,0), legs at (-2,12,0)/(2,12,0)
- Always has `bowAndArrow=true` in setupAnim

---

## 2. CreeperModel

**Reference**: `CreeperModel.h/cpp` (lines 7-80)

### Model Parts
| Part | Parent | Dimensions (w,h,d) | Pivot Offset | Texture UV |
|------|--------|-------------------|--------------|------------|
| Head | Body | 8×8×8 | (0, 4, 0) | (0,0) |
| Hair | Head | 8×8×8 (+0.5) | (0, 4, 0) | (32,0) |
| Body | Root | 8×12×4 | (0, 4, 0) | (16,16) |
| Leg0 | Body | 4×6×4 | (-2, 16, 4) | (0,16) |
| Leg1 | Body | 4×6×4 | (2, 16, 4) | (0,16) |
| Leg2 | Body | 4×6×4 | (-2, 16, -4) | (0,16) |
| Leg3 | Body | 4×6×4 | (2, 16, -4) | (0,16) |

### Animation
- Legs use standard walk cycle with PI phase offset for diagonal pairs
- Leg0/3 in phase, Leg1/2 in opposite phase (see `CreeperModel.cpp` lines 76-79)

---

## 3. SpiderModel

**Reference**: `SpiderModel.h/cpp` (lines 6-145)

### Model Parts
| Part | Parent | Dimensions (w,h,d) | Pivot Offset | Texture UV |
|------|--------|-------------------|--------------|------------|
| Head | Body0 | 8×8×8 | (0, 15, -3) | (32,4) |
| Body0 | Root | 6×6×6 | (0, 15, 0) | (0,0) |
| Body1 | Root | 10×8×12 | (0, 15, 9) | (0,12) |
| Leg0 | Root | 16×2×2 | (-4, 15, 2) | (18,0) |
| Leg1 | Root | 16×2×2 | (4, 15, 2) | (18,0) mirror |
| Leg2 | Root | 16×2×2 | (-4, 15, 1) | (18,0) |
| Leg3 | Root | 16×2×2 | (4, 15, 1) | (18,0) mirror |
| Leg4 | Root | 16×2×2 | (-4, 15, 0) | (18,0) |
| Leg5 | Root | 16×2×2 | (4, 15, 0) | (18,0) mirror |
| Leg6 | Root | 16×2×2 | (-4, 15, -1) | (18,0) |
| Leg7 | Root | 16×2×2 | (4, 15, -1) | (18,0) mirror |

### Animation
- 8 legs with fixed base angles (zRot, yRot) for spread
- Complex walk cycle with 4-phase offset per leg pair
- Uses both cosine and absolute sine for x/z rotation components
- See `SpiderModel.cpp` lines 88-145 for exact formulas

---

## 4. QuadrupedModel (Base for Cow, Pig, Sheep, Wolf)

**Reference**: `QuadrupedModel.h/cpp` (lines 6-131)

### Base Model Parts (parameterized by legSize)
| Part | Parent | Dimensions | Pivot Offset | Texture UV |
|------|--------|------------|--------------|------------|
| Head | Root | 8×8×8 | (0, 18-legSize, -6) | (0,0) |
| Body | Root | 10×16×8 | (0, 17-legSize, 2) | (28,8) |
| Leg0 | Body | 4×legSize×4 | (-3, 24-legSize, 7) | (0,16) |
| Leg1 | Body | 4×legSize×4 | (3, 24-legSize, 7) | (0,16) mirror |
| Leg2 | Body | 4×legSize×4 | (-3, 24-legSize, -5) | (0,16) |
| Leg3 | Body | 4×legSize×4 | (3, 24-legSize, -5) | (0,16) mirror |

### Derived Models

#### CowModel (`CowModel.cpp`)
- legSize=12, grow=0
- Head: 8×8×6 at (0, 4, -8) with horns at (22,0)
- Body: 12×18×10 at (0, 5, 2) with udder at (52,0)
- Legs adjusted: x±1, z±1
- zHeadOffs += 2

#### PigModel (`PigModel.cpp`)
- legSize=6, grow=0
- Head snout: 4×3×1 at (16,16) extending to -9 Z
- yHeadOffs = 4

#### SheepModel (`SheepModel.cpp`)
- legSize=12, grow=0
- Head: 6×6×8 at (0, 6, -8)
- Body: 8×16×6 at (0, 5, 2)
- Head eating animation: headY +9, headXRot from entity state

---

## 5. ChickenModel

**Reference**: `ChickenModel.h/cpp` (lines 6-104)

### Model Parts
| Part | Parent | Dimensions | Pivot Offset | Texture UV |
|------|--------|------------|--------------|------------|
| Head | Root | 4×6×3 | (0, 15, -4) | (0,0) |
| Beak | Head | 4×2×2 | (0, 15, -4) | (14,0) |
| RedThing | Head | 2×2×2 | (0, 15, -4) | (14,4) |
| Body | Root | 6×8×6 | (0, 16, 0) | (0,9) |
| Leg0 | Body | 3×5×3 | (-2, 19, 1) | (26,0) |
| Leg1 | Body | 3×5×3 | (1, 19, 1) | (26,0) |
| Wing0 | Body | 1×4×6 | (-4, 13, 0) | (24,13) |
| Wing1 | Body | 1×4×6 | (4, 13, 0) | (24,13) mirror |

### Animation
- Wings flap with bob: wing0 zRot = +bob, wing1 zRot = -bob
- Legs use standard walk cycle
- Head/beak/redThing follow head rotation

---

## 6. WolfModel

**Reference**: `WolfModel.h/cpp` (lines 5-167)

### Model Parts
| Part | Parent | Dimensions | Pivot Offset | Texture UV |
|------|--------|------------|--------------|------------|
| Head | Root | 6×6×4 | (-1, 13.5, -7) | (0,0) + extras |
| Body | Root | 6×9×6 | (0, 14, 2) | (18,14) |
| UpperBody | Root | 8×6×7 | (-1, 14, 2) | (21,0) |
| Leg0 | Body | 2×8×2 | (-2.5, 16, 7) | (0,18) |
| Leg1 | Body | 2×8×2 | (0.5, 16, 7) | (0,18) mirror |
| Leg2 | Body | 2×8×2 | (-2.5, 16, -4) | (0,18) |
| Leg3 | Body | 2×8×2 | (0.5, 16, -4) | (0,18) mirror |
| Tail | Root | 2×8×2 | (-1, 12, 8) | (9,18) |
| UpperBody | Root | 8×6×7 | (-1, 14, -3) | (21,0) |

### Special Features
- **Sitting pose**: Completely different leg/body positions when `wolf->isSitting()`
- **Angry tail**: Tail straight (yRot=0) when angry, wags when calm
- **Head/body roll**: Complex roll angles from entity state
- **Tail wag**: Cosine-based when not angry/sitting

---

## 7. Texture UV Reference

### Standard 64×32 Texture Layout (Humanoid/Zombie/Skeleton/Creeper/ZombiePigman)
```
Head:          (0,0) to (8,8)        Hair:      (32,0) to (40,8)
Body:          (16,16) to (24,28)    Arm0:      (40,16) to (44,28)
Arm1:          (44,16) to (48,28)    Leg0:      (0,16) to (4,28)
Leg1:          (4,16) to (8,28)
```

### Creeper 64×32
```
Head: (0,0)-(8,8)     Body: (16,16)-(24,28)
Legs: (0,16)-(4,22)   All 4 legs use same region
```

### Spider 64×32
```
Head: (32,4)-(40,12)  Body0: (0,0)-(6,6)
Body1: (0,12)-(10,24) Legs: (18,0)-(34,2) each
```

### Quadruped 64×32 (Cow/Pig/Sheep)
```
Head: (0,0)-(8,8)     Body: (18,4)-(28,22) or (28,8)-(38,26)
Legs: (0,16)-(4,28)
Cow horns: (22,0)
Cow udder: (52,0)
Pig snout: (16,16)
```

### Chicken 64×32
```
Head: (0,0)-(4,6)     Beak: (14,0)-(18,2)
RedThing: (14,4)-(16,6) Body: (0,9)-(6,17)
Legs: (26,0)-(29,5)   Wings: (24,13)-(25,19)
```

### Wolf 64×32
```
Head: (0,0)-(6,6) + ears (16,14) + nose (0,10)
Body: (18,14)-(24,23) UpperBody: (21,0)-(29,6)
Legs: (0,18)-(2,26)   Tail: (9,18)-(11,26)
```

---

## 8. Animation Formulas (LCE Reference)

### Walk Cycle (time in ticks, r = speed factor, bob = body bob)
```cpp
// Standard leg walk (humanoid, quadruped, creeper)
leg0.xRot = cos(time * 0.6662) * 1.4 * r;
leg1.xRot = cos(time * 0.6662 + PI) * 1.4 * r;
leg2.xRot = cos(time * 0.6662 + PI) * 1.4 * r;
leg3.xRot = cos(time * 0.6662) * 1.4 * r;

// Spider legs (8 legs, 4-phase)
for i in 0..3:
    phase = PI * 2 * i / 4
    c = -cos(time * 0.6662 * 2 + phase) * 0.4 * r
    s = abs(sin(time * 0.6662 + phase) * 0.4 * r)
    leg[2*i].yRot += c; leg[2*i].zRot += s
    leg[2*i+1].yRot -= c; leg[2*i+1].zRot -= s
```

### Arm Swing (Humanoid)
```cpp
arm0.xRot = cos(time * 0.6662 + PI) * 2.0 * r * 0.5;
arm1.xRot = cos(time * 0.6662) * 2.0 * r * 0.5;
arm0.zRot = cos(bob * 0.09) * 0.05 + 0.05;
arm1.zRot = -cos(bob * 0.09) * 0.05 - 0.05;
arm0.xRot += sin(bob * 0.067) * 0.05;
arm1.xRot -= sin(bob * 0.067) * 0.05;
```

### Attack Animation (Zombie/Skeleton)
```cpp
attack2 = sin(attackTime * PI);
attack = sin((1 - (1-attackTime)^2) * PI);
arm0.xRot = -PI/2; arm1.xRot = -PI/2;
arm0.xRot -= attack2*1.2 - attack*0.4;
arm1.xRot -= attack2*1.2 - attack*0.4;
arm0.yRot = -(0.1 - attack2*0.6);
arm1.yRot = +(0.1 - attack2*0.6);
```

### Chicken Wings
```cpp
wing0.zRot = bob;
wing1.zRot = -bob;
```

### Wolf Tail
```cpp
// Calm: wags
tail.yRot = cos(time * 0.6662) * 1.4 * r;
// Angry: straight
tail.yRot = 0;
// Sitting: tail down
```

---

## 9. MCLRE Implementation Mapping

| LCE Model | MCLRE Implementation | Status |
|-----------|---------------------|--------|
| HumanoidModel | `create_humanoid_model()` | ❌ Wrong proportions, UVs, pivots |
| ZombieModel | Uses humanoid | ❌ Missing attack anim |
| SkeletonModel | Uses humanoid | ❌ Wrong arm/leg dimensions |
| CreeperModel | `create_creeper_model()` | ❌ Wrong leg positions, no anim |
| SpiderModel | `create_spider_model()` | ❌ Wrong leg count/positions |
| QuadrupedModel | `create_quadruped_model()` | ❌ Generic, not mob-specific |
| CowModel | Uses quadruped | ❌ Missing horns, udder, wrong size |
| PigModel | Uses quadruped | ❌ Missing snout |
| SheepModel | Uses quadruped | ❌ Missing wool body, eating anim |
| ChickenModel | `create_chicken_model()` | ❌ Missing wings, beak, red thing |
| WolfModel | Uses quadruped | ❌ Completely wrong model |

---

## 10. Required Fixes

1. **Replace all model builders** with LCE-faithful implementations
2. **Implement proper UV mapping** per face per model part
3. **Fix parent-child transform composition** in `generate_mob_mesh()`
4. **Implement actual animation frames** matching LCE formulas
5. **Connect animation state to replicated entity state**
6. **Add missing model parts** (horns, udder, snout, wings, beak, tail, ears, etc.)
7. **Fix Wolf sitting/standing, angry/calm, head/body roll**
8. **Fix Sheep head eating animation**
9. **Fix Chicken wing flapping, head/beak/redThing**
10. **Fix Creeper swelling animation** (when fuse state available)
11. **Fix Skeleton bow-holding pose**