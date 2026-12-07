"""Set the start-up tune to one of the skull themes below, leaving every other setting untouched.

  set_boot_tune.py COM3 BACKUP.bin NAME     write tune NAME to the radio
  set_boot_tune.py preview NAME OUT.wav     hear one on the PC; no radio needed
  set_boot_tune.py samples FOLDER           write a preview of every tune into FOLDER

Backs up the 168-byte settings record first, then reads it back and confirms only the tune changed.
If the start-up sound is turned off, it turns it on too, since the tune wouldn't play otherwise.
"""
import math, os, struct, sys, wave

SETTINGS_ADDR, SETTINGS_BYTES, TUNE_OFFSET, TUNE_PAIRS, SOUND_ON = 0x9000, 168, 72, 48, 31
READ, WRITE = 0x52, 0x57
UNIT_MS = 30  # one duration step

# The firmware's note table: one step per semitone from A2 (1) to F6 (45); 0 is a rest.
NOTES = {f"{n}{o}": 1 + (o - 2) * 12 + i - 9
         for o in range(2, 7) for i, n in enumerate("C C# D D# E F F# G G# A A# B".split())
         if 1 <= 1 + (o - 2) * 12 + i - 9 <= 45}
R = 0


def notes(seq, gap=1):
    """(note, units) pairs, each sounded note cut short by `gap` units of silence to separate it."""
    out = []
    for name, units in seq:
        n = NOTES[name] if name else R
        out += [(n, units - gap), (R, gap)] if n and gap else [(n, units)]
    return out[:-1] if out[-1] == (R, 1) else out


def drums(pattern, slot, kit, tail=()):
    """A beat on the one-tone speaker. `pattern` has one character per step of `slot` units: a kit
    key plays that hit (cut off if it runs past the step), `.` is silence. Gaps merge into one rest,
    so a beat fits the 48-step limit. `tail` is appended as-is, for the final hit."""
    out = []

    def add(n, d):
        if out and n == R and out[-1][0] == R:
            out[-1] = (R, out[-1][1] + d)
        elif d:
            out.append((n, d))

    for ch in pattern.replace(" ", ""):
        left = slot
        for name, d in kit.get(ch, []):
            d = min(d, left)
            add(NOTES[name] if name else R, d)
            left -= d
        add(R, left)
    for name, d in tail:
        add(NOTES[name] if name else R, d)
    return out[:-1] if out[-1][0] == R else out


# Kick: a click dropping to the lowest note. Snare: hopping between clashing high notes, which
# the speaker turns into a gritty buzz. Hat: one high blip. Crash: a longer, wider buzz.
KIT = {
    "K": [("C4", 1), ("A2", 3)],
    "S": [("A#5", 1), ("E6", 1), ("B5", 1), ("F6", 1)],
    "H": [("F6", 1)],
}
FAST_KIT = {"K": [("C4", 1), ("A2", 2)], "S": [("E6", 1), ("A#5", 1), ("F6", 1)], "H": [("F6", 1)]}
STOMP_KIT = {
    "K": [("G3", 1), ("D3", 1), ("A#2", 1), ("A2", 3)],
    "S": [("D4", 1), ("F6", 1), ("A#5", 1), ("E6", 1), ("B5", 1), ("F6", 1)],
    "H": [("F6", 1)],
}
CRASH = [("A#5", 1), ("F6", 1), ("B5", 1), ("E6", 1), ("A#5", 1), ("F6", 1), ("C4", 1), ("A2", 12)]

TUNES = {
    "knell": ("Death Knell", "Heartbeat thumps, a climb that hangs on the tritone, a low toll", notes([
        ("D3", 3), (None, 1), ("D3", 3), (None, 5),
        ("D4", 4), ("F4", 4), ("A4", 4), ("G#4", 10),
        ("D5", 2), ("C#5", 2), ("A4", 2), ("F4", 2), ("D4", 2), ("D3", 14),
    ], gap=0)),
    "waltz": ("Graveyard Waltz", "A slow music-box waltz in E minor that sinks onto a sour note", notes([
        ("B4", 7), ("E5", 7), ("G5", 7), ("F#5", 7), ("D#5", 14), ("B4", 7),
        ("C5", 7), ("E5", 7), ("D#5", 7), ("B4", 21),
    ])),
    "march": ("Crossbones March", "Low pounding drums with a menacing half-step, then a two-note stab", notes([
        ("E3", 3), ("E3", 3), ("E3", 3), ("F3", 6),
        ("E3", 3), ("E3", 3), ("G3", 6), ("F3", 6),
        ("E3", 3), ("E3", 3), ("E4", 4), ("B3", 4), ("E3", 12),
    ])),
    "ignite": ("Eyes Ignite", "A low shiver, a fast rise, two bright flashes for the eyes, then a hum", notes(
        [("D3", 2), ("D#3", 2)] * 3
        + [(n, 2) for n in ["D4", "D#4", "E4", "F4", "F#4", "G4", "G#4", "A4", "A#4", "B4", "C5", "C#5", "D5"]]
        + [(None, 4), ("D6", 3), (None, 4), ("D6", 3), (None, 4), ("D3", 10)], gap=0)),
    "crusher": ("Bone Crusher", "Drums: a heavy rock beat with a double kick, ending on a crash",
                drums("K.H. S.H. KKH. S.SS", 4, KIT, CRASH)),
    "blast": ("Blast Beat", "Drums: a fast metal blast of kick and snare, then a kick roll and a crash",
              drums("KSKSKSKS KSKS KKKK", 3, FAST_KIT, CRASH)),
    "stomp": ("Skull Stomp", "Drums: a slow half-time stomp with booming kicks and a fat snare",
              drums("K..K ..S. .KK. S.", 5, STOMP_KIT, [("G3", 1), ("D3", 1), ("A#2", 1), ("A2", 14)])),
}
for key, (_, _, tune) in TUNES.items():
    assert len(tune) <= TUNE_PAIRS and all(0 <= n <= 45 and d > 0 for n, d in tune), key


def seconds(tune):
    return sum(d for _, d in tune) * UNIT_MS / 1000


def preview(tune, path, rate=22050):
    """Sine tones at the firmware's pitches (A2 = 110 Hz, equal temperament), with tiny fades."""
    out = bytearray()
    for note, units in tune:
        n = units * UNIT_MS * rate // 1000
        hz = 110 * 2 ** ((note - 1) / 12) if note else 0
        fade = max(1, min(n // 2, rate // 400))
        for i in range(n):
            env = min(1, i / fade, (n - 1 - i) / fade) if note else 0
            out += struct.pack("<h", int(12000 * env * math.sin(2 * math.pi * hz * i / rate)))
    with wave.open(path, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes(bytes(out))


def pick(name):
    if name not in TUNES:
        raise SystemExit(f"unknown tune {name!r}; choose from: {', '.join(TUNES)}")
    title, about, tune = TUNES[name]
    print(f"{title}: {about}. {len(tune)} steps, {seconds(tune):.2f} seconds")
    return tune


if sys.argv[1] == "samples":
    os.makedirs(sys.argv[2], exist_ok=True)
    for i, (key, (title, about, tune)) in enumerate(TUNES.items(), 1):
        path = os.path.join(sys.argv[2], f"{i}_{key}.wav")
        preview(tune, path)
        print(f"{os.path.basename(path):14} {title} ({seconds(tune):.1f}s): {about}")
    raise SystemExit
if sys.argv[1] == "preview":
    preview(pick(sys.argv[2]), sys.argv[3])
    print("wrote", sys.argv[3])
    raise SystemExit

port, backup, name = sys.argv[1:4]
tune_bytes = bytes(b for pair in pick(name) for b in pair).ljust(TUNE_PAIRS * 2, b"\0")

here = os.path.dirname(os.path.abspath(__file__))
source = open(os.path.join(here, "cps_tool.py"), encoding="utf-8").read()
exec(source[:source.index("def do_logo")])

os.makedirs(os.path.dirname(os.path.abspath(backup)), exist_ok=True)
cps = Cps(port)
before = cps.send(READ, SETTINGS_ADDR)[2]
assert len(before) == SETTINGS_BYTES, len(before)
open(backup, "wb").write(before)
print(f"settings backed up to {os.path.basename(backup)}")
sound_was_on = before[SOUND_ON] != 0
print("start-up sound was", "on" if sound_was_on else "off; turning it on")

after = bytearray(before[:TUNE_OFFSET] + tune_bytes + before[TUNE_OFFSET + len(tune_bytes):])
after[SOUND_ON] = after[SOUND_ON] or 1
after = bytes(after)
assert len(after) == SETTINGS_BYTES
cps.send(WRITE, SETTINGS_ADDR, after)

check = cps.send(READ, SETTINGS_ADDR)[2]
if check != after:
    print("READ-BACK DIFFERS; restoring the backup")
    cps.send(WRITE, SETTINGS_ADDR, before)
    cps.end()
    raise SystemExit(1)
changed = [i for i in range(SETTINGS_BYTES) if check[i] != before[i]]
expected = all(TUNE_OFFSET <= i < TUNE_OFFSET + len(tune_bytes) or i == SOUND_ON for i in changed)
print("tune written and verified" if expected else f"UNEXPECTED: bytes {changed} changed")
if expected:
    print("other settings unchanged")
cps.end()
print("done; radio restarting")
