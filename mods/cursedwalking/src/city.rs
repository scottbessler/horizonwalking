//! Ruined cities: the Cursed Walking pack's Lost Cities, in spirit.
//!
//! A city is a structure (`data/cursedwalking/worldgen/structure/ruined_city.json`) of the type
//! this file registers, so the game places it during world generation with its own spacing and
//! biome checks and shapes the ground under it. A city is a rough disc of 16-block lots, one per
//! chunk, around its start: every lot has a cracked road on its west and north edges, and most
//! hold a ruined building, the tallest near the centre. Lots follow the land in terraces, one
//! block up or down from lot to lot, and leave out water and steep ground.
//!
//! Size and spacing follow the pack's Lost Cities profile (`custom2`): a city in about one chunk
//! of 2000, 100 to 180 blocks in radius. A structure reaches 8 chunks at most, so ours stop at
//! 136. Upper floors crumble, corners have
//! collapsed, windows are mostly broken. Buildings hide loot chests and zombies.

use std::sync::Arc;

use mod_api::{
    BlockKey, BlockMetadata, BlockState, BoundingBox, Compound, FoundStructure, GenerationContext, HeightmapType,
    PieceBeardifier, PieceContext, Registrar, StructureError, StructurePiece, StructureType, Tag, TerrainAdjustment,
};

/// Lots from the centre to the edge at most: the game looks no further than 8 chunks for the
/// start of a structure, so nothing past that would be built.
const R: i32 = 8;
/// Lots across the square a city's disc sits in.
const W: usize = (2 * R + 1) as usize;
/// How far the land at a lot may be from the lot's terrace.
const MAX_CUT: i32 = 10;
/// How far down a lot's footing goes to meet the ground, and how far up the land over it is cut.
const MAX_FILL: i32 = 32;
/// Building footprint inside a lot, local coordinates (inclusive).
const B0: i32 = 6;
const B1: i32 = 14;
const FLOOR_HEIGHT: i32 = 4;

/// Chest loot tables for buildings; the mod's loot hook thins them and adds its own supplies.
const LOOT: [&str; 6] = [
    "minecraft:chests/village/village_plains_house",
    "minecraft:chests/village/village_weaponsmith",
    "minecraft:chests/village/village_toolsmith",
    "minecraft:chests/simple_dungeon",
    "minecraft:chests/abandoned_mineshaft",
    "minecraft:chests/village/village_armorer",
];

/// Every block a city uses, in the order of [`Palette`] indices.
const BLOCKS: &[&str] = &[
    "minecraft:air",                     // 0
    "minecraft:black_concrete",          // 1 asphalt
    "minecraft:gray_concrete",           // 2
    "minecraft:gravel",                  // 3
    "minecraft:cobblestone",             // 4
    "minecraft:smooth_stone",            // 5 sidewalk
    "minecraft:grass_block",             // 6
    "minecraft:coarse_dirt",             // 7
    "minecraft:dirt",                    // 8
    "minecraft:stone",                   // 9
    "minecraft:glass",                   // 10
    "minecraft:gray_stained_glass",      // 11
    "minecraft:cobweb",                  // 12
    "minecraft:moss_carpet",             // 13
    "minecraft:ladder",                  // 14 (facing north)
    "minecraft:chest",                   // 15 (facing east)
    "minecraft:stone_bricks",            // 16
    "minecraft:cracked_stone_bricks",    // 17
    "minecraft:mossy_stone_bricks",      // 18
    "minecraft:bricks",                  // 19
    "minecraft:spruce_planks",           // 20
    "minecraft:light_gray_concrete",     // 21
    "minecraft:cyan_terracotta",         // 22
    "minecraft:polished_andesite",       // 23
    "minecraft:white_concrete",          // 24
    "minecraft:white_terracotta",        // 25
    "minecraft:deepslate_bricks",        // 26
    "minecraft:cracked_deepslate_bricks", // 27
    "minecraft:polished_deepslate",      // 28
    "minecraft:mossy_cobblestone",       // 29
    "minecraft:dead_bush",               // 30
    "minecraft:short_grass",             // 31
    "minecraft:iron_bars",               // 32
];

/// Building palettes: (wall, worn wall, mossy wall, floor), as [`BLOCKS`] indices.
const PALETTES: [(usize, usize, usize, usize); 5] = [
    (16, 17, 18, 5),
    (19, 19, 29, 20),
    (21, 2, 22, 23),
    (24, 25, 21, 9),
    (26, 27, 29, 28),
];

pub(crate) fn mix(mut h: u64) -> u64 {
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

pub(crate) fn hash(seed: u64, x: i32, y: i32, z: i32) -> u64 {
    let mut h = seed;
    for v in [x, y, z] {
        h = mix(h.wrapping_add(v as i64 as u64).wrapping_add(0x9E37_79B9_7F4A_7C15));
    }
    h
}

/// A roll in 0..1 for position (x, y, z) of a lot.
pub(crate) fn roll(seed: u64, x: i32, y: i32, z: i32) -> f64 {
    (hash(seed, x, y, z) >> 11) as f64 / (1u64 << 53) as f64
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LotKind {
    Building,
    Rubble,
    Overgrown,
}

/// One lot of a city: what it holds, decided when the city is laid out.
#[derive(Clone, Debug, PartialEq)]
pub struct Lot {
    pub x0: i32,
    pub z0: i32,
    /// The first free y: the floor of every lot sits at `base - 1`.
    pub base: i32,
    pub kind: LotKind,
    pub floors: i32,
    pub palette: usize,
    /// How far the top has collapsed, in blocks, and whether a corner went with it.
    pub collapse: i32,
    pub seed: u64,
}

impl Lot {
    pub fn top(&self) -> i32 {
        self.base + self.floors * FLOOR_HEIGHT
    }

    fn save(&self, tag: &mut Compound) {
        let kind = match self.kind {
            LotKind::Building => 0,
            LotKind::Rubble => 1,
            LotKind::Overgrown => 2,
        };
        for (k, v) in [
            ("x0", self.x0),
            ("z0", self.z0),
            ("base", self.base),
            ("kind", kind),
            ("floors", self.floors),
            ("palette", self.palette as i32),
            ("collapse", self.collapse),
        ] {
            tag.insert(k.into(), Tag::Int(v));
        }
        tag.insert("seed".into(), Tag::Long(self.seed as i64));
    }

    fn load(tag: &Compound) -> Result<Self, StructureError> {
        let int = |k: &str| match tag.get(&k.into()) {
            Some(Tag::Int(v)) => Ok(*v),
            _ => Err(StructureError(format!("ruined city lot without {k}"))),
        };
        let seed = match tag.get(&"seed".into()) {
            Some(Tag::Long(v)) => *v as u64,
            _ => return Err(StructureError("ruined city lot without seed".into())),
        };
        let kind = match int("kind")? {
            0 => LotKind::Building,
            1 => LotKind::Rubble,
            _ => LotKind::Overgrown,
        };
        Ok(Lot {
            x0: int("x0")?,
            z0: int("z0")?,
            base: int("base")?,
            kind,
            floors: int("floors")?.clamp(1, 16),
            palette: (int("palette")? as usize).min(PALETTES.len() - 1),
            collapse: int("collapse")?,
            seed,
        })
    }
}

/// The ground at each lot of the square, row by row (dx, then dz): the surface height, or `None`
/// for water.
pub type Land = Vec<Option<i32>>;

fn index(dx: i32, dz: i32) -> usize {
    (dx + R) as usize * W + (dz + R) as usize
}

/// A terrace for every lot: near the land, and never more than a block from its neighbours', so
/// every street can be walked. The mean of the highest and the lowest such surfaces.
pub fn terraces(land: &Land, sea: i32) -> Vec<i32> {
    // The median of the lots around each, so one peak or pit doesn't tilt the whole city.
    let mut smooth = vec![0; W * W];
    for dx in -R..=R {
        for dz in -R..=R {
            let mut near = Vec::with_capacity(25);
            for ex in (dx - 2).max(-R)..=(dx + 2).min(R) {
                for ez in (dz - 2).max(-R)..=(dz + 2).min(R) {
                    near.push(land[index(ex, ez)].unwrap_or(sea + 2));
                }
            }
            near.sort_unstable();
            smooth[index(dx, dz)] = near[near.len() / 2];
        }
    }
    let height = |dx: i32, dz: i32| smooth[index(dx, dz)];
    let mut out = vec![0; W * W];
    for dx in -R..=R {
        for dz in -R..=R {
            let (mut low, mut high) = (i32::MAX, i32::MIN);
            for ex in -R..=R {
                for ez in -R..=R {
                    let d = (dx - ex).abs().max((dz - ez).abs());
                    low = low.min(height(ex, ez) + d);
                    high = high.max(height(ex, ez) - d);
                }
            }
            out[index(dx, dz)] = (low + high).div_euclid(2).max(sea + 2);
        }
    }
    out
}

/// Lays out the city around chunk (cx, cz) on `land`: one lot a chunk, or `None` where too little
/// of the land can be built on.
pub fn layout(world_seed: i64, cx: i32, cz: i32, land: &Land, sea: i32) -> Option<Vec<Lot>> {
    let city = mix(world_seed as u64 ^ mix(((cx as i64) << 32 ^ cz as i64 & 0xFFFF_FFFF) as u64));
    let bases = terraces(land, sea);
    let radius = 6.0 + roll(city, 900, 0, 0) * 2.5;
    let (mut lots, mut wanted) = (Vec::new(), 0);
    for dx in -R..=R {
        for dz in -R..=R {
            let seed = hash(city, dx, 0, dz);
            let r = |salt: i32| roll(seed, salt, 0, 0);
            let distance = ((dx * dx + dz * dz) as f64).sqrt();
            // A ragged edge.
            if distance > radius || (distance > radius - 1.0 && r(6) < 0.35) {
                continue;
            }
            wanted += 1;
            let base = bases[index(dx, dz)];
            if land[index(dx, dz)].is_none_or(|h| (h - base).abs() > MAX_CUT) {
                continue;
            }
            let kind = match r(1) {
                v if v < 0.72 => LotKind::Building,
                v if v < 0.86 => LotKind::Rubble,
                _ => LotKind::Overgrown,
            };
            // Towers in the middle, houses at the edge.
            let floors = (1.0 + (1.0 - distance / radius) * 8.0 + r(2) * 3.0) as i32;
            let floors = floors.clamp(1, 11);
            let collapse = if r(3) < 0.6 { (r(4) * (floors * FLOOR_HEIGHT) as f64 * 0.5) as i32 } else { 0 };
            lots.push(Lot {
                x0: (cx + dx) * 16,
                z0: (cz + dz) * 16,
                base,
                kind,
                floors,
                palette: (r(5) * PALETTES.len() as f64) as usize % PALETTES.len(),
                collapse,
                seed,
            });
        }
    }
    (lots.len() * 2 >= wanted).then_some(lots)
}

/// What lot-local position (lx, lz) of a lot is at ground level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Road,
    Sidewalk,
    Yard,
    Inside,
}

pub fn ground(lx: i32, lz: i32) -> Ground {
    if lx < 4 || lz < 4 {
        Ground::Road
    } else if lx == 4 || lz == 4 || lx == 15 || lz == 15 {
        Ground::Sidewalk
    } else if (B0..=B1).contains(&lx) && (B0..=B1).contains(&lz) {
        Ground::Inside
    } else {
        Ground::Yard
    }
}

/// Whether (lx, y, lz) of a building is above where its top fell in; the break slopes down
/// toward the north-west corner.
pub fn collapsed(lot: &Lot, lx: i32, y: i32, lz: i32) -> bool {
    let height = lot.floors * FLOOR_HEIGHT;
    let slope = ((lx - B0) + (lz - B0)) / 3;
    lot.collapse > 0 && y - lot.base > height - lot.collapse + slope
}

/// Whether the wall block at (lx, y, lz) of a building still stands.
pub fn standing(lot: &Lot, lx: i32, y: i32, lz: i32) -> bool {
    if collapsed(lot, lx, y, lz) {
        return false;
    }
    let rel = y - lot.base;
    let height = (lot.floors * FLOOR_HEIGHT).max(1);
    let decay = if rel < FLOOR_HEIGHT { 0.02 } else { 0.03 + 0.3 * (rel as f64 / height as f64).powi(2) };
    roll(lot.seed, lx, y, lz) >= decay
}

/// The city's structure type, with the block keys it places.
pub struct RuinedCity {
    keys: Vec<BlockKey>,
}

impl RuinedCity {
    pub fn new(r: &mut dyn Registrar) -> Self {
        Self { keys: BLOCKS.iter().map(|id| r.block_key(id)).collect() }
    }
}

impl StructureType for RuinedCity {
    fn find_generation_point(&self, context: &mut dyn GenerationContext) -> Option<FoundStructure> {
        let chunk = context.chunk();
        let (cx, cz) = (chunk.x, chunk.z);
        let sea = context.sea_level();
        let mut ground = |dx: i32, dz: i32| {
            let (x, z) = ((cx + dx) * 16 + 8, (cz + dz) * 16 + 8);
            let surface = context.base_height(x, z, HeightmapType::WorldSurfaceWg);
            let floor = context.base_height(x, z, HeightmapType::OceanFloorWg);
            (floor >= surface && surface > sea).then_some(surface)
        };
        // Mostly water: no city, without looking at every lot.
        let near = [(0, 0), (-5, -5), (-5, 0), (-5, 5), (0, -5), (0, 5), (5, -5), (5, 0), (5, 5)];
        if near.iter().filter(|&&(dx, dz)| ground(dx, dz).is_none()).count() > 4 {
            return None;
        }
        let mut land = Land::with_capacity(W * W);
        for dx in -R..=R {
            for dz in -R..=R {
                land.push(ground(dx, dz));
            }
        }
        let lots = layout(context.seed(), cx, cz, &land, sea)?;
        let base = terraces(&land, sea)[index(0, 0)];
        let pieces: Vec<Arc<dyn StructurePiece>> = lots
            .into_iter()
            .map(|lot| Arc::new(LotPiece { lot, keys: self.keys.clone() }) as Arc<dyn StructurePiece>)
            .collect();
        Some(FoundStructure { position: [cx * 16 + 8, base, cz * 16 + 8], pieces })
    }

    fn load_piece(&self, _metadata: &dyn BlockMetadata, tag: &Compound) -> Result<Arc<dyn StructurePiece>, StructureError> {
        Ok(Arc::new(LotPiece { lot: Lot::load(tag)?, keys: self.keys.clone() }))
    }
}

#[derive(Debug)]
struct LotPiece {
    lot: Lot,
    keys: Vec<BlockKey>,
}

impl StructurePiece for LotPiece {
    fn bounding_box(&self) -> BoundingBox {
        let l = &self.lot;
        BoundingBox::new([l.x0, l.base - 4, l.z0], [l.x0 + 15, l.top() + 1, l.z0 + 15])
    }

    fn beardifier(&self) -> Option<PieceBeardifier> {
        let l = &self.lot;
        let ground = BoundingBox::new([l.x0, l.base - 1, l.z0], [l.x0 + 15, l.base + 2, l.z0 + 15]);
        Some(PieceBeardifier::new(ground, TerrainAdjustment::BeardThin, 1))
    }

    fn post_process(&self, ctx: &mut dyn PieceContext) -> Result<(), StructureError> {
        let s: Vec<BlockState> = self
            .keys
            .iter()
            .enumerate()
            .map(|(i, &k)| match i {
                14 => ctx.state_with(k, &[("facing", "north")]),
                15 => ctx.state_with(k, &[("facing", "east")]),
                _ => ctx.state(k),
            })
            .collect();
        let l = &self.lot;
        let put = |ctx: &mut dyn PieceContext, lx: i32, y: i32, lz: i32, b: usize| {
            ctx.set_block([l.x0 + lx, y, l.z0 + lz], s[b]);
        };
        let floor_y = l.base - 1;
        // Ground: a solid footing, then the road, sidewalk, yard or ground floor on top.
        for lx in 0..16 {
            for lz in 0..16 {
                // The land before the lot: what to fill down to, and what to cut away above.
                let at = (l.x0 + lx, l.z0 + lz);
                let below = ctx.height(HeightmapType::OceanFloorWg, at.0, at.1).unwrap_or(floor_y);
                let above = ctx.height(HeightmapType::WorldSurfaceWg, at.0, at.1).unwrap_or(l.base);
                for y in below.clamp(floor_y - MAX_FILL, floor_y - 3)..floor_y {
                    put(ctx, lx, y, lz, if y < floor_y - 1 { 9 } else { 8 });
                }
                let r = roll(l.seed, lx, floor_y, lz);
                let top = match ground(lx, lz) {
                    Ground::Road => match r {
                        v if v < 0.08 => 3,
                        v if v < 0.14 => 4,
                        v if v < 0.24 => 2,
                        _ => 1,
                    },
                    Ground::Sidewalk => {
                        if r < 0.15 {
                            4
                        } else {
                            5
                        }
                    }
                    Ground::Inside if l.kind == LotKind::Building => PALETTES[l.palette].3,
                    _ => match r {
                        v if v < 0.25 => 7,
                        v if v < 0.35 => 3,
                        _ => 6,
                    },
                };
                put(ctx, lx, floor_y, lz, top);
                // Clear what the ground shaping left above roads and yards.
                for y in l.base..above.clamp(l.base + 4, l.base + MAX_FILL) {
                    put(ctx, lx, y, lz, 0);
                }
                if matches!(ground(lx, lz), Ground::Yard) || (l.kind == LotKind::Overgrown && ground(lx, lz) == Ground::Inside) {
                    let r = roll(l.seed, lx, l.base, lz);
                    if top == 6 && r < 0.3 {
                        put(ctx, lx, l.base, lz, 31);
                    } else if r > 0.95 {
                        put(ctx, lx, l.base, lz, 30);
                    }
                }
            }
        }
        match l.kind {
            LotKind::Building => self.building(ctx, &s),
            LotKind::Rubble => self.rubble(ctx, &s),
            LotKind::Overgrown => {}
        }
        Ok(())
    }

    fn add_additional_save_data(&self, tag: &mut Compound) {
        self.lot.save(tag);
    }
}

impl LotPiece {
    fn building(&self, ctx: &mut dyn PieceContext, s: &[BlockState]) {
        let l = &self.lot;
        let (wall, worn, mossy, floor) = PALETTES[l.palette];
        let height = l.floors * FLOOR_HEIGHT;
        let at = |lx: i32, y: i32, lz: i32| [l.x0 + lx, y, l.z0 + lz];
        for rel in 0..=height {
            let y = l.base + rel;
            let level = rel % FLOOR_HEIGHT;
            for lx in B0..=B1 {
                for lz in B0..=B1 {
                    let edge = lx == B0 || lx == B1 || lz == B0 || lz == B1;
                    let corner = (lx == B0 || lx == B1) && (lz == B0 || lz == B1);
                    let ladder = lx == B1 - 1 && lz == B1 - 1;
                    let r = roll(l.seed, lx, y, lz);
                    let block = if edge {
                        if !standing(l, lx, y, lz) {
                            0
                        } else if level == 0 || corner || rel == height {
                            if r < 0.15 { worn } else if r < 0.22 { mossy } else { wall }
                        } else {
                            // Windows on the middle two blocks of every three along a wall.
                            let along = if lx == B0 || lx == B1 { lz } else { lx };
                            let door = lx == B0 && (lz == 10 || lz == 9) && rel > 0 && rel < 3;
                            if door {
                                0
                            } else if along % 3 != 0 && level >= 2 {
                                match r {
                                    v if v < 0.55 => 0,
                                    v if v < 0.65 => 32,
                                    v if v < 0.8 => 11,
                                    _ => 10,
                                }
                            } else if r < 0.15 {
                                worn
                            } else if r < 0.22 {
                                mossy
                            } else {
                                wall
                            }
                        }
                    } else if level == 0 && rel > 0 {
                        // Upper floors, with holes and the ladder's shaft.
                        if ladder || !standing(l, lx, y, lz) || r < 0.06 {
                            0
                        } else {
                            floor
                        }
                    } else if level == 0 {
                        continue;
                    } else if collapsed(l, lx, y, lz) {
                        0
                    } else if ladder && rel < height {
                        14
                    } else if level == 3 && r < 0.05 {
                        12
                    } else if level == 1 && r < 0.04 {
                        if r < 0.02 { 13 } else { 4 }
                    } else {
                        0
                    };
                    ctx.set_block(at(lx, y, lz), s[block]);
                }
            }
        }
        // Chests and zombies, on floors that still stand.
        let chunk = ctx.chunk_box();
        let chests = 1 + l.floors / 3;
        for i in 0..chests {
            let f = (roll(l.seed, 100, i, 0) * l.floors as f64) as i32;
            let lx = B0 + 1 + (roll(l.seed, 101, i, 0) * 6.0) as i32;
            let lz = B0 + 1 + (roll(l.seed, 102, i, 0) * 6.0) as i32;
            if lx == B1 - 1 && lz == B1 - 1 {
                continue;
            }
            let pos = at(lx, l.base + f * FLOOR_HEIGHT + 1, lz);
            if !chunk.is_inside(pos) || collapsed(l, lx, pos[1], lz) {
                continue;
            }
            ctx.set_block(pos, s[15]);
            let table = LOOT[(roll(l.seed, 103, i, 0) * LOOT.len() as f64) as usize % LOOT.len()];
            let mut nbt = Compound::new();
            nbt.insert("id".into(), Tag::String("minecraft:chest".into()));
            nbt.insert("LootTable".into(), Tag::String(table.into()));
            nbt.insert("LootTableSeed".into(), Tag::Long(hash(l.seed, 104, i, 0) as i64));
            ctx.block_entity(pos, nbt);
        }
        // Cities have some 150 buildings: a zombie in most, two in the towers.
        let zombies = (roll(l.seed, 113, 0, 0) < 0.6) as i32 + (l.floors >= 8) as i32;
        for i in 0..zombies {
            let f = (roll(l.seed, 110, i, 0) * l.floors.min(3) as f64) as i32;
            let x = l.x0 as f64 + B0 as f64 + 1.5 + roll(l.seed, 111, i, 0) * 6.0;
            let z = l.z0 as f64 + B0 as f64 + 1.5 + roll(l.seed, 112, i, 0) * 6.0;
            let y = (l.base + f * FLOOR_HEIGHT + 1) as f64;
            if !chunk.is_inside([x.floor() as i32, y as i32, z.floor() as i32]) {
                continue;
            }
            let mut nbt = Compound::new();
            nbt.insert("id".into(), Tag::String("minecraft:zombie".into()));
            nbt.insert("Pos".into(), Tag::List(vec![Tag::Double(x.to_bits()), Tag::Double(y.to_bits()), Tag::Double(z.to_bits())]));
            nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
            nbt.insert("horizon:finalize".into(), Tag::Byte(1));
            ctx.entity(nbt);
        }
    }

    /// A building that came down: low broken walls and heaps of rubble, now and then a chest.
    fn rubble(&self, ctx: &mut dyn PieceContext, s: &[BlockState]) {
        let l = &self.lot;
        let (wall, worn, mossy, _) = PALETTES[l.palette];
        for lx in B0..=B1 {
            for lz in B0..=B1 {
                let edge = lx == B0 || lx == B1 || lz == B0 || lz == B1;
                let r = roll(l.seed, lx, 0, lz);
                let h = if edge { (r * 4.0) as i32 } else if r < 0.3 { 1 + (r * 6.0) as i32 % 2 } else { 0 };
                for dy in 0..h {
                    let b = match roll(l.seed, lx, dy + 1, lz) {
                        v if v < 0.3 => 4,
                        v if v < 0.45 => 3,
                        v if v < 0.6 => worn,
                        v if v < 0.7 => mossy,
                        _ => wall,
                    };
                    ctx.set_block([l.x0 + lx, l.base + dy, l.z0 + lz], s[b]);
                }
            }
        }
        if roll(l.seed, 120, 0, 0) < 0.3 {
            let pos = [l.x0 + 10, l.base, l.z0 + 10];
            if ctx.chunk_box().is_inside(pos) {
                ctx.set_block(pos, s[15]);
                let mut nbt = Compound::new();
                nbt.insert("id".into(), Tag::String("minecraft:chest".into()));
                nbt.insert("LootTable".into(), Tag::String(LOOT[3].into()));
                nbt.insert("LootTableSeed".into(), Tag::Long(hash(l.seed, 121, 0, 0) as i64));
                ctx.block_entity(pos, nbt);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(y: i32) -> Land {
        vec![Some(y); W * W]
    }

    fn city(seed: i64) -> Vec<Lot> {
        layout(seed, 10, -4, &flat(70), 63).unwrap()
    }

    #[test]
    fn layout_is_a_deterministic_disc_with_towers_in_the_middle() {
        let a = city(42);
        assert_eq!(a, city(42));
        assert_ne!(a, city(43));
        // Between a 5-lot and an 8.5-lot radius.
        assert!((78..=228).contains(&a.len()), "{}", a.len());
        assert!(a.iter().all(|l| l.x0 % 16 == 0 && l.z0 % 16 == 0 && l.base == 70));
        assert!(a.iter().all(|l| (l.x0 / 16 - 10).abs() <= R && (l.z0 / 16 + 4).abs() <= R));
        let ring = |l: &Lot| (l.x0 / 16 - 10).abs().max((l.z0 / 16 + 4).abs());
        let centre = a.iter().find(|l| ring(l) == 0).unwrap();
        let edge = a.iter().filter(|l| ring(l) >= 6).map(|l| l.floors).max().unwrap();
        assert!(centre.floors > edge);
        assert!(a.iter().filter(|l| l.kind == LotKind::Building).count() > a.len() / 2);
    }

    #[test]
    fn terraces_follow_hills_in_steps_of_one() {
        // A slope of 2 blocks a lot, with a pit in it.
        let mut land: Land = (0..W * W).map(|i| Some(70 + (i / W) as i32 * 2)).collect();
        land[index(3, 3)] = Some(50);
        let t = terraces(&land, 63);
        for dx in -R..R {
            for dz in -R..R {
                let here = t[index(dx, dz)];
                assert!((here - t[index(dx + 1, dz)]).abs() <= 1);
                assert!((here - t[index(dx, dz + 1)]).abs() <= 1);
            }
        }
        assert!(t[index(R, 0)] > t[index(-R, 0)] + 8);
        assert!(terraces(&flat(70), 63).iter().all(|&y| y == 70));
    }

    #[test]
    fn water_and_cliffs_are_left_out_and_too_much_of_them_is_no_city() {
        let mut land = flat(70);
        land[index(0, 1)] = None;
        land[index(2, 0)] = Some(120);
        let lots = layout(42, 0, 0, &land, 63).unwrap();
        let has = |x: i32, z: i32| lots.iter().any(|l| l.x0 == x * 16 && l.z0 == z * 16);
        assert!(has(0, 0) && !has(0, 1) && !has(2, 0));
        assert!(layout(42, 0, 0, &vec![None; W * W], 63).is_none());
    }

    #[test]
    fn lots_round_trip_through_their_saved_tag() {
        for lot in city(7) {
            let mut tag = Compound::new();
            lot.save(&mut tag);
            assert_eq!(Lot::load(&tag).unwrap(), lot);
        }
    }

    #[test]
    fn roads_frame_every_lot_and_buildings_sit_inside() {
        assert_eq!(ground(0, 9), Ground::Road);
        assert_eq!(ground(9, 3), Ground::Road);
        assert_eq!(ground(4, 9), Ground::Sidewalk);
        assert_eq!(ground(15, 9), Ground::Sidewalk);
        assert_eq!(ground(10, 10), Ground::Inside);
        assert_eq!(ground(5, 10), Ground::Yard);
    }

    #[test]
    fn ruins_crumble_toward_the_top() {
        // The share of wall standing in the four layers from `y0`, over every lot of a city.
        let lots: Vec<Lot> = city(3).into_iter().map(|l| Lot { floors: 10, collapse: 0, ..l }).collect();
        let share = |y0: i32| {
            let mut n = 0;
            for lot in &lots {
                for y in y0..y0 + 4 {
                    n += (B0..=B1).filter(|&i| standing(lot, i, lot.base + y, B0)).count();
                }
            }
            n as f64 / (lots.len() * 4 * (B1 - B0 + 1) as usize) as f64
        };
        assert!(share(0) > 0.9);
        assert!(share(36) < share(0) - 0.2);
        let lot = Lot { collapse: 20, ..lots[0].clone() };
        assert!(!standing(&lot, B0, lot.base + 40, B0));
    }
}
