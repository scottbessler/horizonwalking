#!/usr/bin/env python3
"""Draws the Void's blocks, its ores' drops and the bismuth armour, and writes their files.

Run from anywhere: `python3 mods/cursedwalking/tools/gen_void.py`. It needs Pillow, and reuses
the helpers in gen_guns.py. It writes:
- 16x16 block textures for the three ores with their block states, block models,
  item definitions, block data (data/cursedwalking/horizon/block/), loot tables and the mining
  tags that say which pickaxe each needs
- 16x16 item textures for lavendite, onyx, raw bismuth, the bismuth ingot and the four armour
  pieces, with their models, item data and recipes (smelting raw bismuth, the armour)
- the armour's worn textures (humanoid and humanoid_leggings layers) and its equipment asset
- English names in lang/en_us.json

The art is original pixel art drawn from simple shapes and seeded noise.
"""

import json
import random

from PIL import Image

from gen_guns import ASSETS, DATA, NS, K, Sprite, darker, lighter, write_json

# The ores sit in the Void's deepslate, so they are drawn on a deepslate-dark ground.
VOID = (74, 72, 80)
LAVENDER = (182, 140, 255)
ONYX = (28, 26, 34)
ONYX_HI = (120, 118, 150)
BISMUTH = [(230, 120, 190), (240, 200, 90), (80, 200, 200), (150, 110, 230), (110, 220, 140)]


# ---------------------------------------------------------------- textures

def noise_fill(img, base, spread, seed):
    rng = random.Random(seed)
    for y in range(img.height):
        for x in range(img.width):
            f = 1.0 + rng.uniform(-spread, spread)
            img.putpixel((x, y), (*[max(0, min(255, int(c * f))) for c in base], 255))


def ore_ground():
    img = Image.new("RGBA", (16, 16))
    noise_fill(img, VOID, 0.22, 1)
    rng = random.Random(2)
    for _ in range(10):
        x, y = rng.randrange(16), rng.randrange(16)
        img.putpixel((x, y), (*darker(VOID, 0.6), 255))
    return img


def ore(kind):
    img = ore_ground()
    rng = random.Random({"lavendite": 11, "onyx": 12, "bismuth": 13}[kind])
    spots = [(rng.randrange(1, 14), rng.randrange(1, 14)) for _ in range(5)]
    for i, (x, y) in enumerate(spots):
        cells = [(x, y), (x + 1, y), (x, y + 1)] + ([(x + 1, y + 1)] if i % 2 == 0 else [])
        for j, (cx, cy) in enumerate(cells):
            if kind == "lavendite":
                c = lighter(LAVENDER, 1.15) if j == 0 else LAVENDER
            elif kind == "onyx":
                c = (210, 210, 228) if j == 0 else (8, 8, 12)
            else:
                c = BISMUTH[(i + j) % len(BISMUTH)]
            img.putpixel((cx, cy), (*c, 255))
    return img


def gem(colour, highlight):
    s = Sprite(16)
    rows = {4: (6, 9), 5: (5, 10), 6: (4, 11), 7: (4, 11), 8: (5, 10), 9: (6, 9), 10: (7, 8)}
    for y, (x0, x1) in rows.items():
        for x in range(x0, x1 + 1):
            s.set(x, y, colour)
    for (x, y) in [(6, 5), (7, 5), (5, 6)]:
        s.set(x, y, highlight)
    s.set(9, 8, darker(colour, 0.7))
    s.set(8, 9, darker(colour, 0.7))
    return s.outline()


def raw_bismuth():
    s = Sprite(16)
    rng = random.Random(21)
    for y in range(5, 12):
        for x in range(4, 12):
            if (x - 7.5) ** 2 + (y - 8.2) ** 2 * 1.4 < 13:
                s.set(x, y, (172, 168, 176) if rng.random() < 0.6 else BISMUTH[rng.randrange(len(BISMUTH))])
    return s.outline()


def stepped(x, y):
    """Bismuth's stepped rainbow: bands across the diagonal."""
    return BISMUTH[((x + y) // 2) % len(BISMUTH)]


def ingot():
    s = Sprite(16)
    for y in range(6, 11):
        inset = 10 - y
        for x in range(3 + max(0, inset - 2), 13 - max(0, inset - 2)):
            s.set(x, y, stepped(x, y))
    for x in range(5, 11):
        s.set(x, 6, lighter(stepped(x, 6), 1.2))
    return s.outline()


ARMOUR_SHAPES = {
    "helmet": ["  ######  ", " ######## ", " ##    ## ", " #      # "],
    "chestplate": ["### ## ###", "##########", " ######## ", " ######## ", " ######## ", " ######## "],
    "leggings": [" ######## ", " ######## ", " ###  ### ", " ##    ## ", " ##    ## ", " ##    ## "],
    "boots": [" ##    ## ", " ##    ## ", "###    ###", "###    ###"],
}


def armour_icon(piece):
    s = Sprite(16)
    rows = ARMOUR_SHAPES[piece]
    top = (16 - len(rows)) // 2
    for j, row in enumerate(rows):
        for i, ch in enumerate(row):
            if ch == "#":
                s.set(3 + i, top + j, stepped(3 + i, top + j))
    return s.outline()


def worn(layer):
    """A 64x32 armour layer: `humanoid` for helmet, chestplate and boots, `humanoid_leggings`."""
    img = Image.new("RGBA", (64, 32), (0, 0, 0, 0))

    def paint(x0, y0, x1, y1):
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                c = stepped(x, y)
                edge = x in (x0, x1) or y in (y0, y1)
                img.putpixel((x, y), (*(darker(c, 0.7) if edge else c), 255))

    if layer == "humanoid":
        paint(8, 0, 23, 7)     # head top and bottom
        paint(0, 8, 31, 15)    # head sides
        paint(20, 16, 35, 19)  # body top and bottom
        paint(16, 20, 39, 31)  # body sides
        paint(44, 16, 51, 19)  # arm top and bottom
        paint(40, 20, 55, 31)  # arm sides
        paint(4, 16, 11, 19)   # boot soles
        paint(0, 27, 15, 31)   # boot sides, the leg's lowest rows
    else:
        paint(20, 16, 35, 19)
        paint(16, 26, 39, 31)  # the belt: the body's lowest rows
        paint(4, 16, 11, 19)
        paint(0, 20, 15, 30)   # leg sides
    return img


# ---------------------------------------------------------------- data

BLOCKS = {
    # id: (name, template, hardness, light, tier tag, drop, (min, max) count, xp)
    "lavendite_ore": ("Lavendite Ore", "minecraft:deepslate_diamond_ore", 4.5, 4, "needs_iron_tool", "lavendite", (1, 2), (3, 7)),
    "onyx_ore": ("Onyx Ore", "minecraft:deepslate_diamond_ore", 4.5, 0, "needs_iron_tool", "onyx", (1, 1), (3, 7)),
    "bismuth_ore": ("Bismuth Ore", "minecraft:deepslate_iron_ore", 5.0, 0, "needs_diamond_tool", "raw_bismuth", (1, 1), (0, 0)),
}

ITEMS = {
    "lavendite": ("Lavendite", "rare"),
    "onyx": ("Onyx", "rare"),
    "raw_bismuth": ("Raw Bismuth", "uncommon"),
    "bismuth_ingot": ("Bismuth Ingot", "rare"),
}

# Bismuth armour beats netherite a little: one more armour on each piece, more toughness.
ARMOUR = {
    # piece: (name, template, slot, armour, recipe)
    "helmet": ("Bismuth Helmet", "minecraft:netherite_helmet", "head", 4.0, ["YNY", "Y Y"]),
    "chestplate": ("Bismuth Chestplate", "minecraft:netherite_chestplate", "chest", 9.0, ["Y Y", "YNY", "YYY"]),
    "leggings": ("Bismuth Leggings", "minecraft:netherite_leggings", "legs", 7.0, ["YNY", "Y Y", "Y Y"]),
    "boots": ("Bismuth Boots", "minecraft:netherite_boots", "feet", 4.0, ["N N", "Y Y"]),
}
KEYS = {"Y": f"{NS}:bismuth_ingot", "N": "minecraft:netherite_scrap"}


def ore_loot(block, drop, counts):
    """Silk touch gives the ore; otherwise its drop, with fortune and explosion decay."""
    return {
        "type": "minecraft:block",
        "pools": [{
            "rolls": 1,
            "bonus_rolls": 0,
            "entries": [{
                "type": "minecraft:alternatives",
                "children": [
                    {
                        "type": "minecraft:item",
                        "name": f"{NS}:{block}",
                        "conditions": [{
                            "condition": "minecraft:match_tool",
                            "predicate": {"predicates": {"minecraft:enchantments": [
                                {"enchantments": "minecraft:silk_touch", "levels": {"min": 1}}]}},
                        }],
                    },
                    {
                        "type": "minecraft:item",
                        "name": f"{NS}:{drop}",
                        "functions": [
                            {"function": "minecraft:set_count", "count": {"type": "minecraft:uniform", "min": counts[0], "max": counts[1]}},
                            {"function": "minecraft:apply_bonus", "enchantment": "minecraft:fortune", "formula": "minecraft:ore_drops"},
                            {"function": "minecraft:explosion_decay"},
                        ],
                    },
                ],
            }],
        }],
        "random_sequence": f"{NS}:blocks/{block}",
    }


def self_loot(block):
    return {
        "type": "minecraft:block",
        "pools": [{"rolls": 1, "bonus_rolls": 0, "entries": [{"type": "minecraft:item", "name": f"{NS}:{block}"}],
                   "conditions": [{"condition": "minecraft:survives_explosion"}]}],
        "random_sequence": f"{NS}:blocks/{block}",
    }


def main():
    lang_path = ASSETS / "lang" / "en_us.json"
    lang = json.loads(lang_path.read_text())
    block_tex = ASSETS / "textures" / "block"
    block_tex.mkdir(parents=True, exist_ok=True)
    item_tex = ASSETS / "textures" / "item"
    models = ASSETS / "models"

    pickaxe = []
    tiers = {}
    for block, (name, template, hardness, light, tier, drop, counts, xp) in BLOCKS.items():
        ore(block.removesuffix("_ore")).save(block_tex / f"{block}.png")
        write_json(ASSETS / "blockstates" / f"{block}.json", {"variants": {"": {"model": f"{NS}:block/{block}"}}})
        write_json(models / "block" / f"{block}.json", {"parent": "minecraft:block/cube_all", "textures": {"all": f"{NS}:block/{block}"}})
        write_json(ASSETS / "items" / f"{block}.json", {"model": {"type": "minecraft:model", "model": f"{NS}:block/{block}"}})
        props = {"hardness": hardness, "requires_tool": True}
        if light:
            props["light"] = light
        write_json(DATA / "horizon" / "block" / f"{block}.json", {"template": template, "properties": props})
        write_json(DATA / "loot_table" / "blocks" / f"{block}.json", ore_loot(block, drop, counts) if drop else self_loot(block))
        pickaxe.append(f"{NS}:{block}")
        if tier:
            tiers.setdefault(tier, []).append(f"{NS}:{block}")
        lang[f"block.{NS}.{block}"] = name

    tags = ROOT_DATA / "minecraft" / "tags" / "block"
    write_json(tags / "mineable" / "pickaxe.json", {"replace": False, "values": pickaxe})
    for tier, blocks in tiers.items():
        write_json(tags / f"{tier}.json", {"replace": False, "values": blocks})

    gem(LAVENDER, lighter(LAVENDER, 1.3)).save(item_tex / "lavendite.png")
    gem(ONYX, ONYX_HI).save(item_tex / "onyx.png")
    raw_bismuth().save(item_tex / "raw_bismuth.png")
    ingot().save(item_tex / "bismuth_ingot.png")
    for item, (name, rarity) in ITEMS.items():
        write_json(models / "item" / f"{item}.json", {"parent": "minecraft:item/generated", "textures": {"layer0": f"{NS}:item/{item}"}})
        write_json(ASSETS / "items" / f"{item}.json", {"model": {"type": "minecraft:model", "model": f"{NS}:item/{item}"}})
        write_json(DATA / "horizon" / "item" / f"{item}.json", {"template": "minecraft:diamond", "rarity": rarity})
        lang[f"item.{NS}.{item}"] = name
    for kind in ("smelting", "blasting"):
        write_json(DATA / "recipe" / f"bismuth_ingot_from_{kind}.json", {
            "type": f"minecraft:{kind}",
            "category": "misc",
            "ingredient": f"{NS}:raw_bismuth",
            "result": {"id": f"{NS}:bismuth_ingot"},
            "experience": 1.0,
            "cookingtime": 200 if kind == "smelting" else 100,
        })

    for piece, (name, template, slot, armour, pattern) in ARMOUR.items():
        item = f"bismuth_{piece}"
        armour_icon(piece).save(item_tex / f"{item}.png")
        write_json(models / "item" / f"{item}.json", {"parent": "minecraft:item/generated", "textures": {"layer0": f"{NS}:item/{item}"}})
        write_json(ASSETS / "items" / f"{item}.json", {"model": {"type": "minecraft:model", "model": f"{NS}:item/{item}"}})
        group = f"minecraft:armor.{piece}"
        write_json(DATA / "horizon" / "item" / f"{item}.json", {
            "template": template,
            "rarity": "epic",
            "components": {
                "minecraft:equippable": {"slot": slot, "asset_id": f"{NS}:bismuth",
                                         "equip_sound": "minecraft:item.armor.equip_netherite"},
                "minecraft:attribute_modifiers": [
                    {"type": "minecraft:armor", "id": group, "amount": armour, "operation": "add_value", "slot": slot},
                    {"type": "minecraft:armor_toughness", "id": group, "amount": 4.0, "operation": "add_value", "slot": slot},
                    {"type": "minecraft:knockback_resistance", "id": group, "amount": 0.15, "operation": "add_value", "slot": slot},
                ],
                "minecraft:repairable": {"items": f"{NS}:bismuth_ingot"},
            },
        })
        used = sorted({c for row in pattern for c in row if c != " "})
        write_json(DATA / "recipe" / f"{item}.json", {
            "type": "minecraft:crafting_shaped", "category": "equipment", "pattern": pattern,
            "key": {c: KEYS[c] for c in used}, "result": {"id": f"{NS}:{item}", "count": 1},
        })
        lang[f"item.{NS}.{item}"] = name

    for layer in ("humanoid", "humanoid_leggings"):
        path = ASSETS / "textures" / "entity" / "equipment" / layer / "bismuth.png"
        path.parent.mkdir(parents=True, exist_ok=True)
        worn(layer).save(path)
    write_json(ASSETS / "equipment" / "bismuth.json", {"layers": {
        "humanoid": [{"texture": f"{NS}:bismuth"}],
        "humanoid_leggings": [{"texture": f"{NS}:bismuth"}],
    }})

    lang[f"{NS}.void.enter"] = "You fall into the Void. Dig or build up to its roof to climb back out."
    lang[f"{NS}.void.leave"] = "You climb out of the Void."
    lang_path.write_text(json.dumps(lang, indent=2, ensure_ascii=False) + "\n")


ROOT_DATA = DATA.parent

if __name__ == "__main__":
    main()
