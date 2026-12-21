#!/usr/bin/env python3
"""Draws the gun, attachment and ammo art and writes every file that goes with it.

Run from anywhere: `python3 mods/cursedwalking/tools/gen_guns.py`. It needs Pillow. It writes:
- textures under assets/cursedwalking/textures/item/ (32x32 guns and attachments, 16x16 ammo)
- item models under assets/cursedwalking/models/item/: each gun, its aiming pose, and one
  overlay per attachment that gun takes, drawn where that gun's rail, muzzle, rail or
  magazine is
- item definitions under assets/cursedwalking/items/: the gun's model, with an attachment
  overlay shown for each `custom_model_data` flag, and the aiming pose while it is in use
- item, recipe, damage type and tag data under data/, and the English names in lang/en_us.json

The art is original pixel art drawn from simple shapes: guns are side views, muzzle right.
"""

import json
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets" / "cursedwalking"
DATA = ROOT / "data" / "cursedwalking"
NS = "cursedwalking"

# ---------------------------------------------------------------- palette

K = (24, 24, 28)  # outline
P = (46, 47, 52)  # black polymer
p = (70, 72, 79)  # lighter polymer
D = (58, 62, 70)  # dark steel
M = (94, 100, 111)  # steel
L = (150, 157, 170)  # bright steel
S = (196, 202, 212)  # polished steel
W = (112, 66, 34)  # wood
w = (150, 92, 48)  # light wood
O = (86, 99, 56)  # olive
T = (166, 140, 92)  # tan
G = (205, 163, 58)  # brass
g = (150, 112, 36)  # dark brass
R = (214, 52, 52)  # red
r = (140, 30, 30)  # dark red
C = (120, 200, 230)  # lens


def lighter(c, f=1.25):
    return tuple(min(255, int(v * f)) for v in c)


def darker(c, f=0.75):
    return tuple(int(v * f) for v in c)


class Sprite:
    def __init__(self, size=32):
        self.size = size
        self.px = [[None] * size for _ in range(size)]

    def set(self, x, y, c):
        if 0 <= x < self.size and 0 <= y < self.size:
            self.px[y][x] = c

    def get(self, x, y):
        if 0 <= x < self.size and 0 <= y < self.size:
            return self.px[y][x]
        return None

    def rect(self, x0, y0, x1, y1, c, shade=True):
        """A filled box, corners inclusive, lit from the top."""
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                col = c
                if shade and y1 > y0:
                    if y == y0:
                        col = lighter(c)
                    elif y == y1:
                        col = darker(c, 0.82)
                self.set(x, y, col)

    def slant(self, x0, y0, x1, y1, c, step=3, lean=-1):
        """A box whose rows shift by `lean` every `step` rows: a raked grip or curved magazine."""
        for i, y in enumerate(range(y0, y1 + 1)):
            off = (i // step) * lean
            for x in range(x0 + off, x1 + off + 1):
                edge = x == x0 + off
                self.set(x, y, lighter(c, 1.15) if edge else c)

    def pixel(self, x, y, c):
        self.set(x, y, c)

    def clear(self, x0, y0, x1, y1):
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                self.set(x, y, None)

    def outline(self):
        """Rings every drawn shape with the outline colour, as pixel art items are."""
        add = []
        for y in range(self.size):
            for x in range(self.size):
                if self.px[y][x] is not None:
                    continue
                if any(self.get(x + dx, y + dy) not in (None, "edge") for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))):
                    add.append((x, y))
        for x, y in add:
            self.px[y][x] = K
        return self

    def save(self, path):
        img = Image.new("RGBA", (self.size, self.size), (0, 0, 0, 0))
        for y in range(self.size):
            for x in range(self.size):
                c = self.px[y][x]
                if c is not None:
                    img.putpixel((x, y), (*c, 255))
        path.parent.mkdir(parents=True, exist_ok=True)
        img.save(path)


def trigger_guard(s, x, y):
    """A small guard and trigger under the receiver at (x, y)."""
    for i in range(4):
        s.pixel(x + i, y + 2, D)
    s.pixel(x + 3, y, D)
    s.pixel(x + 3, y + 1, D)
    s.pixel(x + 1, y, M)
    s.pixel(x + 1, y + 1, M)


# ---------------------------------------------------------------- guns
#
# Each gun is drawn by a function, with its anchors: `rail` (x range and the row the sight
# sits on), `muzzle` (the barrel's last pixel), `under` (where a foregrip hangs) and `mag`
# (the magazine's bottom row and x range).


def g17(s):
    s.rect(6, 10, 24, 13, P)
    for x in (8, 10, 12):
        s.pixel(x, 11, p)
    s.rect(25, 11, 25, 12, M, shade=False)
    s.pixel(22, 9, P)
    s.pixel(7, 9, P)
    s.rect(8, 14, 23, 15, p)
    s.slant(9, 16, 13, 22, P, step=3, lean=-1)
    s.rect(7, 23, 12, 23, p, shade=False)
    trigger_guard(s, 14, 16)
    return dict(rail=(10, 20, 9), muzzle=(25, 11), under=(19, 16), mag=(23, 7, 12))


def m1911(s):
    s.rect(6, 10, 24, 13, M)
    s.rect(6, 10, 24, 10, L, shade=False)
    for x in (8, 10):
        s.pixel(x, 12, D)
    s.rect(25, 11, 25, 12, D, shade=False)
    s.pixel(5, 10, D)
    s.pixel(5, 11, D)
    s.rect(8, 14, 22, 15, D)
    s.slant(9, 16, 13, 22, W, step=3, lean=-1)
    for y in (17, 19, 21):
        s.pixel(11 - (y - 16) // 3, y, w)
    s.rect(7, 23, 12, 23, D, shade=False)
    trigger_guard(s, 14, 16)
    return dict(rail=(10, 20, 9), muzzle=(25, 11), under=(19, 16), mag=(23, 7, 12))


def deagle(s):
    s.rect(4, 9, 26, 13, L)
    s.rect(4, 9, 26, 9, S, shade=False)
    for x in (6, 8, 10):
        s.pixel(x, 12, M)
    s.rect(27, 10, 27, 12, M, shade=False)
    s.rect(14, 11, 25, 11, M, shade=False)
    s.rect(6, 14, 23, 15, M)
    s.slant(8, 16, 13, 23, P, step=3, lean=-1)
    s.rect(6, 24, 11, 24, p, shade=False)
    trigger_guard(s, 14, 16)
    return dict(rail=(10, 22, 8), muzzle=(27, 11), under=(20, 16), mag=(24, 6, 11))


def mp5(s):
    s.rect(1, 11, 5, 11, D, shade=False)
    s.rect(1, 14, 5, 14, D, shade=False)
    s.rect(1, 11, 1, 14, D, shade=False)
    s.rect(6, 10, 22, 14, P)
    s.rect(6, 10, 22, 10, p, shade=False)
    s.rect(18, 13, 24, 15, p)
    s.rect(23, 11, 28, 12, M)
    s.pixel(21, 8, P)
    s.pixel(21, 9, P)
    s.pixel(8, 9, P)
    s.slant(15, 15, 17, 23, M, step=3, lean=1)
    s.slant(9, 15, 11, 20, P, step=3, lean=-1)
    trigger_guard(s, 11, 15)
    return dict(rail=(10, 19, 9), muzzle=(28, 11), under=(20, 16), mag=(23, 17, 19))


def vector(s):
    s.rect(0, 10, 5, 12, P)
    s.rect(6, 9, 24, 14, P)
    s.rect(6, 9, 24, 9, p, shade=False)
    s.rect(18, 15, 23, 16, P)
    s.rect(25, 11, 27, 12, M)
    for x in (9, 12, 15):
        s.pixel(x, 12, p)
    s.rect(14, 15, 16, 25, D)
    s.slant(9, 15, 11, 20, P, step=3, lean=-1)
    return dict(rail=(9, 20, 8), muzzle=(27, 11), under=(20, 17), mag=(25, 14, 16))


def m4a1(s):
    s.rect(0, 10, 2, 15, P)
    s.rect(3, 11, 8, 13, P)
    s.rect(9, 10, 20, 14, p)
    s.rect(9, 9, 19, 9, K, shade=False)
    for x in range(9, 20, 2):
        s.pixel(x, 9, D)
    s.rect(21, 10, 27, 13, P)
    for x in (22, 24, 26):
        s.pixel(x, 11, p)
    s.rect(28, 11, 31, 12, M)
    s.pixel(27, 8, P)
    s.pixel(27, 9, P)
    s.slant(15, 15, 18, 22, D, step=4, lean=1)
    s.slant(10, 15, 12, 20, P, step=3, lean=-1)
    trigger_guard(s, 12, 15)
    return dict(rail=(10, 19, 8), muzzle=(31, 11), under=(23, 14), mag=(22, 16, 19))


def ak47(s):
    s.rect(0, 12, 3, 15, W)
    s.rect(4, 11, 8, 14, W)
    s.rect(9, 10, 19, 13, M)
    s.rect(9, 10, 19, 10, L, shade=False)
    s.rect(20, 10, 25, 13, W)
    s.rect(20, 9, 27, 9, M, shade=False)
    s.rect(26, 11, 31, 12, D)
    s.pixel(29, 9, D)
    s.pixel(29, 10, D)
    s.slant(15, 14, 18, 23, D, step=3, lean=1)
    s.slant(10, 14, 12, 19, W, step=3, lean=-1)
    trigger_guard(s, 12, 14)
    return dict(rail=(10, 18, 9), muzzle=(31, 11), under=(22, 14), mag=(23, 18, 21))


def m249(s):
    s.rect(0, 10, 5, 14, P)
    s.rect(6, 9, 21, 14, P)
    s.rect(6, 9, 21, 9, p, shade=False)
    s.rect(14, 7, 18, 7, D, shade=False)
    s.pixel(14, 8, D)
    s.pixel(18, 8, D)
    s.rect(22, 10, 26, 13, p)
    s.rect(27, 11, 31, 12, M)
    s.rect(23, 14, 30, 14, D, shade=False)
    s.rect(12, 15, 19, 20, O)
    s.rect(13, 16, 18, 16, lighter(O), shade=False)
    s.slant(8, 15, 10, 20, P, step=3, lean=-1)
    return dict(rail=(7, 13, 8), muzzle=(31, 11), under=(24, 15), mag=(20, 12, 19))


def m870(s):
    s.rect(0, 12, 3, 16, W)
    s.rect(4, 11, 9, 14, W)
    s.rect(10, 10, 17, 13, D)
    s.rect(18, 10, 31, 11, M)
    s.rect(18, 12, 28, 13, D)
    s.rect(19, 12, 24, 14, W)
    for x in (20, 22):
        s.pixel(x, 13, w)
    s.pixel(30, 9, M)
    trigger_guard(s, 11, 14)
    return dict(rail=(11, 17, 9), muzzle=(31, 10), under=(26, 14), mag=(13, 11, 15))


def aa12(s):
    s.rect(0, 10, 4, 13, P)
    s.rect(5, 9, 24, 14, P)
    s.rect(5, 9, 24, 9, p, shade=False)
    s.rect(9, 7, 20, 7, D, shade=False)
    s.pixel(9, 8, D)
    s.pixel(20, 8, D)
    s.rect(25, 11, 30, 12, M)
    for y, (a, b) in zip(range(15, 22), [(14, 18), (13, 19), (13, 19), (13, 19), (13, 19), (13, 19), (14, 18)]):
        s.rect(a, y, b, y, D, shade=False)
    s.pixel(16, 18, M)
    s.slant(7, 15, 9, 20, P, step=3, lean=-1)
    return dict(rail=(10, 20, 8), muzzle=(30, 11), under=(22, 15), mag=(21, 14, 18))


def m14(s):
    s.rect(0, 12, 3, 15, W)
    s.rect(4, 11, 9, 14, W)
    s.rect(10, 11, 24, 13, W)
    s.rect(10, 11, 24, 11, w, shade=False)
    s.rect(10, 9, 20, 10, M)
    s.rect(21, 10, 31, 10, M, shade=False)
    s.rect(25, 11, 28, 11, D, shade=False)
    s.pixel(30, 8, M)
    s.pixel(30, 9, M)
    s.rect(14, 14, 17, 19, D)
    s.slant(9, 15, 11, 18, W, step=2, lean=-1)
    trigger_guard(s, 11, 14)
    return dict(rail=(11, 19, 8), muzzle=(31, 10), under=(22, 14), mag=(19, 14, 17))


def m700(s):
    s.rect(0, 12, 3, 16, W)
    s.rect(4, 12, 8, 14, W)
    s.rect(9, 12, 21, 14, W)
    s.rect(9, 12, 21, 12, w, shade=False)
    s.rect(10, 10, 18, 11, M)
    s.rect(10, 10, 18, 10, L, shade=False)
    s.pixel(14, 12, S)
    s.pixel(14, 13, S)
    s.pixel(15, 14, L)
    s.rect(19, 10, 31, 10, D, shade=False)
    s.rect(19, 11, 22, 11, D, shade=False)
    s.slant(8, 15, 10, 18, W, step=2, lean=-1)
    trigger_guard(s, 11, 14)
    return dict(rail=(10, 18, 9), muzzle=(31, 10), under=(20, 15), mag=(15, 12, 15))


GUNS = {
    # id: (draw, name, ammo, tier, slots)
    "pistol": (g17, "G17 Pistol", "pistol_ammo", "basic", "SMX"),
    "m1911": (m1911, "M1911", "ammo_45acp", "basic", "SMX"),
    "desert_eagle": (deagle, "Desert Eagle", "ammo_50ae", "advanced", "SMX"),
    "mp5": (mp5, "MP5", "pistol_ammo", "basic", "SMGX"),
    "vector": (vector, "Vector", "ammo_45acp", "advanced", "SMGX"),
    "m4a1": (m4a1, "M4A1", "ammo_556", "basic", "SMGX"),
    "ak47": (ak47, "AK-47", "ammo_762", "basic", "SMGX"),
    "m249": (m249, "M249", "ammo_556", "advanced", "SG"),
    "shotgun": (m870, "M870 Shotgun", "shotgun_shell", "basic", "SG"),
    "aa12": (aa12, "AA-12", "shotgun_shell", "advanced", "SGX"),
    "m14": (m14, "M14", "rifle_ammo", "basic", "SMGX"),
    "rifle": (m700, "M700 Rifle", "rifle_ammo", "basic", "SM"),
}

# Attachments in `custom_model_data` flag order (guns.rs `Attachment::ALL`), with their slot letter.
ATTACHMENTS = [
    ("red_dot", "Red Dot Sight", "S"),
    ("scope", "4x Scope", "S"),
    ("suppressor", "Suppressor", "M"),
    ("grip", "Vertical Grip", "G"),
    ("extended_mag", "Extended Magazine", "X"),
]


def overlay(att, a):
    """The attachment drawn where gun anchors `a` put it, on its own sprite."""
    s = Sprite()
    x0, x1, rail_y = a["rail"]
    mid = (x0 + x1) // 2
    if att == "red_dot":
        s.rect(mid - 2, rail_y - 3, mid + 2, rail_y - 1, D)
        s.pixel(mid - 1, rail_y - 2, C)
        s.pixel(mid, rail_y - 2, R)
        s.pixel(mid + 1, rail_y - 2, C)
    elif att == "scope":
        s.rect(mid - 6, rail_y - 4, mid + 6, rail_y - 2, P)
        s.rect(mid - 7, rail_y - 5, mid - 5, rail_y - 1, P)
        s.rect(mid + 5, rail_y - 5, mid + 7, rail_y - 1, P)
        s.pixel(mid + 7, rail_y - 3, C)
        s.pixel(mid - 7, rail_y - 3, C)
        s.pixel(mid - 2, rail_y - 1, D)
        s.pixel(mid + 2, rail_y - 1, D)
        s.pixel(mid, rail_y - 5, D)
    elif att == "suppressor":
        mx, my = a["muzzle"]
        s.rect(mx + 1, my - 1, min(31, mx + 8), my + 1, D)
        s.rect(mx + 1, my - 1, min(31, mx + 8), my - 1, M, shade=False)
        # Long guns already reach the edge: the can then sits over the barrel's end instead.
        if mx + 8 > 31:
            s.rect(mx - 6, my - 1, mx, my + 1, D)
            s.rect(mx - 6, my - 1, mx, my - 1, M, shade=False)
    elif att == "grip":
        ux, uy = a["under"]
        s.rect(ux, uy, ux + 1, uy + 5, P)
        s.pixel(ux, uy + 5, p)
    elif att == "extended_mag":
        bottom, mx0, mx1 = a["mag"]
        # The magazine's lowest row sits at the slanted offset its drawing left it at.
        s.rect(mx0, bottom + 1, mx1, min(31, bottom + 4), D)
        s.rect(mx0, min(31, bottom + 4), mx1, min(31, bottom + 4), M, shade=False)
    return s


def attachment_icon(att):
    s = Sprite()
    if att == "red_dot":
        s.rect(9, 12, 22, 19, D)
        s.rect(11, 13, 20, 17, C)
        s.rect(15, 15, 16, 15, R, shade=False)
        s.rect(10, 20, 21, 21, P)
    elif att == "scope":
        s.rect(4, 13, 27, 17, P)
        s.rect(2, 11, 6, 19, P)
        s.rect(25, 11, 29, 19, P)
        s.rect(29, 13, 29, 17, C, shade=False)
        s.rect(12, 18, 13, 20, D)
        s.rect(19, 18, 20, 20, D)
        s.rect(15, 10, 16, 12, D)
    elif att == "suppressor":
        s.rect(4, 12, 27, 18, D)
        s.rect(4, 12, 27, 13, M, shade=False)
        for x in (10, 16, 22):
            s.rect(x, 14, x, 18, P, shade=False)
        s.rect(2, 14, 3, 16, M)
    elif att == "grip":
        s.rect(8, 8, 23, 10, P)
        s.rect(13, 11, 18, 25, P)
        s.rect(13, 11, 13, 25, p, shade=False)
        for y in (15, 18, 21):
            s.rect(14, y, 18, y, p, shade=False)
    elif att == "extended_mag":
        s.slant(12, 4, 18, 27, D, step=5, lean=1)
        s.rect(12, 4, 18, 5, G, shade=False)
        for y in (10, 16, 22):
            s.rect(13 + (y - 4) // 5, y, 18 + (y - 4) // 5, y, M, shade=False)
    return s.outline()


def cartridge(s, x, y, length, width, case, tip, base=None):
    """One round standing up at (x, y), its tip at the top."""
    s.rect(x, y + 2, x + width - 1, y + length - 1, case)
    s.rect(x + (1 if width > 2 else 0), y, x + width - 1 - (1 if width > 2 else 0), y + 1, tip, shade=False)
    if base:
        s.rect(x, y + length - 2, x + width - 1, y + length - 1, base, shade=False)


def ammo_icon(kind):
    s = Sprite(16)
    if kind == "pistol_ammo":  # 9mm: short brass, round copper nose
        for i, x in enumerate((2, 6, 10)):
            cartridge(s, x, 6 - i, 7, 3, G, (184, 115, 51))
    elif kind == "ammo_45acp":  # fat and short
        for i, x in enumerate((1, 6, 11)):
            cartridge(s, x, 6 - i % 2, 7, 4, G, M)
    elif kind == "ammo_50ae":  # two big ones
        for i, x in enumerate((2, 8)):
            cartridge(s, x, 4 + i, 9, 5, S, (184, 115, 51))
    elif kind == "ammo_556":  # long and slim, green tip
        for i, x in enumerate((2, 6, 10)):
            cartridge(s, x, 2 + i, 11, 3, G, (90, 160, 60))
    elif kind == "ammo_762":  # lacquered steel case
        for i, x in enumerate((2, 6, 10)):
            cartridge(s, x, 3 + (i % 2), 10, 3, (110, 112, 90), (184, 115, 51))
    elif kind == "shotgun_shell":  # red hull, brass head
        for i, x in enumerate((2, 9)):
            s.rect(x, 3 + i, x + 4, 11 + i, R)
            s.rect(x, 3 + i, x + 4, 3 + i, r, shade=False)
            s.rect(x, 11 + i, x + 4, 13 + i, G)
    elif kind == "rifle_ammo":  # .308: long brass, pointed
        for i, x in enumerate((3, 9)):
            cartridge(s, x, 1 + i, 13, 4, G, (184, 115, 51))
    return s.outline()


AMMO = {
    # id: (name, recipe ingredients, count)
    "pistol_ammo": ("9mm Rounds", ["minecraft:gunpowder", "minecraft:copper_ingot"], 8),
    "shotgun_shell": ("12 Gauge Shells", ["minecraft:gunpowder", "minecraft:paper", "minecraft:iron_nugget"], 4),
    "rifle_ammo": (".308 Rounds", ["minecraft:gunpowder", "minecraft:gunpowder", "minecraft:copper_ingot", "minecraft:iron_nugget"], 4),
    "ammo_45acp": (".45 ACP Rounds", ["minecraft:gunpowder", "minecraft:copper_ingot", "minecraft:gold_nugget"], 6),
    "ammo_50ae": (".50 AE Rounds", ["minecraft:gunpowder", "minecraft:gunpowder", "minecraft:copper_ingot", "minecraft:gold_nugget"], 4),
    "ammo_556": ("5.56mm Rounds", ["minecraft:gunpowder", "minecraft:gunpowder", "minecraft:copper_ingot"], 6),
    "ammo_762": ("7.62mm Rounds", ["minecraft:gunpowder", "minecraft:gunpowder", "minecraft:iron_ingot"], 6),
}

# Shaped recipes. I iron ingot, T tripwire hook, P planks, G gunpowder, C copper ingot,
# D diamond, N netherite scrap, V lavendite, O onyx, Y bismuth ingot, S spyglass, R redstone, Q glass pane, L leather, U wool.
KEYS = {
    "I": "minecraft:iron_ingot",
    "T": "minecraft:tripwire_hook",
    "P": "#minecraft:planks",
    "G": "minecraft:gunpowder",
    "C": "minecraft:copper_ingot",
    "D": "minecraft:diamond",
    "N": "minecraft:netherite_scrap",
    "S": "minecraft:spyglass",
    "R": "minecraft:redstone",
    "Q": "minecraft:glass_pane",
    "L": "minecraft:leather",
    "U": "#minecraft:wool",
    # The Void's materials, which the advanced guns need, as in the pack.
    "V": "cursedwalking:lavendite",
    "O": "cursedwalking:onyx",
    "Y": "cursedwalking:bismuth_ingot",
}
# What the gunsmith table asks for each gun and attachment, as crafting-grid patterns over KEYS:
# the table takes the materials, not the shape. Ammo's costs are in AMMO.
RECIPES = {
    "pistol": ["III", " TP"],
    "shotgun": ["III", "GTP", "  P"],
    "rifle": ["SII", "IIT", "  P"],
    "m1911": ["IIG", " TP"],
    "desert_eagle": ["VII", " TO"],
    "mp5": ["III", "PTI", " I "],
    "vector": ["OII", "PTV", " I "],
    "m4a1": ["CII", "ITI", "P  "],
    "ak47": ["PII", "ITI", "P  "],
    "m249": ["YII", "ITO", "P V"],
    "aa12": ["VII", "GTO", "P  "],
    "m14": ["III", "PTP", "  P"],
    "red_dot": [" R ", "IQI"],
    "scope": ["ISI"],
    "suppressor": [" I ", "IUI", " I "],
    "grip": ["I", "L", "L"],
    "extended_mag": ["ICI", "I I", "III"],
}

# ---------------------------------------------------------------- models

# The guns' sprites are side views pointing right. These transforms hold them level and
# pointing forward, in the hand and on the player's back.
DISPLAY = {
    "thirdperson_righthand": {"rotation": [0, 90, 0], "translation": [0, 0.5, 1.0], "scale": [0.9, 0.9, 0.9]},
    "thirdperson_lefthand": {"rotation": [0, -90, 0], "translation": [0, 0.5, 1.0], "scale": [0.9, 0.9, 0.9]},
    "firstperson_righthand": {"rotation": [0, 95, -2], "translation": [2.5, 3.2, -1.0], "scale": [0.55, 0.55, 0.55]},
    "firstperson_lefthand": {"rotation": [0, -95, 2], "translation": [2.5, 3.2, -1.0], "scale": [0.55, 0.55, 0.55]},
    "ground": {"rotation": [0, 0, 0], "translation": [0, 2, 0], "scale": [0.5, 0.5, 0.5]},
    "gui": {"rotation": [0, 0, 0], "translation": [0, 0, 0], "scale": [1, 1, 1]},
    "fixed": {"rotation": [0, 180, 0], "translation": [0, 0, 0], "scale": [1, 1, 1]},
}
# Aiming down the sights: the gun comes to the middle of the view, sights to the eye.
AIM = {
    "firstperson_righthand": {"rotation": [-3, 65, 2], "translation": [-7.0, 5.2, -3.0], "scale": [0.55, 0.55, 0.55]},
    "firstperson_lefthand": {"rotation": [-3, -65, -2], "translation": [-7.0, 5.2, -3.0], "scale": [0.55, 0.55, 0.55]},
}


def write_json(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2) + "\n")


def model_ref(name):
    return {"type": "minecraft:model", "model": f"{NS}:item/{name}"}


def gun_definition(gun, slots):
    def pose(suffix):
        parts = [model_ref(f"{gun}{suffix}")]
        for i, (att, _, slot) in enumerate(ATTACHMENTS):
            if slot in slots:
                parts.append({
                    "type": "minecraft:condition",
                    "property": "minecraft:custom_model_data",
                    "index": i,
                    "on_true": model_ref(f"{gun}_{att}{suffix}"),
                    "on_false": {"type": "minecraft:empty"},
                })
        return {"type": "minecraft:composite", "models": parts}

    return {
        "model": {
            "type": "minecraft:condition",
            "property": "minecraft:using_item",
            "on_true": pose("_aim"),
            "on_false": pose(""),
        }
    }


def costs(pattern):
    """A pattern's materials and how many of each, in first-seen order."""
    out = {}
    for row in pattern:
        for c in row:
            if c != " ":
                out[KEYS[c]] = out.get(KEYS[c], 0) + 1
    return list(out.items())


def write_gunsmith_recipes():
    """Guns, attachments and ammo are made at the gunsmith table, not the crafting table: their
    costs go to src/gunsmith_recipes.rs, and any crafting recipe for them is removed."""
    entries = []
    for gun in GUNS:
        entries.append((gun, 1, 0, costs(RECIPES[gun])))
    for att, _, _ in ATTACHMENTS:
        entries.append((att, 1, 1, costs(RECIPES[att])))
    for ammo, (_, ingredients, count) in AMMO.items():
        cost = {}
        for i in ingredients:
            cost[i] = cost.get(i, 0) + 1
        entries.append((ammo, count, 2, list(cost.items())))
    lines = [
        "//! Generated by tools/gen_guns.py: edit RECIPES and AMMO there, not this file.",
        "",
        "/// What the gunsmith table makes, in its menu's order: the item, how many, its row group",
        "/// (0 guns, 1 attachments, 2 ammo) and the materials it takes (`#` names an item tag,",
        "/// matched by the end of the item's id).",
        "pub const RECIPES: &[(&str, u32, u8, &[(&str, u32)])] = &[",
    ]
    for item, count, group, cost in entries:
        parts = ", ".join(f'("{i}", {n})' for i, n in cost)
        lines.append(f'    ("{NS}:{item}", {count}, {group}, &[{parts}]),')
        (DATA / "recipe" / f"{item}.json").unlink(missing_ok=True)
    lines.append("];")
    (ROOT / "src" / "gunsmith_recipes.rs").write_text("\n".join(lines) + "\n")


def main():
    tex = ASSETS / "textures" / "item"
    models = ASSETS / "models" / "item"
    items = ASSETS / "items"
    lang_path = ASSETS / "lang" / "en_us.json"
    lang = json.loads(lang_path.read_text())

    write_json(models / "gun.json", {"parent": "minecraft:item/generated", "display": DISPLAY})
    write_json(models / "gun_aim.json", {"parent": f"{NS}:item/gun", "display": {**DISPLAY, **AIM}})

    for gun, (draw, name, ammo, tier, slots) in GUNS.items():
        s = Sprite()
        anchors = draw(s)
        s.outline().save(tex / f"{gun}.png")
        for suffix, parent in (("", "gun"), ("_aim", "gun_aim")):
            write_json(models / f"{gun}{suffix}.json", {"parent": f"{NS}:item/{parent}", "textures": {"layer0": f"{NS}:item/{gun}"}})
        for att, _, slot in ATTACHMENTS:
            if slot not in slots:
                continue
            overlay(att, anchors).outline().save(tex / f"{gun}_{att}.png")
            for suffix, parent in (("", "gun"), ("_aim", "gun_aim")):
                write_json(
                    models / f"{gun}_{att}{suffix}.json",
                    {"parent": f"{NS}:item/{parent}", "textures": {"layer0": f"{NS}:item/{gun}_{att}"}},
                )
        write_json(items / f"{gun}.json", gun_definition(gun, slots))
        write_json(
            DATA / "horizon" / "item" / f"{gun}.json",
            {
                "template": "minecraft:stick",
                "max_stack_size": 1,
                "rarity": "rare" if tier == "advanced" else "uncommon",
                "arm_pose": "crossbow_hold",
            },
        )
        lang[f"item.{NS}.{gun}"] = name

    for att, name, _ in ATTACHMENTS:
        attachment_icon(att).save(tex / f"{att}.png")
        write_json(models / f"{att}.json", {"parent": "minecraft:item/generated", "textures": {"layer0": f"{NS}:item/{att}"}})
        write_json(items / f"{att}.json", {"model": model_ref(att)})
        write_json(DATA / "horizon" / "item" / f"{att}.json", {"template": "minecraft:stick", "max_stack_size": 16, "rarity": "uncommon"})
        lang[f"item.{NS}.{att}"] = name

    for ammo, (name, ingredients, count) in AMMO.items():
        ammo_icon(ammo).save(tex / f"{ammo}.png")
        write_json(models / f"{ammo}.json", {"parent": "minecraft:item/generated", "textures": {"layer0": f"{NS}:item/{ammo}"}})
        write_json(items / f"{ammo}.json", {"model": model_ref(ammo)})
        write_json(DATA / "horizon" / "item" / f"{ammo}.json", {"template": "minecraft:iron_nugget"})
        lang[f"item.{NS}.{ammo}"] = name

    write_gunsmith_recipes()

    # Bullets: their own damage type, so deaths read "shot", and projectile protection counts.
    write_json(DATA / "damage_type" / "bullet.json", {"message_id": f"{NS}.bullet", "exhaustion": 0.1, "scaling": "when_caused_by_living_non_player"})
    tags = ROOT / "data" / "minecraft" / "tags" / "damage_type"
    for tag in ("is_projectile", "bypasses_cooldown"):
        write_json(tags / f"{tag}.json", {"values": [f"{NS}:bullet"]})
    lang[f"death.attack.{NS}.bullet"] = "%1$s was shot by %2$s"
    lang[f"death.attack.{NS}.bullet.item"] = "%1$s was shot by %2$s using %3$s"
    lang["key.categories.cursedwalking"] = "Cursed Walking"
    lang["key.cursedwalking.reload"] = "Reload gun"
    lang["key.cursedwalking.fit"] = "Fit attachment"
    lang_path.write_text(json.dumps(lang, indent=2, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
