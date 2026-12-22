#!/usr/bin/env python3
"""Builds the native cursedwalking.hmod that Horizon's "Add from GitHub" installs.

    python3 mods/cursedwalking/tools/build_release.py

The mod is developed as a WebAssembly mod, but the launcher's GitHub importer only takes native
mods: ones whose Rust source the launcher compiles on the player's computer. The same source
builds both ways, so this copies the mod to target/native/cursedwalking, swaps the manifest's
[wasm] table for a [native] one, and builds that. It writes target/release/cursedwalking.hmod;
attach that file to a GitHub release (see "Releasing" in the README).

Run the art generators first if the art changed. Needs `cargo horizon-mod` on the PATH.
"""

import re
import shutil
import subprocess
from pathlib import Path

MOD = Path(__file__).resolve().parent.parent
ROOT = MOD.parent.parent
STAGE = ROOT / "target" / "native" / "cursedwalking"
OUT = ROOT / "target" / "release" / "cursedwalking.hmod"

# The Minecraft version of the Horizon build that Cargo.toml pins. If it is wrong the launcher
# doesn't fail: it leaves the mod out ("This mod targets a different Minecraft version").
GAME = "26.3"
# The horizon-mixins commit `cargo horizon-mod new --template native` writes for that build.
MIXINS = "4b21053b491513f3991272cca1898e39889de06c"


def native_manifest(text, horizon):
    head, wasm, _ = text.partition("[wasm]\n")
    if not wasm:
        raise SystemExit("horizon-mod.toml has no [wasm] table")
    head = re.sub(r"^# A wasm mod:.*\n", "", head, flags=re.M)
    return f'{head}[native]\ngame = "{GAME}"\nhorizon = "{horizon}"\nmixins = "{MIXINS}"\n'


def main():
    pin = re.search(r'^sdk = "([0-9a-f]{40})"$', (MOD / "Cargo.toml").read_text(), re.M)
    if not pin:
        raise SystemExit("Cargo.toml has no [package.metadata.horizon] sdk commit")
    horizon = pin.group(1)

    if STAGE.exists():
        shutil.rmtree(STAGE)
    skip = shutil.ignore_patterns("target", "mod.wasm", "tools", ".DS_Store")
    shutil.copytree(MOD, STAGE, ignore=skip, symlinks=True)
    manifest = STAGE / "horizon-mod.toml"
    manifest.write_text(native_manifest(manifest.read_text(), horizon))

    subprocess.run(["cargo", "horizon-mod", "build"], cwd=STAGE, check=True)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(STAGE / "target" / "horizon-mod" / "cursedwalking.hmod", OUT)
    print(f"{OUT} ({OUT.stat().st_size // 1024} KiB)")


if __name__ == "__main__":
    main()
