#!/usr/bin/env python3
"""Draws the backpacks and writes their items, recipes and names.

Two backpacks, after the pack's Sophisticated Backpacks: a leather **Backpack** of 27 slots and
a **Military Backpack** of 54. Using one opens its contents in a chest menu; what it holds is
kept on the item (src/backpack.rs). Rerun after changing it.
"""

import json

from PIL import Image

from gen_guns import ASSETS, DATA, NS, write_json

LOOKS = {
    # body, dark, light, strap, buckle
    "backpack": ((139, 90, 52), (98, 60, 33), (170, 118, 74), (74, 46, 26), (200, 170, 90)),
    "military_backpack": ((92, 104, 60), (62, 72, 40), (122, 134, 82), (48, 54, 32), (150, 150, 140)),
}

NAMES = {"backpack": "Backpack", "military_backpack": "Military Backpack"}

RECIPES = {
    "backpack": (["LSL", "LCL", "LLL"], {"L": "minecraft:leather", "S": "minecraft:string", "C": "minecraft:chest"}),
    "military_backpack": (
        ["ILI", "LCL", "IWI"],
        {"I": "minecraft:iron_ingot", "L": "minecraft:leather", "C": "minecraft:chest", "W": "#minecraft:wool"},
    ),
}


def icon(kind):
    body, dark, light, strap, buckle = LOOKS[kind]
    img = Image.new("RGBA", (16, 16))
    px = lambda x, y, c: img.putpixel((x, y), c + (255,))
    # The carry handle.
    for x in range(6, 10):
        px(x, 1, strap)
    px(5, 2, strap)
    px(10, 2, strap)
    # The body, rounded at the top corners, with an outline.
    for y in range(3, 15):
        for x in range(3, 13):
            if (y == 3 and x in (3, 12)) or (y == 14 and x in (3, 12)):
                continue
            edge = x in (3, 12) or y in (3, 14) or (y == 4 and x in (3, 12))
            px(x, y, dark if edge else body)
    for y in range(4, 13):
        px(4, y, light)
    # The flap over the top, and its buckle.
    for y in range(4, 8):
        for x in range(4, 12):
            px(x, y, light if y == 4 else body)
    for x in range(4, 12):
        px(x, 8, dark)
    px(7, 8, buckle)
    px(8, 8, buckle)
    px(7, 9, strap)
    px(8, 9, strap)
    # A front pocket (two on the military pack).
    if kind == "military_backpack":
        for x0 in (4, 9):
            for y in range(10, 14):
                for x in range(x0, x0 + 3):
                    px(x, y, dark if y in (10, 13) or x in (x0, x0 + 2) else body)
            px(x0 + 1, 10, buckle)
    else:
        for y in range(10, 14):
            for x in range(5, 11):
                px(x, y, dark if y in (10, 13) or x in (5, 10) else body)
    return img


def main():
    tex = ASSETS / "textures" / "item"
    lang_path = ASSETS / "lang" / "en_us.json"
    lang = json.loads(lang_path.read_text())
    for kind, name in NAMES.items():
        icon(kind).save(tex / f"{kind}.png")
        write_json(ASSETS / "models" / "item" / f"{kind}.json", {"parent": "minecraft:item/generated", "textures": {"layer0": f"{NS}:item/{kind}"}})
        write_json(ASSETS / "items" / f"{kind}.json", {"model": {"type": "minecraft:model", "model": f"{NS}:item/{kind}"}})
        write_json(DATA / "horizon" / "item" / f"{kind}.json", {
            "template": "minecraft:paper",
            "max_stack_size": 1,
        })
        pattern, key = RECIPES[kind]
        write_json(DATA / "recipe" / f"{kind}.json", {
            "type": "minecraft:crafting_shaped",
            "category": "equipment",
            "pattern": pattern,
            "key": key,
            "result": {"id": f"{NS}:{kind}", "count": 1},
        })
        lang[f"item.{NS}.{kind}"] = name
    lang.update({
        f"{NS}.backpack.holds": "Holds %s of %s slots",
        f"{NS}.backpack.empty": "Empty. Use to open",
        f"{NS}.backpack.no_nesting": "A backpack won't go in a backpack",
    })
    lang_path.write_text(json.dumps(lang, indent=2, ensure_ascii=False) + "\n")
    print("backpacks written")


if __name__ == "__main__":
    main()
