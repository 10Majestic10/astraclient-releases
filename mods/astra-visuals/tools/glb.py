"""Minimal glTF-binary (.glb) reader and a small numpy rasterizer (for item icons and previews).

Reads triangle primitives with their world transform, UVs, normals, base colour (texture or
factor) and, for skinned meshes, the dominant joint per vertex. No animation playback.
"""
import io
import json
import struct

import numpy as np
from PIL import Image

_TYPES = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
_SIZES = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


class Glb:
    def __init__(self, path):
        data = open(path, "rb").read()
        off, self.json, self.bin = 12, None, b""
        while off < len(data):
            length, kind = struct.unpack("<II", data[off:off + 8])
            chunk = data[off + 8:off + 8 + length]
            if kind == 0x4E4F534A:
                self.json = json.loads(chunk)
            else:
                self.bin = chunk
            off += 8 + length
        self.parents = {c: i for i, n in enumerate(self.json["nodes"]) for c in n.get("children", [])}

    def accessor(self, index):
        a = self.json["accessors"][index]
        view = self.json["bufferViews"][a["bufferView"]]
        dtype, n = np.dtype(_TYPES[a["componentType"]]), _SIZES[a["type"]]
        stride = view.get("byteStride") or dtype.itemsize * n
        base = view.get("byteOffset", 0) + a.get("byteOffset", 0)
        raw = np.frombuffer(self.bin, dtype=np.uint8, count=stride * (a["count"] - 1) + dtype.itemsize * n, offset=base)
        rows = np.stack([raw[i * stride:i * stride + dtype.itemsize * n].view(dtype) for i in range(a["count"])]) \
            if stride != dtype.itemsize * n else raw.view(dtype).reshape(a["count"], n)
        out = rows.astype(np.float64)
        if a.get("normalized"):
            out /= np.iinfo(dtype).max
        return out

    def image(self, texture_index):
        img = self.json["images"][self.json["textures"][texture_index]["source"]]
        view = self.json["bufferViews"][img["bufferView"]]
        start = view.get("byteOffset", 0)
        return Image.open(io.BytesIO(self.bin[start:start + view["byteLength"]])).convert("RGBA")

    def world(self, node):
        m = local(self.json["nodes"][node])
        while node in self.parents:
            node = self.parents[node]
            m = local(self.json["nodes"][node]) @ m
        return m

    def primitives(self):
        """Yields dicts: positions (world), normals, uv, tris, colour (rgba 0..1), image, joint."""
        for ni, node in enumerate(self.json["nodes"]):
            if "mesh" not in node:
                continue
            skinned = "skin" in node
            m = np.eye(4) if skinned else self.world(ni)
            for prim in self.json["meshes"][node["mesh"]]["primitives"]:
                if prim.get("mode", 4) != 4:
                    continue
                at = prim["attributes"]
                pos = self.accessor(at["POSITION"])
                pos = (np.c_[pos, np.ones(len(pos))] @ m.T)[:, :3]
                nrm = self.accessor(at["NORMAL"]) @ m[:3, :3].T if "NORMAL" in at else None
                uv = self.accessor(at["TEXCOORD_0"]) if "TEXCOORD_0" in at else np.zeros((len(pos), 2))
                tris = (self.accessor(prim["indices"]).astype(np.int64).reshape(-1, 3) if "indices" in prim
                        else np.arange(len(pos)).reshape(-1, 3))
                mat = self.json["materials"][prim["material"]] if "material" in prim else {}
                pbr = mat.get("pbrMetallicRoughness", {})
                tex = pbr.get("baseColorTexture", {}).get("index")
                colour = pbr.get("baseColorFactor", [1, 1, 1, 1])
                sg = mat.get("extensions", {}).get("KHR_materials_pbrSpecularGlossiness")
                if tex is None and sg:
                    tex = sg.get("diffuseTexture", {}).get("index")
                    colour = sg.get("diffuseFactor", colour)
                joint = None
                if skinned and "JOINTS_0" in at:
                    joints, weights = self.accessor(at["JOINTS_0"]).astype(int), self.accessor(at["WEIGHTS_0"])
                    names = [self.json["nodes"][j]["name"] for j in self.json["skins"][node["skin"]]["joints"]]
                    joint = [names[j] for j in joints[np.arange(len(joints)), weights.argmax(1)]]
                yield {"positions": pos, "normals": nrm, "uv": uv, "tris": tris, "colour": colour,
                       "image": self.image(tex) if tex is not None else None, "joint": joint, "mode": mat.get("alphaMode")}

    def inverse_bind(self, joint_name):
        skin = self.json["skins"][0]
        names = [self.json["nodes"][j]["name"] for j in skin["joints"]]
        ibm = self.accessor(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
        return np.linalg.inv(ibm[names.index(joint_name)])


def local(node):
    if "matrix" in node:
        return np.array(node["matrix"]).reshape(4, 4).T
    t = np.eye(4)
    t[:3, 3] = node.get("translation", [0, 0, 0])
    x, y, z, w = node.get("rotation", [0, 0, 0, 1])
    r = np.eye(4)
    r[:3, :3] = [[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                 [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                 [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]]
    return t @ r @ np.diag(list(node.get("scale", [1, 1, 1])) + [1])


def flat_normals(pos, tris):
    n = np.cross(pos[tris[:, 1]] - pos[tris[:, 0]], pos[tris[:, 2]] - pos[tris[:, 0]])
    length = np.linalg.norm(n, axis=1, keepdims=True)
    return n / np.where(length == 0, 1, length)


def rasterize(batches, size, view=np.eye(3), light=(0.3, 0.6, 0.75)):
    """Orthographic RGBA render looking down -Z after `view`. batches: (pos, uv, tris, rgba, image)."""
    allp = np.vstack([b[0] for b in batches]) @ view.T
    centre, extent = (allp.max(0) + allp.min(0)) / 2, (allp.max(0) - allp.min(0))[:2].max()
    img = np.zeros((size, size, 4))
    depth = np.full((size, size), -1e9)
    lv = np.array(light) / np.linalg.norm(light)
    for pos, uv, tris, rgba, image in batches:
        q = (pos @ view.T - centre) / extent * size * 0.94
        q[:, 0] += size / 2
        q[:, 1] = size / 2 - q[:, 1]
        tex = np.asarray(image, dtype=np.float64) / 255 if image is not None else None
        normals = flat_normals(pos @ view.T, tris)
        for t, n in zip(tris, normals):
            a, b, c = q[t]
            shade = 0.45 + 0.55 * abs(n @ lv)
            x0, x1 = int(max(0, min(a[0], b[0], c[0]))), int(min(size - 1, max(a[0], b[0], c[0]))) + 1
            y0, y1 = int(max(0, min(a[1], b[1], c[1]))), int(min(size - 1, max(a[1], b[1], c[1]))) + 1
            det = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
            if x1 <= x0 or y1 <= y0 or abs(det) < 1e-12:
                continue
            xs, ys = np.meshgrid(np.arange(x0, x1) + .5, np.arange(y0, y1) + .5)
            w1 = ((xs - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (ys - a[1])) / det
            w2 = ((b[0] - a[0]) * (ys - a[1]) - (xs - a[0]) * (b[1] - a[1])) / det
            w0 = 1 - w1 - w2
            z = w0 * a[2] + w1 * b[2] + w2 * c[2]
            region = depth[y0:y1, x0:x1]
            hit = (w0 >= 0) & (w1 >= 0) & (w2 >= 0) & (z > region)
            if not hit.any():
                continue
            region[hit] = z[hit]
            if tex is not None:
                u = w0 * uv[t[0], 0] + w1 * uv[t[1], 0] + w2 * uv[t[2], 0]
                v = w0 * uv[t[0], 1] + w1 * uv[t[1], 1] + w2 * uv[t[2], 1]
                col = tex[((v % 1) * (tex.shape[0] - 1)).astype(int), ((u % 1) * (tex.shape[1] - 1)).astype(int), :3]
                col = col * np.array(rgba[:3])
            else:
                col = np.broadcast_to(np.array(rgba[:3]), xs.shape + (3,))
            out = img[y0:y1, x0:x1]
            out[hit, :3] = col[hit] * shade
            out[hit, 3] = 1
    return Image.fromarray((np.clip(img, 0, 1) * 255).astype(np.uint8), "RGBA")
