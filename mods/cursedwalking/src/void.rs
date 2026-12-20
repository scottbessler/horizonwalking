//! The Void: the dark dimension under the Overworld, where the ores for advanced guns and the
//! best armour are.
//!
//! As in the pack, you reach it at 0, -64, 0: the bedrock under the world's centre is open
//! there, and falling through it drops you into a chamber at the Void's centre. To leave, dig
//! or build upwards: reaching y = [`CEILING`], just under its bedrock roof, brings you back to
//! the Overworld.
//!
//! The terrain is the game's own: vast caverns between a bedrock floor and roof (the vanilla
//! `caves` noise settings) in the dripstone caves biome, dark and full of zombies. In this
//! Horizon build a wasm mod can neither run a chunk generator nor ship worldgen data, only name
//! the game's own, so the Void's ores go in as each new Void chunk loads: lavendite, onyx and,
//! deep down, bismuth, in small clusters, replacing stone and deepslate.

use mod_api::{BlockKey, BlockUpdateFlags, DimensionSettings, EntityRef, Heightmap, PlayerRef, ServerHost, Text};

pub const DIMENSION: &str = "cursedwalking:void";
const OVERWORLD: &str = "minecraft:overworld";
pub const FLOOR: i32 = -64;
/// The Void's terrain, from the `caves` noise settings, stops under its roof here.
const TERRAIN_TOP: i32 = 120;
/// Climbing above this in the Void, just under its roof, takes you back to the Overworld.
pub const CEILING: f64 = 116.0;
/// The bedrock left open under the world's centre.
pub const ENTRANCE: [i32; 2] = [0, 0];
/// Where a player leaving the Void for an Overworld column not yet loaded waits, drifting, to
/// be put on the ground.
const ARRIVAL_Y: f64 = 150.0;
/// The chamber at the Void's centre that arrivals land in: its floor's y.
const CHAMBER_Y: i32 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ore {
    Lavendite,
    Onyx,
    Bismuth,
}

impl Ore {
    pub fn block(self) -> &'static str {
        match self {
            Ore::Lavendite => "cursedwalking:lavendite_ore",
            Ore::Onyx => "cursedwalking:onyx_ore",
            Ore::Bismuth => "cursedwalking:bismuth_ore",
        }
    }
}

fn hash(seed: i64, x: i32, y: i32, z: i32, salt: u64) -> u64 {
    let mut h = (seed as u64) ^ salt;
    for v in [x as i64 as u64, y as i64 as u64, z as i64 as u64] {
        h = h.wrapping_add(v).wrapping_add(0x9E37_79B9_7F4A_7C15);
        h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 31;
    }
    h
}

/// The ore of the 4-block cell holding (x, y, z), if the cell is a deposit.
fn deposit(seed: i64, x: i32, y: i32, z: i32) -> Option<Ore> {
    let roll = hash(seed, x >> 2, y >> 2, z >> 2, 4) % 1000;
    if y < -20 && roll < 6 {
        Some(Ore::Bismuth)
    } else if y < 24 && (6..22).contains(&roll) {
        Some(Ore::Onyx)
    } else if (-40..100).contains(&y) && (22..42).contains(&roll) {
        Some(Ore::Lavendite)
    } else {
        None
    }
}

/// The ore meant to be at (x, y, z): half the blocks of a deposit's cell.
pub fn ore_at(seed: i64, x: i32, y: i32, z: i32) -> Option<Ore> {
    deposit(seed, x, y, z).filter(|_| hash(seed, x, y, z, 5) % 2 == 0)
}

/// Every ore position of chunk (cx, cz), cell by cell, so empty cells cost one hash.
pub fn chunk_ores(seed: i64, cx: i32, cz: i32) -> Vec<([i32; 3], Ore)> {
    let mut out = Vec::new();
    for cell_x in 0..4 {
        for cell_z in 0..4 {
            for cell_y in (FLOOR + 1) >> 2..TERRAIN_TOP >> 2 {
                let base = [cx * 16 + cell_x * 4, cell_y * 4, cz * 16 + cell_z * 4];
                if deposit(seed, base[0], base[1], base[2]).is_none() {
                    continue;
                }
                for dx in 0..4 {
                    for dy in 0..4 {
                        for dz in 0..4 {
                            let p = [base[0] + dx, base[1] + dy, base[2] + dz];
                            if p[1] > FLOOR + 4 {
                                if let Some(ore) = ore_at(seed, p[0], p[1], p[2]) {
                                    out.push((p, ore));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

/// The Void's level: dark, without sky or day, caverns from the vanilla `caves` noise settings
/// in the dripstone caves biome, so zombies roam it.
pub fn settings() -> DimensionSettings {
    DimensionSettings {
        min_y: FLOOR,
        height: 192,
        logical_height: 192,
        has_skylight: false,
        noise_settings: "minecraft:caves".into(),
        biome: "minecraft:dripstone_caves".into(),
        has_fixed_time: true,
        ambient_light: 0.04,
        skybox: "none".into(),
        sky_color: Some("#120b1c".into()),
        fog_color: Some("#1c1029".into()),
        day_cycle: "none".into(),
        bed_can_sleep: "never".into(),
        bed_can_set_spawn: "never".into(),
        ..DimensionSettings::default()
    }
}

/// Places the ores of a new Void chunk, in stone and deepslate only.
pub fn place_ores(host: &mut dyn ServerHost, chunk: [i32; 2]) {
    let Some(level) = host.level(DIMENSION) else { return };
    let Some(seed) = level.seed(&*host) else { return };
    let rock: Vec<BlockKey> = ["minecraft:stone", "minecraft:deepslate"].iter().filter_map(|id| host.block_key(id)).collect();
    let ores: Vec<_> = [Ore::Lavendite, Ore::Onyx, Ore::Bismuth]
        .into_iter()
        .filter_map(|o| Some((o, host.block_key(o.block()).and_then(|k| host.block_state_default(k))?)))
        .collect();
    for (pos, ore) in chunk_ores(seed, chunk[0], chunk[1]) {
        let Some(&(_, state)) = ores.iter().find(|(o, _)| *o == ore) else { continue };
        if level.block_state(&*host, pos).is_some_and(|s| rock.contains(&s.block())) {
            let _ = level.set_block(host, pos, state, BlockUpdateFlags::CLIENTS);
        }
    }
}

/// Keeps the entrance open: the bedrock at the world's centre, wherever it is loaded.
pub fn open_entrance(host: &mut dyn ServerHost) {
    let Some(level) = host.level(OVERWORLD) else { return };
    let (Some(air), Some(bedrock)) = (host.block_state_id("minecraft:air"), host.block_key("minecraft:bedrock")) else {
        return;
    };
    open_bedrock(host, level, air, bedrock);
}

fn open_bedrock(host: &mut dyn ServerHost, level: mod_api::LevelRef, air: mod_api::BlockState, bedrock: BlockKey) {
    for y in FLOOR..=FLOOR + 4 {
        let pos = [ENTRANCE[0], y, ENTRANCE[1]];
        if level.is_loaded(&*host, pos) && level.block_state(&*host, pos).map(|s| s.block()) == Some(bedrock) {
            let _ = level.set_block(host, pos, air, BlockUpdateFlags::CLIENTS);
        }
    }
}

fn slow_fall(host: &mut dyn ServerHost, entity: EntityRef, seconds: i32) {
    if let (Some(living), Some(key)) = (host.living(entity), host.effect_key("minecraft:slow_falling")) {
        living.add_effect(host, &mod_api::ActiveEffect::new(key, seconds * 20, 0, false, false, true));
    }
}

/// The ground at (x, z) in `dimension`, if its column is loaded.
fn ground(host: &dyn ServerHost, dimension: &str, x: f64, z: f64) -> Option<f64> {
    let column = (x.floor() as i32, z.floor() as i32);
    let heights = host.surface_heights(dimension, &[column], Heightmap::MotionBlockingNoLeaves).ok()?;
    heights.first().copied().flatten().map(|h| h as f64)
}

/// Moves players who fell through the entrance into the Void and those who climbed high enough
/// back out, and puts arrivals waiting in the air on the ground once it has loaded. `landing`
/// holds those arrivals.
pub fn move_players(host: &mut dyn ServerHost, landing: &mut Vec<u128>) {
    for player in host.players().server_players() {
        let entity = player.entity();
        let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) else { continue };
        let dimension = crate::level_name(&*host, level);
        if dimension == OVERWORLD && at[1] < (FLOOR - 2) as f64 {
            let chamber = [ENTRANCE[0] as f64 + 0.5, CHAMBER_Y as f64, ENTRANCE[1] as f64 + 0.5];
            travel(host, player, DIMENSION, chamber, "cursedwalking.void.enter", landing);
        } else if dimension == DIMENSION && at[1] > CEILING {
            travel(host, player, OVERWORLD, at, "cursedwalking.void.leave", landing);
        } else if landing.contains(&player.uuid()) && dimension == DIMENSION {
            if carve_chamber(host, level) {
                let to = [ENTRANCE[0] as f64 + 0.5, CHAMBER_Y as f64, ENTRANCE[1] as f64 + 0.5];
                entity.teleport_to(host, to, None);
                entity.reset_fall_distance(host);
                landing.retain(|u| *u != player.uuid());
            }
        } else if landing.contains(&player.uuid()) {
            if let Some(y) = ground(&*host, &dimension, at[0], at[2]) {
                if y < at[1] {
                    entity.teleport_to(host, [at[0], y + 0.1, at[2]], None);
                    entity.reset_fall_distance(host);
                }
                landing.retain(|u| *u != player.uuid());
            }
        }
    }
}

/// Opens a 3x3, 3-high room at the Void's centre with a solid floor, once its chunk is loaded.
fn carve_chamber(host: &mut dyn ServerHost, level: mod_api::LevelRef) -> bool {
    let [cx, cz] = ENTRANCE;
    if !level.is_loaded(&*host, [cx, CHAMBER_Y, cz]) {
        return false;
    }
    let (Some(air), Some(floor)) = (host.block_state_id("minecraft:air"), host.block_key("minecraft:deepslate")) else {
        return false;
    };
    let Some(floor) = host.block_state_default(floor) else { return false };
    for x in cx - 1..=cx + 1 {
        for z in cz - 1..=cz + 1 {
            let _ = level.set_block(host, [x, CHAMBER_Y - 1, z], floor, BlockUpdateFlags::CLIENTS);
            for y in CHAMBER_Y..CHAMBER_Y + 3 {
                let _ = level.set_block(host, [x, y, z], air, BlockUpdateFlags::CLIENTS);
            }
        }
    }
    true
}

fn travel(host: &mut dyn ServerHost, player: PlayerRef, to: &str, at: [f64; 3], message: &str, landing: &mut Vec<u128>) {
    let entity = player.entity();
    // Into the Void, the chamber is carved on arrival; out of it, the Overworld's ground.
    let y = if to == DIMENSION { None } else { ground(&*host, to, at[0], at[2]) };
    entity.set_velocity(host, [0.0, 0.0, 0.0]);
    let arrive = if to == DIMENSION { at[1] } else { y.map_or(ARRIVAL_Y, |h| h + 0.1) };
    if entity.teleport_to_level(host, to, [at[0], arrive, at[2]], None) {
        entity.reset_fall_distance(host);
        slow_fall(host, entity, 10);
        if y.is_none() {
            landing.push(player.uuid());
        }
        let _ = player.tell(host, Text::translate(message, Vec::new()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn ores_are_deterministic_and_inside_their_chunk() {
        let a = chunk_ores(42, 3, -2);
        assert_eq!(a, chunk_ores(42, 3, -2));
        assert!(!a.is_empty());
        for ([x, y, z], ore) in a {
            assert!((48..64).contains(&x) && (-32..-16).contains(&z));
            assert!(y > FLOOR + 4 && y < TERRAIN_TOP);
            assert_eq!(ore_at(42, x, y, z), Some(ore));
        }
    }

    #[test]
    fn ores_are_rare_and_bismuth_is_deep() {
        let mut counts: HashMap<Ore, usize> = HashMap::new();
        for cx in 0..6 {
            for cz in 0..6 {
                for ([_, y, _], ore) in chunk_ores(7, cx, cz) {
                    if ore == Ore::Bismuth {
                        assert!(y < -20);
                    }
                    *counts.entry(ore).or_default() += 1;
                }
            }
        }
        let blocks = 36.0 * 16.0 * 16.0 * (TERRAIN_TOP - FLOOR) as f64;
        let share = |o| counts.get(&o).copied().unwrap_or(0) as f64 / blocks;
        assert!(share(Ore::Lavendite) > 0.001 && share(Ore::Lavendite) < 0.02, "{counts:?}");
        assert!(share(Ore::Onyx) > 0.001 && share(Ore::Onyx) < 0.02, "{counts:?}");
        assert!(share(Ore::Bismuth) > 0.00005 && share(Ore::Bismuth) < share(Ore::Lavendite), "{counts:?}");
    }
}
