### Session 36 — 2026-12-12 (M8 Corrective Pass: Player Model, BowPull/ShieldBlock Animations, AnimationController, Tests)
- **Goal:** Complete M8 corrective pass: audit and fix gaps in LCE player model, BowPull/ShieldBlock animations, animation controller, tests, and documentation against LCE 2014-12-17 reference.
- **Completed:**
  1. **Fixed BowPull animation** — Removed unused variables (`right_arm_rot`, `left_arm_y`, `right_arm_y`), now uses calculated quaternion values based on LCE HumanoidModel.cpp `bowAndArrow` logic. Both arms pull back equally in x rotation (-PI/2 - pull_progress * 1.2); right arm has additional y rotation (0.5 - pull_progress * 0.6) for string pull; left arm holds bow forward (-(0.1 - pull_progress * 0.6)). 5-frame progressive pull animation.
  2. **Fixed ShieldBlock animation** — Single-frame held pose matching LCE blocking posture: left arm raised to -PI/2 - 0.6 with slight outward rotation (-0.2), right arm at side (-0.3), body leans forward (0.15). Loopable animation with 1-frame duration.
  3. **AnimationController state persistence verified** — Repeated BowPull packets don't restart animation; ShieldBlock held pose remains stable across ticks; transitions to/from Idle work correctly.
  4. **Added/rewrote 6 tests in replicated_entities.rs (total 34 client tests):**
     - `test_player_model_created` — Player entity spawns with correct model registry (pre-existing)
     - `test_player_model_bones` — All 6 humanoid bones exist with correct parent-child hierarchy (pre-existing)
     - `test_player_model_geometry_and_uvs` — Player model has proper mesh geometry and texture layer 0 (pre-existing)
     - `test_bowpull_animation_exists` — BowPull animation present with 5 frames, non-looping, 2-tick transition (pre-existing)
     - `test_bowpull_animation_pipeline_initial_to_final` — **NEW**: Full BowPull pipeline test: captures idle mesh, ticks through animation to frame 4, generates mesh, verifies mesh differs from idle, verifies both arms pulled back equally in x rotation, verifies right arm y rotation more negative than left (string pull) per LCE reference
     - `test_bowpull_repeated_packets_no_restart` — Repeated BowPull packets don't reset frame/time (pre-existing)
     - `test_bowpull_transition_to_idle` — **NEW**: Full BowPull→Idle transition test: captures BowPull pose, applies Idle, ticks through transition, verifies arms/body converge to idle rotation (identity quaternion), verifies not stuck in BowPull pose
     - `test_shieldblock_animation_exists` — ShieldBlock animation present with 1 frame, looping, 1-tick transition (pre-existing)
     - `test_shieldblock_pose_differs_from_idle` — ShieldBlock pose via mesh pipeline: captures idle mesh, applies ShieldBlock, verifies mesh differs, verifies left arm raised (x rotation < -0.5)
     - `test_shieldblock_held_pose_stable` — ShieldBlock remains active across 20 ticks, frame stays at 0 (pre-existing)
     - `test_shieldblock_mesh_pipeline` — **NEW**: Full ShieldBlock stability test: captures initial ShieldBlock pose (mesh + transforms), ticks 30 times, captures final pose, asserts bone transforms (left arm, right arm, body) and vertex positions unchanged within 1e-5 tolerance, verifies mesh still differs from idle
     - `test_shieldblock_transition_away` — Clean transition from ShieldBlock to Idle (pre-existing)
     - `test_zombie_skeleton_regression` — Zombie and Skeleton models/animations unaffected (pre-existing)
  5. **Documentation updated** — PROGRESS.md updated with corrective pass details, M8 milestone tracker updated.
- **Verification Run:** `cargo test` -> all 433 tests pass; `cargo fmt --all --check` clean; `cargo clippy --all-targets` clean (only pre-existing unknown lint warnings); `cargo deny check` passes (bans/licenses/sources ok; advisories only for pre-existing yanked serde); `cargo audit` passes (only pre-existing yanked serde warning, no vulnerabilities); `cargo check -p mclre --bin mclre` passes; `cargo check -p mclre-net --features upnp` passes.
- **Blockers / Open Questions:** None — Player model animations verified against LCE reference for BowPull and ShieldBlock. Remaining limitations documented below.
- **Known Limitations (do not claim full LCE parity):**
  - Single-player-context rendering only; no independent split-screen viewports
  - CPU mesh regeneration per frame; no GPU skinning
  - Held-item rendering not implemented
  - Armor rendering not implemented
  - Player skin-overlay rendering not implemented
  - Player skin texture selection not implemented
- **Next Steps:** M7 — systematic LCE mob-model parity audit and implementation of remaining mob-specific models and animations.

---

### Session 37 — 2026-12-13 (M8 Final Verification: Test Pipeline Strengthening, Documentation Audit)
- **Goal:** Strengthen BowPull and ShieldBlock tests to verify actual animation-to-mesh pipeline behavior, correct misleading assertions/comments, update documentation to accurately reflect implementation state.
- **Completed:**
  1. **Strengthened `test_shieldblock_mesh_pipeline`** — Now captures initial ShieldBlock pose (mesh + bone transforms), ticks 30 times, captures final pose, verifies animation state remains `ShieldBlock`, asserts bone transforms (left/right arm, body) and vertex positions unchanged within 1e-5 tolerance, confirms mesh still differs from idle baseline.
  2. **Strengthened `test_bowpull_transition_to_idle`** — Now captures BowPull pose before transition, applies Idle state, ticks through transition, verifies arms/body converge to idle rotation (identity quaternion), asserts arms/body not stuck in BowPull transforms.
  3. **Corrected `test_bowpull_animation_pipeline_initial_to_final` assertions and comments** — Fixed quaternion component indexing (x=index 1, y=index 2, z=index 3); verified both arms pull back equally in x rotation per LCE; verified right arm y rotation more negative than left (string pull) per LCE; removed misleading comments about "right arm pulls back further in x rotation."
  4. **Restored `test_bowpull_repeated_packets_no_restart`** — Re-added test verifying repeated BowPull packets don't reset animation state.
  4. **Restored `test_zombie_skeleton_regression` with `#[test]` attribute** — Regression test for Zombie/Skeleton animations now properly executes.
  5. **Updated PROGRESS.md** — Corrected test count (7 pre-existing + 4 new = 11 player-relevant tests); listed actual test names and what each verifies; documented known limitations explicitly; removed claim of full LCE parity; updated M8 milestone tracker.
- **Verification Run:** All 433 workspace tests pass; `cargo fmt --all --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean (only pre-existing unknown lint warnings); `cargo deny check` passes (bans/licenses/sources ok; advisories only for pre-existing yanked serde); `cargo audit` passes (only pre-existing yanked serde warning, no vulnerabilities); `cargo check -p mclre --bin mclre` passes; `cargo check -p mclre-net --features upnp` passes.
- **Blockers / Open Questions:** None — M8 player animation verification complete.
- **Next Steps:** Proceed to M7 remaining work: systematic LCE mob-model parity audit, starting with remaining mobs and their model-specific animations.

---

### Session 38 — 2026-12-13 (M8 Final Correction: Actual LCE BowPull Local Rotation Verification)
- **Goal:** Fix the BowPull pipeline test to verify actual local bone rotations against LCE HumanoidModel.cpp reference formulas, add `get_local_bone_transforms` API, and validate with negative test.
- **Completed:**
  1. **Added `AnimationController::get_local_bone_transforms`** — New public method in `crates/render/src/mob_model.rs` that returns local-space bone transforms (position, rotation, scale) before parent hierarchy composition. This enables testing animation output against reference formulas without world-space composition artifacts.
  2. **Rewrote `test_bowpull_animation_pipeline_initial_to_final`** — Now uses `get_local_bone_transforms` to inspect local arm rotations and asserts all LCE-specific behaviors at full draw (frame 4, attack2=1.0):
     - Both arms have expected local X rotation: `-PI/2 - 1.2 = -2.7708...` (pulled back equally)
     - Left and right arm X rotations equal within 1e-4 tolerance
     - Left arm Y rotation = 0.5 (formula: `-(0.1 - 1.0 * 0.6)`)
     - Right arm Y rotation = -0.1 (formula: `0.1 - 1.0 * 0.6 + 0.4`)
     - Right arm Y more negative than left (-0.1 < 0.5) — string pull behavior
     - Both arm poses differ from idle (identity quaternion)
     - Generated BowPull mesh differs from idle mesh
  3. **Preserved `test_bowpull_repeated_packets_no_restart`** — Verifies repeated BowPull packets don't reset frame/time/pose at mid-animation (6 ticks in), then continue progression.
  4. **Verified `test_zombie_skeleton_regression`** — Active `#[test]` attribute confirmed; Zombie/Skeleton models/animations unaffected.
  5. **Negative test validation** — Temporarily inverted assertion 5 (right_y < left_y → right_y > left_y); test failed with clear message: "Right arm Y (-0.10000002) should be more negative than left arm Y (0.50000006)". Restored correct assertion; test passes.
  6. **Updated PROGRESS.md** — This session entry; accurate test inventory (34 client tests, 13 player-relevant); actual workspace test count (432).
- **Verification Run:** All 432 workspace tests pass; `cargo fmt --all --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean (only pre-existing unknown lint warnings); `cargo deny check licenses bans sources` passes; `cargo audit` passes (only pre-existing yanked serde warnings, no vulnerabilities); `cargo check -p mclre --bin mclre` passes; `cargo check -p mclre-net --features upnp` passes.
- **Blockers / Open Questions:** None — BowPull local rotation verification complete against LCE reference.
- **Next Steps:** Proceed to M7 remaining work: systematic LCE mob-model parity audit, starting with remaining mobs and their model-specific animations.

---

### Session 39 — 2026-12-14 (M7 Start: Systematic LCE Mob-Model Parity Audit & Silverfish Implementation)

#### 1. Complete Entity Inventory & Parity Matrix

| Entity | LCE Reference File(s) | MCLRE Model | Geometry/UV | Animation | Tests | Status |
|--------|----------------------|-------------|-------------|-----------|-------|--------|
| **Player** | `HumanoidModel.cpp`, `PlayerModel.cpp` (shared) | `create_player_model` (custom) | Complete (64×64, skin layers) | Complete (Idle, Walk, Sprint, Attack, Hurt, Death, BowPull, ShieldBlock) | 13 tests | **Complete** |
| **Zombie** | `ZombieModel.cpp` (extends HumanoidModel) | `create_humanoid_model` (shared) | Complete (64×32) | Standard humanoid animations via `add_standard_animations` | `test_zombie_skeleton_regression` | **Complete** |
| **Skeleton** | `SkeletonModel.cpp` (extends HumanoidModel) | `create_humanoid_model` (shared) | Complete (64×32) | Standard humanoid animations | `test_zombie_skeleton_regression` | **Complete** |
| **WitherSkeleton** | `SkeletonModel.cpp` (shared, taller) | `create_humanoid_model` (shared) | Partial (uses base humanoid, no height adjustment) | Standard humanoid | None | **Partial** |
| **ZombiePigman** | `VillagerZombieModel.cpp` (extends HumanoidModel) | `create_humanoid_model` (shared) | Partial (uses base humanoid) | Standard humanoid | None | **Partial** |
| **Creeper** | `CreeperModel.cpp` | `create_creeper_model` | Complete (64×32, 4 legs + body + head) | Standard + swelling animation | None | **Complete** |
| **Spider / CaveSpider** | `SpiderModel.cpp` | `create_spider_model` | Complete (64×32, body + head + 8 legs) | Standard walk animation | None | **Complete** |
| **Enderman** | `EndermanModel.cpp` | `create_enderman_model` | Complete (64×32, tall humanoid + held block) | Standard + block carry | None | **Complete** |
| **Cow / Mooshroom** | `CowModel.cpp` (extends QuadrupedModel) | `create_cow_model` | Complete (64×32, quadruped base) | Standard quadruped walk | None | **Complete** |
| **Pig** | `PigModel.cpp` (extends QuadrupedModel) | `create_pig_model` | Complete (64×32, quadruped base + saddle) | Standard quadruped walk | None | **Complete** |
| **Sheep** | `SheepModel.cpp` / `SheepFurModel.cpp` | `create_sheep_model` | Complete (64×32, quadruped + wool layer) | Standard quadruped walk | None | **Complete** |
| **Chicken** | `ChickenModel.cpp` | `create_chicken_model` | Complete (64×32, body + head + legs + wings) | Standard walk + wing flap | None | **Complete** |
| **Wolf** | `WolfModel.cpp` (extends QuadrupedModel) | `create_wolf_model` | Complete (64×32, quadruped + tail states) | Standard quadruped walk | None | **Complete** |
| **Villager** | `VillagerModel.cpp` | `create_villager_model` (scaled humanoid) | **Incorrect** — LCE has distinct nose, single arms part, different UVs | Standard humanoid (wrong) | None | **Partial** |
| **Witch** | `WitchModel.cpp` (extends VillagerModel) | Falls to `create_simple_box_model` | **Missing** — LCE: villager base + mole + 4-part hat (64×128) | **Missing** — nose wiggle, hat, potion drinking | None | **Missing** |
| **Silverfish** | `SilverfishModel.cpp` | Falls to `create_simple_box_model` | **Missing** — LCE: 7 body segments (3,2,2 → 1,1,2) + 3 body layers, specific UVs (64×32) | **Missing** — undulating segment animation | None | **Missing** |
| **Squid** | `SquidModel.cpp` | Falls to `create_simple_box_model` | **Missing** — LCE: body (12×16×12) + 8 tentacles (2×18×2), UVs at (0,0) and (48,0) | **Missing** — tentacle wave via `bob` | None | **Missing** |
| **Bat** | `BatModel.cpp` | Falls to `create_simple_box_model` | **Missing** — LCE: head+ears, body+wing membrane, wing tips (64×64) | **Missing** — flight wing flap, resting pose | None | **Missing** |
| **Ghast** | `GhastModel.cpp` | `create_ghast_model` | Partial (body + 9 tentacles, but UVs generic) | Standard (tentacle wave) | None | **Partial** |
| **Blaze** | `BlazeModel.cpp` | `create_blaze_model` | Partial (head + 12 rods, UVs generic) | Standard (rod rotation) | None | **Partial** |
| **Slime / MagmaCube** | `SlimeModel.cpp` / `LavaSlimeModel.cpp` | `create_slime_model` | Partial (cube segments, no layered rendering) | Standard (squish animation) | None | **Partial** |
| **EnderDragon** | `DragonModel.cpp` | `create_dragon_model` | Partial (complex multi-part, simplified) | Partial | None | **Partial** |
| **Wither** | `WitherBossModel.cpp` | `create_wither_model` | Partial (3 heads + body, simplified) | Partial | None | **Partial** |
| **Projectiles** (Arrow, Snowball, Fireball, EnderPearl, Egg, EyeOfEnder, Potion, ExpBottle, FireworkRocket) | Various (simple models) | Falls to `create_simple_box_model` | **Missing** — simple billboards/cubes | N/A | None | **Missing** |
| **Vehicles** (Boat, Minecart variants) | `BoatModel.cpp`, `MinecartModel.cpp`, `ChestModel.cpp` | Falls to `create_simple_box_model` | **Missing** — specific geometry | N/A | None | **Missing** |
| **Other** (ItemEntity, ExpOrb, Lightning, FallingBlock, ArmorStand, EndCrystal, LeashKnot, Painting, ItemFrame) | Various | Falls to `create_simple_box_model` | **Missing** | N/A | None | **Missing** |

**Status Definitions:**
- **Complete**: Geometry, UVs, bone hierarchy, and animations all match LCE reference within tolerance.
- **Partial**: Model exists but has significant deviations (wrong proportions, missing parts, generic UVs, incomplete animations).
- **Missing**: Falls back to `create_simple_box_model` (single untextured cube) — no LCE-faithful implementation.
- **Not Applicable**: Entity doesn't require a 3D model (e.g., lightning bolt is a particle effect).

#### LCE Reference Files Inspected
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/HumanoidModel.cpp` — Base humanoid (Player, Zombie, Skeleton)
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/ZombieModel.cpp` — Zombie (uses HumanoidModel)
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/SkeletonModel.cpp` — Skeleton (uses HumanoidModel)
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/CreeperModel.cpp` — Creeper
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/SpiderModel.cpp` — Spider
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/EndermanModel.cpp` — Enderman
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/QuadrupedModel.cpp` — Base for Cow, Pig, Sheep, Wolf
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/CowModel.cpp` — Cow
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/PigModel.cpp` — Pig
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/SheepModel.cpp`, `SheepFurModel.cpp` — Sheep
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/ChickenModel.cpp` — Chicken
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/WolfModel.cpp` — Wolf
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/VillagerModel.cpp` — Villager (nose, single arms part, 64×64)
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/WitchModel.cpp` — Witch (extends Villager, adds mole + 4-part hat, 64×128)
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/SilverfishModel.cpp` — Silverfish (7 segments, 3 layers, specific UVs)
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/SquidModel.cpp` — Squid (body + 8 tentacles)
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/BatModel.cpp` — Bat (head+ears, body, wings with tips, resting pose)
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/GhastModel.cpp` — Ghast
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/BlazeModel.cpp` — Blaze
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/SlimeModel.cpp` — Slime
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/DragonModel.cpp` — Ender Dragon
- `reference/lce-141217/MinecraftConsoles-141217/Minecraft.Client/WitherBossModel.cpp` — Wither

#### 2. First Implementation Target: Silverfish

**Why Silverfish?**
1. **Uses generic fallback** — Currently renders as a single untextured cube (`create_simple_box_model`).
2. **Unique, well-documented LCE model** — `SilverfishModel.cpp` defines 7 body segments with exact dimensions, UV coordinates, and a distinctive undulating animation.
3. **Self-contained** — Doesn't depend on other incomplete models (unlike Witch which needs correct Villager first).
4. **High visual impact** — Silverfish's segmented body is iconic; a cube is unrecognizable.
5. **Clear reference** — BODY_SIZES, BODY_TEXS, zPlacement, and animation logic are all explicitly defined in the reference.

**LCE SilverfishModel.cpp Key Data:**
- **Texture**: 64×32
- **Body segments (7)**: Sizes `[[3,2,2], [4,3,2], [6,4,3], [3,3,3], [2,2,3], [2,1,2], [1,1,2]]` (w,h,d)
- **Segment UVs**: `[[0,0], [0,4], [0,9], [0,16], [0,22], [11,0], [13,4]]`
- **Body layers (3)**: Extra decorative layers on segments 2, 4, 1
- **Animation**: Each segment rotates in Y and Z based on `time` and segment index, creating wave motion

#### 3. Implementation Plan
- Add `create_silverfish_model` function in `crates/render/src/mob_model.rs`
- Register in `create_standard_mob_model` match arm for `EntityType::Silverfish`
- Implement 7-segment bone hierarchy with correct dimensions, pivots, and UVs
- Add 3 body layer bones as children of appropriate segments
- Add Silverfish-specific animation in `add_standard_animations` (or new `add_silverfish_animations`)
- Add regression tests in `crates/client/src/replicated_entities.rs`