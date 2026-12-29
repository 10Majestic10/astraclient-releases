"""Converts the knife models from <repo>/3dmodell (glTF, CC-BY-4.0) into Astra Visuals assets.

Per knife variant it writes
  knife/<id>.mesh                    binary mesh: parts with hinge pivots, batches per texture
  textures/knife/<id>_<n>.png        base colour textures (max 512 px, opaque)
  textures/item/knife/<id>.png       32 px inventory icon rendered from the mesh
  models/item/knife/<id>.json, items/knife/<id>.json   the icon as item model (GUI, ground, frames)
  knife/CREDITS.txt                  author, licence and source of every model (CC-BY attribution)

Coordinates are written in item model units (16 per block, model centre at 8,8,8) and laid out
like the old cube knives so Knife.java keeps its animation numbers:
  butterfly: blade up (+Y), flat in XY, handle A (held) on -X; pins near y=4, length 22 units
  karambit:  finger ring centred at (8, 1.5), blade on top curving to -X, ring-to-tip ~16 units

Mesh format (big-endian, read by KnifeMesh.java):
  'AMSH' int version=1, float gripY, int parts
  part:  float pivotX, float pivotY, int batches
  batch: UTF texture id, int argb, int vertices (3 per triangle), vertices * 8 floats x y z u v nx ny nz
"""
import os
import struct
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(__file__))
from glb import Glb, flat_normals, rasterize  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
SOURCE = os.path.normpath(os.path.join(HERE, "..", "..", "..", "3dmodell"))
ROOT = os.path.join(HERE, "..", "src", "main", "resources", "assets", "astra_visuals")

R90 = [[0, 1, 0], [-1, 0, 0], [0, 0, 1]]      # in-plane quarter turn: (x, y) -> (y, -x)
FLIP = [[1, 0, 0], [0, -1, 0], [0, 0, -1]]    # half turn around X: blade from bottom to top
KNIVES = {
    "butterfly": {"file": "butterfly_knife__freehand.glb", "kind": "butterfly"},
    # ring: rough ring centre in tenths of the model's extent on the two plane axes (refined below)
    "karambit_fade": {"file": "karambit.glb", "axes": (0, 1, 2), "rot": FLIP, "ring": (7.1, 8.8)},
    "karambit_rose": {"file": "karambit (1).glb", "axes": (0, 1, 2), "rot": R90, "ring": (8.7, 4.4)},
    "karambit_ozean": {"file": "karambit (2).glb", "axes": (0, 1, 2), "rot": np.eye(3), "ring": (1.1, 0.9)},
    "karambit_magenta": {"file": "karambit_knife.glb", "axes": (0, 1, 2), "rot": R90, "ring": (9.0, 3.0)},
    "karambit_rubin": {"file": "karambit__rubi.glb", "axes": (1, 2, 0), "rot": np.eye(3), "ring": (6.8, 1.2)},
}
BUTTERFLY_LENGTH, KARAMBIT_REACH = 22.0, 16.0
BUTTERFLY_PARTS = {"weapon_hand_r_03": 0, "v_weapon_blade1_04": 1, "v_weapon_rear_05": 2, "v_weapon_lock_06": 2}


def texture_id(name):
    return f"astra_visuals:textures/knife/{name}.png"


def save_texture(image, name, mode):
    if max(image.size) > 512:
        image = image.resize((min(512, image.width), min(512, image.height)), Image.LANCZOS)
    if mode not in ("MASK", "BLEND"):
        image.putalpha(255)  # base colour alpha is often unused data; the knife is opaque
    image.save(os.path.join(ROOT, "textures", "knife", name + ".png"), optimize=True)


def batches_of(prims, name, transform, part_of=None):
    """[(part, pos, nrm, uv, tris, rgba, texture)] with textures saved and positions mapped."""
    out, saved = [], {}
    for prim in prims:
        pos, nrm = transform(prim["positions"], prim["normals"])
        if nrm is None:
            nrm = np.repeat(flat_normals(pos, prim["tris"]), 3, axis=0)
            pos, uv = pos[prim["tris"].ravel()], prim["uv"][prim["tris"].ravel()]
            tris = np.arange(len(pos)).reshape(-1, 3)
            joint = [prim["joint"][i] for i in prim["tris"].ravel()] if prim["joint"] else None
        else:
            uv, tris, joint = prim["uv"], prim["tris"], prim["joint"]
        tex = "white"
        if prim["image"] is not None:
            key = id(prim["image"])
            if key not in saved:
                saved[key] = f"{name}_{len(saved)}"
                save_texture(prim["image"], saved[key], prim["mode"])
            tex = saved[key]
        parts = [part_of[joint[t[0]]] for t in tris] if part_of else [0] * len(tris)
        for part in sorted(set(parts)):
            sel = tris[np.array(parts) == part]
            out.append((part, pos, nrm, uv, sel, prim["colour"], tex))
    return out


def butterfly(glb, name):
    prims = list(glb.primitives())
    allp = np.vstack([p["positions"] for p in prims])
    pin_a, pin_b = glb.inverse_bind("v_weapon_blade1_04")[:3, 3], glb.inverse_bind("v_weapon_rear_05")[:3, 3]
    scale = BUTTERFLY_LENGTH / (allp[:, 1].max() - allp[:, 1].min())
    centre = np.array([(pin_a[0] + pin_b[0]) / 2, (pin_a[1] + pin_b[1]) / 2, (allp[:, 2].max() + allp[:, 2].min()) / 2])
    to_model = lambda p: (p - centre) * scale + [8, 4, 8]  # noqa: E731
    batches = batches_of(prims, name, lambda p, n: (to_model(p), n), BUTTERFLY_PARTS)
    handle = np.vstack([b[1][b[4].ravel()] for b in batches if b[0] == 0])
    grip = float(handle[:, 1].min() + 0.55 * (handle[:, 1].max() - handle[:, 1].min()))
    pa, pb = to_model(pin_a), to_model(pin_b)
    return grip, [(8, 8), (pa[0], pa[1]), (pb[0], pb[1])], batches


def karambit(glb, name, spec):
    prims = list(glb.primitives())
    axes, rot = list(spec["axes"]), np.array(spec["rot"], float)
    allp = np.vstack([p["positions"][:, axes] for p in prims])
    lo, hi = allp.min(0), allp.max(0)
    ring = np.array([lo[0] + (hi[0] - lo[0]) * spec["ring"][0] / 10, lo[1] + (hi[1] - lo[1]) * spec["ring"][1] / 10])
    flat = allp[:, :2]
    radius = 0.07 * np.linalg.norm(hi[:2] - lo[:2])
    for _ in range(3):  # bounding-box centre of the ring's vertices
        near = flat[np.linalg.norm(flat - ring, axis=1) < radius]
        ring = (near.min(0) + near.max(0)) / 2
    origin = np.array([ring[0], ring[1], (lo[2] + hi[2]) / 2])
    scale = KARAMBIT_REACH / np.linalg.norm(flat - ring, axis=1).max()

    def transform(p, n):
        q = (p[:, axes] - origin) @ rot.T * scale + [8, 1.5, 8]
        return q, None if n is None else n[:, axes] @ rot.T

    return 6.5, [(8, 1.5)], batches_of(prims, name, transform)


def write_mesh(path, grip, pivots, batches):
    with open(path, "wb") as f:
        f.write(b"AMSH" + struct.pack(">ifi", 1, grip, len(pivots)))
        for part, pivot in enumerate(pivots):
            mine = [b for b in batches if b[0] == part]
            f.write(struct.pack(">ffi", pivot[0], pivot[1], len(mine)))
            for _, pos, nrm, uv, tris, rgba, tex in mine:
                tid = texture_id(tex).encode()
                argb = (round(rgba[3] * 255) << 24) | (round(rgba[0] * 255) << 16) | (round(rgba[1] * 255) << 8) | round(rgba[2] * 255)
                idx = tris.ravel()
                n = nrm[idx] / np.maximum(np.linalg.norm(nrm[idx], axis=1, keepdims=True), 1e-9)
                data = np.hstack([pos[idx], uv[idx], n]).astype(">f4")
                f.write(struct.pack(">H", len(tid)) + tid + struct.pack(">Ii", argb & 0xFFFFFFFF, len(idx)))
                f.write(data.tobytes())


def icon(batches, path):
    textures = {}
    loaded = []
    for _, pos, _, uv, tris, rgba, tex in batches:
        if tex not in textures:
            textures[tex] = Image.open(os.path.join(ROOT, "textures", "knife", tex + ".png")).convert("RGBA")
        loaded.append((pos, uv, tris, rgba, textures[tex]))
    c, s = np.cos(np.radians(-45)), np.sin(np.radians(-45))
    view = np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]])  # tip to the top right like vanilla swords
    rasterize(loaded, 256, view).resize((32, 32), Image.LANCZOS).save(path, optimize=True)


def credits(glb, name):
    extras = glb.json["asset"].get("extras", {})
    return f"{name}: \"{extras.get('title')}\" by {extras.get('author')}, {extras.get('license')}, {extras.get('source')}"


def main():
    dirs = {k: os.path.join(ROOT, *k.split("/")) for k in ("knife", "textures/knife", "textures/item/knife", "models/item/knife", "items/knife")}
    for d in dirs.values():
        os.makedirs(d, exist_ok=True)
        for f in os.listdir(d):
            os.remove(os.path.join(d, f))  # the old cube knives and stale variants
    Image.new("RGBA", (4, 4), (255, 255, 255, 255)).save(os.path.join(dirs["textures/knife"], "white.png"))
    lines = ["Knife models used by Astra Visuals (converted, scaled and textures resized), all CC-BY-4.0:", ""]
    for name, spec in KNIVES.items():
        glb = Glb(os.path.join(SOURCE, spec["file"]))
        grip, pivots, batches = butterfly(glb, name) if spec.get("kind") == "butterfly" else karambit(glb, name, spec)
        write_mesh(os.path.join(dirs["knife"], name + ".mesh"), grip, pivots, batches)
        icon(batches, os.path.join(dirs["textures/item/knife"], name + ".png"))
        with open(os.path.join(dirs["models/item/knife"], name + ".json"), "w", encoding="utf-8") as f:
            f.write('{"parent": "minecraft:item/handheld", "textures": {"layer0": "astra_visuals:item/knife/%s"}}\n' % name)
        with open(os.path.join(dirs["items/knife"], name + ".json"), "w", encoding="utf-8") as f:
            f.write('{"model": {"type": "minecraft:model", "model": "astra_visuals:item/knife/%s"}}\n' % name)
        tris = sum(len(b[4]) for b in batches)
        allp = np.vstack([b[1][b[4].ravel()] for b in batches])
        print(f"{name}: {tris} triangles, grip {grip:.1f}, pivots {np.round(pivots, 2).tolist()}, "
              f"bounds {np.round(allp.min(0), 1).tolist()}..{np.round(allp.max(0), 1).tolist()}")
        lines.append(credits(glb, name))
    with open(os.path.join(dirs["knife"], "CREDITS.txt"), "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
