#!/usr/bin/env python3
"""Synthesizes the guns' sounds and writes them as Ogg Vorbis, with sounds.json and subtitles.

Every sound is made from noise and sine sweeps, shaped by envelopes and simple filters: no
recordings. A shot is a sharp crack, a body of filtered noise, a low thump, and a long tail;
each class of gun mixes them differently. Mechanical sounds (clicks, magazines, the pump or
bolt) are short metallic transients and slides.

Needs numpy and soundfile (`pip install numpy soundfile`): soundfile bundles a libsndfile that
encodes Vorbis. Unlike the art generators this is not run by every build; rerun it after
changing a sound and commit the .ogg files.
"""

import json
from pathlib import Path

import numpy as np
import soundfile as sf

SR = 44100
ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets" / "cursedwalking"
OUT = ASSETS / "sounds" / "gun"
VARIANTS = 3


def t_axis(seconds):
    return np.arange(int(SR * seconds)) / SR


def lowpass(x, cutoff):
    """One-pole low-pass, run four times for a steep (24 dB/octave) slope."""
    a = np.exp(-2 * np.pi * cutoff / SR)
    for _ in range(4):
        y = np.empty_like(x)
        acc = 0.0
        for i, v in enumerate(x):
            acc = (1 - a) * v + a * acc
            y[i] = acc
        x = y
    return x


def highpass(x, cutoff):
    return x - lowpass(x, cutoff)


def env(t, attack, decay):
    """A quick rise, then an exponential fall with time constant `decay` seconds."""
    rise = np.clip(t / max(attack, 1e-4), 0, 1)
    return rise * np.exp(-t / decay)


def sweep(t, f0, f1, rate):
    """A sine whose frequency falls from f0 toward f1."""
    freq = f1 + (f0 - f1) * np.exp(-t * rate)
    return np.sin(2 * np.pi * np.cumsum(freq) / SR)


def ring(t, freqs, decay, rng):
    """A metallic ping: a few inharmonic partials with their own decays."""
    out = np.zeros_like(t)
    for i, f in enumerate(freqs):
        f = f * rng.uniform(0.97, 1.03)
        out += np.sin(2 * np.pi * f * t + rng.uniform(0, 6)) * np.exp(-t / (decay / (1 + i * 0.6))) / (1 + i)
    return out


def place(buf, sound, at):
    i = int(at * SR)
    n = min(len(sound), len(buf) - i)
    buf[i : i + n] += sound[:n]
    return buf


def finish(x, gain=0.9, drive=1.5):
    x = np.tanh(x * drive)
    peak = np.abs(x).max() or 1
    fade = np.ones_like(x)
    n = min(len(x), int(SR * 0.02))
    fade[-n:] = np.linspace(1, 0, n)
    return (x / peak * gain * fade).astype(np.float32)


# ------------------------------------------------------------------ shots

# crack: (level, decay s); body: (level, cutoff Hz, decay s); thump: (level, from Hz, to Hz,
# decay s); tail: (level, cutoff Hz, decay s); length s.
SHOTS = {
    "pistol": dict(crack=(0.8, 0.006), body=(0.7, 2600, 0.035), thump=(0.6, 160, 60, 0.05), tail=(0.25, 1400, 0.22), length=0.7),
    "magnum": dict(crack=(1.0, 0.008), body=(0.9, 2000, 0.06), thump=(1.0, 120, 45, 0.09), tail=(0.4, 1100, 0.45), length=1.1),
    "smg": dict(crack=(0.7, 0.004), body=(0.6, 3200, 0.025), thump=(0.45, 180, 70, 0.035), tail=(0.18, 1700, 0.14), length=0.45),
    "rifle": dict(crack=(1.0, 0.005), body=(0.75, 2400, 0.04), thump=(0.7, 140, 50, 0.06), tail=(0.35, 1200, 0.35), length=0.9),
    "marksman": dict(crack=(1.2, 0.007), body=(0.85, 1900, 0.06), thump=(0.9, 110, 40, 0.1), tail=(0.5, 900, 0.7), length=1.5),
    "shotgun": dict(crack=(0.6, 0.01), body=(1.0, 1500, 0.08), thump=(1.1, 100, 38, 0.12), tail=(0.45, 800, 0.55), length=1.2),
}


def shot(spec, rng):
    t = t_axis(spec["length"])
    noise = rng.standard_normal(t.size)
    lvl, dec = spec["crack"]
    crack = lowpass(highpass(noise, 1500), 8000) * env(t, 0.0003, dec * rng.uniform(0.9, 1.1)) * lvl * 3.2
    lvl, cut, dec = spec["body"]
    body = lowpass(noise, cut * rng.uniform(0.9, 1.1)) * env(t, 0.001, dec) * lvl * 3
    lvl, f0, f1, dec = spec["thump"]
    thump = sweep(t, f0, f1, 25) * env(t, 0.002, dec) * lvl
    lvl, cut, dec = spec["tail"]
    late = env(t - 0.02, 0.03, dec) * (t > 0.02)
    tail = lowpass(rng.standard_normal(t.size), cut) * late * lvl * 3
    return finish(crack + body + thump * 0.8 + tail, gain=0.7)


def suppressed(rng):
    t = t_axis(0.35)
    noise = rng.standard_normal(t.size)
    pop = lowpass(highpass(noise, 500), 1800) * env(t, 0.0005, 0.02) * 2.2
    thud = sweep(t, 220, 90, 40) * env(t, 0.001, 0.03) * 0.5
    hiss = lowpass(highpass(noise, 3000), 9000) * env(t, 0.002, 0.05) * 0.2
    action = place(np.zeros_like(t), click(rng, 0.05) * 0.5, 0.03)
    return finish(pop + thud + hiss + action, gain=0.7)


# ------------------------------------------------------------------ mechanics


def click(rng, seconds=0.08, pitch=1.0):
    t = t_axis(seconds)
    tick = highpass(rng.standard_normal(t.size), 2000) * env(t, 0.0002, 0.0025)
    metal = ring(t, [2600 * pitch, 4100 * pitch, 6300 * pitch], 0.02, rng) * 0.6
    return (tick + metal * env(t, 0.0003, 0.02)).astype(np.float64)


def slide(rng, seconds, cutoff=2500, level=0.35):
    t = t_axis(seconds)
    grit = lowpass(highpass(rng.standard_normal(t.size), 600), cutoff)
    shape = np.sin(np.pi * np.clip(t / seconds, 0, 1)) ** 0.6
    return grit * shape * level * 3


def mechanical(kind, rng):
    if kind == "dry":
        buf = place(np.zeros(int(SR * 0.15)), click(rng, 0.1, 1.2), 0.0)
    elif kind == "mag_out":
        buf = np.zeros(int(SR * 0.45))
        place(buf, click(rng, 0.08, 0.9), 0.0)
        place(buf, slide(rng, 0.16, 1800), 0.04)
        place(buf, click(rng, 0.1, 0.7) * 0.6, 0.2)
    elif kind == "mag_in":
        buf = np.zeros(int(SR * 0.5))
        place(buf, slide(rng, 0.12, 2000), 0.0)
        place(buf, click(rng, 0.12, 0.8) * 1.3, 0.12)
        place(buf, click(rng, 0.1, 1.1) * 0.9, 0.3)
    elif kind == "shell_in":
        buf = np.zeros(int(SR * 0.3))
        place(buf, slide(rng, 0.08, 1500, 0.25), 0.0)
        t = t_axis(0.12)
        thunk = sweep(t, 400, 180, 60) * env(t, 0.001, 0.025) * 0.7 + click(rng, 0.12, 0.6) * 0.5
        place(buf, thunk, 0.07)
    elif kind == "cycle":
        buf = np.zeros(int(SR * 0.6))
        place(buf, click(rng, 0.1, 0.75), 0.0)
        place(buf, slide(rng, 0.14, 2200, 0.45), 0.02)
        place(buf, slide(rng, 0.1, 2600, 0.4), 0.26)
        place(buf, click(rng, 0.12, 0.95) * 1.3, 0.36)
    else:
        raise ValueError(kind)
    return finish(buf, gain=0.7, drive=1.2)


EVENTS = {
    # event: (subtitle, file stem, variants)
    **{f"gun.{name}": (f"{name.capitalize()} fires", name, VARIANTS) for name in SHOTS},
    "gun.suppressed": ("Suppressed shot", "suppressed", VARIANTS),
    "gun.dry": ("Gun clicks empty", "dry", 2),
    "gun.mag_out": ("Magazine comes out", "mag_out", 2),
    "gun.mag_in": ("Magazine goes in", "mag_in", 2),
    "gun.shell_in": ("Shell loaded", "shell_in", 2),
    "gun.cycle": ("Gun action cycles", "cycle", 2),
}
SUBTITLES = {
    "gun.smg": "SMG fires",
    "gun.marksman": "Rifle fires",
}


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for stale in OUT.glob("*.ogg"):
        stale.unlink()
    sounds = {}
    lang = {}
    for event, (subtitle, stem, n) in EVENTS.items():
        files = []
        for v in range(n):
            rng = np.random.default_rng(sum(map(ord, stem)) * 31 + v)
            if stem in SHOTS:
                data = shot(SHOTS[stem], rng)
            elif stem == "suppressed":
                data = suppressed(rng)
            else:
                data = mechanical(stem, rng)
            name = f"{stem}_{v + 1}"
            sf.write(OUT / f"{name}.ogg", data, SR, format="OGG", subtype="VORBIS")
            files.append({"name": f"cursedwalking:gun/{name}"})
        key = f"subtitles.cursedwalking.{event}"
        sounds[event] = {"subtitle": key, "sounds": files}
        lang[key] = SUBTITLES.get(event, subtitle)
    (ASSETS / "sounds.json").write_text(json.dumps(sounds, indent=2) + "\n")
    lang_path = ASSETS / "lang" / "en_us.json"
    current = json.loads(lang_path.read_text())
    current.update(lang)
    lang_path.write_text(json.dumps(current, indent=2, ensure_ascii=False) + "\n")
    print(f"wrote {sum(len(v['sounds']) for v in sounds.values())} sounds in {len(sounds)} events")


if __name__ == "__main__":
    main()
