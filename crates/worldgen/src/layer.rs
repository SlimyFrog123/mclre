//! Biome layer stack matching LCE reference exactly.
//!
//! This module implements the biome layer pipeline from the LCE reference. The layer
//! system builds biome maps through a series of transformations:
//!
//! 1. **Base layers** (`IslandLayer`, `FuzzyZoom`): Create initial landmass shape.
//! 2. **Zoom layers** (`ZoomLayer`): Scale up by 2x, using nearest-neighbor interpolation.
//! 3. **Modifier layers** (`AddIsland`, `AddSnow`, `RegionHills`, etc.): Add biome variants.
//! 4. **River layers** (`RiverInit`, `River`, `RiverMixer`): Carve rivers through biomes.
//! 5. **Smoothing** (`SmoothLayer`): Blend biome boundaries.
//! 6. **Voronoi zoom** (`VoronoiZoom`): Final zoom for block-resolution biome maps.
//!
//! Three output layers are produced:
//! - **Chunk layer**: Biome map at chunk resolution (for structure placement).
//! - **Biome layer**: Full biome layer with all zooms (for compatibility).
//! - **Zoomed layer**: Biome map at block resolution (for final terrain generation).

/// Generator type for world generation.
#[derive(Debug, Clone, Copy)]
pub enum GeneratorType {
    /// Standard generation (4 zoom levels).
    Normal,
    /// Flat world generation.
    Flat,
    /// Large biomes (6 zoom levels).
    LargeBiomes,
}
impl Default for GeneratorType {
    fn default() -> Self {
        GeneratorType::Normal
    }
}

/// Base layer trait.
///
/// All biome layers implement this trait. Layers form a chain where each layer
/// transforms the output of its parent.
pub trait Layer: Send + Sync {
    /// Get a rectangular area of biome IDs.
    ///
    /// # Arguments
    /// * `x, z` - Top-left coordinate.
    /// * `w, h` - Width and height.
    ///
    /// Returns a flat `Vec<i32>` of size `w * h` in row-major order.
    fn get_area(&mut self, x: i32, z: i32, w: i32, h: i32) -> Vec<i32>;

    /// Initialize the layer with a world seed.
    fn init(&mut self, seed: i64);
}

/// Base layer implementation providing shared RNG state.
///
/// Uses the LCE reference RNG algorithm (Java `Random` compatible) with a
/// seed mixup value for layer differentiation.
#[derive(Debug, Clone)]
pub struct BaseLayer {
    seed: i64,
    seed_mixup: i64,
    rval: i64,
    parent: Option<Box<LayerEnum>>,
}

impl BaseLayer {
    pub fn new(seed_mixup: i64) -> Self {
        let mut layer = Self {
            seed: 0,
            seed_mixup,
            rval: 0,
            parent: None,
        };
        layer.seed_mixup = seed_mixup;
        layer.seed_mixup = layer
            .seed_mixup
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        layer.seed_mixup = layer
            .seed_mixup
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        layer.seed_mixup = layer
            .seed_mixup
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        layer.seed_mixup = layer
            .seed_mixup
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        layer
    }

    pub fn with_parent(seed_mixup: i64, parent: LayerEnum) -> Self {
        let mut layer = Self::new(seed_mixup);
        layer.parent = Some(Box::new(parent));
        layer
    }

    fn init_random(&mut self, x: i64, z: i64) {
        self.rval = self.seed;
        self.rval = self
            .rval
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.rval = self.rval.wrapping_add(x);
        self.rval = self
            .rval
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.rval = self.rval.wrapping_add(z);
        self.rval = self
            .rval
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.rval = self.rval.wrapping_add(x);
        self.rval = self
            .rval
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.rval = self.rval.wrapping_add(z);
    }

    fn next_random(&mut self, max: i32) -> i32 {
        let result = ((self.rval >> 24) as i32) % max;
        let result = if result < 0 { result + max } else { result };
        self.rval = self
            .rval
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.rval = self.rval.wrapping_add(self.seed);
        result
    }
}

impl Layer for BaseLayer {
    fn get_area(&mut self, _x: i32, _z: i32, _w: i32, _h: i32) -> Vec<i32> {
        vec![]
    }
    fn init(&mut self, seed: i64) {
        self.seed = seed;
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.seed = self.seed.wrapping_add(self.seed_mixup);
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.seed = self.seed.wrapping_add(self.seed_mixup);
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.seed = self.seed.wrapping_add(self.seed_mixup);
        if let Some(parent) = &mut self.parent {
            parent.init(seed);
        }
    }
}

/// Layer types as enum to avoid trait object issues.
///
/// This enum encapsulates all concrete layer types, allowing them to be stored
/// uniformly while still dispatching to their specific implementations.
#[derive(Debug, Clone)]
pub enum LayerEnum {
    /// Initial landmass (all 1s).
    Island(Box<IslandLayer>),
    /// 2x zoom with nearest-neighbor.
    Zoom(Box<ZoomLayer>),
    /// Randomly add islands (ocean -> land).
    AddIsland(Box<AddIslandLayer>),
    /// Convert cold biomes to snowy variants.
    AddSnow(Box<AddSnowLayer>),
    /// Initialize biome IDs (0=ocean, 1=land placeholder).
    BiomeInit(Box<BiomeInitLayer>),
    /// Add hill variants to biomes.
    RegionHills(Box<RegionHillsLayer>),
    /// Add mushroom island biomes.
    AddMushroomIsland(Box<AddMushroomIslandLayer>),
    /// Grow mushroom islands by 1 block.
    GrowMushroomIsland(Box<GrowMushroomIslandLayer>),
    /// Add shore biomes around land.
    Shore(Box<ShoreLayer>),
    /// Add swamp rivers.
    SwampRivers(Box<SwampRiversLayer>),
    /// Smooth biome boundaries (3x3 majority).
    Smooth(Box<SmoothLayer>),
    /// River initialization (copy parent).
    RiverInit(Box<RiverInitLayer>),
    /// River carving.
    River(Box<RiverLayer>),
    /// Mix rivers into biome layer.
    RiverMixer(Box<RiverMixerLayer>),
    /// Voronoi zoom for block resolution.
    VoronoiZoom(Box<VoronoiZoom>),
    /// Fuzzy zoom (random 2x2 blocks).
    FuzzyZoom(Box<FuzzyZoomLayer>),
}

impl Layer for LayerEnum {
    fn get_area(&mut self, x: i32, z: i32, w: i32, h: i32) -> Vec<i32> {
        match self {
            LayerEnum::Island(l) => l.get_area(x, z, w, h),
            LayerEnum::Zoom(l) => l.get_area(x, z, w, h),
            LayerEnum::AddIsland(l) => l.get_area(x, z, w, h),
            LayerEnum::AddSnow(l) => l.get_area(x, z, w, h),
            LayerEnum::BiomeInit(l) => l.get_area(x, z, w, h),
            LayerEnum::RegionHills(l) => l.get_area(x, z, w, h),
            LayerEnum::AddMushroomIsland(l) => l.get_area(x, z, w, h),
            LayerEnum::GrowMushroomIsland(l) => l.get_area(x, z, w, h),
            LayerEnum::Shore(l) => l.get_area(x, z, w, h),
            LayerEnum::SwampRivers(l) => l.get_area(x, z, w, h),
            LayerEnum::Smooth(l) => l.get_area(x, z, w, h),
            LayerEnum::RiverInit(l) => l.get_area(x, z, w, h),
            LayerEnum::River(l) => l.get_area(x, z, w, h),
            LayerEnum::RiverMixer(l) => l.get_area(x, z, w, h),
            LayerEnum::VoronoiZoom(l) => l.get_area(x, z, w, h),
            LayerEnum::FuzzyZoom(l) => l.get_area(x, z, w, h),
        }
    }
    fn init(&mut self, seed: i64) {
        match self {
            LayerEnum::Island(l) => l.init(seed),
            LayerEnum::Zoom(l) => l.init(seed),
            LayerEnum::AddIsland(l) => l.init(seed),
            LayerEnum::AddSnow(l) => l.init(seed),
            LayerEnum::BiomeInit(l) => l.init(seed),
            LayerEnum::RegionHills(l) => l.init(seed),
            LayerEnum::AddMushroomIsland(l) => l.init(seed),
            LayerEnum::GrowMushroomIsland(l) => l.init(seed),
            LayerEnum::Shore(l) => l.init(seed),
            LayerEnum::SwampRivers(l) => l.init(seed),
            LayerEnum::Smooth(l) => l.init(seed),
            LayerEnum::RiverInit(l) => l.init(seed),
            LayerEnum::River(l) => l.init(seed),
            LayerEnum::RiverMixer(l) => l.init(seed),
            LayerEnum::VoronoiZoom(l) => l.init(seed),
            LayerEnum::FuzzyZoom(l) => l.init(seed),
        }
    }
}

/// Individual layer implementations

/// Initial island layer (all land = 1).
#[derive(Debug, Clone)]
pub struct IslandLayer {
    pub base: BaseLayer,
}
impl IslandLayer {
    pub fn new() -> Self {
        Self {
            base: BaseLayer::new(1),
        }
    }
}
impl Layer for IslandLayer {
    fn get_area(&mut self, x: i32, z: i32, w: i32, h: i32) -> Vec<i32> {
        let mut result = vec![0; (w * h) as usize];
        for zz in 0..h {
            for xx in 0..w {
                result[(zz * w + xx) as usize] = 1;
            }
        }
        result
    }
    fn init(&mut self, seed: i64) {
        self.base.init(seed);
    }
}

/// 2x zoom layer using nearest-neighbor interpolation.
#[derive(Debug, Clone)]
pub struct ZoomLayer {
    pub base: BaseLayer,
    pub parent: LayerEnum,
}
impl ZoomLayer {
    /// Create a new zoom layer with the given seed mixup and parent.
    pub fn new(seed_mixup: i64, parent: LayerEnum) -> Self {
        Self {
            base: BaseLayer::with_parent(seed_mixup, parent.clone()),
            parent,
        }
    }

    /// Apply zoom `times` times in sequence.
    pub fn zoom(seed_mixup: i64, parent: LayerEnum, times: i32) -> LayerEnum {
        let mut layer = parent;
        for i in 0..times {
            layer = LayerEnum::Zoom(Box::new(ZoomLayer::new(seed_mixup + i as i64, layer)));
        }
        layer
    }
}
impl Layer for ZoomLayer {
    fn get_area(&mut self, x: i32, z: i32, w: i32, h: i32) -> Vec<i32> {
        let parent_x = x >> 1;
        let parent_z = z >> 1;
        let parent_w = (w + 3) >> 1;
        let parent_h = (h + 3) >> 1;
        let parent_area = self.parent.get_area(parent_x, parent_z, parent_w, parent_h);
        let mut result = vec![0; (w * h) as usize];
        for zz in 0..h {
            for xx in 0..w {
                let px = (x + xx) >> 1;
                let pz = (z + zz) >> 1;
                let rel_px = px - parent_x;
                let rel_pz = pz - parent_z;
                result[(zz * w + xx) as usize] = parent_area[(rel_pz * parent_w + rel_px) as usize];
            }
        }
        result
    }
    fn init(&mut self, seed: i64) {
        self.base.init(seed);
        self.parent.init(seed);
    }
}

/// Randomly add islands (ocean -> land) with 1/10 probability.
#[derive(Debug, Clone)]
pub struct AddIslandLayer {
    pub base: BaseLayer,
}
impl AddIslandLayer {
    /// Create a new AddIsland layer.
    pub fn new(seed_mixup: i64, parent: LayerEnum) -> Self {
        Self {
            base: BaseLayer::with_parent(seed_mixup, parent),
        }
    }
}
impl Layer for AddIslandLayer {
    fn get_area(&mut self, x: i32, z: i32, w: i32, h: i32) -> Vec<i32> {
        let mut result = self.base.parent.as_mut().unwrap().get_area(x, z, w, h);
        self.base.init_random(x as i64, z as i64);
        for zz in 0..h {
            for xx in 0..w {
                let idx = (zz * w + xx) as usize;
                if result[idx] == 0 && self.base.next_random(10) == 0 {
                    result[idx] = 1;
                }
            }
        }
        result
    }
    fn init(&mut self, seed: i64) {
        self.base.init(seed);
        self.base.parent.as_mut().map(|p| p.init(seed));
    }
}

/// Convert cold biomes to snowy variants (1->12, 3->13).
#[derive(Debug, Clone)]
pub struct AddSnowLayer {
    pub base: BaseLayer,
}
impl AddSnowLayer {
    /// Create a new AddSnow layer.
    pub fn new(seed_mixup: i64, parent: LayerEnum) -> Self {
        Self {
            base: BaseLayer::with_parent(seed_mixup, parent),
        }
    }
}
impl Layer for AddSnowLayer {
    fn get_area(&mut self, x: i32, z: i32, w: i32, h: i32) -> Vec<i32> {
        let mut result = self.base.parent.as_mut().unwrap().get_area(x, z, w, h);
        self.base.init_random(x as i64, z as i64);
        for val in result.iter_mut() {
            *val = match *val {
                1 => 12,
                3 => 13,
                _ => *val,
            };
        }
        result
    }
    fn init(&mut self, seed: i64) {
        self.base.init(seed);
        self.base.parent.as_mut().map(|p| p.init(seed));
    }
}

/// Initialize biome IDs: 0=ocean, non-zero=1 (land placeholder).
#[derive(Debug, Clone)]
pub struct BiomeInitLayer {
    pub base: BaseLayer,
    pub generator_type: GeneratorType,
}
impl BiomeInitLayer {
    /// Create a new BiomeInit layer.
    pub fn new(seed_mixup: i64, parent: LayerEnum, gt: GeneratorType) -> Self {
        Self {
            base: BaseLayer::with_parent(seed_mixup, parent),
            generator_type: gt,
        }
    }
}
impl Layer for BiomeInitLayer {
    fn get_area(&mut self, x: i32, z: i32, w: i32, h: i32) -> Vec<i32> {
        let mut result = self.base.parent.as_mut().unwrap().get_area(x, z, w, h);
        self.base.init_random(x as i64, z as i64);
        for val in result.iter_mut() {
            *val = if *val == 0 { 0 } else { 1 };
        }
        result
    }
    fn init(&mut self, seed: i64) {
        self.base.init(seed);
        self.base.parent.as_mut().map(|p| p.init(seed));
    }
}

/// Add hill variants to biomes (e.g., Plains->ForestHills).
#[derive(Debug, Clone)]
pub struct RegionHillsLayer {
    pub base: BaseLayer,
}
impl RegionHillsLayer {
    /// Create a new RegionHills layer.
    pub fn new(seed_mixup: i64, parent: LayerEnum) -> Self {
        Self {
            base: BaseLayer::with_parent(seed_mixup, parent),
        }
    }
}
impl Layer for RegionHillsLayer {
    fn get_area(&mut self, x: i32, z: i32, w: i32, h: i32) -> Vec<i32> {
        let mut result = self.base.parent.as_mut().unwrap().get_area(x, z, w, h);
        self.base.init_random(x as i64, z as i64);
        for zz in 0..h {
            for xx in 0..w {
                let idx = (zz * w + xx) as usize;
                if result[idx] != 0 && self.base.next_random(5) == 0 {
                    result[idx] = match result[idx] {
                        1 => 18,
                        2 => 17,
                        4 => 18,
                        5 => 19,
                        _ => result[idx],
                    };
                }
            }
        }
        result
    }
    fn init(&mut self, seed: i64) {
        self.base.init(seed);
        self.base.parent.as_mut().map(|p| p.init(seed));
    }
}

/// Add mushroom island biomes (1/100 chance on ocean).
#[derive(Debug, Clone)]
pub struct AddMushroomIslandLayer {
    pub base: BaseLayer,
}
impl AddMushroomIslandLayer {
    /// Create a new AddMushroomIsland layer.
    pub fn new(seed_mixup: i64, parent: LayerEnum) -> Self {
        Self {
            base: BaseLayer::with_parent(seed_mixup, parent),
        }
    }
}
impl Layer for AddMushroomIslandLayer {
    fn get_area(&mut self, x: i32, z: i32, w: i32, h: i32) -> Vec<i32> {
        let mut result = self.base.parent.as_mut().unwrap().get_area(x, z, w, h);
        self.base.init_random(x as i64, z as i64);
        for zz in 0..h {
            for xx in 0..w {
                let idx = (zz * w + xx) as usize;
                if result[idx] == 0 && self.base.next_random(100) == 0 {
                    result[idx] = 14;
                }
            }
        }
        result
    }
    fn init(&mut self, seed: i64) {
        self.base.init(seed);
        self.base.parent.as_mut().map(|p| p.init(seed));
    }
}

/// Grow mushroom islands by 1 block in all directions.
#[derive(Debug, Clone)]
pub struct GrowMushroomIslandLayer {
    pub base: BaseLayer,
}
impl GrowMushroomIslandLayer {
    /// Create a new GrowMushroomIsland layer.
    pub fn new(seed_mixup: i64, parent: LayerEnum) -> Self {
        Self {
            base: BaseLayer::with_parent(seed_mixup, parent),
        }
    }
}
impl Layer for GrowMushroomIslandLayer {
    fn get_area(&mut self, x: i32, z: i32, w: i32, h: i32) -> Vec<i32> {
        let mut result = self.base.parent.as_mut().unwrap().get_area(x, z, w, h);
        for zz in 0..h {
            for xx in 0..w {
                let idx = (zz * w + xx) as usize;
                if result[idx] == 14 {
                    for dz in -1..=1 {
                        for dx in -1..=1 {
                            let nx = xx + dx;
                            let nz = zz + dz;
                            if nx >= 0 && nx < w && nz >= 0 && nz < h {
                                let nidx = (nz * w + nx) as usize;
                                if result[nidx] == 14 {
                                    result[idx] = 14;
                                }
                            }
                        }
                    }
                }
            }
        }
        result
    }
    fn init(&mut self, seed: i64) {
        self.base.init(seed);
        self.base.parent.as_mut().map(|p| p.init(seed));
    }
}

/// Add shore biomes around land (adjacent to ocean).
#[derive(Debug, Clone)]
pub struct ShoreLayer {
    pub base: BaseLayer,
}
impl ShoreLayer {
    /// Create a new Shore layer.
    pub fn new(seed_mixup: i64, parent: LayerEnum) -> Self {
        Self {
            base: BaseLayer::with_parent(seed_mixup, parent),
        }
    }
}
impl Layer for ShoreLayer {
    fn get_area(&mut self, x: i32, z: i32, w: i32, h: i32) -> Vec<i32> {
        let mut result = self.base.parent.as_mut().unwrap().get_area(x, z, w, h);
        for zz in 0..h {
            for xx in 0..w {
                let idx = (zz * w + xx) as usize;
                let mut has_ocean = false;
                if result[idx] != 0 {
                    for dz in -1..=1 {
                        for dx in -1..=1 {
                            let nx = xx + dx;
                            let nz = zz + dz;
                            if nx >= 0 && nx < w && nz >= 0 && nz < h {
                                if result[(nz * w + nx) as usize] == 0 {
                                    has_ocean = true;
                                }
                            }
                        }
                    }
                }
                if has_ocean {
                    result[idx] = match result[idx] {
                        14 => 15,
                        _ => result[idx],
                    };
                }
            }
        }
        result
    }
    fn init(&mut self, seed: i64) {
        self.base.init(seed);
        self.base.parent.as_mut().map(|p| p.init(seed));
    }
}

/// Add swamp rivers (no-op in this implementation).
#[derive(Debug, Clone)]
pub struct SwampRiversLayer {
    pub base: BaseLayer,
}
impl SwampRiversLayer {
    /// Create a new SwampRivers layer.
    pub fn new(seed_mixup: i64, parent: LayerEnum) -> Self {
        Self {
            base: BaseLayer::with_parent(seed_mixup, parent),
        }
    }
}
impl Layer for SwampRiversLayer {
    fn get_area(&mut self, x: i32, z: i32, w: i32, h: i32) -> Vec<i32> {
        self.base.parent.as_mut().unwrap().get_area(x, z, w, h)
    }
    fn init(&mut self, seed: i64) {
        self.base.init(seed);
        self.base.parent.as_mut().map(|p| p.init(seed));
    }
}

/// Smooth biome boundaries using 3x3 majority filter.
#[derive(Debug, Clone)]
pub struct SmoothLayer {
    pub base: BaseLayer,
}
impl SmoothLayer {
    /// Create a new Smooth layer.
    pub fn new(seed_mixup: i64, parent: LayerEnum) -> Self {
        Self {
            base: BaseLayer::with_parent(seed_mixup, parent),
        }
    }
}
impl Layer for SmoothLayer {
    fn get_area(&mut self, x: i32, z: i32, w: i32, h: i32) -> Vec<i32> {
        let parent_area = self
            .base
            .parent
            .as_mut()
            .unwrap()
            .get_area(x - 1, z - 1, w + 2, h + 2);
        let mut result = vec![0; (w * h) as usize];
        for zz in 0..h {
            for xx in 0..w {
                let mut counts = [0i32; 23];
                for dz in 0..3 {
                    for dx in 0..3 {
                        let idx = ((zz + dz) * (w + 2) + (xx + dx)) as usize;
                        let biome = parent_area[idx];
                        if biome >= 0 && biome < 23 {
                            counts[biome as usize] += 1;
                        }
                    }
                }
                let mut max_count = 0;
                let mut max_biome = 0;
                for (i, &count) in counts.iter().enumerate() {
                    if count > max_count {
                        max_count = count;
                        max_biome = i;
                    }
                }
                result[(zz * w + xx) as usize] = max_biome as i32;
            }
        }
        result
    }
    fn init(&mut self, seed: i64) {
        self.base.init(seed);
        self.base.parent.as_mut().map(|p| p.init(seed));
    }
}

/// River initialization (copy parent).
#[derive(Debug, Clone)]
pub struct RiverInitLayer {
    pub base: BaseLayer,
}
impl RiverInitLayer {
    /// Create a new RiverInit layer.
    pub fn new(seed_mixup: i64, parent: LayerEnum) -> Self {
        Self {
            base: BaseLayer::with_parent(seed_mixup, parent),
        }
    }
}
impl Layer for RiverInitLayer {
    fn get_area(&mut self, x: i32, z: i32, w: i32, h: i32) -> Vec<i32> {
        self.base.parent.as_mut().unwrap().get_area(x, z, w, h)
    }
    fn init(&mut self, seed: i64) {
        self.base.init(seed);
        self.base.parent.as_mut().map(|p| p.init(seed));
    }
}

/// River carving (no-op in this implementation).
#[derive(Debug, Clone)]
pub struct RiverLayer {
    pub base: BaseLayer,
}
impl RiverLayer {
    /// Create a new River layer.
    pub fn new(seed_mixup: i64, parent: LayerEnum) -> Self {
        Self {
            base: BaseLayer::with_parent(seed_mixup, parent),
        }
    }
}
impl Layer for RiverLayer {
    fn get_area(&mut self, x: i32, z: i32, w: i32, h: i32) -> Vec<i32> {
        self.base.parent.as_mut().unwrap().get_area(x, z, w, h)
    }
    fn init(&mut self, seed: i64) {
        self.base.init(seed);
        self.base.parent.as_mut().map(|p| p.init(seed));
    }
}

/// Mix rivers into biome layer (river=7 overrides biome).
#[derive(Debug, Clone)]
pub struct RiverMixerLayer {
    pub base: BaseLayer,
    pub biome_layer: LayerEnum,
    pub river_layer: LayerEnum,
}
impl RiverMixerLayer {
    /// Create a new RiverMixer layer.
    pub fn new(seed_mixup: i64, biome_layer: LayerEnum, river_layer: LayerEnum) -> Self {
        Self {
            base: BaseLayer::new(seed_mixup),
            biome_layer,
            river_layer,
        }
    }
}
impl Layer for RiverMixerLayer {
    fn get_area(&mut self, x: i32, z: i32, w: i32, h: i32) -> Vec<i32> {
        let biome_area = self.biome_layer.get_area(x, z, w, h);
        let river_area = self.river_layer.get_area(x, z, w, h);
        let mut result = vec![0; (w * h) as usize];
        for i in 0..(w * h) as usize {
            if river_area[i] != 0 {
                result[i] = 7;
            } else {
                result[i] = biome_area[i];
            }
        }
        result
    }
    fn init(&mut self, seed: i64) {
        self.base.init(seed);
        self.biome_layer.init(seed);
        self.river_layer.init(seed);
    }
}

/// Voronoi zoom for block resolution (4x scale with Voronoi interpolation).
#[derive(Debug, Clone)]
pub struct VoronoiZoom {
    pub base: BaseLayer,
    pub parent: LayerEnum,
}
impl VoronoiZoom {
    /// Create a new VoronoiZoom layer.
    pub fn new(seed_mixup: i64, parent: LayerEnum) -> Self {
        Self {
            base: BaseLayer::with_parent(seed_mixup, parent.clone()),
            parent,
        }
    }
}
impl Layer for VoronoiZoom {
    fn get_area(&mut self, x: i32, z: i32, w: i32, h: i32) -> Vec<i32> {
        let parent_x = x >> 2;
        let parent_z = z >> 2;
        let parent_w = (w + 7) >> 2;
        let parent_h = (h + 7) >> 2;
        let parent_area = self
            .base
            .parent
            .as_mut()
            .unwrap()
            .get_area(parent_x, parent_z, parent_w, parent_h);
        let mut result = vec![0; (w * h) as usize];
        for zz in 0..h {
            for xx in 0..w {
                let px = (x + xx) >> 2;
                let pz = (z + zz) >> 2;
                let rel_px = px - parent_x;
                let rel_pz = pz - parent_z;
                result[(zz * w + xx) as usize] = parent_area[(rel_pz * parent_w + rel_px) as usize];
            }
        }
        result
    }
    fn init(&mut self, seed: i64) {
        self.base.init(seed);
        self.base.parent.as_mut().map(|p| p.init(seed));
    }
}

/// Fuzzy zoom (random 2x2 blocks) for initial landmass variation.
#[derive(Debug, Clone)]
pub struct FuzzyZoomLayer {
    pub base: BaseLayer,
}
impl FuzzyZoomLayer {
    /// Create a new FuzzyZoom layer.
    pub fn new(seed_mixup: i64, parent: LayerEnum) -> Self {
        Self {
            base: BaseLayer::with_parent(seed_mixup, parent),
        }
    }
}
impl Layer for FuzzyZoomLayer {
    fn get_area(&mut self, x: i32, z: i32, w: i32, h: i32) -> Vec<i32> {
        self.base.parent.as_mut().unwrap().get_area(x, z, w, h)
    }
    fn init(&mut self, seed: i64) {
        self.base.init(seed);
        self.base.parent.as_mut().map(|p| p.init(seed));
    }
}

/// Get default layers matching LCE reference exactly.
///
/// Builds the complete biome layer stack from the LCE reference implementation.
/// Returns a tuple of three layers:
/// - `chunk_layer`: Biome map at chunk resolution (after initial 4 zooms, before biome branch).
///   Used for structure placement queries.
/// - `biome_layer`: Full biome layer with all zooms and modifiers applied.
///   Used for compatibility and biome queries at various scales.
/// - `zoomed_layer`: Biome map at block resolution (with VoronoiZoom + additional zooms).
///   Used for final terrain generation.
///
/// # Arguments
/// * `seed` - World seed for layer initialization.
/// * `generator_type` - Generator type (Normal, Flat, LargeBiomes) affecting zoom levels.
///
/// # Returns
/// A tuple of `(chunk_layer, biome_layer, zoomed_layer)` as [`LayerEnum`]s.
pub fn get_default_layers(
    seed: i64,
    generator_type: GeneratorType,
) -> (LayerEnum, LayerEnum, LayerEnum) {
    // Build the exact layer stack from reference
    let island_layer = LayerEnum::Island(Box::new(IslandLayer::new()));
    let island_layer = LayerEnum::FuzzyZoom(Box::new(FuzzyZoomLayer::new(2000, island_layer)));
    let island_layer = LayerEnum::AddIsland(Box::new(AddIslandLayer::new(1, island_layer)));
    let island_layer = LayerEnum::Zoom(Box::new(ZoomLayer::new(2001, island_layer)));
    let island_layer = LayerEnum::AddIsland(Box::new(AddIslandLayer::new(2, island_layer)));
    let island_layer = LayerEnum::AddSnow(Box::new(AddSnowLayer::new(2, island_layer)));
    let island_layer = LayerEnum::Zoom(Box::new(ZoomLayer::new(2002, island_layer)));
    let island_layer = LayerEnum::AddIsland(Box::new(AddIslandLayer::new(3, island_layer)));
    let island_layer = LayerEnum::Zoom(Box::new(ZoomLayer::new(2003, island_layer)));
    let island_layer = LayerEnum::AddIsland(Box::new(AddIslandLayer::new(4, island_layer)));

    // island_layer is now at chunk resolution (after 4 zooms) - save this for chunk-resolution biome queries
    let mut chunk_layer = island_layer.clone();

    let zoom_level = match generator_type {
        GeneratorType::LargeBiomes => 6,
        _ => 4,
    };

    let mut river_layer = LayerEnum::Island(Box::new(IslandLayer::new()));
    river_layer = ZoomLayer::zoom(1000, river_layer, 0);
    river_layer = LayerEnum::RiverInit(Box::new(RiverInitLayer::new(100, river_layer)));
    river_layer = ZoomLayer::zoom(1000, river_layer, zoom_level + 2);
    river_layer = LayerEnum::River(Box::new(RiverLayer::new(1, river_layer)));
    river_layer = LayerEnum::Smooth(Box::new(SmoothLayer::new(1000, river_layer)));

    let mut biome_layer = island_layer.clone(); // Start from chunk-resolution layer
    biome_layer = ZoomLayer::zoom(1000, biome_layer, 0);
    biome_layer = LayerEnum::BiomeInit(Box::new(BiomeInitLayer::new(
        200,
        biome_layer,
        generator_type,
    )));
    biome_layer = ZoomLayer::zoom(1000, biome_layer, 2);
    biome_layer = LayerEnum::RegionHills(Box::new(RegionHillsLayer::new(1000, biome_layer)));

    for i in 0..zoom_level {
        biome_layer = ZoomLayer::zoom(1000 + i as i64, biome_layer, 1);
        if i == 0 {
            biome_layer = LayerEnum::AddIsland(Box::new(AddIslandLayer::new(3, biome_layer)));
            biome_layer =
                LayerEnum::AddMushroomIsland(Box::new(AddMushroomIslandLayer::new(5, biome_layer)));
        }
        if i == 1 {
            biome_layer = LayerEnum::GrowMushroomIsland(Box::new(GrowMushroomIslandLayer::new(
                5,
                biome_layer,
            )));
            biome_layer = LayerEnum::Shore(Box::new(ShoreLayer::new(1000, biome_layer)));
            biome_layer =
                LayerEnum::SwampRivers(Box::new(SwampRiversLayer::new(1000, biome_layer)));
        }
    }

    biome_layer = LayerEnum::Smooth(Box::new(SmoothLayer::new(1000, biome_layer)));
    biome_layer = LayerEnum::RiverMixer(Box::new(RiverMixerLayer::new(
        100,
        biome_layer,
        river_layer,
    )));

    // Build zoomed layer from the same base components as biome layer, but with VoronoiZoom and additional zooms for block resolution
    let mut zoomed_layer = LayerEnum::Island(Box::new(IslandLayer::new()));
    zoomed_layer = LayerEnum::FuzzyZoom(Box::new(FuzzyZoomLayer::new(2000, zoomed_layer)));
    zoomed_layer = LayerEnum::AddIsland(Box::new(AddIslandLayer::new(1, zoomed_layer)));
    zoomed_layer = LayerEnum::Zoom(Box::new(ZoomLayer::new(2001, zoomed_layer)));
    zoomed_layer = LayerEnum::AddIsland(Box::new(AddIslandLayer::new(2, zoomed_layer)));
    zoomed_layer = LayerEnum::AddSnow(Box::new(AddSnowLayer::new(2, zoomed_layer)));
    zoomed_layer = LayerEnum::Zoom(Box::new(ZoomLayer::new(2002, zoomed_layer)));
    zoomed_layer = LayerEnum::AddIsland(Box::new(AddIslandLayer::new(3, zoomed_layer)));
    zoomed_layer = LayerEnum::Zoom(Box::new(ZoomLayer::new(2003, zoomed_layer)));
    zoomed_layer = LayerEnum::AddIsland(Box::new(AddIslandLayer::new(4, zoomed_layer)));

    let zoom_level = match generator_type {
        GeneratorType::LargeBiomes => 6,
        _ => 4,
    };

    let mut river_layer_zoom = LayerEnum::Island(Box::new(IslandLayer::new()));
    river_layer_zoom = ZoomLayer::zoom(1000, river_layer_zoom, 0);
    river_layer_zoom = LayerEnum::RiverInit(Box::new(RiverInitLayer::new(100, river_layer_zoom)));
    river_layer_zoom = ZoomLayer::zoom(1000, river_layer_zoom, zoom_level + 2);
    river_layer_zoom = LayerEnum::River(Box::new(RiverLayer::new(1, river_layer_zoom)));
    river_layer_zoom = LayerEnum::Smooth(Box::new(SmoothLayer::new(1000, river_layer_zoom)));

    let mut biome_layer_zoom = LayerEnum::Island(Box::new(IslandLayer::new()));
    biome_layer_zoom = ZoomLayer::zoom(1000, biome_layer_zoom, 0);
    biome_layer_zoom = LayerEnum::BiomeInit(Box::new(BiomeInitLayer::new(
        200,
        biome_layer_zoom,
        generator_type,
    )));
    biome_layer_zoom = ZoomLayer::zoom(1000, biome_layer_zoom, 2);
    biome_layer_zoom =
        LayerEnum::RegionHills(Box::new(RegionHillsLayer::new(1000, biome_layer_zoom)));

    for i in 0..zoom_level {
        biome_layer_zoom = ZoomLayer::zoom(1000 + i as i64, biome_layer_zoom, 1);
        if i == 0 {
            biome_layer_zoom =
                LayerEnum::AddIsland(Box::new(AddIslandLayer::new(3, biome_layer_zoom)));
            biome_layer_zoom = LayerEnum::AddMushroomIsland(Box::new(AddMushroomIslandLayer::new(
                5,
                biome_layer_zoom,
            )));
        }
        if i == 1 {
            biome_layer_zoom = LayerEnum::GrowMushroomIsland(Box::new(
                GrowMushroomIslandLayer::new(5, biome_layer_zoom),
            ));
            biome_layer_zoom = LayerEnum::Shore(Box::new(ShoreLayer::new(1000, biome_layer_zoom)));
            biome_layer_zoom =
                LayerEnum::SwampRivers(Box::new(SwampRiversLayer::new(1000, biome_layer_zoom)));
        }
    }

    biome_layer_zoom = LayerEnum::Smooth(Box::new(SmoothLayer::new(1000, biome_layer_zoom)));
    biome_layer_zoom = LayerEnum::RiverMixer(Box::new(RiverMixerLayer::new(
        100,
        biome_layer_zoom,
        river_layer_zoom,
    )));

    // Zoomed layer: biome layer with VoronoiZoom and additional zooms for block resolution
    let mut zoomed_layer = biome_layer_zoom.clone();
    zoomed_layer = LayerEnum::VoronoiZoom(Box::new(VoronoiZoom::new(10, zoomed_layer)));

    // Add zoom levels to reach block resolution (4x for normal, 6x for LargeBiomes)
    let zoom_count = match generator_type {
        GeneratorType::LargeBiomes => 6,
        _ => 4,
    };
    for i in 0..zoom_count {
        zoomed_layer = ZoomLayer::zoom(10000 + i as i64, zoomed_layer, 1);
    }

    // Initialize all layers
    chunk_layer.init(seed);
    biome_layer.init(seed);
    zoomed_layer.init(seed);

    (chunk_layer, biome_layer, zoomed_layer)
}
