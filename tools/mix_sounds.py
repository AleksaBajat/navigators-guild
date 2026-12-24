"""Makes heavier hits by layering sounds from Kenney's packs (CC0). Needs ffmpeg.
Usage: python tools/mix_sounds.py <folder with the unpacked packs>
Each layer: file, pitch (below 1 is deeper), volume, delay in ms."""
import glob, os, subprocess, sys

def n(name, i): return f"{name}_00{i}"
MIXES = {}
for i in range(3):
    p = [1.0, 0.93, 1.07][i]  # so three hits in a row are not the same
    # The cut on top, a bite, and a body blow right under it.
    MIXES[f"blade_{i}"] = [(["knifeSlice", "knifeSlice2", "knifeSlice"][i], 0.88 * p, 1.5, 0), ("chop", 0.85 * p, 0.9, 35), (n("impactPunch_medium", i), 0.8, 0.8, 38)]
    # A hard crack first, then wood and weight.
    MIXES[f"blunt_{i}"] = [("chop", 0.62 * p, 1.6, 0), ("doorClose_2", 0.8 * p, 1.0, 0), (n("impactPlank_medium", i), 0.9 * p, 0.8, 4), (n("impactPunch_medium", i), 0.75, 1.1, 6)]
    # Weapon against weapon: a short, dry clack without ringing.
    MIXES[f"parry_{i}"] = [("chop", 1.05 * p, 1.1, 0), (n("impactWood_light", i), 0.9 * p, 1.6, 0), (n("impactPlank_medium", i + 2), 1.2 * p, 0.6, 4)]

source, out = sys.argv[1], os.path.join(os.path.dirname(__file__), "../client/assets/sounds/mixed")
found = {os.path.basename(f)[:-4]: f for f in glob.glob(source + "/**/*.ogg", recursive=True)}
os.makedirs(out, exist_ok=True)
for name, layers in MIXES.items():
    inputs = [x for l in layers for x in ("-i", found[l[0]])]
    chains = [f"[{i}]silenceremove=start_periods=1:start_threshold=-30dB,aresample=44100,asetrate={int(44100 * p)},aresample=44100,volume={v},adelay={d}:all=1,aformat=channel_layouts=mono[l{i}]" for i, (_, p, v, d) in enumerate(layers)]
    mix = "".join(f"[l{i}]" for i in range(len(layers))) + f"amix=inputs={len(layers)}:normalize=0,highpass=f=45,alimiter=limit=0.95:level=false,afade=t=out:st=0.5:d=0.25,atrim=0:0.75"
    subprocess.run(["ffmpeg", "-y", "-v", "error", *inputs, "-filter_complex", ";".join(chains) + ";" + mix, "-c:a", "libvorbis", "-q:a", "5", f"{out}/{name}.ogg"], check=True)
print(f"{len(MIXES)} sounds mixed")
