//! MCLRE core: identifiers, registries, tags, math types, reference-exact RNG,
//! NBT, errors, tick types (SPEC.md 5; PLAN.md M1).
//!
//! Implemented so far: [`identifier`], [`random`], [`mth`] (including [`Vec3`]
//! and [`AABB`]), [`registry`], [`block_state`], and [`nbt`].

pub mod block_state;
pub mod entity_type;
pub mod identifier;
pub mod mth;
pub mod nbt;
pub mod random;
pub mod registry;

pub use block_state::{
    BlockId, BlockProperties, BlockStateId, BlockStateModel, ItemId, PropertyDefinition,
    PropertyValue, StateError,
};
pub use entity_type::EntityType;
pub use identifier::{DEFAULT_NAMESPACE, Identifier, InternedStr, ParseError};
pub use mth::{AABB, Mth, Vec3};
pub use random::{CosmeticRandom, GameRandom};
pub use registry::{FrozenRegistry, Registry, RegistryError, TagEntry};
pub use world_settings::WorldCreationSettings;

mod world_settings {
    use serde::{Deserialize, Serialize};

    /// Settings for world creation from the Create World screen.
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct WorldCreationSettings {
        /// Name of the world.
        pub world_name: String,
        /// World seed (0 for random).
        pub seed: i64,
        /// Game mode: 0=Survival, 1=Creative, 2=Adventure.
        pub game_mode: usize,
        /// World type: 0=Default, 1=Superflat, 2=Large Biomes, etc.
        pub world_type: usize,
        /// Whether to generate structures (villages, temples, etc.).
        pub generate_structures: bool,
        /// Whether to spawn a bonus chest near the player.
        pub bonus_chest: bool,
        /// Whether cheats/commands are allowed.
        pub cheats_allowed: bool,
    }

    impl Default for WorldCreationSettings {
        fn default() -> Self {
            Self {
                world_name: "New World".to_string(),
                seed: 0,
                game_mode: 0,
                world_type: 0,
                generate_structures: true,
                bonus_chest: false,
                cheats_allowed: false,
            }
        }
    }
}
