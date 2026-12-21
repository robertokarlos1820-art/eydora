"""
EYDORA: Shattered Divinity — Original Low-Poly GLB (glTF 2.0) Asset Generator.
Produces valid, Blender-compatible binary .glb meshes with POSITION, NORMAL,
and COLOR_0 (vertex colors with directional shading) for Low-End First rendering.
Zero external dependencies (Python stdlib only).
"""

import json
import math
import os
import struct


class MeshBuilder:
    def __init__(self):
        self.positions = []
        self.normals = []
        self.colors = []
        self.indices = []

    def _shade(self, base_rgba, nx, ny, nz):
        # Soft directional sunlight from (+0.45, +0.82, +0.35)
        dot = max(0.0, nx * 0.45 + ny * 0.82 + nz * 0.35)
        lit = 0.56 + 0.44 * dot
        return [
            min(1.0, base_rgba[0] * lit),
            min(1.0, base_rgba[1] * lit),
            min(1.0, base_rgba[2] * lit),
            base_rgba[3],
        ]

    def add_tri(self, a, b, c, color):
        ux, uy, uz = b[0] - a[0], b[1] - a[1], b[2] - a[2]
        vx, vy, vz = c[0] - a[0], c[1] - a[1], c[2] - a[2]
        nx = uy * vz - uz * vy
        ny = uz * vx - ux * vz
        nz = ux * vy - uy * vx
        length = math.sqrt(nx * nx + ny * ny + nz * nz) or 1.0
        nx, ny, nz = nx / length, ny / length, nz / length
        shaded = self._shade(color, nx, ny, nz)
        base_idx = len(self.positions)
        for p in (a, b, c):
            self.positions.append(p)
            self.normals.append((nx, ny, nz))
            self.colors.append(shaded)
        self.indices.extend([base_idx, base_idx + 1, base_idx + 2])

    def add_quad(self, a, b, c, d, color):
        self.add_tri(a, b, c, color)
        self.add_tri(a, c, d, color)

    def add_box(self, center, size, color):
        cx, cy, cz = center
        hx, hy, hz = size[0] * 0.5, size[1] * 0.5, size[2] * 0.5
        v = [
            (cx - hx, cy - hy, cz + hz),  # 0
            (cx + hx, cy - hy, cz + hz),  # 1
            (cx + hx, cy + hy, cz + hz),  # 2
            (cx - hx, cy + hy, cz + hz),  # 3
            (cx - hx, cy - hy, cz - hz),  # 4
            (cx + hx, cy - hy, cz - hz),  # 5
            (cx + hx, cy + hy, cz - hz),  # 6
            (cx - hx, cy + hy, cz - hz),  # 7
        ]
        # +Z, -Z, +X, -X, +Y, -Y
        self.add_quad(v[0], v[1], v[2], v[3], color)
        self.add_quad(v[5], v[4], v[7], v[6], color)
        self.add_quad(v[1], v[5], v[6], v[2], color)
        self.add_quad(v[4], v[0], v[3], v[7], color)
        self.add_quad(v[3], v[2], v[6], v[7], color)
        self.add_quad(v[4], v[5], v[1], v[0], color)

    def add_cylinder(self, center, r_bottom, r_top, height, sides, color):
        cx, cy, cz = center
        y0 = cy - height * 0.5
        y1 = cy + height * 0.5
        ring0, ring1 = [], []
        for i in range(sides):
            ang = (i / sides) * math.tau
            ca, sa = math.cos(ang), math.sin(ang)
            ring0.append((cx + ca * r_bottom, y0, cz + sa * r_bottom))
            ring1.append((cx + ca * r_top, y1, cz + sa * r_top))
        top_c = (cx, y1, cz)
        bot_c = (cx, y0, cz)
        for i in range(sides):
            j = (i + 1) % sides
            self.add_quad(ring0[j], ring0[i], ring1[i], ring1[j], color)
            if r_top > 0.001:
                self.add_tri(top_c, ring1[j], ring1[i], color)
            if r_bottom > 0.001:
                self.add_tri(bot_c, ring0[i], ring0[j], color)

    def add_cone(self, center, radius, height, sides, color):
        cx, cy, cz = center
        y0 = cy - height * 0.5
        apex = (cx, cy + height * 0.5, cz)
        bot_c = (cx, y0, cz)
        ring = []
        for i in range(sides):
            ang = (i / sides) * math.tau
            ring.append((cx + math.cos(ang) * radius, y0, cz + math.sin(ang) * radius))
        for i in range(sides):
            j = (i + 1) % sides
            self.add_tri(ring[j], ring[i], apex, color)
            self.add_tri(bot_c, ring[i], ring[j], color)

    def write_glb(self, out_path):
        pos_bytes = b"".join(struct.pack("<3f", *p) for p in self.positions)
        nrm_bytes = b"".join(struct.pack("<3f", *n) for n in self.normals)
        col_bytes = b"".join(struct.pack("<4f", *c) for c in self.colors)
        idx_bytes = b"".join(struct.pack("<I", idx) for idx in self.indices)

        # Pad each bufferView to 4-byte boundary
        def pad4(b):
            rem = len(b) % 4
            return b + (b"\x00" * (4 - rem) if rem else b"")

        pos_bytes = pad4(pos_bytes)
        nrm_bytes = pad4(nrm_bytes)
        col_bytes = pad4(col_bytes)
        idx_bytes = pad4(idx_bytes)

        bin_blob = pos_bytes + nrm_bytes + col_bytes + idx_bytes

        min_p = [min(p[i] for p in self.positions) for i in range(3)]
        max_p = [max(p[i] for p in self.positions) for i in range(3)]

        o0 = 0
        o1 = len(pos_bytes)
        o2 = o1 + len(nrm_bytes)
        o3 = o2 + len(col_bytes)

        gltf = {
            "asset": {"version": "2.0", "generator": "EYDORA Low-Poly GLB Builder"},
            "scene": 0,
            "scenes": [{"nodes": [0]}],
            "nodes": [{"mesh": 0}],
            "meshes": [
                {
                    "primitives": [
                        {
                            "attributes": {"POSITION": 0, "NORMAL": 1, "COLOR_0": 2},
                            "indices": 3,
                            "mode": 4,
                        }
                    ]
                }
            ],
            "buffers": [{"byteLength": len(bin_blob)}],
            "bufferViews": [
                {"buffer": 0, "byteOffset": o0, "byteLength": len(pos_bytes), "target": 34962},
                {"buffer": 0, "byteOffset": o1, "byteLength": len(nrm_bytes), "target": 34962},
                {"buffer": 0, "byteOffset": o2, "byteLength": len(col_bytes), "target": 34962},
                {"buffer": 0, "byteOffset": o3, "byteLength": len(idx_bytes), "target": 34963},
            ],
            "accessors": [
                {
                    "bufferView": 0,
                    "componentType": 5126,
                    "count": len(self.positions),
                    "type": "VEC3",
                    "min": min_p,
                    "max": max_p,
                },
                {
                    "bufferView": 1,
                    "componentType": 5126,
                    "count": len(self.normals),
                    "type": "VEC3",
                },
                {
                    "bufferView": 2,
                    "componentType": 5126,
                    "count": len(self.colors),
                    "type": "VEC4",
                },
                {
                    "bufferView": 3,
                    "componentType": 5125,
                    "count": len(self.indices),
                    "type": "SCALAR",
                },
            ],
        }

        json_bytes = json.dumps(gltf, separators=(",", ":")).encode("utf-8")
        while len(json_bytes) % 4 != 0:
            json_bytes += b" "

        total_len = 12 + 8 + len(json_bytes) + 8 + len(bin_blob)
        header = struct.pack("<3I", 0x46546C67, 2, total_len)
        json_chunk = struct.pack("<2I", len(json_bytes), 0x4E4F534A) + json_bytes
        bin_chunk = struct.pack("<2I", len(bin_blob), 0x004E4942) + bin_blob

        os.makedirs(os.path.dirname(out_path), exist_ok=True)
        with open(out_path, "wb") as f:
            f.write(header + json_chunk + bin_chunk)
        print(f"Wrote {out_path} ({total_len} bytes, {len(self.indices)//3} tris)")


def build_solis_castle(out_path):
    m = MeshBuilder()
    stone = [0.74, 0.72, 0.66, 1.0]
    dark_stone = [0.56, 0.54, 0.50, 1.0]
    roof_blue = [0.18, 0.42, 0.78, 1.0]
    gold = [0.95, 0.78, 0.24, 1.0]
    wood = [0.38, 0.24, 0.14, 1.0]

    # Outer curtain walls & stone plinth
    m.add_box((0.0, 0.22, 0.0), (4.2, 0.44, 4.2), dark_stone)
    m.add_box((0.0, 0.90, 0.0), (3.4, 1.15, 3.4), stone)
    # Gatehouse arch
    m.add_box((0.0, 0.75, 1.72), (1.15, 1.05, 0.35), dark_stone)
    m.add_box((0.0, 0.62, 1.88), (0.62, 0.78, 0.12), wood)
    # 4 Octagonal Corner Towers with conical blue roofs
    for sx in (-1.65, 1.65):
        for sz in (-1.65, 1.65):
            m.add_cylinder((sx, 1.25, sz), 0.56, 0.50, 2.2, 8, stone)
            m.add_cone((sx, 2.85, sz), 0.68, 1.15, 8, roof_blue)
    # Central High Keep & Golden Spire
    m.add_cylinder((0.0, 2.05, 0.0), 0.92, 0.82, 2.3, 8, stone)
    m.add_cone((0.0, 3.85, 0.0), 1.05, 1.45, 8, roof_blue)
    m.add_cylinder((0.0, 4.75, 0.0), 0.06, 0.04, 0.85, 6, gold)
    m.add_box((0.35, 4.90, 0.0), (0.65, 0.32, 0.06), gold)
    m.write_glb(out_path)


def build_iron_citadel(out_path):
    m = MeshBuilder()
    basalt = [0.22, 0.20, 0.22, 1.0]
    iron = [0.34, 0.30, 0.32, 1.0]
    crimson = [0.84, 0.16, 0.16, 1.0]
    lava = [1.0, 0.44, 0.10, 1.0]

    # Heavy hexagonal citadel base
    m.add_cylinder((0.0, 0.35, 0.0), 2.55, 2.35, 0.70, 6, basalt)
    m.add_box((0.0, 1.25, 0.0), (3.2, 1.4, 3.2), iron)
    # 4 spiked iron bastions
    for sx in (-1.65, 1.65):
        for sz in (-1.65, 1.65):
            m.add_cylinder((sx, 1.45, sz), 0.62, 0.44, 2.5, 6, basalt)
            m.add_cone((sx, 3.15, sz), 0.48, 1.1, 6, crimson)
    # Central Dread Spire + glowing forge crown
    m.add_cylinder((0.0, 2.55, 0.0), 1.02, 0.68, 2.9, 6, basalt)
    m.add_cylinder((0.0, 4.10, 0.0), 0.72, 0.76, 0.36, 6, lava)
    m.add_cone((0.0, 4.95, 0.0), 0.65, 1.4, 6, crimson)
    m.write_glb(out_path)


def build_stone_colossus(out_path):
    m = MeshBuilder()
    granite = [0.46, 0.44, 0.40, 1.0]
    dark_rock = [0.34, 0.33, 0.30, 1.0]
    moss = [0.26, 0.42, 0.24, 1.0]
    emerald = [0.22, 0.98, 0.50, 1.0]

    # Sculpted pillar legs
    m.add_cylinder((-0.58, 0.78, 0.0), 0.48, 0.40, 1.56, 7, dark_rock)
    m.add_cylinder((0.58, 0.78, 0.0), 0.48, 0.40, 1.56, 7, dark_rock)
    # Tapered colossal torso
    m.add_cylinder((0.0, 2.30, 0.0), 0.95, 1.32, 1.75, 8, granite)
    # Glowing faceted Earth Shard crystal in chest
    m.add_cone((0.0, 2.65, 0.95), 0.44, 0.55, 6, emerald)
    m.add_cylinder((0.0, 2.25, 0.95), 0.36, 0.44, 0.42, 6, emerald)
    # Asymmetric mossy boulder shoulders
    m.add_cylinder((-1.42, 2.95, 0.0), 0.55, 0.46, 0.95, 7, moss)
    m.add_cylinder((1.42, 2.95, 0.0), 0.58, 0.42, 1.05, 7, moss)
    # Heavy crushing forearms & stone fists
    m.add_cylinder((-1.52, 1.72, 0.28), 0.42, 0.34, 1.65, 7, granite)
    m.add_cylinder((1.52, 1.72, 0.28), 0.42, 0.34, 1.65, 7, granite)
    # Carved stone head + stone horns + glowing visor
    m.add_cylinder((0.0, 3.65, 0.06), 0.56, 0.48, 0.95, 7, dark_rock)
    m.add_cone((-0.44, 4.25, 0.0), 0.18, 0.65, 5, granite)
    m.add_cone((0.44, 4.25, 0.0), 0.18, 0.65, 5, granite)
    m.add_box((0.0, 3.68, 0.54), (0.64, 0.18, 0.14), emerald)
    m.write_glb(out_path)


if __name__ == "__main__":
    base = os.path.join("crates", "presentation", "assets", "models")
    build_solis_castle(os.path.join(base, "solis_castle.glb"))
    build_iron_citadel(os.path.join(base, "iron_citadel.glb"))
    build_stone_colossus(os.path.join(base, "stone_colossus.glb"))
