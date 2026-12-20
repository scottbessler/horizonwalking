#!/usr/bin/env python3
"""Draws the melee weapon and gas mask art and writes every file that goes with them.

Run from anywhere: `python3 mods/cursedwalking/tools/gen_survival.py`. It needs Pillow, and
reuses the drawing helpers in gen_guns.py. It writes:
- 16x16 textures under assets/cursedwalking/textures/item/, drawn as vanilla tools are:
  handle at the bottom left, head at the top right
- the gas mask's worn texture, assets/cursedwalking/textures/entity/equipment/humanoid/gas_mask.png,
  and its equipment asset, assets/cursedwalking/equipment/gas_mask.json
- item models, item definitions, item data (attack damage and speed as attribute modifiers,
  durability, repair material), shaped recipes, and English names in lang/en_us.json

The art is original pixel art drawn from simple shapes.
"""

import json

from PIL import Image

from gen_guns import ASSETS, DATA, NS, K, D, M, L, S, W, w, R, r, Sprite, darker, lighter, write_json

# ---------------------------------------------------------------- weapons
#
# id: (name, template, damage, attacks a second, durability, extra knockback, repaired with)
# Damage is the total a hit does (the player's base 1 included), as a tooltip shows it.

WEAPONS = {
    "fire_axe": ("Fire Axe", "minecraft:iron_axe", 9.0, 0.9, 400, 0.0, "minecraft:iron_ingot"),
    "machete": ("Machete", "minecraft:iron_sword", 6.5, 1.8, 350, 0.0, "minecraft:iron_ingot"),
    "baseball_bat": ("Baseball Bat", "minecraft:wooden_sword", 5.5, 1.3, 200, 1.0, "#minecraft:planks"),
    "spiked_bat": ("Spiked Bat", "minecraft:wooden_sword", 7.0, 1.2, 260, 0.8, "#minecraft:planks"),
    "crowbar": ("Crowbar", "minecraft:iron_sword", 6.0, 1.4, 600, 0.3, "minecraft:iron_ingot"),
    "sledgehammer": ("Sledgehammer", "minecraft:iron_axe", 12.0, 0.6, 500, 1.5, "minecraft:iron_ingot"),
    "katana": ("Katana", "minecraft:diamond_sword", 8.0, 1.7, 1200, 0.0, "minecraft:diamond"),
}

KEYS = {
    "I": "minecraft:iron_ingot",
    "B": "minecraft:iron_block",
    "N": "minecraft:iron_nugget",
    "S": "minecraft:stick",
    "R": "minecraft:red_dye",
    "O": "#minecraft:logs",
    "D": "minecraft:diamond",
    "L": "minecraft:leather",
    "X": f"{NS}:baseball_bat",
    "C": "minecraft:charcoal",
    "Q": "minecraft:glass_pane",
    "U": "#minecraft:wool",
}
RECIPES = {
    "fire_axe": ["IIR", "IS ", " S "],
    "machete": ["  I", " I ", "S  "],
    "baseball_bat": ["  O", " O ", "S  "],
    "spiked_bat": ["NXN", " N "],
    "crowbar": ["II ", " I ", " I "],
    "sledgehammer": [" B ", " S ", " S "],
    "katana": ["  D", " D ", "LS "],
    "gas_mask": ["LUL", "QIQ", " C "],
}


def line(s, x0, y0, x1, y1, c):
    """A diagonal or straight run of pixels, end points inclusive."""
    n = max(abs(x1 - x0), abs(y1 - y0))
    for i in range(n + 1):
        s.set(round(x0 + (x1 - x0) * i / n), round(y0 + (y1 - y0) * i / n), c)


def handle(s, length, c=W, hi=w, x=1, y=14):
    """A two-pixel-thick haft from (x, y) up and to the right."""
    for i in range(length):
        s.set(x + i, y - i, hi)
        s.set(x + i + 1, y - i, c)


def fire_axe():
    s = Sprite(16)
    handle(s, 11)
    # The head: a red blade on the right, a pick spike on the left.
    for (x, y) in [(10, 2), (11, 2), (12, 2), (9, 3), (10, 3), (11, 3), (12, 3), (13, 3), (10, 4), (11, 4), (12, 4), (13, 4), (14, 4),
                   (11, 5), (12, 5), (13, 5), (14, 5), (12, 6), (13, 6), (14, 6)]:
        s.set(x, y, R)
    for (x, y) in [(13, 4), (14, 5), (14, 6), (14, 4)]:
        s.set(x, y, S)
    for (x, y) in [(8, 6), (7, 7), (6, 7)]:
        s.set(x, y, r)
    s.set(9, 5, D)
    s.set(10, 5, D)
    return s.outline()


def machete():
    s = Sprite(16)
    handle(s, 4, c=K, hi=D)
    s.set(5, 10, M)
    s.set(6, 10, M)
    s.set(6, 11, M)
    for i in range(8):
        x, y = 6 + i, 9 - i
        s.set(x, y, L)
        s.set(x + 1, y, S)
        s.set(x, y + 1, M)
    s.set(14, 1, S)
    return s.outline()


def bat(spiked=False):
    s = Sprite(16)
    handle(s, 4, c=darker(W), hi=W)
    for i in range(9):
        x, y = 4 + i, 10 - i
        widen = 1 if i < 3 else 2
        for d in range(widen + 1):
            s.set(x + d, y, w if d == 0 else lighter(w, 1.1))
            s.set(x, y + d, W)
    if spiked:
        for (x, y) in [(9, 3), (12, 2), (14, 4), (11, 7), (13, 0), (8, 6)]:
            s.set(x, y, S)
    return s.outline()


def crowbar():
    s = Sprite(16)
    line(s, 2, 14, 12, 4, M)
    line(s, 3, 14, 13, 4, D)
    # The hooked claw at the top and the flat end at the bottom.
    for (x, y) in [(12, 3), (12, 2), (11, 1), (10, 1), (13, 3)]:
        s.set(x, y, M)
    s.set(1, 14, L)
    s.set(1, 13, L)
    line(s, 4, 12, 7, 9, R)
    return s.outline()


def sledgehammer():
    s = Sprite(16)
    handle(s, 9, c=W, hi=w)
    # A steel block across the haft's end: a thick bar running down and to the right.
    for i in range(7):
        x, y = 8 + i, 1 + i
        for d in (-1, 0, 1):
            s.set(x + d, y - d, M if d else L)
        s.set(x - 1, y, D)
    return s.outline()


def katana():
    s = Sprite(16)
    handle(s, 3, c=K, hi=r)
    for (x, y) in [(3, 10), (4, 11), (5, 11), (4, 9)]:
        s.set(x, y, (200, 170, 70))
    for i in range(10):
        x, y = 5 + i, 9 - i
        s.set(x, y, S)
        s.set(x, y + 1, L)
    s.set(15, 0, S)
    return s.outline()


DRAW = {
    "fire_axe": fire_axe,
    "machete": machete,
    "baseball_bat": bat,
    "spiked_bat": lambda: bat(True),
    "crowbar": crowbar,
    "sledgehammer": sledgehammer,
    "katana": katana,
}

# ---------------------------------------------------------------- gas mask

RUBBER = (52, 56, 52)
FILTER = (92, 98, 80)
LENS = (150, 196, 200)


def gas_mask_icon():
    s = Sprite(16)
    for y in range(3, 12):
        for x in range(3, 13):
            if (x - 7.5) ** 2 / 25 + (y - 7) ** 2 / 22 <= 1:
                s.set(x, y, RUBBER)
    for cx in (5, 9):
        s.rect(cx, 5, cx + 1, 6, LENS)
    s.rect(6, 10, 9, 13, FILTER)
    s.rect(7, 13, 8, 14, darker(FILTER))
    s.set(2, 6, D)
    s.set(13, 6, D)
    return s.outline()


def gas_mask_worn():
    """The helmet layer of a 64x32 humanoid armour texture: the head box only."""
    img = Image.new("RGBA", (64, 32), (0, 0, 0, 0))
    px = img.load()

    def put(x, y, c):
        px[x, y] = (*c, 255)

    # Straps round the sides and back (right 0-7, front 8-15, left 16-23, back 24-31; rows 8-15).
    for x in list(range(0, 8)) + list(range(16, 32)):
        put(x, 10, RUBBER)
        put(x, 11, darker(RUBBER))
    # The face: rubber over the lower front, two lenses, and the filter at the mouth.
    for y in range(9, 16):
        for x in range(8, 16):
            put(x, y, RUBBER)
    for x0 in (9, 13):
        for x in range(x0, x0 + 2):
            put(x, 11, LENS)
            put(x, 12, lighter(LENS, 1.1))
    for x in (8, 15):
        put(x, 11, K)
    for y in (14, 15):
        for x in range(10, 14):
            put(x, y, FILTER)
    # The filter canister sticks out under the chin: draw it on the bottom face too (16-23, 0-7).
    for y in range(0, 3):
        for x in range(18, 22):
            put(x, y, FILTER)
    return img


# ---------------------------------------------------------------- files

def modifiers(damage, speed, knockback):
    mods = [
        {"type": "minecraft:attack_damage", "id": "minecraft:base_attack_damage", "amount": damage - 1.0,
         "operation": "add_value", "slot": "mainhand"},
        {"type": "minecraft:attack_speed", "id": "minecraft:base_attack_speed", "amount": speed - 4.0,
         "operation": "add_value", "slot": "mainhand"},
    ]
    if knockback:
        mods.append({"type": "minecraft:attack_knockback", "id": f"{NS}:weapon_knockback", "amount": knockback,
                     "operation": "add_value", "slot": "mainhand"})
    return mods


def recipe(item, pattern, category="equipment"):
    used = sorted({c for row in pattern for c in row if c != " "})
    write_json(DATA / "recipe" / f"{item}.json", {
        "type": "minecraft:crafting_shaped",
        "category": category,
        "pattern": pattern,
        "key": {c: KEYS[c] for c in used},
        "result": {"id": f"{NS}:{item}", "count": 1},
    })


def main():
    tex = ASSETS / "textures" / "item"
    models = ASSETS / "models" / "item"
    lang_path = ASSETS / "lang" / "en_us.json"
    lang = json.loads(lang_path.read_text())

    for item, (name, template, damage, speed, durability, knockback, repair) in WEAPONS.items():
        DRAW[item]().save(tex / f"{item}.png")
        write_json(models / f"{item}.json", {"parent": "minecraft:item/handheld", "textures": {"layer0": f"{NS}:item/{item}"}})
        write_json(ASSETS / "items" / f"{item}.json", {"model": {"type": "minecraft:model", "model": f"{NS}:item/{item}"}})
        write_json(DATA / "horizon" / "item" / f"{item}.json", {
            "template": template,
            "components": {
                "minecraft:attribute_modifiers": modifiers(damage, speed, knockback),
                "minecraft:max_damage": durability,
                "minecraft:repairable": {"items": repair},
            },
        })
        recipe(item, RECIPES[item])
        lang[f"item.{NS}.{item}"] = name

    gas_mask_icon().save(tex / "gas_mask.png")
    worn = ASSETS / "textures" / "entity" / "equipment" / "humanoid" / "gas_mask.png"
    worn.parent.mkdir(parents=True, exist_ok=True)
    gas_mask_worn().save(worn)
    write_json(ASSETS / "equipment" / "gas_mask.json", {"layers": {"humanoid": [{"texture": f"{NS}:gas_mask"}]}})
    write_json(models / "gas_mask.json", {"parent": "minecraft:item/generated", "textures": {"layer0": f"{NS}:item/gas_mask"}})
    write_json(ASSETS / "items" / "gas_mask.json", {"model": {"type": "minecraft:model", "model": f"{NS}:item/gas_mask"}})
    write_json(DATA / "horizon" / "item" / "gas_mask.json", {
        "template": "minecraft:chainmail_helmet",
        "components": {
            "minecraft:equippable": {"slot": "head", "asset_id": f"{NS}:gas_mask",
                                     "equip_sound": "minecraft:item.armor.equip_leather"},
            "minecraft:attribute_modifiers": [
                {"type": "minecraft:armor", "id": "minecraft:armor.helmet", "amount": 1.0,
                 "operation": "add_value", "slot": "head"},
            ],
            "minecraft:max_damage": 150,
            "minecraft:repairable": {"items": "minecraft:leather"},
        },
    })
    recipe("gas_mask", RECIPES["gas_mask"])
    lang[f"item.{NS}.gas_mask"] = "Gas Mask"
    lang[f"{NS}.food.tired"] = "%s is getting old: %s%% as filling"
    lang_path.write_text(json.dumps(lang, indent=2, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
