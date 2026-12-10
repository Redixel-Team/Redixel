"""Compose and synthesize the background music into assets/audio/musica.ogg.

python3 tools/build_music.py          # needs ffmpeg with libvorbis
python3 tools/build_music.py --wav    # writes musica.wav instead

An original tune in D Dorian, in the manner of a medieval dance: a drone like
a hurdy-gurdy, a lute, a recorder and a frame drum with a tambourine. It is
one loop of 32 bars whose last bar leads back into the first. Every note's
tail and the room's echo wrap around the loop's end, and the drone completes
whole cycles in it, so it repeats without a seam.

Everything comes from sine waves and seeded noise, so a rerun writes the same
music.
"""

import math
import random
import struct
import subprocess
import sys
import wave
from pathlib import Path

RATE = 32000
TAU = math.tau
BPM = 100
BEAT = 60 / BPM
BAR = 4 * BEAT
BARS = 32
LENGTH = int(round(BARS * BAR * RATE))
OUT = Path(__file__).resolve().parent.parent / 'assets' / 'audio'

# --- The score -------------------------------------------------------------

# MIDI note numbers of D Dorian, the mode of the tune.
D4, E4, F4, G4, A4, B4, C5, D5, E5, F5, G5 = 62, 64, 65, 67, 69, 71, 72, 74, 76, 77, 79

# Eight bars each, as (note, beats); every bar holds four beats.
TUNE_A = [
    [(D5, 1), (A4, .5), (B4, .5), (C5, 1), (A4, 1)],
    [(G4, .5), (A4, .5), (C5, 1), (E5, 1), (D5, .5), (C5, .5)],
    [(D5, 1.5), (E5, .5), (F5, 1), (E5, .5), (D5, .5)],
    [(C5, 1), (A4, 1), (E4, 1), (A4, 1)],
    [(F4, .5), (G4, .5), (A4, 1), (C5, 1), (A4, .5), (G4, .5)],
    [(E4, 1), (G4, .5), (A4, .5), (C5, 1), (E5, 1)],
    [(D5, .5), (C5, .5), (B4, 1), (G4, 1), (A4, .5), (B4, .5)],
    [(D5, 3), (A4, 1)],
]
TUNE_B = [
    [(A4, 1), (C5, 1), (F5, 1.5), (E5, .5)],
    [(E5, 1), (D5, .5), (C5, .5), (E5, 1), (G4, 1)],
    [(B4, 1), (D5, 1), (G5, 1), (F5, .5), (E5, .5)],
    [(D5, 1.5), (C5, .5), (A4, 1), (D5, 1)],
    [(C5, .5), (D5, .5), (F5, 1), (E5, .5), (D5, .5), (C5, 1)],
    [(E5, 1), (G5, 1), (E5, .5), (D5, .5), (C5, 1)],
    [(A4, 1), (C5, .5), (B4, .5), (A4, 1), (E4, 1)],
    # Up the scale into the first note of the loop.
    [(A4, 2.5), (B4, .5), (C5, 1)],
]
# The chord under each bar: root and whether its third is minor.
DM, C, AM, F, G = (50, True), (48, False), (45, True), (41, False), (43, False)
CHORDS_A = [DM, C, DM, AM, F, C, G, DM]
CHORDS_B = [F, C, G, DM, F, C, AM, AM]

# The lute's broken chord, one tone per eighth: offsets from the root.
ARPEGGIO = ('root', 'fifth', 'octave', 'third2', 'fifth2', 'third2', 'octave', 'fifth')

# Frame drum: (beat, strength, stroke). 'dum' is the deep centre stroke,
# 'ta' the bright edge.
DRUM_LIGHT = [(0, 1.0, 'dum'), (2, 0.6, 'dum')]
DRUM_FULL = [(0, 1.0, 'dum'), (1.5, 0.45, 'ta'), (2, 0.8, 'dum'), (3, 0.5, 'ta'), (3.5, 0.35, 'ta')]
TAMBOURINE = [(1, 0.8), (3, 0.8), (3.5, 0.45)]

# Four sections of eight bars: (tune, chords, melody voice, drum, tambourine, drone level).
SECTIONS = [
    (TUNE_A, CHORDS_A, 'lute', DRUM_LIGHT, False, 0.7),
    (TUNE_A, CHORDS_A, 'recorder', DRUM_FULL, True, 1.0),
    (TUNE_B, CHORDS_B, 'recorder', DRUM_FULL, True, 1.0),
    (TUNE_B, CHORDS_B, 'lute', DRUM_LIGHT, False, 0.8),
]


def hz(midi):
    return 440.0 * 2 ** ((midi - 69) / 12)


# --- Instruments -----------------------------------------------------------


def lute(midi, seconds):
    """A plucked string: damped harmonics, brighter ones dying first, muted
    by the player's hand when the note ends."""
    f = hz(midi)
    ring = seconds + 0.3
    count = int(ring * RATE)
    out = [0.0] * count
    for n in range(1, 11):
        fn = n * f * math.sqrt(1 + 0.00025 * n * n)
        if fn > RATE * 0.45:
            break
        # Plucked a fifth of the way along the string.
        amp = abs(math.sin(n * math.pi * 0.2)) / n
        decay = 1.6 + 0.85 * n
        r = math.exp(-decay / RATE)
        w = TAU * fn / RATE
        c = 2 * r * math.cos(w)
        r2 = r * r
        y2, y1 = 0.0, amp * r * math.sin(w)
        out[1] += y1
        for i in range(2, count):
            y = c * y1 - r2 * y2
            out[i] += y
            y2, y1 = y1, y
    mute_at = int(seconds * RATE)
    for i in range(count):
        attack = min(1.0, i / (0.003 * RATE))
        mute = math.exp(-(i - mute_at) / RATE * 14) if i > mute_at else 1.0
        out[i] *= attack * mute
    return out


def wavetable(harmonics, size=4096):
    table = [sum(gain * math.sin(TAU * n * i / size) for n, gain in harmonics) for i in range(size)]
    return table + [table[0]]


RECORDER_TABLE = wavetable(((1, 1.0), (2, 0.22), (3, 0.09), (4, 0.03)))


def recorder(midi, seconds, rng):
    """A breathy wooden flute, with a vibrato that blooms on long notes."""
    f = hz(midi)
    count = int((seconds + 0.12) * RATE)
    size = len(RECORDER_TABLE) - 1
    out, phase, low = [], 0.0, 0.0
    for i in range(count):
        t = i / RATE
        bloom = min(1.0, max(0.0, (t - 0.22) / 0.3))
        vibrato = 1 + 0.0045 * bloom * math.sin(TAU * 5.3 * t)
        phase = (phase + f * vibrato / RATE) % 1.0
        x = phase * size
        k = int(x)
        value = RECORDER_TABLE[k] + (RECORDER_TABLE[k + 1] - RECORDER_TABLE[k]) * (x - k)
        low += 0.25 * (rng.uniform(-1, 1) - low)
        attack = min(1.0, t / 0.045)
        release = min(1.0, max(0.0, (seconds + 0.12 - t) / 0.12))
        out.append((value + low * 0.09) * attack * release)
    return out


def frame_drum(stroke, rng):
    """Skin struck softly by hand: a falling thump over a light brush of
    noise. A short fade-in rounds off the strike, so it pats rather than
    cracks."""
    deep = stroke == 'dum'
    start, end, decay = (115, 62, 9) if deep else (210, 150, 22)
    count = int(0.5 * RATE)
    out, phase, low = [], 0.0, 0.0
    for i in range(count):
        t = i / RATE
        f = end + (start - end) * math.exp(-t * 30)
        phase += TAU * f / RATE
        low += 0.18 * (rng.uniform(-1, 1) - low)
        slap = low * math.exp(-t * (45 if deep else 60)) * (0.25 if deep else 0.45)
        out.append((math.sin(phase) * math.exp(-t * decay) + slap) * min(1.0, t / 0.004))
    return out


def tambourine(rng):
    """Jingles: bright noise and a few metallic partials."""
    count = int(0.25 * RATE)
    out, low = [], 0.0
    jingles = [(5200, 0.3), (6950, 0.22), (8350, 0.15)]
    for i in range(count):
        t = i / RATE
        noise = rng.uniform(-1, 1)
        low += 0.35 * (noise - low)
        shimmer = sum(g * math.sin(TAU * f * t) for f, g in jingles)
        out.append(((noise - low) * 0.8 + shimmer) * math.exp(-t * 26) * min(1, t / 0.002))
    return out


DRONE_TABLE = wavetable([(n, (1 / n) * (0.85 if n % 2 == 0 else 1.0)) for n in range(1, 13)])


def drone(levels):
    """D and A held under the whole tune, like a hurdy-gurdy. Each voice and
    its slightly detuned twin complete whole cycles in the loop, and the
    level follows the sections, so the loop closes on itself."""
    seconds = LENGTH / RATE
    size = len(DRONE_TABLE) - 1
    voices = []
    for midi, gain in ((38, 1.0), (45, 0.7)):
        cycles = round(hz(midi) * seconds)
        voices.append((cycles / seconds, gain))
        # A twin a few cycles apart beats gently against it.
        voices.append(((cycles + 23) / seconds, gain * 0.6))
    out = [0.0] * LENGTH
    for f, gain in voices:
        step = f / RATE
        phase = 0.0
        for i in range(LENGTH):
            x = phase * size
            k = int(x)
            out[i] += gain * (DRONE_TABLE[k] + (DRONE_TABLE[k + 1] - DRONE_TABLE[k]) * (x - k))
            phase = (phase + step) % 1.0
    # One level per section, eased into the next.
    span = LENGTH / len(levels)
    for i in range(LENGTH):
        position = i / span
        k = int(position) % len(levels)
        nxt = (k + 1) % len(levels)
        blend = max(0.0, (position % 1 - 0.85) / 0.15)
        blend = blend * blend * (3 - 2 * blend)
        out[i] *= levels[k] + (levels[nxt] - levels[k]) * blend
    return out


# --- Arrangement -----------------------------------------------------------


def chord_tone(chord, name):
    root, minor = chord
    third = 3 if minor else 4
    return root + {'root': 0, 'fifth': 7, 'octave': 12, 'third2': 12 + third, 'fifth2': 19}[name]


def events(rng):
    """Every note as (start s, instrument, pitch or stroke, length s, gain)."""
    out = []
    for section, (tune, chords, voice, drum, jingle, _) in enumerate(SECTIONS):
        for bar in range(8):
            start = (section * 8 + bar) * BAR
            beat = 0.0
            for midi, beats in tune[bar]:
                # A touch of a player's unevenness.
                at = start + beat * BEAT + rng.uniform(-0.006, 0.006)
                gain = (0.55 if voice == 'lute' else 0.36) * rng.uniform(0.9, 1.0)
                out.append((at, voice, midi, beats * BEAT * 0.97, gain))
                beat += beats
            chord = chords[bar]
            for step, name in enumerate(ARPEGGIO):
                at = start + step * BEAT / 2 + rng.uniform(-0.004, 0.004)
                strong = 1.0 if step % 4 == 0 else 0.75
                gain = 0.2 * strong * (0.75 if voice == 'lute' else 1.0)
                out.append((at, 'lute', chord_tone(chord, name), BEAT * 0.9, gain))
            for beats, strength, stroke in drum:
                # Kept well under the recorder: it keeps time, it does not lead.
                out.append((start + beats * BEAT, 'drum', stroke, 0.0, 0.15 * strength))
            if jingle:
                for beats, strength in TAMBOURINE:
                    out.append((start + beats * BEAT, 'tambourine', None, 0.0, 0.08 * strength))
    return out


def render():
    rng = random.Random('musica')
    mix = drone([section[5] for section in SECTIONS])
    for i in range(LENGTH):
        mix[i] *= 0.055
    cache = {}
    for at, instrument, pitch, seconds, gain in events(rng):
        key = (instrument, pitch, round(seconds * RATE))
        if key not in cache:
            sound_rng = random.Random(str(key))
            if instrument == 'lute':
                cache[key] = lute(pitch, seconds)
            elif instrument == 'recorder':
                cache[key] = recorder(pitch, seconds, sound_rng)
            elif instrument == 'drum':
                cache[key] = frame_drum(pitch, sound_rng)
            else:
                cache[key] = tambourine(sound_rng)
        start = int(round(at * RATE))
        # Tails past the end wrap to the start: that is how the loop closes.
        for i, value in enumerate(cache[key]):
            mix[(start + i) % LENGTH] += value * gain
    return reverb(mix)


def reverb(dry, wet=0.22):
    """A small stone hall (Schroeder: four combs, two all-passes). It runs
    over the loop twice and keeps the second pass, so the echo of the end
    already rings into the start."""
    looped = dry + dry
    scale = RATE / 44100
    combs = [int(d * scale) for d in (1116, 1188, 1277, 1356)]
    total = [0.0] * len(looped)
    for delay in combs:
        buffer, index, low = [0.0] * delay, 0, 0.0
        for i, x in enumerate(looped):
            y = buffer[index]
            low = y * 0.6 + low * 0.4
            buffer[index] = x + low * 0.8
            index = (index + 1) % delay
            total[i] += y
    for delay in (int(556 * scale), int(441 * scale)):
        buffer, index = [0.0] * delay, 0
        for i, x in enumerate(total):
            held = buffer[index]
            y = -x + held
            buffer[index] = x + held * 0.5
            index = (index + 1) % delay
            total[i] = y
    return [dry[i] + total[LENGTH + i] * wet * 0.25 for i in range(LENGTH)]


def write(samples, path):
    top = max(abs(v) for v in samples) or 1.0
    data = b''.join(struct.pack('<h', int(v / top * 0.85 * 32767)) for v in samples)
    with wave.open(str(path), 'wb') as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(RATE)
        out.writeframes(data)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    samples = render()
    wav = OUT / 'musica.wav'
    write(samples, wav)
    if '--wav' in sys.argv:
        print(wav, f'{LENGTH / RATE:.1f} s')
        return
    ogg = OUT / 'musica.ogg'
    subprocess.run(
        ['ffmpeg', '-v', 'error', '-y', '-i', str(wav), '-c:a', 'libvorbis', '-q:a', '4', str(ogg)],
        check=True,
    )
    wav.unlink()
    print(ogg, f'{LENGTH / RATE:.1f} s, {ogg.stat().st_size // 1024} KiB')


if __name__ == '__main__':
    main()
