"""Packs the Astra Capes mod (metadata only) into a jar, byte-for-byte reproducible.
Run from this folder: python build.py  ->  ../../assets/mods/astra-capes-1.0.0.jar"""
import zipfile
from pathlib import Path

SRC = Path(__file__).parent / "src"
OUT = Path(__file__).parent.parent.parent / "assets" / "mods" / "astra-capes-1.0.0.jar"

with zipfile.ZipFile(OUT, "w", zipfile.ZIP_DEFLATED) as z:
    for f in sorted(p for p in SRC.rglob("*") if p.is_file()):
        info = zipfile.ZipInfo(f.relative_to(SRC).as_posix(), date_time=(2026, 11, 27, 0, 0, 0))
        info.compress_type = zipfile.ZIP_DEFLATED
        z.writestr(info, f.read_bytes())
print("wrote", OUT, OUT.stat().st_size, "bytes")
