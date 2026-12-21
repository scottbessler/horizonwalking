#!/usr/bin/env python3
"""Rewrites modrinth.index.json from Modrinth: the newest NeoForge 1.21.1 build of each mod in
MODS, and of every mod they require.

    python3 packs/cursed-walking/update_index.py

MODS are the Cursed Walking pack's world mods that Horizon carries over (its launcher's coverage
report for the original pack): Terralith's villages and outposts (its biomes need Lithostitched's
code, so they don't come over), Ecologics' blocks and YUNG's dungeons and mineshafts. Their 1.21.1
builds port far more cleanly than the 1.20.1 ones the original pack uses: Terralith 1.20's data
stops a world from loading. Decorative Blocks and Immersive Weathering have no 1.21.1 build,
Tidal Towns 2.0 carries nothing over and Cool Rain is client code, so they are not here. The
original's gun, melee, horde and food mods are rebuilt in mods/cursedwalking.
"""

import json
import urllib.request
from pathlib import Path

MODS = ["terralith", "ecologics", "yungs-better-dungeons", "yungs-better-mineshafts"]
LOADER, GAME = "neoforge", "1.21.1"
INDEX = Path(__file__).resolve().parent / "modrinth.index.json"
API = "https://api.modrinth.com/v2"


def get(path):
    req = urllib.request.Request(API + path, headers={"User-Agent": "horizonwalking-pack-builder"})
    with urllib.request.urlopen(req) as r:
        return json.loads(r.read().decode(), strict=False)


def newest(project):
    versions = get(f'/project/{project}/version?loaders=["{LOADER}"]&game_versions=["{GAME}"]'.replace('"', "%22"))
    if not versions:
        raise SystemExit(f"{project} has no {LOADER} {GAME} build")
    return versions[0]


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
        print(f"{project}: {v['version_number']} {f['filename']}")
    index = json.loads(INDEX.read_text())
    index["files"] = files
    index["dependencies"] = {"minecraft": GAME, LOADER: index["dependencies"].get(LOADER, "21.1.219")}
    INDEX.write_text(json.dumps(index, indent=2) + "\n")


if __name__ == "__main__":
    main()
