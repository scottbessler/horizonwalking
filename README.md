# Horizon Walking

A port of the gameplay of the **Cursed Walking** zombie-apocalypse modpack to
[Horizon](https://playhorizon.dev), Minecraft Java 26.3 rewritten in Rust.

Horizon can't run Forge or Fabric jars, so this is a rebuild, not a repack. Behaviour is written
against Horizon's mod API (`mod_api`). Content is plain data and assets, and the Horizon Walking pack
(`packs/cursed-walking`) adds the original pack's world mods whose content Horizon carries over.

## Mods

| Mod | Kind | What it does |
| --- | --- | --- |
| [`mods/cursedwalking`](mods/cursedwalking) | WebAssembly + content | The core loop, noise, special zombies, medical supplies, guns, melee weapons, food variety, the Void, cities, labyrinths, the gunsmith table and backpacks (slices 1 to 13, below) |

### Slice 1: core gameplay

| Cursed Walking feature | Here |
| --- | --- |
| Zombies everywhere | Overworld monster cap raised to 110 (vanilla 70), and 80% of natural skeleton, creeper, spider and other hostile spawns refused, so zombies fill the cap. Zombies don't burn in daylight. |
| Zombie variants | **Walker** (slow), **Runner** (+45% speed, −25% health), **Brute** (+150% health, +50% damage, armour, knockback resistance), **Military** (iron and chain armour). All have +16 follow range. |
| Difficulty Scaling | From day 3, zombies gain +2% health, +1.5% damage and +0.25% speed per day. As in the pack, it stops at about day 100: triple health, 2.5× damage, +25% speed. |
| The Hordes | Every 10th night from day 10, as in the pack: a warning at dusk, a boss bar, and waves every 30 s that spawn in a 24–40 block ring and hunt each player. Waves grow with every horde survived. |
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

### Slices 3 and 4: guns

Guns play like the pack's gun mod, Timeless and Classics Zero:

| Control | What it does |
| --- | --- |
| Left click | Fire. Hold it for automatic guns. Semi-automatic guns fire once a click. |
| Right click (hold) | Aim down the sights: tighter spread, less recoil and a zoom (more with a red dot or scope). |
| **R** | Reload from the ammo you carry. The shotgun and the bolt rifle load one round at a time, and firing cuts that short. |
| **Z** | Fit the attachment in your off hand. With an empty off hand, take every attachment off. |

| Gun | Ammo | Action | Damage | Magazine | Attachments |
| --- | --- | --- | --- | --- | --- |
| **G17 Pistol** | 9mm | semi | 6 | 17 | sight, muzzle, magazine |
| **M1911** | .45 ACP | semi | 8 | 8 | sight, muzzle, magazine |
| **Desert Eagle** ★ | .50 AE | semi | 15 | 7 | sight, muzzle, magazine |
| **MP5** | 9mm | auto, 10/s | 5 | 30 | all four |
| **Vector** ★ | .45 ACP | auto, 20/s | 6 | 25 | all four |
| **M4A1** | 5.56mm | auto, 10/s | 7 | 30 | all four |
| **AK-47** | 7.62mm | auto, 10/s | 9 | 30 | all four |
| **M249** ★ | 5.56mm | auto, 10/s | 7 | 100 | sight, grip |
| **M870 Shotgun** | 12 gauge | pump | 8 × 4 | 6 | sight, grip |
| **AA-12** ★ | 12 gauge | auto, 5/s | 8 × 3.5 | 20 | sight, grip, magazine |
| **M14** | .308 | semi | 14 | 20 | all four |
| **M700 Rifle** | .308 | bolt | 22 | 5 | sight, muzzle |

★ Advanced guns. In the pack these need ores from the void dimension. Here they need diamonds
(the M249 also needs netherite scrap).

- **Attachments:** a Red Dot (zoom 1.4×, tighter aim) or a 4x Scope (zoom 3.5×, much tighter
  aim) on the sight, a Suppressor (heard from about a third as far, 5% less damage), a Vertical
  Grip (40% less recoil, tighter hip fire) and an Extended Magazine (+50% rounds). Each shows on
  the gun's model and icon.
- **Shooting:** shots hit instantly along your aim and stop at the first block. They do 1.5×
  damage on a headshot, and fall to half damage between a gun's effective and maximum range.
  Bullets ignore the usual damage cooldown, so automatic fire lands every round.
- **HUD:** the rounds loaded and carried sit beside the hotbar, with the fire mode. The item bar
  shows how full the magazine is, and the tooltip lists the stats and attachments.
- **Noise:** gunfire draws idle zombies. A suppressor cuts the distance.
- **Crafting:** guns and attachments use iron, a tripwire hook and planks, with copper, diamonds,
  a spyglass, glass, leather or wool. Ammo is shapeless from gunpowder plus copper, iron or gold.
- **Loot:** military zombies drop common ammo (9mm, 5.56, 7.62, shells), and sometimes an
  attachment. Fresh chests hold ammo, guns (one in five of those is an advanced gun) and
  attachments.
- **Art:** the gun, attachment and ammo pixel art and models are generated by
  `mods/cursedwalking/tools/gen_guns.py`. Edit and rerun it rather than editing the JSON or
  PNG files by hand.

### Slice 5: survival start, melee weapons, food variety

| Cursed Walking feature | Here |
| --- | --- |
| Starting kit | A new player wakes wearing a **Gas Mask** and leather boots, with a **Fire Axe** and 6 bread, once per player. A player who quit on the death screen gets it after respawning. |
| Melee weapons (Marbled's Arsenal in the pack) | Original weapons in the same spirit, crafted on a crafting table (see the table below). |
| Gas Mask | A helmet with 1 armour and its own worn look. Crafted from leather, wool, glass panes, an iron ingot and charcoal. |
| Food variety (Spice of Life: Apple Pie in the pack) | Of your last 16 foods, the third of the same kind fills 75%, then 50%, 25% and 10%, and the action bar says so. Every 5 different foods you have ever eaten grant a lasting extra heart, up to 10, kept through death. |

| Weapon | Damage | Attacks a second | Durability | Recipe |
| --- | --- | --- | --- | --- |
| **Fire Axe** | 9 | 0.9 | 400 | iron ingots, sticks, red dye |
| **Machete** | 6.5 | 1.8 | 350 | 2 iron ingots and a stick, diagonal |
| **Baseball Bat** | 5.5 (+1 knockback) | 1.3 | 200 | 2 logs and a stick, diagonal |
| **Spiked Bat** | 7 (+0.8 knockback) | 1.2 | 260 | a baseball bat and 3 iron nuggets |
| **Crowbar** | 6 | 1.4 | 600 | 4 iron ingots |
| **Sledgehammer** | 12 (+1.5 knockback) | 0.6 | 500 | an iron block on 2 sticks |
| **Katana** | 8 | 1.7 | 1200 | 2 diamonds, a stick and leather |

The art is drawn by `mods/cursedwalking/tools/gen_survival.py`, which reuses the gun generator's
helpers. Edit and rerun it rather than editing the files it writes.

### Slice 6: the Void

| Cursed Walking feature | Here |
| --- | --- |
| The Void, a dark dimension under the world | `cursedwalking:void`: vast dark caverns between a bedrock floor and roof, with no sky, sun or beds. Zombies roam it. |
| Entering at 0, -64, 0 | The bedrock under the world's centre is kept open. Fall through it and you land in a small chamber at the Void's centre, with 10 s of slow falling. |
| Leaving by building up | Dig or build up to y 116, just under the Void's roof, and you come back out on the Overworld's ground above (or high up, slow falling, if that ground isn't loaded yet). |
| Lavendite, Onyx, Bismuth ores | Only in the Void, in small clusters in its stone. **Lavendite** (iron pickaxe; y -40 to 100) is the commonest, **Onyx** (iron pickaxe; below y 24) next, **Bismuth** (diamond pickaxe; below y -20) rare. Silk touch and fortune work. Raw bismuth smelts into ingots. |
| Advanced guns from Void materials | The Desert Eagle and Vector need lavendite and onyx, and the M249 and AA-12 need bismuth, lavendite or onyx too. |
| Bismuth armour | Slightly better than netherite: 24 armour and 16 toughness for the set (netherite: 20 and 12), 15% knockback resistance a piece. Bismuth ingots with a netherite scrap in each piece. |

In this Horizon build a wasm mod can't run a chunk generator of its own or ship worldgen data,
only name the game's. So the Void's terrain is the game's `caves` noise settings, and the mod
places the ores as each new Void chunk loads. A native mod could give it terrain of its own.
The art is drawn by `mods/cursedwalking/tools/gen_void.py`.

### Slice 7: light and loot

| Cursed Walking feature | Here |
| --- | --- |
| Zombies drawn to light | At night, a player standing in block light of 10 or more (by torches, a lit base) or holding a torch, lantern or other light is seen from 24 blocks away: idle zombies in range walk over, through walls or not. Spectators and invisible players aren't. Set `noise_light = 0` to turn it off. |
| Scarce loot | The game's own chest loot is picked over: each stack is kept with a 55% chance and then holds half its items, rounded up (`loot_vanilla_keep`, `loot_vanilla_share`). Medical supplies, ammo and guns still turn up on top. |

### Slice 8: ruined cities

| Cursed Walking feature | Here |
| --- | --- |
| Ruined cities (Lost Cities in the pack) | A `cursedwalking:ruined_city` structure in any land biome: a rough disc of 16-block lots, 190 to 270 blocks across, in terraces that follow the land. Water and steep ground are left out. The game tries one in every 28 by 28 chunks (448 blocks). `/locate structure cursedwalking:ruined_city` finds one. |
| Streets | Cracked asphalt roads around every lot, with sidewalks. |
| Ruined buildings | Towers of up to 11 floors in the middle, houses at the edges, in five materials (stone brick, brick, concrete, white concrete, deepslate). Upper storeys crumble, many tops have collapsed, most windows are broken. Ladders run up through the floors. Some lots are rubble heaps or overgrown. |
| Loot | Chests on the floors with village, dungeon and mineshaft loot, thinned as in slice 7, plus the mod's medical supplies, ammo and guns. |
| Zombies | One in most buildings and two in the towers, on the lower floors, kept from despawning, with variants and day scaling like any other. |

The city type is Rust (`mods/cursedwalking/src/city.rs`): this Horizon build lets a wasm mod
register a structure type and load structures and structure sets from its data pack, though
not noise settings. Spacing and biomes are in `data/cursedwalking/worldgen/`.

Size and spacing follow the pack's Lost Cities profile (`custom2`): a city in about 1 of 2000
chunks, 100 to 180 blocks in radius. A structure can reach only 8 chunks, so ours stop at a
radius of 136, and they are spaced a little closer because there are no highways leading to them.

### Slice 9: underground labyrinths

| Cursed Walking feature | Here |
| --- | --- |
| Labyrinths | A `cursedwalking:labyrinth` structure under most land biomes: a maze of 17 by 17 cells (69 blocks square) of 3-wide stone brick corridors, about 28 blocks down (at most y -12), sealed from caves and water. About one per 640 blocks. `/locate structure cursedwalking:labyrinth` gives its north-west corner, where the entrance is. |
| Entrance | A mossy stone brick ring at the surface over a ladder shaft down into the maze's corner. |
| Dead ends | Almost half hold a chest (dungeon, mineshaft or stronghold loot, thinned, plus the mod's supplies), some with a zombie on guard. |
| Spawners | Zombie spawners in a few corridors. |
| Treasure room | An open hall at the centre, lit by soul lanterns and full of zombies, with two chests of ancient city and stronghold loot. |

The maze is a perfect maze (one way to every cell), worked out from the seed in
`mods/cursedwalking/src/labyrinth.rs`.

### Slice 10: gun sounds

Guns no longer borrow vanilla sounds. Each class has its own shot, three takes of it so bursts
don't repeat, heard up to 96 blocks away (the zombies' hearing is set apart, per gun):

| Sound | Guns |
| --- | --- |
| Pistol | Pistol, M1911 |
| Magnum | Desert Eagle |
| SMG | MP5, Vector |
| Rifle | M4A1, AK-47, M249 |
| Marksman | M14, hunting rifle |
| Shotgun | Shotgun, AA-12 |
| Suppressed | any gun with a suppressor |

Mechanical sounds: a dry click when empty, the magazine coming out and going in on a reload, a
shell going in for each shell of a tube-fed gun, and the pump or bolt cycling. Every sound has
a subtitle.

The sounds are synthesized, not recorded, by `mods/cursedwalking/tools/gen_sounds.py`. It
needs `pip install numpy soundfile` (soundfile encodes Ogg Vorbis), so the build doesn't run
it: rerun it after changing a sound and commit the `.ogg` files.

### Slice 11: the gunsmith table

Guns, attachments and ammo are now made at a **Gunsmith Table**, not the crafting table, as
with TaCZ's gun smith table. You make the table from three iron ingots over planks around a
crafting table, and an axe mines it.

Using the table opens a menu with every gun on the top rows, the attachments in the middle and
the ammo at the bottom. Each entry lists what it takes: green for what you carry, red for what
you lack. Clicking an entry takes the materials from your inventory and gives you the item. The
costs are the old crafting recipes' materials, with planks and wool matched by any kind.

The costs live in `RECIPES` and `AMMO` in `tools/gen_guns.py`, which writes them to
`src/gunsmith_recipes.rs` and removes the old crafting recipes. `tools/gen_gunsmith.py` draws
the table and writes its block, loot and recipe.

### Slice 12: the Horizon Walking pack

[`packs/cursed-walking`](packs/cursed-walking) is a Modrinth pack, `horizon-walking.mrpack`, that
Horizon's launcher imports and plays as its own profile. It holds the cursedwalking mod and the
original Cursed Walking's world mods that Horizon carries over. Which ones come over was taken from
the launcher's coverage report for the original pack: 15 of its 151 mods port as content, and most
of those are rebuilt here or don't help.

| Mod | Build | What comes over |
| --- | --- | --- |
| Terralith | 26.3 | Its fortified villages and desert outposts. Not its terrain or biomes: they override the vanilla overworld, which the port leaves out. |
| YUNG's Better Dungeons | 26.1 | Its dungeons, with spawners and chests |
| Ecologics | 26.3 | Its blocks, items and recipes (coconut and azalea wood and more). Not its trees, which need tree code of their own. |

YUNG's API and Lithostitched come along as dependencies, and Horizon covers what they provide.

The pack uses each mod's NeoForge build for the newest Minecraft up to 26.3, Horizon's own
version, not the original's Forge 1.20.1 builds. Data made for 1.20 ports badly: Terralith 1.20's
data stops a world from loading at all, and Ecologics 1.20's recipes don't load.

Left out:

- YUNG's Better Mineshafts: its mineshafts are built in code.
- Decorative Blocks and Immersive Weathering: no build Horizon can port.
- Tidal Towns: nothing carries over.
- Project: Vibrant Journeys: the pack importer wants a deep port.
- Cool Rain: client code.
- Farmer's Delight: ports only through the mod browser, because its cooking pot needs machine support.
- Create: its machines don't work in Horizon.

`update_index.py` writes `modrinth.index.json` from Modrinth, with each mod's build and its
required dependencies. `build_pack.py` zips the pack with the built mod. The launcher doesn't
unpack a pack's overrides, so `build_pack.py --install` imports and ports the pack, then puts the
cursedwalking mod into the profile itself.

### Slice 13: backpacks

Backpacks, after the pack's Sophisticated Backpacks:

| Backpack | Slots | Recipe |
| --- | --- | --- |
| **Backpack** | 27 | leather around string and a chest |
| **Military Backpack** | 54 | iron, leather and wool around a chest |

Hold one and use it to open it. Items move as in a chest: click, right-click for half,
shift-click across, number keys, Q and double-click. What a backpack holds is saved on the item,
so it keeps its contents when dropped, stored or handed to someone. Its tooltip shows how full it
is. The open backpack can't be moved while it's open, and a backpack won't go inside another.

Horizon's chest menus for mods move nothing when clicked, so `src/backpack.rs` moves the items
itself, the way vanilla's chest menu does. Number keys can't reach the off hand, and drag-placing
across several slots is ignored (the menu is redrawn as it was). `tools/gen_backpack.py` draws
the icons and writes the items and recipes.

### Not yet (later slices)

- The highways between the pack's cities, and what it scatters outside them: power lines, wind
  turbines, radio towers, cabins, supply houses and bunkers.
- Create-style machines and trains, which need machine support Horizon's mod API doesn't have yet.

## Status

The mod is pinned to Horizon **nightly-2026-12-20** (`c666da0`). Slices 1 to 12 were played
through in nightly-2026-11-22 (`f1bb66f`) by driving the game with `horizon-ctl`. Moving to
c666da0 needed no code changes: the update reported three changed API items, none of which
this mod's code relies on, and all 42 tests pass. A rebuild was enough, because the older build
imported a function the new game no longer allows wasm mods (`ClientHost::clipboard_text`), and
the new game refused it. In c666da0 the mod loads and the starting kit is given. The gunsmith
table opens and makes a G17. The pistol reloads, fires and kills a zombie, with its sound. The
cities and labyrinths are found with `/locate`. In the launcher-played pack it loads with
content from all 5 mods.

The rest of the mod was then re-checked in c666da0:

- Infection: a bite infects, the fever stage follows, and the antidote cures. An infected player
  who dies rises as a zombie with their name.
- Horde night: the dusk warning and start message appear, and the waves close to within 1 to 3
  blocks in 25 s.
- The Void: falling through the hole at 0, -64, 0 lands in the Void, and climbing to its roof
  returns to the Overworld.
- Light: at night, with the player sealed in a stone box, zombies stayed 10 to 31 blocks away in
  the dark. With a torch in hand, 11 zombies came to the box within 14 s.

To move to a later build, run `cargo horizon-mod update --horizon <short sha>` in
`mods/cursedwalking` and rebuild. The launcher keeps only the two newest builds.

Each feature was checked in game:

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

Slice 4 was checked the same way:

- M4A1: R loaded 30 rounds. Holding the trigger fired about 10 rounds a second. Recoil walked the
  shots up into headshots, and the zombie died. Aimed fire hit with every shot.
- AK-47: a 1.2 s burst used 12 rounds and killed a 32-health zombie.
- Pistol: holding the trigger fired once. The shotgun reloaded one shell at a time, and the pump
  and bolt blocked quick second shots. Switching slots cancelled a reload.
- Attachments: a scope and an extended magazine fitted to the M4A1, which then loaded 45 rounds.
  The shotgun refused a suppressor. Taking them off returned both, with the 15 extra rounds.
  Screenshots showed the scope, grip and magazine on the gun in hand and in the hotbar icon.
- Out of ammo: "Empty: press R to reload", and "No 7.62mm rounds to load".
- 20 military zombies dropped 5 stacks of shells and 7.62mm rounds.

Slice 5 was checked the same way:

- Starting kit: in a fresh world the player woke wearing the gas mask and boots, with the fire
  axe and 6 bread. After death and respawn there was no second kit.
- Food variety: five breads in a row filled 5, 5, 4, 3 and 1 food points, and from the third
  the action bar read "Bread is getting old: 75% as filling", then 50% and 25%.
- Hearts: after bread, an apple, a carrot, a cookie and a baked potato, max health went from 20
  to 22, and it was still 22 after death.
- Weapons: one full-strength hit on a zombie (2 armour) did 8.9 (fire axe), 6.4 (machete), 5.4
  (bat), 6.9 (spiked bat), 5.9 (crowbar), 11.8 (sledgehammer) and 7.9 (katana).
- Screenshots showed every icon in the hotbar, the sledgehammer in hand, and the gas mask worn.

Slice 6 was checked the same way:

- Entrance: the bedrock at 0, -64, 0 was gone. Falling through the hole put the player in the
  Void's centre chamber at full health, with "You fall into the Void".
- Ores: in fresh Void chunks, a 49 by 49 column from y -60 to 112 held 1394 lavendite, 530
  onyx and 75 bismuth ore blocks.
- Exit: climbing to y 117 put the player back in the Overworld on the ground at the same x and
  z, with "You climb out of the Void".
- Bismuth armour: the full set gave 24 armour and 16 toughness, and showed its worn look.

Slice 7 was checked the same way, with the player sealed in a stone box at night and six
zombies 20 blocks away:

- Empty-handed in the dark, they stayed 13 to 23 blocks away after 14 s. Holding a torch or a
  lantern, all six came to the box (about 3 blocks). A torch placed in the box did the same. A
  held torch at noon did not.
- 20 dungeon chests rolled straight from the game's table held 456 items. 20 opened in game held
  151 of the game's items, plus 26 of the mod's own.

Slice 8 was checked the same way, in two new worlds:

- `/locate` found a city 718 blocks from spawn in one world and 2561 in the other.
  Screenshots showed the streets, towers in the middle, houses at the edges, rubble and
  overgrown lots, broken windows and collapsed tops.
- 63 zombies stood in the city, all persistent and all set up by the mod (17 were runners).
- A chest on a first floor held the village toolsmith table. Opened, it held thinned vanilla
  loot and 14 rounds of 7.62mm.

Slice 9 was checked the same way, in a new world:

- `/locate` found a labyrinth 786 blocks from spawn. Its ring stood at the surface, and the
  ladder ran from y 79 down to the maze at y -12.
- The maze held 13 chests (the two in the treasure room among them, one with ancient city
  loot), 9 spawners, 4 soul lanterns and no water or lava.
- In the treasure room, 13 zombies were within 40 blocks and attacked at once.

Slice 10 was checked the same way:

- Measured before shipping: every file is mono with peaks under 0.9, and the shots are ordered
  from deep to bright as meant (spectral centroid: shotgun 358 Hz, marksman 459, magnum 578,
  rifle 689, pistol 868, SMG 1260).
- In game, firing an empty M4A1, reloading it and firing a burst, then loading and firing the
  shotgun, made the client decode 11 of the new files, with no missing-sound or decode errors
  in the log.

Slice 11 was checked the same way:

- Using a placed table opened its menu: 13 guns, 5 attachments and 7 ammo, each listing its
  cost in green or red.
- With 3 iron, a tripwire hook and a plank, clicking the G17 took exactly those and gave the
  pistol. A second click, with nothing left, gave a dry click and "Missing materials". With
  gunpowder and copper, the 9mm entry gave 8 rounds.
- `/recipe give` no longer knows the pistol's crafting recipe; it knows the table's.
- An axe breaks the table and drops it, and the drop is picked up.

Slice 12 was checked in the launcher and in game:

- The launcher imported the pack and ported its 3 content mods (2 libraries not needed). Playing
  the profile with the pinned Horizon loaded the cursedwalking mod and the mods' content, with no
  panics.
- In a new world (seed 42), with the same mods loaded through `horizon-ctl`, `/locate` found a
  Terralith fortified village and YUNG's dungeons, as well as our cities and labyrinths. YUNG's
  small dungeon 99 blocks from spawn was built: a spawner, a skull, chests and mossy cobblestone at
  y 0–11. Ecologics blocks placed, its items and recipes loaded, and no recipe failed to load.
- The 1.20.1 builds first tried here crashed world creation on a Terralith item modifier.

Slice 13 was checked in game on c666da0:

- Using a backpack opened a 3-row menu titled Backpack, and the military backpack a 6-row one.
- Clicking dirt into it and shift-clicking cobblestone in worked. Shift-clicking the military
  backpack in was refused with "A backpack won't go in a backpack", and clicking the open
  backpack's own slot moved nothing.
- Closed, the backpack held both stacks in its data, with "Holds 2 of 27 slots" in its tooltip.
  Dropped with Q and picked up again, it still held them, and reopening showed them.
- Right-click took half the dirt, a click put it down, and shift-clicks moved stacks back to the
  hotbar. Closing the menu with a stack on the cursor put the stack back in the inventory. Every
  item was still there after each step.
- The recipes loaded without errors.

Cities were then made bigger and closer (they had been 112 blocks across and up to 2600 blocks
apart), and checked in new worlds:

- In three worlds the city `/locate` found from spawn was 343, 375 and 400 blocks away. From 18
  points 4000 blocks out, it was 349 to 1353 blocks away, with a median near 590.
- Screenshots showed a city on both banks of a river and one on jungle hills. The first had 73
  zombies within 200 blocks. The middle 96 by 96 blocks of the second held 51 chests, and the
  game kept 20 ticks a second.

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

## Releasing

The launcher's GitHub importer takes only native mods, so a release holds a native build of the
same source, not the WebAssembly one:

```bash
python3 mods/cursedwalking/tools/build_release.py
```

1. Raise `version` in `mods/cursedwalking/horizon-mod.toml`, run the script and push.
2. Make a GitHub release tagged `v<version>` with `target/release/cursedwalking.hmod` attached. The
   importer uses the latest release.

After `cargo horizon-mod update` moves the mod to another Horizon build, check `GAME` and `MIXINS`
in the script against a fresh `cargo horizon-mod new probe --template native`. If `GAME` isn't that
build's Minecraft version, the launcher leaves the mod out of the game and only says so in its
build output.

## Play

### From GitHub

In the Horizon launcher, on the **Mods** page, choose **Add from GitHub** and paste this repo's
link:

```text
https://github.com/scottbessler/horizonwalking
```

Accept the warning about native mods, choose **Build**, then start the instance and make a new
world. Or on the command line:

```sh
horizon-launcher mods add-github https://github.com/scottbessler/horizonwalking --trust-native-code
horizon-launcher native-build --trust-native-code
```

The launcher compiles the mod on your computer, for the instance you have selected. Native mods
run with full access to your computer, and the Horizon registry hasn't reviewed this one. The
instance needs the Horizon build named in `mods/cursedwalking/Cargo.toml`, or a newer one the mod
still fits. `horizon-launcher mods update-github` fetches later releases. This installs the mod
alone, not the pack's extra world mods.

### From a file

1. Build the mod (above). In the Horizon launcher, open your instance's folder: **Open folder** in its ⋮ menu.
2. Copy `cursedwalking.hmod` into `horizon-mods/`.
3. Add the line `mod.cursedwalking:true` to `horizon-mods.txt`.
4. Start the instance and make a new world.

Use one way or the other in an instance, not both.

### The whole pack

Build the mod, then:

```bash
python3 packs/cursed-walking/build_pack.py --install
```

```bash
/Applications/Horizon.app/Contents/MacOS/horizon-launcher modpack play horizon-walking
```

(On other systems, run `horizon-launcher` from wherever the launcher is installed.) The pack also
shows up in the launcher's list of modpacks.

Handy for testing: `/time set 252500` jumps to just before dusk on day 10, the first horde night.
For a quick infection test, set `infection_chance = 1.0` and `infection_ticks_to_death = 1200` in
the config.

### Testing with agent control

`horizon-ctl`, beside the game in the launcher's `versions/<tag>/` folder, drives a running game.
An isolated game folder keeps tests away from your own saves:

```sh
HORIZON_HOME=/tmp/hzn/home horizon-ctl --socket /tmp/hzn/ctl.sock launch \
  --world CWTest --seed 42 --wait --game-dir /tmp/hzn/game
horizon-ctl --socket /tmp/hzn/ctl.sock command 'time set 252500'
horizon-ctl --socket /tmp/hzn/ctl.sock entities 64 zombie
```

Add `--offscreen` to `launch` to run the window hidden. Then `horizon-ctl screenshot out.png` still
works. Without it, screenshots of a hidden window fail as "occluded".

Put the `.hmod` in `/tmp/hzn/game/horizon-mods/`, and `mod.cursedwalking:true` in
`/tmp/hzn/game/horizon-mods.txt`, before you launch.

## Layout

- `packs/cursed-walking/` is the Horizon Walking pack: its Modrinth index and the scripts that refresh, build and install it.

- `mods/cursedwalking/src/rules.rs` holds the gameplay rules as pure, unit-tested functions.
- `mods/cursedwalking/src/config.rs` holds the server config and its reader.
- `mods/cursedwalking/src/lib.rs` wires the rules to Horizon's hooks.
- `mods/cursedwalking/src/guns.rs` holds the gun specs, attachments and ballistics (unit-tested).
- `mods/cursedwalking/src/gunplay.rs` is the server side of guns: firing, reloading, fitting.
- `mods/cursedwalking/src/gunclient.rs` is the client side: trigger, aim, recoil, zoom and HUD.
- `mods/cursedwalking/src/survival.rs` holds the starting kit and food variety.
- `mods/cursedwalking/src/city.rs` holds the ruined city structure type: its layout, buildings and decay.
- `mods/cursedwalking/src/labyrinth.rs` holds the labyrinth structure type: the maze, its chests, spawners and shaft.
- `mods/cursedwalking/src/void.rs` holds the Void: its settings, entrance, travel and ore placement.
- `mods/cursedwalking/tools/gen_void.py` draws the Void's ores and Bismuth armour and writes their blocks, items, loot and recipes.
- `mods/cursedwalking/src/gunsmith.rs` is the gunsmith table's menu and crafting; `src/gunsmith_recipes.rs` is generated.
- `mods/cursedwalking/tools/gen_gunsmith.py` draws the gunsmith table and writes its block data.
- `mods/cursedwalking/src/backpack.rs` is the backpacks: their menu, its clicks and saving.
  `tools/gen_backpack.py` draws them and writes their items and recipes.
- `mods/cursedwalking/tools/gen_sounds.py` synthesizes the gun sounds and writes `sounds.json` and subtitles.
- `mods/cursedwalking/tools/gen_guns.py` draws the gun art and writes the gun items, models and recipes.
- `mods/cursedwalking/tools/build_release.py` builds the native `.hmod` for GitHub releases.
- `mods/cursedwalking/data`, `assets` hold the items, recipes, models, textures and names.
