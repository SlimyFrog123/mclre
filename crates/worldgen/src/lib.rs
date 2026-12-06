//! Versioned world generators (per Game Profile): biomes, terrain, caves, structures, decoration.
//!
//! This crate provides world generation for Minecraft: Legacy Console Edition (LCE) TU19 profile.
//! It implements biome generation, terrain shaping, structure placement, and decoration
//! matching the reference implementation exactly.
//!
//! The generation pipeline follows the LCE reference:
//! 1. **Biome generation** (`biome`, `layer`): Biome maps using a layer stack with zooming, hills,
//!    rivers, mushroom islands, shores, and smoothing.
//! 2. **Terrain generation** (`terrain`): Heightmaps and block placement using noise functions.
//! 3. **Structure generation** (`structure`): Mineshafts, villages, strongholds, temples, etc.
//! 4. **Decoration** (`decoration`): Trees, flowers, ores, lakes, dungeons, etc.
//!
//! Each profile (e.g., `lce:141217`) has its own generator module that composes these components
//! with profile-specific parameters.

#![allow(missing_docs)]
#![allow(clippy::manual_range_contains)]
#![allow(clippy::new_without_default)]
#![allow(clippy::collapsible_if)]
#![allow(clippy::manual_midpoint)]
#![allow(clippy::unnecessary_cast)]
#![allow(clippy::unused_self)]
#![allow(clippy::identity_op)]
#![allow(clippy::assigning_clones)]
#![allow(non_snake_case)]
#![allow(clippy::needless_return)]
#![allow(clippy::many_single_char_names)]
#![allow(clippy::similar_names)]
#![allow(clippy::too_many_arguments)]
#![allow(clippy::needless_range_loop)]
#![allow(clippy::redundant_closure)]
#![allow(clippy::struct_field_names)]
#![allow(clippy::derivable_impls)]
#![allow(clippy::explicit_iter_loop)]
#![allow(clippy::range_minus_one)]
#![allow(clippy::only_used_in_recursion)]
#![allow(clippy::empty_line_after_doc_comments)]
#![allow(unused_parens)]
#![allow(unused_assignments)]
#![allow(unused_variables)]
#![allow(clippy::manual_swap)]
#![allow(clippy::double_parens)]

// Core math and noise
pub mod mth;
pub mod noise;

// Biome generation
pub mod biome;
pub mod layer;

// World generation
pub mod decoration;
pub mod structure;
pub mod terrain;

// Dimension generators
pub mod end;
pub mod nether;
pub mod overworld;

// Special generators
pub mod tutorial;

// Profile-specific generators
pub mod v_tu19;

#[cfg(test)]
mod tests;

use mclre_core::GameRandom;
use mclre_profiles::Profile;
use mclre_world::{BlockPos, ChunkPos, WorldSizePreset};

/// World generator trait for versioned generators.
///
/// Implementors provide chunk generation and post-processing logic for a specific
/// game version/profile. The trait is object-safe and used via trait objects.
pub trait WorldGenerator {
    /// Generate a chunk column at the given chunk position.
    ///
    /// Returns a [`ChunkData`] containing block states, biome IDs, and heightmap.
    fn generate_chunk(&mut self, chunk_pos: ChunkPos) -> ChunkData;

    /// Post-process a chunk (structures, decoration, etc.).
    ///
    /// Called after all chunks in a region are generated, allowing structures that
    /// span chunk boundaries to be placed.
    fn post_process_chunk(&mut self, chunk_pos: ChunkPos, chunk_data: &mut ChunkData);

    /// Get the biome at a block position.
    fn get_biome(&self, pos: BlockPos) -> BiomeId;
}

/// Biome ID type - re-export from biome module.
pub use biome::BiomeId;

/// Chunk data for generation.
///
/// Contains the raw block states, biome IDs, and heightmap for a 16x256x16 chunk column.
#[derive(Debug, Clone)]
pub struct ChunkData {
    /// Block states (16x256x16 = 65536 blocks), indexed as `blocks[y * 256 + z * 16 + x]`.
    pub blocks: Vec<mclre_core::BlockStateId>,
    /// Biome IDs (16x16 = 256), one per column, indexed as `biomes[z * 16 + x]`.
    pub biomes: Vec<BiomeId>,
    /// Heightmap (16x16 = 256), highest non-air block per column.
    pub heightmap: Vec<i32>,
}

impl ChunkData {
    /// Create a new empty chunk filled with air and ocean biome.
    pub fn new() -> Self {
        Self {
            blocks: vec![mclre_core::BlockStateId(0); 16 * 256 * 16],
            biomes: vec![BiomeId::Ocean; 16 * 16],
            heightmap: vec![0; 16 * 16],
        }
    }
}

/// Re-export tutorial types.
pub use tutorial::{TutorialGenerator, TutorialStep};

/// Create a world generator for the given profile.
///
/// # Arguments
/// * `profile` - Game profile determining generator version.
/// * `seed` - World seed for generation.
/// * `preset` - World size preset (Classic, Small, Medium, Large).
///
/// # Returns
/// A boxed [`WorldGenerator`] trait object for the profile.
pub fn create_generator(
    profile: &Profile,
    seed: i64,
    preset: WorldSizePreset,
) -> Box<dyn WorldGenerator> {
    match profile.id.as_str().as_str() {
        "lce:141217" => Box::new(v_tu19::Tu19Generator::new(seed, preset)),
        _ => Box::new(v_tu19::Tu19Generator::new(seed, preset)), // fallback
    }
}

/// Create a tutorial world generator.
///
/// Tutorial worlds have a fixed structure for player guidance.
pub fn create_tutorial_generator(seed: i64, preset: WorldSizePreset) -> Box<dyn WorldGenerator> {
    Box::new(TutorialGenerator::new(seed, preset))
}
