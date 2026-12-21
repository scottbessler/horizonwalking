#!/usr/bin/env python3
"""Builds horizon-walking.mrpack, the Horizon Walking pack, and can install it in Horizon's launcher.

    python3 packs/cursed-walking/build_pack.py [OUT] [--install]

The pack is modrinth.index.json (the original Cursed Walking's world mods that Horizon carries
over, by Modrinth URL and hash; update_index.py writes it) with the built cursedwalking mod as
an override in horizon-mods/. Build the mod first (`cargo horizon-mod build --wasm` in
mods/cursedwalking).

The launcher imports the pack and ports its jars, but plays a pack's profile with only the
mods it ported: it does not unpack overrides. --install does the whole job: imports the pack,
ports it, and puts the cursedwalking mod into the profile's game folder, turned on. Then play
it from the launcher, or with `horizon-launcher modpack play horizon-walking`.
"""

import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
HMOD = ROOT / "mods" / "cursedwalking" / "target" / "horizon-mod" / "cursedwalking.hmod"
SLUG = "horizon-walking"
LAUNCHER = {
    "darwin": Path("/Applications/Horizon.app/Contents/MacOS/horizon-launcher"),
}.get(sys.platform, Path("horizon-launcher"))
# Where the launcher keeps an imported pack (its import prints it).
PORTS = {
    "darwin": Path.home() / "Library" / "Application Support" / "horizon" / "ports",
    "win32": Path.home() / "AppData" / "Roaming" / "horizon" / "ports",
}.get(sys.platform, Path.home() / ".local" / "share" / "horizon" / "ports")


def build(out):
    if not HMOD.exists():
        sys.exit(f"build the mod first: {HMOD} is missing")
    out.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        z.write(HERE / "modrinth.index.json", "modrinth.index.json")
        z.write(HMOD, "overrides/horizon-mods/cursedwalking.hmod")
        z.writestr("overrides/horizon-mods.txt", "mod.cursedwalking:true\n")
    return out


def install(pack):
    launcher = str(LAUNCHER) if LAUNCHER.exists() else "horizon-launcher"
    subprocess.run([launcher, "modpack", "remove", SLUG], capture_output=True)
    subprocess.run([launcher, "modpack", "import", str(pack)], check=True)
    subprocess.run([launcher, "modpack", "port", SLUG], check=True)
    home = PORTS / SLUG / "home"
    (home / "horizon-mods").mkdir(parents=True, exist_ok=True)
    shutil.copy2(HMOD, home / "horizon-mods" / "cursedwalking.hmod")
    listing = home / "horizon-mods.txt"
    lines = [l for l in (listing.read_text().splitlines() if listing.exists() else []) if not l.startswith("mod.cursedwalking:")]
    listing.write_text("\n".join(lines + ["mod.cursedwalking:true"]) + "\n")
    print(f"installed: play it with `{launcher} modpack play {SLUG}`")


def main():
    args = [a for a in sys.argv[1:] if a != "--install"]
    out = Path(args[0]) if args else ROOT / "target" / f"{SLUG}.mrpack"
    pack = build(out)
    print(pack)
    if "--install" in sys.argv:
        install(pack)


if __name__ == "__main__":
    main()
