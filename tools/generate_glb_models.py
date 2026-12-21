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


def build_solis_knight(out_path):
    m = MeshBuilder()
    steel = [0.68, 0.72, 0.78, 1.0]
    blue = [0.18, 0.42, 0.80, 1.0]
    gold = [0.94, 0.78, 0.24, 1.0]
    crimson = [0.84, 0.18, 0.18, 1.0]
    dark = [0.20, 0.20, 0.22, 1.0]

    # Tapered greaves & boots
    m.add_cylinder((-0.14, 0.36, 0.0), 0.11, 0.13, 0.72, 6, dark)
    m.add_cylinder((0.14, 0.36, 0.0), 0.11, 0.13, 0.72, 6, dark)
    # Flared surcoat & chamfered steel cuirass
    m.add_cylinder((0.0, 0.82, 0.0), 0.30, 0.24, 0.36, 8, blue)
    m.add_cylinder((0.0, 1.18, 0.0), 0.24, 0.30, 0.52, 8, steel)
    # Rounded gold-trimmed pauldrons
    m.add_cylinder((-0.34, 1.34, 0.0), 0.15, 0.11, 0.24, 6, gold)
    m.add_cylinder((0.34, 1.34, 0.0), 0.15, 0.11, 0.24, 6, gold)
    # Flowing cloak
    m.add_box((0.0, 0.96, -0.24), (0.48, 0.90, 0.08), crimson)
    # Conical greathelm + red crest plume
    m.add_cylinder((0.0, 1.62, 0.0), 0.18, 0.16, 0.30, 8, steel)
    m.add_cone((0.0, 1.84, 0.0), 0.17, 0.22, 8, gold)
    m.add_box((0.0, 1.92, -0.06), (0.08, 0.22, 0.34), crimson)
    # Heater shield (left) & broadsword (right)
    m.add_box((-0.38, 1.06, 0.22), (0.10, 0.74, 0.50), blue)
    m.add_box((-0.44, 1.06, 0.22), (0.04, 0.42, 0.24), gold)
    m.add_box((0.38, 1.05, 0.44), (0.07, 0.07, 0.98), steel)
    m.add_box((0.38, 1.05, 0.02), (0.24, 0.08, 0.07), gold)
    m.write_glb(out_path)


def build_solis_cavalry(out_path):
    m = MeshBuilder()
    horse = [0.46, 0.30, 0.18, 1.0]
    mane = [0.16, 0.12, 0.10, 1.0]
    steel = [0.68, 0.72, 0.78, 1.0]
    blue = [0.18, 0.44, 0.82, 1.0]
    gold = [0.92, 0.76, 0.24, 1.0]

    # 4 horse legs
    for sx in (-0.22, 0.22):
        for sz in (-0.52, 0.52):
            m.add_cylinder((sx, 0.44, sz), 0.07, 0.09, 0.88, 6, horse)
    # Sculpted horse barrel, barding, neck & head
    m.add_box((0.0, 0.98, 0.0), (0.56, 0.52, 1.38), horse)
    m.add_box((0.0, 0.96, 0.08), (0.60, 0.34, 0.90), blue)
    m.add_box((0.0, 1.38, 0.72), (0.26, 0.54, 0.34), horse)
    m.add_box((0.0, 1.62, 0.94), (0.22, 0.24, 0.42), horse)
    m.add_box((0.0, 1.48, 0.56), (0.10, 0.44, 0.14), mane)
    # Armored rider + lance
    m.add_cylinder((0.0, 1.62, -0.05), 0.22, 0.26, 0.58, 7, steel)
    m.add_cylinder((0.0, 2.04, -0.05), 0.16, 0.14, 0.26, 7, gold)
    m.add_cylinder((0.36, 1.56, 0.85), 0.04, 0.02, 2.1, 6, [0.52, 0.36, 0.20, 1.0])
    m.write_glb(out_path)


def build_solis_archer(out_path):
    m = MeshBuilder()
    green = [0.22, 0.44, 0.24, 1.0]
    leather = [0.46, 0.32, 0.20, 1.0]
    wood = [0.56, 0.38, 0.20, 1.0]
    skin = [0.84, 0.68, 0.54, 1.0]

    m.add_cylinder((-0.12, 0.35, 0.0), 0.09, 0.10, 0.70, 6, leather)
    m.add_cylinder((0.12, 0.35, 0.0), 0.09, 0.10, 0.70, 6, leather)
    m.add_cylinder((0.0, 1.02, 0.0), 0.24, 0.22, 0.68, 7, green)
    # Hooded head
    m.add_cylinder((0.0, 1.50, 0.0), 0.15, 0.14, 0.24, 7, skin)
    m.add_cone((0.0, 1.68, -0.02), 0.20, 0.28, 7, green)
    # Quiver on back + curved longbow in hand
    m.add_cylinder((-0.12, 1.18, -0.22), 0.08, 0.09, 0.52, 6, leather)
    m.add_box((0.28, 1.12, 0.34), (0.06, 0.96, 0.10), wood)
    m.add_box((0.28, 1.56, 0.24), (0.05, 0.24, 0.22), wood)
    m.add_box((0.28, 0.68, 0.24), (0.05, 0.24, 0.22), wood)
    m.write_glb(out_path)


def build_storm_mage(out_path):
    m = MeshBuilder()
    robe = [0.24, 0.18, 0.48, 1.0]
    gold = [0.94, 0.78, 0.26, 1.0]
    cyan = [0.24, 0.94, 1.0, 1.0]
    wood = [0.40, 0.26, 0.16, 1.0]

    # Flared wizard robe
    m.add_cylinder((0.0, 0.62, 0.0), 0.36, 0.22, 1.24, 8, robe)
    m.add_box((0.0, 0.92, 0.20), (0.14, 0.76, 0.06), gold)
    m.add_cylinder((0.0, 1.32, 0.0), 0.24, 0.26, 0.26, 8, robe)
    # Pointed wizard hood / hat
    m.add_cone((0.0, 1.76, 0.0), 0.26, 0.52, 8, robe)
    # Lightning crystal staff
    m.add_cylinder((0.36, 1.05, 0.22), 0.04, 0.04, 1.95, 6, wood)
    m.add_cone((0.36, 2.16, 0.22), 0.16, 0.32, 6, cyan)
    m.write_glb(out_path)


def build_medieval_village(out_path):
    m = MeshBuilder()
    plaster = [0.76, 0.71, 0.60, 1.0]
    timber = [0.38, 0.24, 0.14, 1.0]
    thatch = [0.72, 0.56, 0.24, 1.0]
    roof_red = [0.64, 0.28, 0.18, 1.0]
    stone = [0.54, 0.52, 0.48, 1.0]

    # Dirt village square
    m.add_cylinder((0.0, 0.04, 0.0), 2.15, 2.10, 0.08, 10, [0.58, 0.50, 0.34, 1.0])
    # Cottage 1 (main hall)
    m.add_box((-0.80, 0.48, -0.55), (1.10, 0.88, 0.95), plaster)
    m.add_cone((-0.80, 1.24, -0.55), 0.88, 0.72, 4, thatch)
    m.add_box((-0.80, 0.38, -0.06), (0.28, 0.52, 0.08), timber)
    # Cottage 2
    m.add_box((0.92, 0.44, 0.45), (0.95, 0.80, 0.88), plaster)
    m.add_cone((0.92, 1.16, 0.45), 0.78, 0.68, 4, roof_red)
    # Cottage 3 (granary)
    m.add_box((-0.65, 0.40, 0.92), (0.82, 0.72, 0.78), timber)
    m.add_cone((-0.65, 1.04, 0.92), 0.68, 0.58, 4, thatch)
    # Central stone well
    m.add_cylinder((0.15, 0.28, -0.10), 0.28, 0.28, 0.46, 8, stone)
    m.add_cone((0.15, 0.76, -0.10), 0.36, 0.32, 6, timber)
    m.write_glb(out_path)


def build_dominion_knight(out_path):
    m = MeshBuilder()
    blacksteel = [0.22, 0.20, 0.24, 1.0]
    iron = [0.34, 0.32, 0.36, 1.0]
    crimson = [0.84, 0.16, 0.14, 1.0]
    ember = [1.0, 0.42, 0.12, 1.0]

    # Heavy greaves
    m.add_cylinder((-0.15, 0.36, 0.0), 0.12, 0.14, 0.72, 6, blacksteel)
    m.add_cylinder((0.15, 0.36, 0.0), 0.12, 0.14, 0.72, 6, blacksteel)
    # Dark surcoat & spiked cuirass
    m.add_cylinder((0.0, 0.82, 0.0), 0.32, 0.25, 0.38, 8, crimson)
    m.add_cylinder((0.0, 1.20, 0.0), 0.25, 0.33, 0.54, 8, blacksteel)
    # Spiked crimson pauldrons
    m.add_cone((-0.38, 1.44, 0.0), 0.17, 0.36, 6, crimson)
    m.add_cone((0.38, 1.44, 0.0), 0.17, 0.36, 6, crimson)
    # Horned dread helm + glowing visor slit
    m.add_cylinder((0.0, 1.64, 0.0), 0.19, 0.17, 0.32, 8, blacksteel)
    m.add_cone((-0.18, 1.88, 0.0), 0.06, 0.34, 5, iron)
    m.add_cone((0.18, 1.88, 0.0), 0.06, 0.34, 5, iron)
    m.add_box((0.0, 1.64, 0.17), (0.20, 0.05, 0.05), ember)
    # Tower shield & heavy iron cleaver
    m.add_box((-0.40, 1.06, 0.22), (0.11, 0.86, 0.54), blacksteel)
    m.add_box((-0.46, 1.06, 0.22), (0.04, 0.56, 0.22), crimson)
    m.add_box((0.40, 1.08, 0.46), (0.12, 0.08, 1.04), iron)
    m.write_glb(out_path)


def build_dominion_raider(out_path):
    m = MeshBuilder()
    dark = [0.24, 0.18, 0.16, 1.0]
    bronze = [0.62, 0.34, 0.16, 1.0]
    crimson = [0.76, 0.16, 0.14, 1.0]
    steel = [0.56, 0.56, 0.60, 1.0]

    m.add_cylinder((-0.13, 0.35, 0.0), 0.10, 0.11, 0.70, 6, dark)
    m.add_cylinder((0.13, 0.35, 0.0), 0.10, 0.11, 0.70, 6, dark)
    m.add_cylinder((0.0, 1.04, 0.0), 0.26, 0.28, 0.68, 7, bronze)
    m.add_box((0.0, 1.02, 0.16), (0.14, 0.56, 0.06), crimson)
    m.add_cylinder((0.0, 1.54, 0.0), 0.17, 0.14, 0.28, 7, dark)
    m.add_cone((0.0, 1.76, 0.0), 0.16, 0.22, 6, crimson)
    # Long war spear / halberd
    m.add_cylinder((0.36, 1.25, 0.30), 0.04, 0.04, 1.95, 6, dark)
    m.add_cone((0.36, 2.34, 0.30), 0.10, 0.34, 5, steel)
    m.write_glb(out_path)


def build_dominion_archer(out_path):
    m = MeshBuilder()
    cloak = [0.26, 0.14, 0.16, 1.0]
    iron = [0.36, 0.34, 0.38, 1.0]
    wood = [0.36, 0.22, 0.14, 1.0]

    m.add_cylinder((-0.12, 0.35, 0.0), 0.09, 0.10, 0.70, 6, iron)
    m.add_cylinder((0.12, 0.35, 0.0), 0.09, 0.10, 0.70, 6, iron)
    m.add_cylinder((0.0, 1.02, 0.0), 0.25, 0.23, 0.68, 7, cloak)
    m.add_cone((0.0, 1.64, -0.02), 0.22, 0.38, 7, cloak)
    # Heavy iron crossbow
    m.add_box((0.26, 1.08, 0.38), (0.10, 0.10, 0.62), wood)
    m.add_box((0.26, 1.08, 0.62), (0.68, 0.06, 0.08), iron)
    m.write_glb(out_path)


def build_solhaven_acropolis(out_path):
    """Grand White-Marble Solis Capital with classical colonnade, golden dome & Sun Spire."""
    m = MeshBuilder()
    marble = [0.88, 0.85, 0.78, 1.0]
    limestone = [0.72, 0.68, 0.60, 1.0]
    gold = [0.98, 0.80, 0.24, 1.0]
    royal_blue = [0.16, 0.44, 0.84, 1.0]

    # Stepped white marble acropolis terrace
    m.add_cylinder((0.0, 0.28, 0.0), 3.1, 2.85, 0.56, 8, limestone)
    m.add_cylinder((0.0, 0.72, 0.0), 2.5, 2.35, 0.36, 8, marble)
    # Classical perimeter columns
    for i in range(8):
        ang = (i / 8.0) * math.tau
        cx, cz = math.cos(ang) * 2.15, math.sin(ang) * 2.15
        m.add_cylinder((cx, 1.55, cz), 0.18, 0.16, 1.35, 6, marble)
    # Central Pantheon Rotunda + Golden Dome
    m.add_cylinder((0.0, 1.75, 0.0), 1.45, 1.38, 1.75, 10, marble)
    m.add_cylinder((0.0, 2.82, 0.0), 1.52, 1.15, 0.55, 10, royal_blue)
    m.add_cone((0.0, 3.65, 0.0), 1.18, 1.25, 10, gold)
    # Soaring Sun Spire finial
    m.add_cylinder((0.0, 4.75, 0.0), 0.10, 0.05, 1.25, 6, gold)
    m.write_glb(out_path)


def build_aurenport_harbor(out_path):
    """Northern Coastal Port City with towering Stone Lighthouse & Wooden Pier."""
    m = MeshBuilder()
    stone = [0.74, 0.72, 0.66, 1.0]
    blue = [0.18, 0.48, 0.82, 1.0]
    wood = [0.46, 0.30, 0.16, 1.0]
    beacon = [1.0, 0.90, 0.42, 1.0]

    # Harbor seawall & stone quay
    m.add_box((0.0, 0.32, 0.0), (4.4, 0.64, 3.2), stone)
    # Merchant warehouses with blue roofs
    m.add_box((-1.15, 1.05, -0.35), (1.45, 0.92, 1.35), stone)
    m.add_cone((-1.15, 1.88, -0.35), 1.05, 0.82, 4, blue)
    m.add_box((0.45, 0.95, 0.65), (1.25, 0.78, 1.10), stone)
    m.add_cone((0.45, 1.65, 0.65), 0.88, 0.68, 4, blue)
    # Tall Coastal Lighthouse with glowing golden lantern
    m.add_cylinder((1.45, 2.25, -0.55), 0.62, 0.38, 3.6, 8, stone)
    m.add_cylinder((1.45, 4.25, -0.55), 0.44, 0.44, 0.48, 8, beacon)
    m.add_cone((1.45, 4.82, -0.55), 0.52, 0.72, 8, blue)
    # Timber harbor pier extending outward
    m.add_box((-0.6, 0.25, 2.25), (1.1, 0.22, 1.85), wood)
    m.write_glb(out_path)


def build_dawn_fort(out_path):
    """Solis Border Star-Bastion Fortress with blue banner keep."""
    m = MeshBuilder()
    stone = [0.68, 0.66, 0.60, 1.0]
    dark = [0.48, 0.46, 0.42, 1.0]
    blue = [0.18, 0.44, 0.84, 1.0]
    gold = [0.94, 0.78, 0.26, 1.0]

    m.add_cylinder((0.0, 0.55, 0.0), 2.45, 2.25, 1.1, 6, dark)
    m.add_box((0.0, 1.45, 0.0), (2.4, 1.3, 2.4), stone)
    for sx in (-1.4, 1.4):
        m.add_cylinder((sx, 1.65, 0.0), 0.54, 0.48, 2.4, 8, stone)
        m.add_cone((sx, 3.25, 0.0), 0.62, 0.95, 8, blue)
    m.add_cylinder((0.0, 2.75, 0.0), 0.10, 0.06, 1.6, 6, gold)
    m.add_box((0.45, 3.25, 0.0), (0.85, 0.42, 0.08), blue)
    m.write_glb(out_path)


def build_ashen_keep(out_path):
    """Iron Dominion Border Stronghold: jagged black basalt & glowing furnace core."""
    m = MeshBuilder()
    basalt = [0.22, 0.20, 0.22, 1.0]
    crimson = [0.84, 0.16, 0.14, 1.0]
    lava = [1.0, 0.42, 0.10, 1.0]

    m.add_box((0.0, 0.65, 0.0), (3.4, 1.3, 3.0), basalt)
    for sx in (-1.65, 1.65):
        for sz in (-1.4, 1.4):
            m.add_cone((sx, 2.1, sz), 0.52, 2.4, 5, basalt)
    m.add_cylinder((0.0, 2.15, 0.0), 1.05, 0.72, 2.2, 6, basalt)
    m.add_cylinder((0.0, 3.35, 0.0), 0.76, 0.80, 0.34, 6, lava)
    m.add_cone((0.0, 4.15, 0.0), 0.72, 1.35, 6, crimson)
    m.write_glb(out_path)


def build_dominion_mining_village(out_path):
    """Iron Dominion Ashland Mining & Smithy Settlement (dark slate huts + glowing forge)."""
    m = MeshBuilder()
    slate = [0.34, 0.32, 0.34, 1.0]
    timber = [0.28, 0.20, 0.16, 1.0]
    crimson = [0.68, 0.20, 0.16, 1.0]
    ember = [1.0, 0.46, 0.12, 1.0]

    m.add_cylinder((0.0, 0.05, 0.0), 2.1, 2.0, 0.10, 8, [0.36, 0.30, 0.26, 1.0])
    # Dark smithy hall + glowing forge chimney
    m.add_box((-0.75, 0.48, -0.45), (1.15, 0.86, 0.95), timber)
    m.add_cone((-0.75, 1.20, -0.45), 0.92, 0.65, 4, slate)
    m.add_cylinder((-1.25, 1.25, -0.45), 0.20, 0.16, 1.25, 6, slate)
    m.add_box((-1.25, 1.92, -0.45), (0.24, 0.24, 0.24), ember)
    # Miners' barracks
    m.add_box((0.88, 0.44, 0.50), (0.98, 0.78, 0.88), timber)
    m.add_cone((0.88, 1.12, 0.50), 0.80, 0.62, 4, crimson)
    m.write_glb(out_path)


def build_pine_tree(out_path):
    """Sculpted Low-Poly Alpine Pine Tree (tapered trunk + 3 layered conical foliage tiers)."""
    m = MeshBuilder()
    bark = [0.36, 0.24, 0.14, 1.0]
    foliage_dark = [0.16, 0.36, 0.20, 1.0]
    foliage_mid = [0.22, 0.46, 0.24, 1.0]
    foliage_tip = [0.30, 0.56, 0.28, 1.0]

    # Tapered trunk with root flare
    m.add_cylinder((0.0, 0.42, 0.0), 0.22, 0.13, 0.84, 6, bark)
    # Three overlapping conical pine bough tiers (7-sided for natural silhouette)
    m.add_cone((0.0, 1.35, 0.0), 1.08, 1.25, 7, foliage_dark)
    m.add_cone((0.0, 2.08, 0.0), 0.84, 1.18, 7, foliage_mid)
    m.add_cone((0.0, 2.74, 0.0), 0.56, 1.02, 7, foliage_tip)
    m.write_glb(out_path)


def build_cypress_tree(out_path):
    """Sculpted Mediterranean Titan Quest Cypress Tree (slender tapered emerald column)."""
    m = MeshBuilder()
    bark = [0.40, 0.28, 0.16, 1.0]
    cy_dark = [0.18, 0.42, 0.22, 1.0]
    cy_mid = [0.26, 0.52, 0.26, 1.0]
    cy_sun = [0.36, 0.60, 0.30, 1.0]

    m.add_cylinder((0.0, 0.38, 0.0), 0.16, 0.11, 0.76, 6, bark)
    m.add_cylinder((0.0, 1.22, 0.0), 0.38, 0.54, 1.05, 7, cy_dark)
    m.add_cylinder((0.0, 2.18, 0.0), 0.52, 0.38, 1.05, 7, cy_mid)
    m.add_cone((0.0, 3.16, 0.0), 0.38, 1.15, 7, cy_sun)
    m.write_glb(out_path)


if __name__ == "__main__":
    base = os.path.join("crates", "presentation", "assets", "models")
    build_solis_castle(os.path.join(base, "solis_castle.glb"))
    build_solhaven_acropolis(os.path.join(base, "solhaven_acropolis.glb"))
    build_aurenport_harbor(os.path.join(base, "aurenport_harbor.glb"))
    build_dawn_fort(os.path.join(base, "dawn_fort.glb"))
    build_ashen_keep(os.path.join(base, "ashen_keep.glb"))
    build_iron_citadel(os.path.join(base, "iron_citadel.glb"))
    build_stone_colossus(os.path.join(base, "stone_colossus.glb"))
    build_solis_knight(os.path.join(base, "solis_knight.glb"))
    build_solis_cavalry(os.path.join(base, "solis_cavalry.glb"))
    build_solis_archer(os.path.join(base, "solis_archer.glb"))
    build_storm_mage(os.path.join(base, "storm_mage.glb"))
    build_medieval_village(os.path.join(base, "medieval_village.glb"))
    build_dominion_mining_village(os.path.join(base, "dominion_mining_village.glb"))
    build_dominion_knight(os.path.join(base, "dominion_knight.glb"))
    build_dominion_raider(os.path.join(base, "dominion_raider.glb"))
    build_dominion_archer(os.path.join(base, "dominion_archer.glb"))
    build_pine_tree(os.path.join(base, "pine_tree.glb"))
    build_cypress_tree(os.path.join(base, "cypress_tree.glb"))
