# Horizon Walking

A port of the gameplay of the **Cursed Walking** zombie-apocalypse modpack to
[Horizon](https://playhorizon.dev), Minecraft Java 26.3 rewritten in Rust.

Horizon can't run Forge or Fabric jars, so this is a rebuild, not a repack. Behaviour is written
against Horizon's mod API (`mod_api`). Content is plain data and assets, and a pack definition can
later pull in any Java mods whose content Horizon can carry over.

## Mods

| Mod | Kind | What it does |
| --- | --- | --- |
| [`mods/cursedwalking`](mods/cursedwalking) | WebAssembly + content | The core loop (slice 1, below) |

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

### Not yet (later slices)

Zombies drawn to noise and light, mutant and special zombies, loot and medical items, thirst,
guns, vehicles, ruined cities, and a pack definition that pulls in carried-over content mods.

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

## Layout

- `mods/cursedwalking/src/rules.rs` holds the gameplay rules as pure, unit-tested functions.
- `mods/cursedwalking/src/config.rs` holds the server config and its reader.
- `mods/cursedwalking/src/lib.rs` wires the rules to Horizon's hooks.
- `mods/cursedwalking/data`, `assets` hold the antidote item, its recipe, model and name.
