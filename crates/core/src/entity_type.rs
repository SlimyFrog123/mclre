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
    /// The player entity.
    Player = 0,
    /// Chicken (passive mob).
    Chicken = 1,
    /// Cow (passive mob).
    Cow = 2,
    /// Pig (passive mob).
    Pig = 3,
    /// Sheep (passive mob).
    Sheep = 4,
    /// Wolf (neutral mob).
    Wolf = 5,
    /// Villager (passive mob).
    Villager = 6,
    /// Mooshroom (passive mob).
    Mooshroom = 7,
    /// Squid (passive mob).
    Squid = 8,
    /// Bat (passive mob).
    Bat = 9,

    // Monsters
    /// Zombie (hostile mob).
    Zombie = 10,
    /// Creeper (hostile mob).
    Creeper = 11,
    /// Skeleton (hostile mob).
    Skeleton = 12,
    /// Spider (hostile mob).
    Spider = 13,
    /// Zombie Pigman (neutral mob).
    ZombiePigman = 14,
    /// Slime (hostile mob).
    Slime = 15,
    /// Enderman (neutral mob).
    Enderman = 16,
    /// Silverfish (hostile mob).
    Silverfish = 17,
    /// Cave Spider (hostile mob).
    CaveSpider = 18,
    /// Ghast (hostile mob).
    Ghast = 19,
    /// Magma Cube (hostile mob).
    MagmaCube = 20,
    /// Blaze (hostile mob).
    Blaze = 21,
    /// Wither Skeleton (hostile mob).
    WitherSkeleton = 22,
    /// Witch (hostile mob).
    Witch = 23,

    // Boss
    /// Ender Dragon (boss mob).
    EnderDragon = 24,
    /// Wither (boss mob).
    Wither = 25,

    // Projectiles
    /// Arrow projectile.
    Arrow = 50,
    /// Snowball projectile.
    Snowball = 51,
    /// Fireball projectile.
    Fireball = 52,
    /// Ender Pearl projectile.
    EnderPearl = 53,
    /// Egg projectile.
    Egg = 54,
    /// Eye of Ender projectile.
    EyeOfEnder = 55,
    /// Potion projectile.
    Potion = 56,
    /// Experience Bottle projectile.
    ExperienceBottle = 57,
    /// Firework Rocket projectile.
    FireworkRocket = 58,

    // Vehicles
    /// Boat vehicle.
    Boat = 60,
    /// Minecart vehicle.
    Minecart = 61,
    /// Chest Minecart vehicle.
    ChestMinecart = 62,
    /// Furnace Minecart vehicle.
    FurnaceMinecart = 63,
    /// TNT Minecart vehicle.
    TNTMinecart = 64,
    /// Hopper Minecart vehicle.
    HopperMinecart = 65,

    // Other
    /// Item entity (dropped item).
    ItemEntity = 70,
    /// Experience Orb entity.
    ExperienceOrb = 71,
    /// Lightning Bolt entity.
    LightningBolt = 72,
    /// Falling Block entity.
    FallingBlock = 73,
    /// Armor Stand entity.
    ArmorStand = 74,
    /// End Crystal entity.
    EndCrystal = 75,
    /// Leash Knot entity.
    LeashKnot = 76,
    /// Painting entity.
    Painting = 77,
    /// Item Frame entity.
    ItemFrame = 78,
}

impl EntityType {
    // Player dimensions (matching LCE reference)
    const PLAYER_WIDTH: f32 = 0.6;
    const PLAYER_HEIGHT: f32 = 1.8;
    const PLAYER_EYE_HEIGHT: f32 = 1.62;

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

    /// Try to create an EntityType from a numeric ID (matching LCE reference).
    /// Returns None if the ID is not recognized.
    pub fn from_u32(id: u32) -> Option<Self> {
        match id {
            0 => Some(EntityType::Player),
            1 => Some(EntityType::Chicken),
            2 => Some(EntityType::Cow),
            3 => Some(EntityType::Pig),
            4 => Some(EntityType::Sheep),
            5 => Some(EntityType::Wolf),
            6 => Some(EntityType::Villager),
            7 => Some(EntityType::Mooshroom),
            8 => Some(EntityType::Squid),
            9 => Some(EntityType::Bat),
            10 => Some(EntityType::Zombie),
            11 => Some(EntityType::Creeper),
            12 => Some(EntityType::Skeleton),
            13 => Some(EntityType::Spider),
            14 => Some(EntityType::ZombiePigman),
            15 => Some(EntityType::Slime),
            16 => Some(EntityType::Enderman),
            17 => Some(EntityType::Silverfish),
            18 => Some(EntityType::CaveSpider),
            19 => Some(EntityType::Ghast),
            20 => Some(EntityType::MagmaCube),
            21 => Some(EntityType::Blaze),
            22 => Some(EntityType::WitherSkeleton),
            23 => Some(EntityType::Witch),
            24 => Some(EntityType::EnderDragon),
            25 => Some(EntityType::Wither),
            50 => Some(EntityType::Arrow),
            51 => Some(EntityType::Snowball),
            52 => Some(EntityType::Fireball),
            53 => Some(EntityType::EnderPearl),
            54 => Some(EntityType::Egg),
            55 => Some(EntityType::EyeOfEnder),
            56 => Some(EntityType::Potion),
            57 => Some(EntityType::ExperienceBottle),
            58 => Some(EntityType::FireworkRocket),
            60 => Some(EntityType::Boat),
            61 => Some(EntityType::Minecart),
            62 => Some(EntityType::ChestMinecart),
            63 => Some(EntityType::FurnaceMinecart),
            64 => Some(EntityType::TNTMinecart),
            65 => Some(EntityType::HopperMinecart),
            70 => Some(EntityType::ItemEntity),
            71 => Some(EntityType::ExperienceOrb),
            72 => Some(EntityType::LightningBolt),
            73 => Some(EntityType::FallingBlock),
            74 => Some(EntityType::ArmorStand),
            75 => Some(EntityType::EndCrystal),
            76 => Some(EntityType::LeashKnot),
            77 => Some(EntityType::Painting),
            78 => Some(EntityType::ItemFrame),
            _ => None,
        }
    }

    /// Get the collision width of this entity type
    pub fn get_width(self) -> f32 {
        match self {
            EntityType::Player => Self::PLAYER_WIDTH,
            EntityType::Chicken => 0.4,
            EntityType::Cow | EntityType::Pig | EntityType::Sheep => 0.9,
            EntityType::Spider => 1.4,
            EntityType::Ghast => 4.0,
            EntityType::WitherSkeleton => 0.7,
            // All other entity types have width 0.6
            EntityType::Wolf
            | EntityType::Villager
            | EntityType::Zombie
            | EntityType::Creeper
            | EntityType::Skeleton
            | EntityType::Enderman
            | EntityType::Blaze
            | EntityType::Witch
            | EntityType::Slime
            | EntityType::MagmaCube
            | EntityType::Squid
            | EntityType::ZombiePigman
            | EntityType::Silverfish
            | EntityType::CaveSpider
            | EntityType::EnderDragon
            | EntityType::Wither
            | EntityType::Arrow
            | EntityType::Snowball
            | EntityType::Fireball
            | EntityType::EnderPearl
            | EntityType::Egg
            | EntityType::EyeOfEnder
            | EntityType::Potion
            | EntityType::ExperienceBottle
            | EntityType::FireworkRocket
            | EntityType::Boat
            | EntityType::Minecart
            | EntityType::ChestMinecart
            | EntityType::FurnaceMinecart
            | EntityType::TNTMinecart
            | EntityType::HopperMinecart
            | EntityType::ItemEntity
            | EntityType::ExperienceOrb
            | EntityType::LightningBolt
            | EntityType::FallingBlock
            | EntityType::ArmorStand
            | EntityType::EndCrystal
            | EntityType::LeashKnot
            | EntityType::Painting
            | EntityType::ItemFrame
            | EntityType::Mooshroom
            | EntityType::Bat => 0.6,
        }
    }

    /// Get the collision height of this entity type
    pub fn get_height(self) -> f32 {
        match self {
            EntityType::Player => Self::PLAYER_HEIGHT,
            EntityType::Chicken => 0.7,
            EntityType::Cow | EntityType::Mooshroom => 1.4,
            EntityType::Pig | EntityType::Spider => 0.9,
            EntityType::Sheep => 1.3,
            EntityType::Wolf => 0.85,
            EntityType::Villager | EntityType::Zombie | EntityType::Witch => 1.95,
            EntityType::Creeper => 1.7,
            EntityType::Skeleton => 1.99,
            EntityType::Enderman => 2.9,
            EntityType::Ghast => 4.0,
            EntityType::Slime | EntityType::MagmaCube => 0.6,
            EntityType::WitherSkeleton => 2.4,
            // All remaining entity types have height 1.8 (including Blaze)
            EntityType::Blaze
            | EntityType::Bat
            | EntityType::Squid
            | EntityType::ZombiePigman
            | EntityType::Silverfish
            | EntityType::CaveSpider
            | EntityType::EnderDragon
            | EntityType::Wither
            | EntityType::Arrow
            | EntityType::Snowball
            | EntityType::Fireball
            | EntityType::EnderPearl
            | EntityType::Egg
            | EntityType::EyeOfEnder
            | EntityType::Potion
            | EntityType::ExperienceBottle
            | EntityType::FireworkRocket
            | EntityType::Boat
            | EntityType::Minecart
            | EntityType::ChestMinecart
            | EntityType::FurnaceMinecart
            | EntityType::TNTMinecart
            | EntityType::HopperMinecart
            | EntityType::ItemEntity
            | EntityType::ExperienceOrb
            | EntityType::LightningBolt
            | EntityType::FallingBlock
            | EntityType::ArmorStand
            | EntityType::EndCrystal
            | EntityType::LeashKnot
            | EntityType::Painting
            | EntityType::ItemFrame => 1.8,
        }
    }

    /// Get the eye height of this entity type
    pub fn get_eye_height(self) -> f32 {
        match self {
            EntityType::Player => Self::PLAYER_EYE_HEIGHT,
            EntityType::Cow => 1.05,
            EntityType::Pig | EntityType::Spider => 0.63,
            EntityType::Sheep => 0.91,
            EntityType::Wolf => 0.59,
            EntityType::Creeper => 1.445,
            EntityType::Enderman => 2.55,
            EntityType::Ghast => 2.6,
            EntityType::Blaze | EntityType::WitherSkeleton => 1.26,
            // All entity types with eye height 0.42
            EntityType::Chicken | EntityType::Slime | EntityType::MagmaCube => 0.42,
            // All entity types with eye height 1.62
            EntityType::Villager
            | EntityType::Zombie
            | EntityType::Skeleton
            | EntityType::Witch
            | EntityType::Bat
            | EntityType::Squid
            | EntityType::ZombiePigman
            | EntityType::Silverfish
            | EntityType::CaveSpider
            | EntityType::EnderDragon
            | EntityType::Wither
            | EntityType::Arrow
            | EntityType::Snowball
            | EntityType::Fireball
            | EntityType::EnderPearl
            | EntityType::Egg
            | EntityType::EyeOfEnder
            | EntityType::Potion
            | EntityType::ExperienceBottle
            | EntityType::FireworkRocket
            | EntityType::Boat
            | EntityType::Minecart
            | EntityType::ChestMinecart
            | EntityType::FurnaceMinecart
            | EntityType::TNTMinecart
            | EntityType::HopperMinecart
            | EntityType::ItemEntity
            | EntityType::ExperienceOrb
            | EntityType::LightningBolt
            | EntityType::FallingBlock
            | EntityType::ArmorStand
            | EntityType::EndCrystal
            | EntityType::LeashKnot
            | EntityType::Painting
            | EntityType::ItemFrame
            | EntityType::Mooshroom => 1.62,
        }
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

    /// Compute the axis-aligned bounding box for this entity type at the given position.
    /// The box is centered horizontally on the position, with the bottom at the position's Y.
    /// This matches the LCE reference's entity bounding box construction.
    pub fn bounding_box_at(self, position: crate::mth::Vec3<f64>) -> crate::mth::AABB<f64> {
        let width = f64::from(self.get_width());
        let height = f64::from(self.get_height());
        let half_width = width / 2.0;
        let min =
            crate::mth::Vec3::new(position.x - half_width, position.y, position.z - half_width);
        let max = crate::mth::Vec3::new(
            position.x + half_width,
            position.y + height,
            position.z + half_width,
        );
        crate::mth::AABB::new(min, max)
    }

    /// Get the identifier for this entity type (namespace:path format).
    ///
    /// # Panics
    /// This function will panic if the `Identifier::new` constructor fails,
    /// which should never happen for the hardcoded valid entity type names.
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

impl std::str::FromStr for EntityType {
    type Err = ();

    /// Parse an EntityType from a string identifier.
    /// Accepts both "minecraft:zombie" and "zombie" formats.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        // Strip "minecraft:" prefix if present
        let name = s.strip_prefix("minecraft:").unwrap_or(s);

        // Match against known entity types
        Ok(match name {
            "player" => EntityType::Player,
            "chicken" => EntityType::Chicken,
            "cow" => EntityType::Cow,
            "pig" => EntityType::Pig,
            "sheep" => EntityType::Sheep,
            "wolf" => EntityType::Wolf,
            "villager" => EntityType::Villager,
            "mooshroom" => EntityType::Mooshroom,
            "squid" => EntityType::Squid,
            "bat" => EntityType::Bat,
            "zombie" => EntityType::Zombie,
            "creeper" => EntityType::Creeper,
            "skeleton" => EntityType::Skeleton,
            "spider" => EntityType::Spider,
            "zombie_pigman" | "zombified_piglin" => EntityType::ZombiePigman,
            "slime" => EntityType::Slime,
            "enderman" => EntityType::Enderman,
            "silverfish" => EntityType::Silverfish,
            "cave_spider" => EntityType::CaveSpider,
            "ghast" => EntityType::Ghast,
            "magma_cube" => EntityType::MagmaCube,
            "blaze" => EntityType::Blaze,
            "wither_skeleton" => EntityType::WitherSkeleton,
            "witch" => EntityType::Witch,
            "ender_dragon" => EntityType::EnderDragon,
            "wither" => EntityType::Wither,
            "arrow" => EntityType::Arrow,
            "snowball" => EntityType::Snowball,
            "fireball" => EntityType::Fireball,
            "ender_pearl" => EntityType::EnderPearl,
            "egg" => EntityType::Egg,
            "potion" => EntityType::Potion,
            "experience_bottle" => EntityType::ExperienceBottle,
            "firework_rocket" => EntityType::FireworkRocket,
            "boat" => EntityType::Boat,
            "minecart" => EntityType::Minecart,
            "chest_minecart" => EntityType::ChestMinecart,
            "furnace_minecart" => EntityType::FurnaceMinecart,
            "tnt_minecart" => EntityType::TNTMinecart,
            "hopper_minecart" => EntityType::HopperMinecart,
            "item" => EntityType::ItemEntity,
            "experience_orb" => EntityType::ExperienceOrb,
            "lightning_bolt" => EntityType::LightningBolt,
            "falling_block" => EntityType::FallingBlock,
            "armor_stand" => EntityType::ArmorStand,
            "end_crystal" => EntityType::EndCrystal,
            "leash_knot" => EntityType::LeashKnot,
            "painting" => EntityType::Painting,
            "item_frame" => EntityType::ItemFrame,
            _ => return Err(()),
        })
    }
}
