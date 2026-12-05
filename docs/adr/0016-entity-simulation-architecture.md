# 0016. Entity Simulation Architecture

- **Status:** Accepted
- **Date:** 2026-12-04
- **Deciders:** Project Owner

## Context

The current entity simulation has several architectural problems:

1. **Entity collection disappears during AI ticks**: `run_ai_impl()` uses `std::mem::take()` to extract all entities from `SimLevel.entities`, leaving it empty during the tick. AI goals like `NearestAttackableTargetGoal` and `HurtByTargetGoal` query `SimLevel` for other entities but find nothing.

2. **Players are not visible to mob AI**: Players are stored in Bevy ECS as `SimPlayer` components, while mobs query `SimLevel.entities` (which only contains `MobEntity`). There is no synchronization between these two storage systems.

3. **GoalSelector lifecycle issues**: The goal arbitration logic needs a correctness audit for priority handling, control flag conflicts, and goal start/stop/continue behavior.

4. **Target acquisition problems**: `NearestAttackableTargetGoal` searches twice (in `can_use()` and `start()`) with potential inconsistency. `HurtByTargetGoal` doesn't properly track attackers from damage sources.

5. **Duplicated tick implementations**: Both `tick()` and `tick_with_world()` exist on `MobEntity` and `GoalSelector`, creating maintenance burden and potential drift.

## Options considered

### Option 1: Minimal fixes to existing structure
- Keep `std::mem::take()` pattern but add entity snapshots
- Add player entities to `SimLevel.entities` alongside mobs
- Patch GoalSelector logic

### Option 2: Entity tick context with read-only access
- Create a dedicated `EntityTickContext` that provides read-only access to other entities during a tick
- Players exposed through the same context
- Deferred commands for structural changes (add/remove entities)

### Option 3: Bevy ECS for all entities (including mobs)
- Move mob entities into Bevy ECS alongside players
- Use ECS queries for entity iteration and AI
- Significant refactoring, changes architecture

### Option 4: Hybrid with entity view snapshot
- Maintain single authoritative `Vec<MobEntity>` in `SimLevel`
- During tick, create immutable snapshot/view for queries
- Process structural changes through a command queue
- Minimal changes to existing patterns

## Decision

**Option 4: Hybrid with entity view snapshot and command queue**

This approach:
- Preserves the existing `Vec<MobEntity>` as the single source of truth
- Adds an `EntityTickContext` that provides read-only access to all entities (including player snapshots) during the tick
- Uses a deferred command queue for entity creation/removal
- Keeps players in Bevy ECS but exposes snapshots through the context
- Consolidates `tick()` and `tick_with_world()` into a single implementation
- Requires minimal refactoring while fixing the core visibility and lifecycle issues

## Consequences

### Positive
- Entities can see each other during AI ticks
- Players are visible to hostile mob targeting
- Safe entity addition/removal during ticks
- Deterministic iteration order preserved
- No unsafe code introduced
- Clear separation between read phase and write phase of entity tick

### Negative
- Slight increase in memory during tick (entity snapshot)
- Command queue adds indirection for entity creation/removal
- Requires updating all AI goals to use the context API

### When to revisit
- If performance measurements show the snapshot/command queue overhead is significant
- If Bevy ECS migration (Option 3) becomes viable for the full simulation
- If the command queue becomes a bottleneck for entity-dense scenarios