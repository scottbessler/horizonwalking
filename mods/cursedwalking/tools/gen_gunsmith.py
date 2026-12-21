#!/usr/bin/env python3
"""Draws the gunsmith table and writes its block, item, loot, tag, recipe and name.

The table is a workbench: a dark steel top with a rifle laid out on it, walnut sides banded in
iron with a rack of tools. Its menu and recipes are the mod's (src/gunsmith.rs and the
generated src/gunsmith_recipes.rs). Rerun after changing it.
"""

import json
import random

from PIL import Image

from gen_guns import ASSETS, DATA, NS, ROOT, write_json

WOOD = (92, 58, 36)
WOOD_DARK = (64, 40, 25)
IRON = (150, 152, 158)
IRON_DARK = (92, 94, 100)
STEEL = (54, 57, 63)
GUN = (28, 29, 33)
GUN_HI = (78, 80, 88)


def grain(img, x0, y0, x1, y1, base, seed):
    rng = random.Random(seed)
    for y in range(y0, y1):
        for x in range(x0, x1):
            d = rng.randint(-10, 10) + (8 if (x * 7 + y // 3) % 5 == 0 else 0)
            img.putpixel((x, y), tuple(max(0, min(255, c + d)) for c in base))


def top():
    img = Image.new("RGBA", (16, 16))
    grain(img, 0, 0, 16, 16, STEEL, 1)
    for i in range(16):
        for p in ((i, 0), (i, 15), (0, i), (15, i)):
            img.putpixel(p, IRON_DARK + (255,))
    # A rifle laid out across the bench: stock, receiver, barrel, magazine.
    for x in range(2, 5):
        for y in range(7, 10):
            img.putpixel((x, y), WOOD + (255,))
    for x in range(5, 10):
        for y in range(7, 9):
            img.putpixel((x, y), GUN + (255,))
        img.putpixel((x, 7), GUN_HI + (255,))
    for x in range(10, 14):
        img.putpixel((x, 7), GUN + (255,))
    for y in range(9, 12):
        img.putpixel((7, y), GUN + (255,))
    # Loose rounds in the corner.
    for x, y in ((11, 11), (12, 12), (13, 11)):
        img.putpixel((x, y), (200, 160, 70, 255))
    return img


def side():
    img = Image.new("RGBA", (16, 16))
    grain(img, 0, 0, 16, 16, WOOD, 2)
    for x in range(16):
        img.putpixel((x, 0), IRON_DARK + (255,))
        img.putpixel((x, 1), IRON + (255,))
        img.putpixel((x, 15), WOOD_DARK + (255,))
    for y in range(2, 15):
        img.putpixel((0, y), WOOD_DARK + (255,))
        img.putpixel((15, y), WOOD_DARK + (255,))
    # A rack of tools: a hammer, a file and a wrench.
    for y in range(4, 11):
        img.putpixel((4, y), IRON_DARK + (255,))
    for x in range(3, 6):
        img.putpixel((x, 4), IRON + (255,))
    for y in range(4, 12):
        img.putpixel((8, y), IRON + (255,))
    for y in range(5, 12):
        img.putpixel((12, y), IRON_DARK + (255,))
    img.putpixel((11, 4), IRON + (255,))
    img.putpixel((13, 4), IRON + (255,))
    # The shelf.
    for x in range(1, 15):
        img.putpixel((x, 12), WOOD_DARK + (255,))
    return img


def bottom():
    img = Image.new("RGBA", (16, 16))
    grain(img, 0, 0, 16, 16, WOOD_DARK, 3)
    return img


def main():
    tex = ASSETS / "textures" / "block"
    tex.mkdir(parents=True, exist_ok=True)
    top().save(tex / "gunsmith_table_top.png")
    side().save(tex / "gunsmith_table_side.png")
    bottom().save(tex / "gunsmith_table_bottom.png")
    write_json(ASSETS / "blockstates" / "gunsmith_table.json", {"variants": {"": {"model": f"{NS}:block/gunsmith_table"}}})
    write_json(
        ASSETS / "models" / "block" / "gunsmith_table.json",
        {
            "parent": "minecraft:block/cube_bottom_top",
            "textures": {
                "top": f"{NS}:block/gunsmith_table_top",
                "side": f"{NS}:block/gunsmith_table_side",
                "bottom": f"{NS}:block/gunsmith_table_bottom",
            },
        },
    )
    write_json(ASSETS / "items" / "gunsmith_table.json", {"model": {"type": "minecraft:model", "model": f"{NS}:block/gunsmith_table"}})
    # A fletching table underneath: wooden, axe-mined, and with no menu of its own.
    write_json(
        DATA / "horizon" / "block" / "gunsmith_table.json",
        {"template": "minecraft:fletching_table", "properties": {"hardness": 2.5}},
    )
    write_json(
        DATA / "loot_table" / "blocks" / "gunsmith_table.json",
        {
            "type": "minecraft:block",
            "pools": [
                # No survives_explosion condition: Horizon fails it outside explosions, so the
                # table would never drop.
                {"rolls": 1, "bonus_rolls": 0, "entries": [{"type": "minecraft:item", "name": f"{NS}:gunsmith_table"}]}
            ],
        },
    )
    write_json(ROOT / "data" / "minecraft" / "tags" / "block" / "mineable" / "axe.json", {"replace": False, "values": [f"{NS}:gunsmith_table"]})
    write_json(
        DATA / "recipe" / "gunsmith_table.json",
        {
            "type": "minecraft:crafting_shaped",
            "category": "misc",
            "pattern": ["III", "PCP", "P P"],
            "key": {"I": "minecraft:iron_ingot", "P": "#minecraft:planks", "C": "minecraft:crafting_table"},
            "result": {"id": f"{NS}:gunsmith_table", "count": 1},
        },
    )
    lang_path = ASSETS / "lang" / "en_us.json"
    lang = json.loads(lang_path.read_text())
    lang.update(
        {
            f"block.{NS}.gunsmith_table": "Gunsmith Table",
            f"container.{NS}.gunsmith": "Gunsmith Table",
            f"{NS}.gunsmith.cost": "Needs:",
            f"{NS}.gunsmith.click": "Click to make",
            f"{NS}.gunsmith.missing": "Missing materials",
            f"{NS}.gunsmith.made": "Made %s",
        }
    )
    lang_path.write_text(json.dumps(lang, indent=2, ensure_ascii=False) + "\n")
    print("gunsmith table written")


if __name__ == "__main__":
    main()
