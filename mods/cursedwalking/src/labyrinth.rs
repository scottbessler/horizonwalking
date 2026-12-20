//! Underground labyrinths: mazes of stone corridors below the Overworld, reached by a shaft
//! from a mossy ring at the surface. Dead ends hide chests, zombie spawners hum in the
//! corridors, and the treasure room at the centre holds the best loot.
//!
//! A labyrinth is a structure (`data/cursedwalking/worldgen/structure/labyrinth.json`) of the
//! type this file registers: one piece over the whole maze, which every chunk it crosses
//! places its own part of. The maze itself is worked out again, the same, for each chunk.

use std::sync::Arc;

use mod_api::{
    BlockKey, BlockMetadata, BlockState, BoundingBox, Compound, FoundStructure, GenerationContext, HeightmapType,
    PieceContext, Registrar, StructureError, StructurePiece, StructureType, Tag,
};

use crate::city::{hash, mix, roll};

/// Cells a side, and the blocks a cell takes (3 of corridor and 1 of wall).
pub const CELLS: i32 = 17;
const PITCH: i32 = 4;
/// Blocks a side, walls included.
pub const SIZE: i32 = CELLS * PITCH + 1;
/// The treasure room: these cells, in both directions, are one open hall.
const ROOM: std::ops::RangeInclusive<i32> = 7..=9;
/// Floor, three blocks of corridor, ceiling.
const HEIGHT: i32 = 5;
/// The maze's floor sits this far below the surface, at most at [`MAX_FLOOR`].
const DEPTH: i32 = 28;
const MAX_FLOOR: i32 = -12;

const LOOT: [&str; 3] = [
    "minecraft:chests/simple_dungeon",
    "minecraft:chests/abandoned_mineshaft",
    "minecraft:chests/stronghold_corridor",
];
const TREASURE: [&str; 2] = ["minecraft:chests/ancient_city", "minecraft:chests/stronghold_crossing"];

const BLOCKS: &[&str] = &[
    "minecraft:air",                   // 0
    "minecraft:stone_bricks",          // 1
    "minecraft:cracked_stone_bricks",  // 2
    "minecraft:mossy_stone_bricks",    // 3
    "minecraft:polished_andesite",     // 4
    "minecraft:gravel",                // 5
    "minecraft:cobweb",                // 6
    "minecraft:ladder",                // 7 (facing south)
    "minecraft:chest",                 // 8 (facing north)
    "minecraft:spawner",               // 9
    "minecraft:soul_lantern",          // 10
    "minecraft:chiseled_stone_bricks", // 11
    "minecraft:cobblestone",           // 12
    "minecraft:moss_block",            // 13
];

/// The maze's passages: whether each cell opens east and south.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Maze {
    east: Vec<bool>,
    south: Vec<bool>,
}

fn idx(i: i32, j: i32) -> usize {
    (i * CELLS + j) as usize
}

impl Maze {
    /// A perfect maze from `seed` (every cell reachable, by one way only), with the treasure
    /// room's cells opened into one hall.
    pub fn new(seed: u64) -> Self {
        let n = (CELLS * CELLS) as usize;
        let (mut east, mut south) = (vec![false; n], vec![false; n]);
        let mut seen = vec![false; n];
        let mut stack = vec![(0, 0)];
        seen[0] = true;
        let mut step = 0u64;
        while let Some(&(i, j)) = stack.last() {
            let mut next: Vec<(i32, i32)> = [(i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)]
                .into_iter()
                .filter(|&(a, b)| (0..CELLS).contains(&a) && (0..CELLS).contains(&b) && !seen[idx(a, b)])
                .collect();
            if next.is_empty() {
                stack.pop();
                continue;
            }
            step += 1;
            let (a, b) = next.swap_remove((mix(seed ^ step) % next.len() as u64) as usize);
            match (a - i, b - j) {
                (1, _) => east[idx(i, j)] = true,
                (-1, _) => east[idx(a, b)] = true,
                (_, 1) => south[idx(i, j)] = true,
                _ => south[idx(a, b)] = true,
            }
            seen[idx(a, b)] = true;
            stack.push((a, b));
        }
        for i in ROOM {
            for j in ROOM {
                if i < *ROOM.end() {
                    east[idx(i, j)] = true;
                }
                if j < *ROOM.end() {
                    south[idx(i, j)] = true;
                }
            }
        }
        Maze { east, south }
    }

    pub fn opens_east(&self, i: i32, j: i32) -> bool {
        (0..CELLS).contains(&i) && (0..CELLS).contains(&j) && self.east[idx(i, j)]
    }

    pub fn opens_south(&self, i: i32, j: i32) -> bool {
        (0..CELLS).contains(&i) && (0..CELLS).contains(&j) && self.south[idx(i, j)]
    }

    /// How many ways lead out of cell (i, j).
    pub fn exits(&self, i: i32, j: i32) -> usize {
        [self.opens_east(i, j), self.opens_east(i - 1, j), self.opens_south(i, j), self.opens_south(i, j - 1)]
            .into_iter()
            .filter(|&o| o)
            .count()
    }

    /// Whether maze-local block (bx, bz) is corridor (not wall).
    pub fn open(&self, bx: i32, bz: i32) -> bool {
        let (i, j) = (bx / PITCH, bz / PITCH);
        match (bx % PITCH == 0, bz % PITCH == 0) {
            (false, false) => true,
            (true, true) => {
                // Posts stand at every corner but inside the treasure room.
                let (i, j) = (i - 1, j - 1);
                ROOM.contains(&i) && ROOM.contains(&(i + 1)) && ROOM.contains(&j) && ROOM.contains(&(j + 1))
            }
            (true, false) => self.opens_east(i - 1, j),
            (false, true) => self.opens_south(i, j - 1),
        }
    }
}

pub fn in_room(i: i32, j: i32) -> bool {
    ROOM.contains(&i) && ROOM.contains(&j)
}

/// What cell (i, j) holds besides corridor: dead ends hold chests, some corridors spawners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feature {
    None,
    Chest,
    Spawner,
}

pub fn feature(maze: &Maze, seed: u64, i: i32, j: i32) -> Feature {
    if in_room(i, j) || (i, j) == (0, 0) {
        return Feature::None;
    }
    let r = roll(seed, i, 7, j);
    if maze.exits(i, j) == 1 && r < 0.45 {
        Feature::Chest
    } else if r > 0.965 {
        Feature::Spawner
    } else {
        Feature::None
    }
}

pub struct Labyrinth {
    keys: Vec<BlockKey>,
}

impl Labyrinth {
    pub fn new(r: &mut dyn Registrar) -> Self {
        Self { keys: BLOCKS.iter().map(|id| r.block_key(id)).collect() }
    }
}

impl StructureType for Labyrinth {
    fn find_generation_point(&self, context: &mut dyn GenerationContext) -> Option<FoundStructure> {
        let chunk = context.chunk();
        let (x0, z0) = (chunk.x * 16, chunk.z * 16);
        // The shaft comes up in the maze's first cell; not out of water.
        let (sx, sz) = (x0 + 2, z0 + 2);
        let surface = context.base_height(sx, sz, HeightmapType::WorldSurfaceWg);
        if context.base_height(sx, sz, HeightmapType::OceanFloorWg) < surface || surface <= context.sea_level() {
            return None;
        }
        let y0 = (surface - DEPTH).min(MAX_FLOOR).max(context.min_y() + 8);
        let seed = mix(context.seed() as u64 ^ mix(((chunk.x as i64) << 32 ^ chunk.z as i64 & 0xFFFF_FFFF) as u64 ^ 0x1AB));
        let piece = MazePiece { x0, y0, z0, surface, seed, keys: self.keys.clone(), maze: Maze::new(seed) };
        Some(FoundStructure { position: [x0 + SIZE / 2, y0, z0 + SIZE / 2], pieces: vec![Arc::new(piece)] })
    }

    fn load_piece(&self, _metadata: &dyn BlockMetadata, tag: &Compound) -> Result<Arc<dyn StructurePiece>, StructureError> {
        let int = |k: &str| match tag.get(&k.into()) {
            Some(Tag::Int(v)) => Ok(*v),
            _ => Err(StructureError(format!("labyrinth without {k}"))),
        };
        let seed = match tag.get(&"seed".into()) {
            Some(Tag::Long(v)) => *v as u64,
            _ => return Err(StructureError("labyrinth without seed".into())),
        };
        Ok(Arc::new(MazePiece {
            x0: int("x0")?,
            y0: int("y0")?,
            z0: int("z0")?,
            surface: int("surface")?,
            seed,
            keys: self.keys.clone(),
            maze: Maze::new(seed),
        }))
    }
}

#[derive(Debug)]
struct MazePiece {
    x0: i32,
    y0: i32,
    z0: i32,
    surface: i32,
    seed: u64,
    keys: Vec<BlockKey>,
    maze: Maze,
}

impl MazePiece {
    fn chest(&self, ctx: &mut dyn PieceContext, s: &[BlockState], pos: [i32; 3], table: &str, salt: i32) {
        ctx.set_block(pos, s[8]);
        let mut nbt = Compound::new();
        nbt.insert("id".into(), Tag::String("minecraft:chest".into()));
        nbt.insert("LootTable".into(), Tag::String(table.into()));
        nbt.insert("LootTableSeed".into(), Tag::Long(hash(self.seed, pos[0], salt, pos[2]) as i64));
        ctx.block_entity(pos, nbt);
    }

    fn zombie(&self, ctx: &mut dyn PieceContext, pos: [f64; 3]) {
        let mut nbt = Compound::new();
        nbt.insert("id".into(), Tag::String("minecraft:zombie".into()));
        nbt.insert("Pos".into(), Tag::List(pos.iter().map(|v| Tag::Double(v.to_bits())).collect()));
        nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
        nbt.insert("horizon:finalize".into(), Tag::Byte(1));
        ctx.entity(nbt);
    }
}

impl StructurePiece for MazePiece {
    fn bounding_box(&self) -> BoundingBox {
        let top = (self.surface + 3).max(self.y0 + HEIGHT);
        BoundingBox::new([self.x0, self.y0, self.z0], [self.x0 + SIZE - 1, top, self.z0 + SIZE - 1])
    }

    fn post_process(&self, ctx: &mut dyn PieceContext) -> Result<(), StructureError> {
        let s: Vec<BlockState> = self
            .keys
            .iter()
            .enumerate()
            .map(|(i, &k)| match i {
                7 => ctx.state_with(k, &[("facing", "south")]),
                8 => ctx.state_with(k, &[("facing", "north")]),
                _ => ctx.state(k),
            })
            .collect();
        let clip = ctx.chunk_box();
        let (bx0, bx1) = ((clip.min[0] - self.x0).max(0), (clip.max[0] - self.x0).min(SIZE - 1));
        let (bz0, bz1) = ((clip.min[2] - self.z0).max(0), (clip.max[2] - self.z0).min(SIZE - 1));
        let y0 = self.y0;
        let wall = |r: f64| if r < 0.2 { 2 } else if r < 0.4 { 3 } else { 1 };
        for bx in bx0..=bx1 {
            for bz in bz0..=bz1 {
                let (x, z) = (self.x0 + bx, self.z0 + bz);
                let open = self.maze.open(bx, bz);
                let (i, j) = (bx / PITCH, bz / PITCH);
                let room = in_room(i, j) && open;
                for dy in 0..HEIGHT {
                    let r = roll(self.seed, bx, dy, bz);
                    let b = if dy == 0 {
                        if room { 11 } else if r < 0.15 { 5 } else if r < 0.25 { 12 } else { 4 }
                    } else if dy == HEIGHT - 1 {
                        if r < 0.08 { 13 } else { wall(r) }
                    } else if !open {
                        wall(r)
                    } else if dy == HEIGHT - 2 && r < 0.04 {
                        6
                    } else {
                        0
                    };
                    ctx.set_block([x, y0 + dy, z], s[b]);
                }
            }
        }
        // Each cell's centre: a chest, a spawner, or the treasure room's lanterns and hoard.
        for i in 0..CELLS {
            for j in 0..CELLS {
                let c = [self.x0 + i * PITCH + 2, y0 + 1, self.z0 + j * PITCH + 2];
                if !clip.is_inside(c) {
                    continue;
                }
                let at = |dx: f64, dz: f64| [c[0] as f64 + 0.5 + dx, c[1] as f64, c[2] as f64 + 0.5 + dz];
                match feature(&self.maze, self.seed, i, j) {
                    Feature::Chest => {
                        let table = LOOT[(roll(self.seed, i, 8, j) * LOOT.len() as f64) as usize % LOOT.len()];
                        self.chest(ctx, &s, c, table, 1);
                        if roll(self.seed, i, 9, j) < 0.4 {
                            self.zombie(ctx, at(0.0, -1.0));
                        }
                    }
                    Feature::Spawner => {
                        ctx.set_block(c, s[9]);
                        let mut entity = Compound::new();
                        entity.insert("id".into(), Tag::String("minecraft:zombie".into()));
                        let mut data = Compound::new();
                        data.insert("entity".into(), Tag::Compound(entity));
                        let mut nbt = Compound::new();
                        nbt.insert("id".into(), Tag::String("minecraft:mob_spawner".into()));
                        nbt.insert("SpawnData".into(), Tag::Compound(data));
                        ctx.block_entity(c, nbt);
                    }
                    Feature::None if in_room(i, j) => {
                        let corner = (i == *ROOM.start() || i == *ROOM.end()) && (j == *ROOM.start() || j == *ROOM.end());
                        if corner {
                            ctx.set_block(c, s[10]);
                        } else if (i, j) == (8, 8) {
                            self.chest(ctx, &s, c, TREASURE[0], 2);
                            self.chest(ctx, &s, [c[0] + 1, c[1], c[2]], TREASURE[1], 3);
                        } else {
                            self.zombie(ctx, at(0.0, 0.0));
                        }
                    }
                    Feature::None => {}
                }
            }
        }
        // The shaft: up from the first cell, through its ceiling, to a ring at the surface.
        let top = self.surface;
        for y in y0 + HEIGHT - 1..=top + 2 {
            for bx in 0..=PITCH {
                for bz in 0..=PITCH {
                    let pos = [self.x0 + bx, y, self.z0 + bz];
                    if !clip.is_inside(pos) {
                        continue;
                    }
                    let inside = (1..PITCH).contains(&bx) && (1..PITCH).contains(&bz);
                    let b = if inside {
                        0
                    } else if y >= top {
                        if y == top && roll(self.seed, bx, y, bz) < 0.7 { 3 } else { 0 }
                    } else {
                        wall(roll(self.seed, bx, y, bz))
                    };
                    ctx.set_block(pos, s[b]);
                }
            }
        }
        for y in y0 + 1..top {
            let pos = [self.x0 + 2, y, self.z0 + 1];
            if clip.is_inside(pos) {
                ctx.set_block(pos, s[7]);
            }
        }
        Ok(())
    }

    fn add_additional_save_data(&self, tag: &mut Compound) {
        for (k, v) in [("x0", self.x0), ("y0", self.y0), ("z0", self.z0), ("surface", self.surface)] {
            tag.insert(k.into(), Tag::Int(v));
        }
        tag.insert("seed".into(), Tag::Long(self.seed as i64));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cells reachable from the entrance, walking the open walls.
    fn reachable(m: &Maze) -> usize {
        let mut seen = vec![false; (CELLS * CELLS) as usize];
        let mut todo = vec![(0, 0)];
        seen[0] = true;
        while let Some((i, j)) = todo.pop() {
            for (a, b, open) in [
                (i + 1, j, m.opens_east(i, j)),
                (i - 1, j, m.opens_east(i - 1, j)),
                (i, j + 1, m.opens_south(i, j)),
                (i, j - 1, m.opens_south(i, j - 1)),
            ] {
                if open && !seen[idx(a, b)] {
                    seen[idx(a, b)] = true;
                    todo.push((a, b));
                }
            }
        }
        seen.iter().filter(|&&s| s).count()
    }

    #[test]
    fn every_cell_is_reachable_and_the_maze_is_deterministic() {
        for seed in [1, 42, 99_999] {
            let m = Maze::new(seed);
            assert_eq!(m, Maze::new(seed));
            assert_eq!(reachable(&m), (CELLS * CELLS) as usize);
        }
        assert_ne!(Maze::new(1), Maze::new(2));
    }

    #[test]
    fn outer_walls_are_closed_and_the_room_is_open() {
        let m = Maze::new(5);
        for k in 0..SIZE {
            assert!(!m.open(0, k) && !m.open(SIZE - 1, k) && !m.open(k, 0) && !m.open(k, SIZE - 1));
        }
        let (a, b) = (*ROOM.start() * PITCH + 1, *ROOM.end() * PITCH + 3);
        for bx in a..=b {
            for bz in a..=b {
                assert!(m.open(bx, bz), "room block {bx},{bz}");
            }
        }
    }

    #[test]
    fn dead_ends_hold_chests() {
        let m = Maze::new(77);
        let (mut chests, mut spawners) = (0, 0);
        for i in 0..CELLS {
            for j in 0..CELLS {
                match feature(&m, 77, i, j) {
                    Feature::Chest => {
                        assert_eq!(m.exits(i, j), 1);
                        chests += 1;
                    }
                    Feature::Spawner => spawners += 1,
                    Feature::None => {}
                }
            }
        }
        assert!(chests >= 10 && chests < 60, "{chests}");
        assert!(spawners >= 2 && spawners < 25, "{spawners}");
    }
}
