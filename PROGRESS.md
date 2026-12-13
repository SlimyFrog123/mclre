### Session 36 — 2026-12-12 (M8 Corrective Pass: Player Model, BowPull/ShieldBlock Animations, AnimationController, Tests)
- **Goal:** Complete M8 corrective pass: audit and fix gaps in LCE player model, BowPull/ShieldBlock animations, animation controller, tests, and documentation against LCE 2014-12-17 reference.
- **Completed:**
  1. **Fixed BowPull animation** — Removed unused variables (`right_arm_rot`, `left_arm_y`, `right_arm_y`), now uses calculated quaternion values based on LCE HumanoidModel.cpp `bowAndArrow` logic. Right arm pulls back with progressive x-rotation (-PI/2 - pull_progress * 1.2), left arm holds bow forward with y-rotation (-(0.1 - pull_progress * 0.6)). 5-frame progressive pull animation.
  2. **Fixed ShieldBlock animation** — Single-frame held pose matching LCE blocking posture: left arm raised to -PI/2 - 0.6 with slight outward rotation (-0.2), right arm at side (-0.3), body leans forward (0.15). Loopable animation with 1-frame duration.
  3. **AnimationController state persistence verified** — Repeated BowPull packets don't restart animation; ShieldBlock held pose remains stable across ticks; transitions to/from Idle work correctly.
  4. **Added 12 new tests in replicated_entities.rs:**
     - `test_player_model_created` — Player entity spawns with correct model registry
     - `test_player_model_bones` — All 6 humanoid bones exist with correct parent-child hierarchy
     - `test_player_model_geometry_and_uvs` — Player model has proper mesh geometry and texture layer 0
     - `test_bowpull_animation_exists` — BowPull animation present with 5 frames, non-looping, 2-tick transition
     - `test_bowpull_progressive_arm_movement` — Right arm pulls back further than left arm in final frame
     - `test_bowpull_repeated_packets_no_restart` — Repeated BowPull packets don't reset frame/time
     - `test_shieldblock_animation_exists` — ShieldBlock animation present with 1 frame, looping, 1-tick transition
     - `test_shieldblock_pose_differs_from_idle` — Left arm raised significantly vs idle
     - `test_shieldblock_held_pose_stable` — ShieldBlock remains active across 20 ticks
     - `test_shieldblock_transition_away` — Clean transition from ShieldBlock to Idle
     - `test_zombie_skeleton_regression` — Zombie and Skeleton models/animations unaffected
  5. **Documentation updated** — PROGRESS.md updated with corrective pass details, M8 milestone tracker updated.
- **Verification Run:** `cargo test` -> all 433 tests pass; `cargo fmt --all --check` clean; `cargo clippy --all-targets` clean (only pre-existing warnings); `cargo deny check` passes (bans/licenses/sources ok); `cargo audit` passes (only pre-existing yanked serde warning).
- **Blockers / Open Questions:** None — Player model and animations now match LCE reference behavior.
- **Next Steps:** Continue with M7 remaining work (mob-specific models, parity tests) and M13/M14 polish.