# Horizon Walking

A port of the gameplay of the **Cursed Walking** zombie-apocalypse modpack to
[Horizon](https://playhorizon.dev), Minecraft Java 26.3 rewritten in Rust.

Horizon can't run Forge or Fabric jars, so this is a rebuild, not a repack. Behaviour is written
against Horizon's mod API (`mod_api`). Content is plain data and assets, and a pack definition can
later pull in any Java mods whose content Horizon can carry over.

## Mods

| Mod | Kind | What it does |
| --- | --- | --- |
| [`mods/cursedwalking`](mods/cursedwalking) | WebAssembly + content | The core loop, noise, special zombies, medical supplies and guns (slices 1 to 3, below) |

### Slice 1: core gameplay

| Cursed Walking feature | Here |
| --- | --- |
| Zombies everywhere | Overworld monster cap raised to 110 (vanilla 70), and 80% of natural skeleton, creeper, spider and other hostile spawns refused, so zombies fill the cap. Zombies don't burn in daylight. |
| Zombie variants | **Walker** (slow), **Runner** (+45% speed, −25% health), **Brute** (+150% health, +50% damage, armour, knockback resistance), **Military** (iron and chain armour). All have +16 follow range. |
| Difficulty Scaling | From day 3, zombies gain +3% health, +2% damage and +0.5% speed per day, with caps. |
| The Hordes | Every 3rd night from day 3: a warning at dusk, a boss bar, and waves every 30 s that spawn in a 24–40 block ring and hunt each player. Waves grow with every horde survived. |
| Infection | A damaging zombie hit has a 15% chance to infect. Over one in-game day it goes Bitten → Fever → Delirium → Turning, piling on hunger, weakness, slowness, nausea and finally wither. If it kills you, a zombie with your name rises where you fell. |
| Cure | **Antidote**: shapeless recipe from a glass bottle, golden carrot, fermented spider eye and glistering melon slice. Drink it to cure the infection. |

Every number above is in the server config, `config/cursedwalking-server.toml`, which is written
on first start and reloaded while the game runs.

### Slice 2: noise, special zombies, medical supplies

| Cursed Walking feature | Here |
| --- | --- |
| Zombies hear you | Idle zombies walk over to a block a player breaks within 12 blocks, and to any explosion within 64. |
| Special zombies | From day 2, three rarer variants, each named and sized so you can spot it. The **Screamer** (×0.9 size, frail, fast) screams when it sees you and sends every idle zombie within 40 blocks after you, even ones that can't see you. The **Bloater** (×1.25) bursts when it dies, a 2.5-power blast that hurts but breaks no blocks. The **Juggernaut** (×1.45, +300% health, +75% damage, armour, a netherite chestplate, immune to knockback) is slow. |
| Medical supplies | A **Bandage** (wool + string → 2) gives Regeneration II for 5 s. A **Medkit** (2 bandages, honey bottle, golden carrot, leather) heals 4 hearts at once, regenerates for 10 s, and pushes an infection back by a quarter of its course, without curing it. |
| Loot | A freshly opened chest from any vanilla chest loot table can hold bandages (35%), a medkit (10%) or an antidote (6%). |

### Slice 3: guns

| Gun | Damage | Fire rate | Range | Ammo (crafted from) | Heard from |
| --- | --- | --- | --- | --- | --- |
| **Pistol** | 7 | 2 a second | 48 | Pistol Ammo ×8 (gunpowder, copper ingot) | 48 blocks |
| **Shotgun** | 8 pellets × 4 | every 1.2 s | 20 | Shotgun Shell ×4 (gunpowder, paper, iron nugget) | 64 blocks |
| **Rifle** | 18 | every 1.5 s | 96 | Rifle Ammo ×4 (2 gunpowder, copper ingot, iron nugget) | 80 blocks |

Right-click to fire. Shots hit instantly along your aim, stop at the first block, and do 1.5×
damage on a hit in the top quarter of a body (a headshot). Each shot uses one round, except in
creative, and wears the gun by 1 (pistol 350 shots, shotgun 250, rifle 300). An empty gun just
clicks. Gunfire is loud: idle zombies come to where you fired.

Guns are crafted from iron ingots, a tripwire hook and planks, plus gunpowder for the shotgun and
a spyglass for the rifle. Military zombies drop pistol ammo or shells 35% of the time, fresh
chests hold ammo 30% of the time, and 4% hold a gun.

### Not yet (later slices)

Zombies drawn to light, thirst, reloading and magazines, vehicles, ruined cities, and a pack definition that pulls in
carried-over content mods.

## Status

The mod is pinned to Horizon **nightly-2026-11-22** (`f1bb66f`), and was played through in that
build by driving the game with `horizon-ctl`. Each feature was checked in game:

- Spawn mix: on the same seed, creepers went from 18 to 0, skeletons from 15 to 5 and zombies
  from 7 to 9 at first load, and the cap filled to about 67 zombies.
- Variants: the four health tiers appear, and military zombies wear their armour.
- No sunburn: zombies stay at full health under the noon sun while skeletons burn.
- Day scaling: day-20 walkers and runners have exactly the predicted max health.
- Horde night: the warning, the start message, the boss bar and the waves all work, and horde
  zombies target the player.
- Infection: a bite infects, the stages and their messages progress, the player rises as a
  named zombie on death, and the antidote cures.

Slice 2 was checked the same way:

- Noise: after a block broke, three of four idle zombies about 10 blocks away walked to it
  within 5 s. After a blast, four of five zombies 15 to 20 blocks away walked to it.
- Specials: in 40 zombies summoned on day 20, all seven variants appeared, with the right names
  and sizes.
- Screamer: zombies hidden behind a wall stayed put for 10 s. Once a screamer saw the player,
  all of them walked around the wall to the player.
- Bloater: its burst killed a weakened player ("blown up by Bloater") and left the floor intact.
- Bandage and medkit: the bandage gave Regeneration II. The medkit delayed an infection, which
  resumed and reached Turning afterwards.
- Loot: of 9 freshly opened dungeon chests, 3 held bandages and 2 a medkit.

Slice 3 was checked the same way:

- Pistol: each shot used one round and did about 7 damage. The shotgun killed a zombie at 4
  blocks in one shot.
- Rifle: at 40 blocks it did 17.7 damage to the body and 26.6 to the head. A glass wall in the
  way stopped the shot, and a second shot during the cooldown did not fire.
- An empty gun clicked and used nothing, each shot wore the gun by 1, and creative used no
  ammo.
- A rifle shot into the sky drew idle zombies from 11 blocks to the shooter within 6 s.
- 12 military zombies dropped 17 pistol rounds. Of 12 fresh dungeon chests, 5 held ammo and 1
  a pistol.

To move to a newer Horizon, run `cargo horizon-mod update --horizon <build>` and rebuild. Handle
methods differ between builds.

## Build

You need Rust and the mod tool. See the Horizon docs: [Set up the mod tool](https://playhorizon.dev/docs/make-a-mod).

```sh
cargo install --locked --git https://github.com/horizon-rust/horizon cargo-horizon-mod
cd mods/cursedwalking
cargo test                      # the rules and the config reader
cargo horizon-mod build --wasm  # -> target/horizon-mod/cursedwalking.hmod
```

## Play

1. In the Horizon launcher, open your instance's folder: **Open folder** in its ⋮ menu.
2. Copy `cursedwalking.hmod` into `horizon-mods/`.
3. Add the line `mod.cursedwalking:true` to `horizon-mods.txt`.
4. Start the instance and make a new world.

Handy for testing: `/time set 84500` jumps to just before dusk on day 3, the first horde night.
For a quick infection test, set `infection_chance = 1.0` and `infection_ticks_to_death = 1200` in
the config.

### Testing with agent control

`horizon-ctl`, beside the game in the launcher's `versions/<tag>/` folder, drives a running game.
An isolated game folder keeps tests away from your own saves:

```sh
HORIZON_HOME=/tmp/hzn/home horizon-ctl --socket /tmp/hzn/ctl.sock launch \
  --world CWTest --seed 42 --wait --game-dir /tmp/hzn/game
horizon-ctl --socket /tmp/hzn/ctl.sock command 'time set 84500'
horizon-ctl --socket /tmp/hzn/ctl.sock entities 64 zombie
```

Put the `.hmod` in `/tmp/hzn/game/horizon-mods/`, and `mod.cursedwalking:true` in
`/tmp/hzn/game/horizon-mods.txt`, before you launch.

## Layout

- `mods/cursedwalking/src/rules.rs` holds the gameplay rules as pure, unit-tested functions.
- `mods/cursedwalking/src/config.rs` holds the server config and its reader.
- `mods/cursedwalking/src/lib.rs` wires the rules to Horizon's hooks.
- `mods/cursedwalking/data`, `assets` hold the antidote item, its recipe, model and name.
