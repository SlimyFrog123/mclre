//! Entity type identifiers for mobs and entities.
//! 
//! These are shared between worldgen (for biome spawn data) and sim (for entity logic).
//! Using a minimal representation here to avoid depending on the full sim crate.

use crate::identifier::Identifier;
use std::fmt;

/// Entity type identifier for mobs and entities.
/// Matches LCE reference entity IDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum EntityType {
    // Living entities (mobs)
    Player = 0,
    Chicken = 1,
    Cow = 2,
    Pig = 3,
    Sheep = 4,
    Wolf = 5,
    Villager = 6,
    Mooshroom = 7,
    Squid = 8,
    Bat = 9,

    // Monsters
    Zombie = 10,
    Creeper = 11,
    Skeleton = 12,
    Spider = 13,
    ZombiePigman = 14,
    Slime = 15,
    Enderman = 16,
    Silverfish = 17,
    CaveSpider = 18,
    Ghast = 19,
    MagmaCube = 20,
    Blaze = 21,
    WitherSkeleton = 22,
    Witch = 23,

    // Boss
    EnderDragon = 24,
    Wither = 25,

    // Projectiles
    Arrow = 50,
    Snowball = 51,
    Fireball = 52,
    EnderPearl = 53,
    Egg = 54,
    EyeOfEnder = 55,
    Potion = 56,
    ExperienceBottle = 57,
    FireworkRocket = 58,

    // Vehicles
    Boat = 60,
    Minecart = 61,
    ChestMinecart = 62,
    FurnaceMinecart = 63,
    TNTMinecart = 64,
    HopperMinecart = 65,

    // Other
    ItemEntity = 70,
    ExperienceOrb = 71,
    LightningBolt = 72,
    FallingBlock = 73,
    ArmorStand = 74,
    EndCrystal = 75,
    LeashKnot = 76,
    Painting = 77,
    ItemFrame = 78,
}

impl EntityType {
    /// Check if this entity type is a mob (living entity that can move and act)
    pub fn is_mob(self) -> bool {
        matches!(
            self,
            EntityType::Chicken
                | EntityType::Cow
                | EntityType::Pig
                | EntityType::Sheep
                | EntityType::Wolf
                | EntityType::Villager
                | EntityType::Mooshroom
                | EntityType::Squid
                | EntityType::Bat
                | EntityType::Zombie
                | EntityType::Creeper
                | EntityType::Skeleton
                | EntityType::Spider
                | EntityType::ZombiePigman
                | EntityType::Slime
                | EntityType::Enderman
                | EntityType::Silverfish
                | EntityType::CaveSpider
                | EntityType::Ghast
                | EntityType::MagmaCube
                | EntityType::Blaze
                | EntityType::WitherSkeleton
                | EntityType::Witch
                | EntityType::EnderDragon
                | EntityType::Wither
        )
    }

    /// Check if this entity type is a monster (hostile mob)
    pub fn is_monster(self) -> bool {
        matches!(
            self,
            EntityType::Zombie
                | EntityType::Creeper
                | EntityType::Skeleton
                | EntityType::Spider
                | EntityType::ZombiePigman
                | EntityType::Slime
                | EntityType::Enderman
                | EntityType::Silverfish
                | EntityType::CaveSpider
                | EntityType::Ghast
                | EntityType::MagmaCube
                | EntityType::Blaze
                | EntityType::WitherSkeleton
                | EntityType::Witch
                | EntityType::EnderDragon
                | EntityType::Wither
        )
    }

    /// Check if this entity type is an animal (passive mob)
    pub fn is_animal(self) -> bool {
        matches!(
            self,
            EntityType::Chicken
                | EntityType::Cow
                | EntityType::Pig
                | EntityType::Sheep
                | EntityType::Wolf
                | EntityType::Mooshroom
                | EntityType::Squid
                | EntityType::Bat
        )
    }

    /// Get the identifier for this entity type (namespace:path format)
    pub fn identifier(self) -> Identifier {
        let name = match self {
            EntityType::Player => "player",
            EntityType::Chicken => "chicken",
            EntityType::Cow => "cow",
            EntityType::Pig => "pig",
            EntityType::Sheep => "sheep",
            EntityType::Wolf => "wolf",
            EntityType::Villager => "villager",
            EntityType::Mooshroom => "mooshroom",
            EntityType::Squid => "squid",
            EntityType::Bat => "bat",
            EntityType::Zombie => "zombie",
            EntityType::Creeper => "creeper",
            EntityType::Skeleton => "skeleton",
            EntityType::Spider => "spider",
            EntityType::ZombiePigman => "zombie_pigman",
            EntityType::Slime => "slime",
            EntityType::Enderman => "enderman",
            EntityType::Silverfish => "silverfish",
            EntityType::CaveSpider => "cave_spider",
            EntityType::Ghast => "ghast",
            EntityType::MagmaCube => "magma_cube",
            EntityType::Blaze => "blaze",
            EntityType::WitherSkeleton => "wither_skeleton",
            EntityType::Witch => "witch",
            EntityType::EnderDragon => "ender_dragon",
            EntityType::Wither => "wither",
            EntityType::Arrow => "arrow",
            EntityType::Snowball => "snowball",
            EntityType::Fireball => "fireball",
            EntityType::EnderPearl => "ender_pearl",
            EntityType::Egg => "egg",
            EntityType::EyeOfEnder => "eye_of_ender",
            EntityType::Potion => "potion",
            EntityType::ExperienceBottle => "experience_bottle",
            EntityType::FireworkRocket => "firework_rocket",
            EntityType::Boat => "boat",
            EntityType::Minecart => "minecart",
            EntityType::ChestMinecart => "chest_minecart",
            EntityType::FurnaceMinecart => "furnace_minecart",
            EntityType::TNTMinecart => "tnt_minecart",
            EntityType::HopperMinecart => "hopper_minecart",
            EntityType::ItemEntity => "item",
            EntityType::ExperienceOrb => "experience_orb",
            EntityType::LightningBolt => "lightning_bolt",
            EntityType::FallingBlock => "falling_block",
            EntityType::ArmorStand => "armor_stand",
            EntityType::EndCrystal => "end_crystal",
            EntityType::LeashKnot => "leash_knot",
            EntityType::Painting => "painting",
            EntityType::ItemFrame => "item_frame",
        };
        Identifier::new("minecraft", name).unwrap()
    }
}

impl fmt::Display for EntityType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.identifier())
    }
}