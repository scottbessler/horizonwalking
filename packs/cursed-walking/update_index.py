#!/usr/bin/env python3
"""Rewrites modrinth.index.json from Modrinth: for each mod in MODS, and every mod they require,
the NeoForge release for the newest Minecraft up to 26.3 (Horizon's), the newest of those.

    python3 packs/cursed-walking/update_index.py

MODS are the Cursed Walking pack's world mods that Horizon carries over (its launcher's coverage
report for the original pack): Terralith's villages and outposts, Ecologics' blocks and YUNG's
dungeons. Their newest builds port far more cleanly than the 1.20.1 ones the original pack uses:
Terralith 1.20's data stops a world from loading, and Ecologics 1.20's recipes don't load.

Left out: Terralith's terrain and biomes (they override the vanilla overworld, which the port
leaves out), YUNG's Better Mineshafts (its mineshafts are built in code), Decorative Blocks and
Immersive Weathering (no build Horizon can port), Tidal Towns (nothing carries over), Project:
Vibrant Journeys (the pack importer wants a deep port), Cool Rain (client code). The original's
gun, melee, horde and food mods are rebuilt in mods/cursedwalking.
"""

import json
import urllib.request
from pathlib import Path

MODS = ["terralith", "ecologics", "yungs-better-dungeons"]
# Horizon is Minecraft 26.3. Builds for it, or the newest before it, port most faithfully.
LOADER, GAME = "neoforge", "26.3"
# NeoForge's newest 26.3 release (maven.neoforged.net): the launcher reads mods against it.
LOADER_VERSION = "26.3.0.119"
INDEX = Path(__file__).resolve().parent / "modrinth.index.json"
API = "https://api.modrinth.com/v2"


def get(path):
    req = urllib.request.Request(API + path, headers={"User-Agent": "horizonwalking-pack-builder"})
    with urllib.request.urlopen(req) as r:
        return json.loads(r.read().decode(), strict=False)


def release(version):
    """A Minecraft version as a sortable tuple: 1.21.1 → (1, 21, 1), 26.3 → (26, 3); None for snapshots."""
    parts = version.split(".")
    return tuple(int(p) for p in parts) if all(p.isdigit() for p in parts) else None


def newest(project):
    """The project's LOADER release for the newest Minecraft up to GAME; of those, the newest.

    Modrinth lists builds by date, so a late 1.21.1 patch can come before a 26.1 build."""
    top = release(GAME)
    best, best_for = None, None
    for v in get(f'/project/{project}/version?loaders=["{LOADER}"]'.replace('"', "%22")):
        made_for = [r for r in map(release, v["game_versions"]) if r and r <= top]
        if v["version_type"] == "release" and made_for and (best_for is None or max(made_for) > best_for):
            best, best_for = v, max(made_for)
    if best is None:
        raise SystemExit(f"{project} has no {LOADER} build for {GAME} or earlier")
    return best


def main():
    files, seen, queue = [], set(), list(MODS)
    while queue:
        project = queue.pop(0)
        v = newest(project)
        if v["project_id"] in seen:
            continue
        seen.add(v["project_id"])
        f = next(f for f in v["files"] if f["primary"])
        files.append({
            "path": "mods/" + f["filename"],
            "hashes": {"sha1": f["hashes"]["sha1"], "sha512": f["hashes"]["sha512"]},
            "env": {"client": "required", "server": "required"},
            "downloads": [f["url"]],
            "fileSize": f["size"],
        })
        queue += [d["project_id"] for d in v["dependencies"] if d["dependency_type"] == "required" and d.get("project_id")]
        print(f"{project}: {v['version_number']} {f['filename']} (for {', '.join(v['game_versions'][-3:])})")
    index = json.loads(INDEX.read_text())
    index["files"] = files
    index["dependencies"] = {"minecraft": GAME, LOADER: LOADER_VERSION}
    INDEX.write_text(json.dumps(index, indent=2) + "\n")


if __name__ == "__main__":
    main()
