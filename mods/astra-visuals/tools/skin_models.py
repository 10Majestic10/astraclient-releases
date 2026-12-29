"""Generates the built-in 3D model skins of Astra Visuals (original designs, no third-party characters).

Run: python tools/skin_models.py   (from mods/astra-visuals). Deterministic.

Per skin it writes assets/astra_visuals/skins/<id>.json (parts, boxes, UVs, animation roles; read
by ModelSkin.java), textures/skin/<id>.png and textures/skin/<id>_glow.png (emissive pixels).
Coordinates follow Minecraft's player model: 1 unit = 1 px, y grows downwards, feet at y = 24,
the face is the box's "front" texture face.
Roles: head, body, right_arm, left_arm, right_leg, left_leg, antenna (wobbles), none.
"""
import json
import os

import numpy as np
from PIL import Image

ROOT = os.path.join(os.path.dirname(__file__), "..", "src", "main", "resources", "assets", "astra_visuals")
TEX = 128


def hexc(h):
    return np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], float)


def box(frm, size, colour, front=(), back=(), sides=(), bands=(), glow=False):
    return {"from": frm, "size": size, "colour": colour, "front": front, "back": back,
            "sides": sides, "bands": bands, "glow": glow}


def part(name, role, pivot, boxes, rotation=(0, 0, 0), children=()):
    return {"name": name, "role": role, "pivot": pivot, "rotation": list(rotation), "boxes": boxes, "children": list(children)}


def mirror_x(p):
    """Left-side copy of a right-side part: x mirrored, name/role swapped."""
    q = json.loads(json.dumps(p))
    for key in ("name", "role"):
        q[key] = q[key].replace("right", "left")
    q["pivot"][0] = -q["pivot"][0]
    q["rotation"][1] = -q["rotation"][1]
    q["rotation"][2] = -q["rotation"][2]
    for b in q["boxes"]:
        b["from"][0] = -b["from"][0] - b["size"][0]
    q["children"] = [mirror_x(c) for c in q["children"]]
    return q


# ---- Designs ----------------------------------------------------------------------------------
WHITE, ORANGE, GREY, DARK, GOLD, VIOLET = "#E8ECF2", "#F97316", "#6B7280", "#2B3240", "#F2B636", "#A78BFA"

astronaut = {
    "name": "Astronaut", "float": False, "parts": [
        part("head", "head", [0, 0, 0], [
            box([-5, -10, -5], [10, 10, 10], WHITE,
                front=[(1, 2, 8, 6, GOLD), (2, 3, 3, 1, "#FFF3C4"), (2, 4, 1, 1, "#FFF3C4")],
                bands=[(9, 1, "#B8C0CC")]),
            box([-6, -6, -1], [1, 3, 2], GREY), box([5, -6, -1], [1, 3, 2], GREY),
        ], children=[part("antenna", "antenna", [4, -10, 2], [box([0, -4, 0], [1, 4, 1], GREY),
                                                              box([-0.5, -5, -0.5], [2, 1, 2], "#F43F5E", glow=True)])]),
        part("body", "body", [0, 0, 0], [
            box([-4, 0, -2], [8, 12, 4], WHITE,
                front=[(1, 2, 6, 3, DARK), (2, 3, 1, 1, "#F43F5E", True), (4, 3, 1, 1, "#34D399", True),
                       (5, 3, 1, 1, "#60A5FA", True), (3, 6, 2, 2, VIOLET, True)],
                bands=[(8, 1, "#9CA3AF")]),
            box([-4, 1, 2], [8, 9, 3], "#C9CFD8", back=[(1, 1, 6, 1, ORANGE), (2, 3, 4, 4, "#AEB6C2")]),
        ]),
        part("right_arm", "right_arm", [-5, 2, 0], [box([-3, -2, -2], [4, 12, 4], WHITE, bands=[(3, 1, ORANGE), (9, 3, GREY)])]),
        part("right_leg", "right_leg", [-1.9, 12, 0], [box([-2, 0, -2], [4, 12, 4], WHITE, bands=[(4, 2, "#D5DAE1"), (9, 3, GREY)])]),
    ]}

METAL, METAL_D, CYAN = "#9AA4B2", "#3A4150", "#22D3EE"
robot = {
    "name": "Roboter Bolt", "float": False, "parts": [
        part("head", "head", [0, 0, 0], [
            box([-4, -8, -4], [8, 7, 8], METAL,
                front=[(1, 1, 6, 4, "#1F2430"), (1, 2, 6, 1, CYAN, True), (2, 5, 4, 1, "#5B6472")],
                sides=[(3, 2, 2, 2, "#5B6472")]),
            box([-1.5, -1, -1.5], [3, 1, 3], METAL_D),
        ], children=[part("antenna", "antenna", [0, -8, 0], [box([-0.5, -4, -0.5], [1, 4, 1], METAL_D),
                                                             box([-1, -6, -1], [2, 2, 2], "#F43F5E", glow=True)])]),
        part("body", "body", [0, 0, 0], [
            box([-5, 0, -3], [10, 11, 6], "#7C8796",
                front=[(3, 2, 4, 4, "#1F2430"), (4, 3, 2, 2, CYAN, True), (1, 8, 1, 1, METAL), (8, 8, 1, 1, METAL)],
                bands=[(10, 1, METAL_D)]),
            box([-4, 11, -2], [8, 1, 4], METAL_D),
        ]),
        part("right_arm", "right_arm", [-6, 2, 0], [
            box([-2, -2, -2], [4, 4, 4], "#5B6472"),
            box([-1, 2, -1], [2, 7, 2], METAL_D),
            box([-1.5, 9, -1.5], [3, 3, 3], METAL, front=[(1, 2, 1, 1, "#1F2430")]),
        ]),
        part("right_leg", "right_leg", [-2.2, 12, 0], [
            box([-1.5, 0, -1.5], [3, 9, 3], METAL_D, bands=[(3, 1, METAL)]),
            box([-2, 9, -3], [4, 3, 5], METAL),
        ]),
    ]}

STONE, STONE_D, CRYSTAL = "#6B6478", "#4A4456", "#B78CFF"
crystal = part("crystal", "none", [0, 0, 0], [box([-1, -5, -1], [2, 5, 2], CRYSTAL, glow=True)])
golem = {
    "name": "Kristallgolem", "float": False, "parts": [
        part("body", "body", [0, 0, 0], [
            box([-6, -1, -4], [12, 11, 8], STONE,
                front=[(5, 2, 1, 6, CRYSTAL, True), (6, 4, 2, 1, CRYSTAL, True), (2, 7, 3, 1, "#3B3545")],
                back=[(3, 3, 2, 1, "#5E8C4A"), (7, 6, 3, 1, "#5E8C4A")]),
        ], children=[
            part("crystal_back", "none", [-2, 0, 3], [box([-1, -6, -1], [2, 6, 2], CRYSTAL, glow=True)], rotation=(-20, 0, -15)),
            part("crystal_back2", "none", [2, 1, 3], [box([-1, -4, -1], [2, 4, 2], CRYSTAL, glow=True)], rotation=(-25, 0, 20)),
        ]),
        part("head", "head", [0, -1, -1], [
            box([-3, -6, -4], [6, 6, 6], STONE_D,
                front=[(1, 2, 1, 1, CRYSTAL, True), (4, 2, 1, 1, CRYSTAL, True), (1, 4, 4, 1, "#2E2938")]),
        ]),
        part("right_arm", "right_arm", [-7.5, 1, 0], [
            box([-2.5, -2, -2.5], [5, 15, 5], STONE, bands=[(11, 4, STONE_D)], sides=[(1, 5, 2, 1, "#3B3545")]),
        ], children=[part("crystal_shoulder", "none", [-1, -2, 0], [box([-1, -5, -1], [2, 5, 2], CRYSTAL, glow=True)],
                          rotation=(0, 0, -25))]),
        part("right_leg", "right_leg", [-3, 10, 0], [box([-2.5, 0, -2.5], [5, 14, 5], STONE_D, bands=[(12, 2, "#3B3545")])]),
    ]}

GHOST, GHOST_D, EYE = "#E9E4FF", "#CFC6F5", "#2A1F4A"
ghost = {
    "name": "Geist", "float": True, "parts": [
        part("head", "head", [0, 0, 0], [
            box([-5, -10, -5], [10, 10, 10], GHOST,
                front=[(2, 3, 2, 3, EYE), (6, 3, 2, 3, EYE), (2, 3, 1, 1, "#9EE7FF", True), (6, 3, 1, 1, "#9EE7FF", True),
                       (1, 6, 1, 1, "#F9A8D4"), (8, 6, 1, 1, "#F9A8D4"), (4, 7, 2, 1, EYE)]),
        ]),
        part("body", "body", [0, 0, 0], [
            box([-4, 0, -3], [8, 5, 6], GHOST),
            box([-3.5, 5, -2.5], [7, 4, 5], GHOST_D),
            box([-3, 9, -2], [6, 3, 4], GHOST),
            box([-2, 12, -1.5], [4, 3, 3], GHOST_D),
        ]),
        part("right_arm", "right_arm", [-4.5, 1, 0], [box([-2, 0, -1], [2, 5, 2], GHOST_D)]),
    ]}

SKINS = {"astronaut": astronaut, "robot": robot, "golem": golem, "ghost": ghost}


# ---- Packing and painting -----------------------------------------------------------------------
def all_boxes(parts):
    for p in parts:
        yield from p["boxes"]
        yield from all_boxes(p["children"])


def pack(boxes):
    """Shelf packer: each box needs (2d + 2w) x (d + h) texels (Minecraft's cube UV net)."""
    x = y = shelf = 0
    for b in sorted(boxes, key=lambda b: -(b["size"][2] + b["size"][1])):
        w, h, d = (int(np.ceil(s)) for s in b["size"])
        nw, nh = 2 * d + 2 * w, d + h
        if x + nw > TEX:
            x, y, shelf = 0, y + shelf, 0
        b["uv"] = [x, y]
        x += nw
        shelf = max(shelf, nh)
    assert y + shelf <= TEX, "texture too small"


def paint(boxes, rng):
    img = np.zeros((TEX, TEX, 4))
    glow = np.zeros((TEX, TEX, 4))

    def rect(target, x, y, w, h, c, alpha=255):
        target[y:y + h, x:x + w, :3] = c
        target[y:y + h, x:x + w, 3] = alpha

    for b in boxes:
        u, v = b["uv"]
        w, h, d = (int(np.ceil(s)) for s in b["size"])
        base = hexc(b["colour"])
        faces = {  # name: (x, y, width, height, shade)
            "top": (u + d, v, w, d, 1.12), "bottom": (u + d + w, v, w, d, 0.7),
            "right": (u, v + d, d, h, 0.86), "front": (u + d, v + d, w, h, 1.0),
            "left": (u + d + w, v + d, d, h, 0.86), "back": (u + 2 * d + w, v + d, w, h, 0.8),
        }
        for name, (fx, fy, fw, fh, shade) in faces.items():
            if fw == 0 or fh == 0:
                continue
            noise = 1 + 0.05 * (rng.random((fh, fw, 1)) - 0.5)
            img[fy:fy + fh, fx:fx + fw, :3] = np.clip(base * shade * noise, 0, 255)
            img[fy:fy + fh, fx:fx + fw, 3] = 255
            if name not in ("top", "bottom") and fw > 2 and fh > 2:  # soft edge shading
                img[fy:fy + fh, fx, :3] *= 0.88
                img[fy:fy + fh, fx + fw - 1, :3] *= 0.88
                img[fy + fh - 1, fx:fx + fw, :3] *= 0.85
            if b["glow"]:
                glow[fy:fy + fh, fx:fx + fw, :3] = np.clip(base * (0.85 + 0.15 * shade), 0, 255)
                glow[fy:fy + fh, fx:fx + fw, 3] = 255
        for (by, bh, c) in b["bands"]:  # rings around the four side faces
            for name in ("right", "front", "left", "back"):
                fx, fy, fw, fh, shade = faces[name]
                rect(img, fx, fy + by, fw, min(bh, fh - by), hexc(c) * shade)
        for name, details in (("front", b["front"]), ("back", b["back"])):
            fx, fy, fw, fh, shade = faces[name]
            for det in details:
                x, y, dw, dh, c = det[:5]
                rect(img, fx + x, fy + y, dw, dh, hexc(c) * shade)
                if len(det) > 5 and det[5]:
                    rect(glow, fx + x, fy + y, dw, dh, hexc(c))
        for det in b["sides"]:
            for name in ("right", "left"):
                fx, fy, fw, fh, shade = faces[name]
                x, y, dw, dh, c = det[:5]
                rect(img, fx + x, fy + y, dw, dh, hexc(c) * shade)
    return img, glow


def export_part(p):
    return {"name": p["name"], "role": p["role"], "pivot": p["pivot"], "rotation": p["rotation"],
            "boxes": [{"from": b["from"], "size": b["size"], "uv": b["uv"]} for b in p["boxes"]],
            "children": [export_part(c) for c in p["children"]]}


def main():
    skins_dir = os.path.join(ROOT, "skins")
    tex_dir = os.path.join(ROOT, "textures", "skin")
    os.makedirs(skins_dir, exist_ok=True)
    os.makedirs(tex_dir, exist_ok=True)
    for sid, skin in SKINS.items():
        parts = list(skin["parts"])
        for p in skin["parts"]:
            if p["role"].startswith("right_"):
                parts.append(mirror_x(p))
        boxes = list(all_boxes(parts))
        pack(boxes)
        img, glow = paint(boxes, np.random.default_rng(len(sid)))
        Image.fromarray(img.round().astype(np.uint8), "RGBA").save(os.path.join(tex_dir, sid + ".png"))
        Image.fromarray(glow.round().astype(np.uint8), "RGBA").save(os.path.join(tex_dir, sid + "_glow.png"))
        data = {"name": skin["name"], "float": skin["float"], "texture": [TEX, TEX], "parts": [export_part(p) for p in parts]}
        with open(os.path.join(skins_dir, sid + ".json"), "w", encoding="utf-8") as f:
            json.dump(data, f, indent=1)
    print("written", len(SKINS), "skins")


if __name__ == "__main__":
    main()
