#!/usr/bin/env python3
"""Turn a flat bloodshot GLB export into the game's model layout.

Bloodshot exports one node per drawn instance. Rimkit names each instance
`<node/path>#<material>`. This tool:
  - merges instances that share a path into one node with several primitives,
  - nests nodes by path, so each node's translation is its pivot relative to its parent,
  - turns `mark` instances into empty nodes,
  - names materials, drops unused meshes/materials/accessors and rewrites the buffer.

Usage: glb_pack.py in.glb out.glb   (prints a one-line summary)
"""
import json
import struct
import sys


def read_glb(path):
    data = open(path, "rb").read()
    magic, version, _ = struct.unpack_from("<III", data, 0)
    assert magic == 0x46546C67 and version == 2, "not a GLB v2 file"
    off, doc, blob = 12, None, b""
    while off < len(data):
        n, kind = struct.unpack_from("<II", data, off)
        chunk = data[off + 8: off + 8 + n]
        if kind == 0x4E4F534A:
            doc = json.loads(chunk)
        elif kind == 0x004E4942:
            blob = chunk
        off += 8 + n
    return doc, blob


def write_glb(path, doc, blob):
    js = json.dumps(doc, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    blob += b"\0" * (-len(blob) % 4)
    total = 12 + 8 + len(js) + 8 + len(blob)
    with open(path, "wb") as f:
        f.write(struct.pack("<III", 0x46546C67, 2, total))
        f.write(struct.pack("<II", len(js), 0x4E4F534A) + js)
        f.write(struct.pack("<II", len(blob), 0x004E4942) + blob)


def main(src, dst):
    doc, blob = read_glb(src)
    nodes = doc.get("nodes", [])
    meshes = doc.get("meshes", [])
    mats = doc.get("materials", [])

    # path -> {"pivot": xyz, "prims": [primitive dicts]}
    parts, order = {}, []
    for node in nodes:
        name = node.get("name", "")
        if "#" not in name:
            raise SystemExit(f"{src}: instance '{name}' has no '#material' tag")
        path, mat_name = name.split("#", 1)
        m = node.get("matrix")
        if m:
            rot = [m[0], m[1], m[2], m[4], m[5], m[6], m[8], m[9], m[10]]
            if any(abs(a - b) > 1e-5 for a, b in zip(rot, [1, 0, 0, 0, 1, 0, 0, 0, 1])):
                raise SystemExit(f"{src}: '{name}' is rotated or scaled; rest pose must be translation only")
            pivot = [m[12], m[13], m[14]]
        else:
            pivot = node.get("translation", [0.0, 0.0, 0.0])
        if path not in parts:
            parts[path] = {"pivot": pivot, "prims": []}
            order.append(path)
        elif any(abs(a - b) > 1e-5 for a, b in zip(parts[path]["pivot"], pivot)):
            raise SystemExit(f"{src}: node '{path}' has two different pivots")
        if mat_name == "mark":
            continue
        for prim in meshes[node["mesh"]]["primitives"]:
            prim = dict(prim)
            mats[prim["material"]]["name"] = mat_name
            parts[path]["prims"].append(prim)

    for path in order:
        parent = path.rsplit("/", 1)[0] if "/" in path else None
        if parent is not None and parent not in parts:
            raise SystemExit(f"{src}: node '{path}' has no parent node '{parent}'")

    # Compact materials, accessors and the buffer to what the kept primitives use.
    mat_map, acc_map, view_map = {}, {}, {}
    new_mats, new_accs, new_views, out = [], [], [], bytearray()

    def keep_acc(i):
        if i in acc_map:
            return acc_map[i]
        acc = dict(doc["accessors"][i])
        old = acc["bufferView"]
        if old not in view_map:
            view = doc["bufferViews"][old]
            start = view.get("byteOffset", 0)
            out.extend(b"\0" * (-len(out) % 4))
            nv = {k: v for k, v in view.items() if k not in ("byteOffset", "buffer")}
            nv.update(buffer=0, byteOffset=len(out))
            out.extend(blob[start: start + view["byteLength"]])
            view_map[old] = len(new_views)
            new_views.append(nv)
        acc["bufferView"] = view_map[old]
        acc_map[i] = len(new_accs)
        new_accs.append(acc)
        return acc_map[i]

    tris = 0
    new_meshes, new_nodes, index = [], [], {}
    for path in order:
        part = parts[path]
        node = {"name": path.rsplit("/", 1)[-1]}
        if part["prims"]:
            prims = []
            for prim in part["prims"]:
                if prim["material"] not in mat_map:
                    mat_map[prim["material"]] = len(new_mats)
                    new_mats.append(mats[prim["material"]])
                tris += doc["accessors"][prim["indices"]]["count"] // 3
                prims.append({
                    "attributes": {k: keep_acc(a) for k, a in prim["attributes"].items()},
                    "indices": keep_acc(prim["indices"]),
                    "material": mat_map[prim["material"]],
                })
            node["mesh"] = len(new_meshes)
            new_meshes.append({"name": node["name"], "primitives": prims})
        index[path] = len(new_nodes)
        new_nodes.append(node)

    roots = []
    for path in order:
        node = new_nodes[index[path]]
        pivot = parts[path]["pivot"]
        if "/" in path:
            parent = path.rsplit("/", 1)[0]
            base = parts[parent]["pivot"]
            new_nodes[index[parent]].setdefault("children", []).append(index[path])
        else:
            base = [0.0, 0.0, 0.0]
            roots.append(index[path])
        t = [round(a - b, 5) for a, b in zip(pivot, base)]
        if any(t):
            node["translation"] = t

    used_ext = sorted({e for m in new_mats for e in m.get("extensions", {})})
    res = {
        "asset": {"version": "2.0", "generator": "bloodshot + rimkit glb_pack"},
        "scene": 0,
        "scenes": [{"nodes": roots}],
        "nodes": new_nodes,
        "meshes": new_meshes,
        "materials": new_mats,
        "accessors": new_accs,
        "bufferViews": new_views,
        "buffers": [{"byteLength": len(out) + (-len(out) % 4)}],
    }
    if used_ext:
        res["extensionsUsed"] = used_ext
    write_glb(dst, res, bytes(out))
    print(f"{dst.rsplit('/', 1)[-1]}: {len(new_nodes)} nodes, {tris} triangles, "
          f"{len(new_mats)} materials, {len(out) // 1024 + 1} KB")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    main(sys.argv[1], sys.argv[2])
