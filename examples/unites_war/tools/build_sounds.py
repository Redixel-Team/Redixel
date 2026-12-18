"""Synthesize the battle sound effects into assets/audio/*.wav.

python3 tools/build_sounds.py

Every sound is generated from noise and sine waves with a fixed seed, so a
rerun writes the same files. 22050 Hz, mono, 16 bit.
"""

import math
import random
import struct
import wave
from pathlib import Path

RATE = 22050
OUT = Path(__file__).resolve().parent.parent / 'assets' / 'audio'
TAU = math.tau


def silence(seconds):
    return [0.0] * int(RATE * seconds)


def mix(into, sound, at=0.0, gain=1.0):
    start = int(at * RATE)
    if len(into) < start + len(sound):
        into.extend([0.0] * (start + len(sound) - len(into)))
    for i, value in enumerate(sound):
        into[start + i] += value * gain
    return into


def noise(seconds, rng, cutoff_start, cutoff_end, decay):
    """Low-passed noise whose cutoff slides down as it fades."""
    out, low = [], 0.0
    count = int(RATE * seconds)
    for i in range(count):
        t = i / RATE
        cutoff = cutoff_start + (cutoff_end - cutoff_start) * (i / count)
        alpha = 1 - math.exp(-TAU * cutoff / RATE)
        low += alpha * (rng.uniform(-1, 1) - low)
        out.append(low * math.exp(-t * decay))
    return out


def tone(seconds, start_hz, end_hz, decay, harmonics=((1, 1.0),), attack=0.004):
    out, phase = [], 0.0
    count = int(RATE * seconds)
    for i in range(count):
        t = i / RATE
        hz = start_hz * (end_hz / start_hz) ** (i / count)
        phase += TAU * hz / RATE
        value = sum(gain * math.sin(phase * n) for n, gain in harmonics)
        out.append(value * min(1, t / attack) * math.exp(-t * decay))
    return out


def bell(hz, seconds=0.45, decay=7.0):
    return tone(seconds, hz, hz, decay, ((1, 1.0), (2, 0.35), (3, 0.12)))


def normalized(samples, peak):
    top = max(abs(v) for v in samples) or 1.0
    # Fade the last 10 ms to avoid a click.
    fade = int(RATE * 0.01)
    out = [v * peak / top for v in samples]
    for i in range(fade):
        out[-1 - i] *= i / fade
    return out


def explosion(rng):
    boom = noise(0.65, rng, 2600, 180, 6.5)
    return mix(boom, tone(0.5, 95, 38, 7.5), gain=0.9)


def thud(rng):
    body = tone(0.2, 120, 48, 22, ((1, 1.0), (2, 0.25)))
    return mix(body, noise(0.06, rng, 3000, 900, 60), gain=0.5)


def zap(rng):
    out = silence(0.42)
    crackle = noise(0.42, rng, 7000, 2500, 9)
    for i in range(len(out)):
        # Bursts of crackle, like an electric arc.
        gate = 1.0 if math.sin(i / RATE * TAU * 31) > -0.2 else 0.25
        out[i] = crackle[i] * gate
    return mix(out, tone(0.3, 1400, 300, 12), gain=0.35)


def level_up(_rng):
    out = silence(0.9)
    for i, hz in enumerate((523.25, 659.25, 783.99, 1046.5)):
        mix(out, bell(hz, 0.5), at=i * 0.085)
    return out


def unlock(_rng):
    out = silence(0.8)
    mix(out, bell(783.99, 0.5, 6), at=0.0)
    mix(out, bell(1174.66, 0.6, 5), at=0.12)
    return out


def coin(_rng):
    out = silence(0.2)
    square = ((1, 1.0), (3, 0.3), (5, 0.12))
    mix(out, tone(0.06, 987.77, 987.77, 20, square), at=0.0)
    mix(out, tone(0.14, 1318.5, 1318.5, 18, square), at=0.05)
    return out


def arrow(rng):
    # The string's twang: a plucked string (Karplus-Strong) that dies fast.
    period = int(RATE / 196)
    ring = [rng.uniform(-1, 1) for _ in range(period)]
    twang = []
    for i in range(int(RATE * 0.22)):
        value = ring[i % period]
        ring[i % period] = 0.5 * (value + ring[(i + 1) % period]) * 0.996
        twang.append(value * math.exp(-i / RATE * 16))
    # Then the arrow cuts the air: a short swell of bright noise.
    whoosh = noise(0.2, rng, 5200, 1800, 0)
    for i in range(len(whoosh)):
        whoosh[i] *= math.sin(math.pi * i / len(whoosh)) ** 2
    out = mix(twang, whoosh, at=0.015, gain=0.55)
    return out


def fireball(rng):
    # The flame catches and roars away: noise whose cutoff flares up, then
    # falls as it leaves, over a low rumble of burning air.
    seconds = 0.55
    out, low = [], 0.0
    count = int(RATE * seconds)
    for i in range(count):
        t = i / count
        cutoff = 300 + 2600 * math.sin(math.pi * min(1, t * 1.6)) ** 1.5
        alpha = 1 - math.exp(-TAU * cutoff / RATE)
        low += alpha * (rng.uniform(-1, 1) - low)
        swell = min(1, t / 0.08) * (1 - t) ** 1.4
        out.append(low * swell)
    mix(out, tone(0.45, 110, 70, 5.5, ((1, 1.0), (2, 0.4))), gain=0.35)
    # Embers crackle as it goes.
    for _ in range(14):
        at = rng.uniform(0.02, 0.42)
        mix(out, noise(0.012, rng, 9000, 6000, 160), at=at, gain=rng.uniform(0.25, 0.6))
    return out


def spider(rng):
    # A dry hiss that rattles: high-passed noise, gated fast like chattering
    # mandibles, over a low growl.
    seconds = 0.85
    bright = noise(seconds, rng, 9000, 6000, 0)
    dull = noise(seconds, rng, 1200, 900, 0)
    out = []
    for i in range(len(bright)):
        t = i / RATE
        rattle = 0.55 + 0.45 * math.sin(TAU * (38 - 14 * t) * t)
        swell = min(1, t / 0.05) * math.exp(-t * 2.6)
        out.append((bright[i] - dull[i] * 0.8) * rattle * swell)
    return mix(out, tone(0.6, 82, 58, 4.5, ((1, 1.0), (2, 0.5), (3, 0.2))), gain=0.28)


def bite(rng):
    # Two fangs snap shut: hard clicks, then a short wet crunch.
    out = silence(0.24)
    for at in (0.0, 0.035):
        mix(out, noise(0.018, rng, 8000, 4000, 220), at=at)
        mix(out, tone(0.03, 1900, 1200, 120), at=at, gain=0.4)
    mix(out, noise(0.16, rng, 2200, 500, 22), at=0.05, gain=0.7)
    return mix(out, tone(0.12, 140, 70, 26), at=0.04, gain=0.6)


def slash(rng):
    # The raider's blade: a quick swish that brightens as it swings, a short
    # metallic glint, then a light hit.
    seconds = 0.11
    out, low = [], 0.0
    count = int(RATE * seconds)
    for i in range(count):
        t = i / count
        cutoff = 1800 + 5200 * t
        alpha = 1 - math.exp(-TAU * cutoff / RATE)
        low += alpha * (rng.uniform(-1, 1) - low)
        out.append(low * math.sin(math.pi * t) ** 1.5)
    out = mix(out, silence(0.16))
    # Inharmonic partials ring like steel, not like a note.
    for hz, gain in ((2650, 0.5), (3980, 0.32), (5310, 0.18)):
        mix(out, tone(0.12, hz, hz * 0.98, 38), at=0.085, gain=gain * 0.45)
    mix(out, noise(0.05, rng, 2600, 700, 70), at=0.09, gain=0.6)
    return mix(out, tone(0.08, 210, 120, 40), at=0.09, gain=0.45)


def shield(rng):
    # The guard's shield bash: a dull wooden knock and a short clank of the
    # iron rim, which rings low for a moment.
    out = silence(0.36)
    mix(out, tone(0.16, 190, 95, 28, ((1, 1.0), (2, 0.35), (3, 0.1))), gain=1.0)
    mix(out, noise(0.08, rng, 2400, 500, 45), gain=0.75)
    for hz, gain in ((620, 0.45), (1430, 0.3), (2210, 0.18)):
        mix(out, tone(0.32, hz, hz * 0.995, 11), at=0.004, gain=gain * 0.5)
    return out


def click(rng):
    # A menu click: a soft wooden tick, short and quiet, that reads under the
    # music without drawing attention to itself.
    out = silence(0.07)
    mix(out, tone(0.05, 1500, 1100, 95, ((1, 1.0), (2, 0.2))), gain=0.8)
    mix(out, noise(0.012, rng, 5000, 2500, 300), gain=0.35)
    return mix(out, tone(0.04, 420, 300, 80), gain=0.4)


def voice(seconds, pitch, harmonics, vibrato, rough, attack, rng, breath):
    """A throat: a pitch curve over time, nasal harmonics, a wobble and a rasp."""
    out, phase, low = [], 0.0, 0.0
    count = int(RATE * seconds)
    for i in range(count):
        t = i / RATE
        hz = pitch(t / seconds) * (1 + vibrato[1] * math.sin(TAU * vibrato[0] * t))
        phase += TAU * hz / RATE
        value = sum(gain * math.sin(phase * n) for n, gain in harmonics)
        # A rough throat: the voice flutters in loudness.
        value *= 1 - rough[1] * (0.5 + 0.5 * math.sin(TAU * rough[0] * t))
        low += 0.3 * (rng.uniform(-1, 1) - low)
        envelope = min(1.0, t / attack) * (1 - i / count) ** 1.4
        out.append((value + low * breath) * envelope)
    return out


def goblin_death(rng):
    # A goblin's last cry: a short yelp that rises for a moment, then falls
    # away as it collapses.
    def pitch(x):
        return 560 + 220 * min(1.0, x / 0.12) if x < 0.12 else 780 * (0.33 ** ((x - 0.12) / 0.88))
    harmonics = ((1, 1.0), (2, 0.65), (3, 0.5), (4, 0.28), (5, 0.18), (6, 0.08))
    out = voice(0.38, pitch, harmonics, (26, 0.035), (70, 0.35), 0.012, rng, 0.25)
    return mix(out, noise(0.05, rng, 3000, 900, 40), at=0.3, gain=0.25)


def ogre_death(rng):
    # The ogre's dying groan: low, rough and long, sinking as it falls. The
    # thud of the body landing is its own sound.
    def pitch(x):
        return 150 * (0.55 ** x)
    harmonics = tuple((n, 1 / n) for n in range(1, 9))
    return voice(0.8, pitch, harmonics, (6, 0.04), (34, 0.45), 0.03, rng, 0.35)


def boar_grunt(rng, seconds=0.26, hz=150):
    # A boar's snorting grunt: a low, rough throat over a burst of breath.
    def pitch(x):
        return hz * (1 + 0.25 * min(1.0, x / 0.2)) * (0.7 ** x)
    harmonics = tuple((n, 1 / n ** 0.7) for n in range(1, 10))
    out = voice(seconds, pitch, harmonics, (9, 0.05), (48, 0.6), 0.01, rng, 0.6)
    return mix(out, noise(0.09, rng, 1400, 400, 30), gain=0.5)


def lance(rng):
    # The boar knight's charge: a heavy rush of air as the lance drives in,
    # a hard wooden knock on the hit, and the boar grunting under it.
    out, low = [], 0.0
    count = int(RATE * 0.14)
    for i in range(count):
        t = i / count
        cutoff = 900 + 2600 * t
        alpha = 1 - math.exp(-TAU * cutoff / RATE)
        low += alpha * (rng.uniform(-1, 1) - low)
        out.append(low * math.sin(math.pi * t) ** 1.2)
    out = mix(out, silence(0.3))
    mix(out, tone(0.18, 170, 70, 24, ((1, 1.0), (2, 0.4), (3, 0.15))), at=0.12, gain=1.0)
    mix(out, noise(0.07, rng, 3000, 600, 50), at=0.12, gain=0.7)
    return mix(out, boar_grunt(rng), at=0.1, gain=0.55)


def knight_death(rng):
    # The knight goes down with his mount: the goblin's yelp, and over it the
    # boar's shrill squeal, which breaks and sinks as the boar falls.
    def squeal(x):
        return 900 + 500 * min(1.0, x / 0.18) if x < 0.18 else 1400 * (0.45 ** ((x - 0.18) / 0.82))
    harmonics = ((1, 1.0), (2, 0.8), (3, 0.55), (4, 0.4), (5, 0.25), (7, 0.12))
    out = goblin_death(rng)
    mix(out, voice(0.62, squeal, harmonics, (14, 0.06), (90, 0.5), 0.02, rng, 0.3), at=0.06, gain=0.8)
    return mix(out, boar_grunt(rng, 0.3, 110), at=0.5, gain=0.5)


def dragon_snarl(rng, seconds, hz, fall):
    # A dragon's throat: deeper and rougher than the ogre's, with a hiss of
    # breath over it, its pitch sinking by `fall` across the sound.
    def pitch(x):
        return hz * (1 + 0.18 * min(1.0, x / 0.15)) * (fall ** x)
    harmonics = tuple((n, 1 / n ** 0.6) for n in range(1, 12))
    out = voice(seconds, pitch, harmonics, (5, 0.05), (28, 0.55), 0.04, rng, 0.55)
    return mix(out, noise(seconds, rng, 2600, 700, 2.5), gain=0.35)


def dragon_bite(rng):
    # The dragon's bite: a rush of breath on the lunge, the great jaws
    # slamming shut (deeper clicks than the spider's), a crunch of bone, a
    # deep knock, and a short snarl as it tears.
    out, low = [], 0.0
    count = int(RATE * 0.14)
    for i in range(count):
        t = i / count
        alpha = 1 - math.exp(-TAU * (500 + 1600 * t) / RATE)
        low += alpha * (rng.uniform(-1, 1) - low)
        out.append(low * math.sin(math.pi * t) ** 1.3)
    out = mix(out, silence(0.45))
    for at in (0.14, 0.165):
        mix(out, noise(0.022, rng, 6000, 2500, 180), at=at, gain=0.9)
        mix(out, tone(0.04, 900, 520, 90), at=at, gain=0.45)
    mix(out, noise(0.2, rng, 1800, 400, 16), at=0.17, gain=0.8)
    mix(out, tone(0.25, 105, 45, 14, ((1, 1.0), (2, 0.45), (3, 0.2))), at=0.15, gain=0.9)
    return mix(out, dragon_snarl(rng, 0.34, 95, 0.8), at=0.12, gain=0.5)


def dragon_death(rng):
    # The dragon's dying roar: long and deep, breaking as it sinks to the
    # ground. The thud of the body is its own sound.
    out = dragon_snarl(rng, 1.3, 120, 0.4)
    return mix(out, dragon_snarl(rng, 0.9, 180, 0.35), at=0.1, gain=0.35)


def tower_fall(rng):
    out = noise(1.8, rng, 900, 120, 1.6)
    mix(out, tone(1.4, 60, 32, 2.2), gain=0.8)
    for at, gain in ((0.0, 1.0), (0.38, 0.7), (0.82, 0.55)):
        mix(out, noise(0.45, rng, 3200, 400, 8), at=at, gain=gain)
    return out


SOUNDS = {
    'explosao': (explosion, 0.85),
    'golpe': (thud, 0.8),
    'raio': (zap, 0.7),
    'nivel': (level_up, 0.6),
    'desbloqueio': (unlock, 0.6),
    'moeda': (coin, 0.5),
    'flecha': (arrow, 0.6),
    'bola_de_fogo': (fireball, 0.7),
    'torre': (tower_fall, 0.9),
    'aranha': (spider, 0.7),
    'mordida': (bite, 0.65),
    'corte': (slash, 0.6),
    'escudo': (shield, 0.7),
    'clique': (click, 0.4),
    'morte_goblin': (goblin_death, 0.6),
    'morte_ogro': (ogre_death, 0.75),
    'lanca': (lance, 0.75),
    'morte_cavaleiro': (knight_death, 0.65),
    'mordida_dragao': (dragon_bite, 0.8),
    'morte_dragao': (dragon_death, 0.8),
}


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name, (make, peak) in SOUNDS.items():
        samples = normalized(make(random.Random(name)), peak)
        with wave.open(str(OUT / f'{name}.wav'), 'wb') as out:
            out.setnchannels(1)
            out.setsampwidth(2)
            out.setframerate(RATE)
            out.writeframes(b''.join(struct.pack('<h', int(max(-1, min(1, v)) * 32767)) for v in samples))
        print(name, f'{len(samples) / RATE:.2f} s')


if __name__ == '__main__':
    main()
