#!/usr/bin/env python3
"""Build a single complete Russian prediction generation or check it offline."""

import argparse
import hashlib
import json
from pathlib import Path
import struct

MAGIC = b"LAYPRD02"
SLOT = b"\x0aru-slot-v1"
PARTS = {
    "notice.txt": b"Lay Russian data",
    "lexical.dawg": b"LAYOPF01",
    "forms.bin": b"LAYFORM3" + SLOT,
    "relations.bin": b"LAYRELA7" + SLOT,
    "weights.bin": b"LAYBAND1" + SLOT,
    "grammar.bin": b"LAYGRM02" + SLOT,
    "resolver.bin": b"LAYINF01" + SLOT,
    "spelling.bin": b"LAYSPL02" + SLOT,
}
LIMIT = 64 * 1024 * 1024
DEFAULT = Path(__file__).resolve().parents[3] / "data/prediction/ru-v1.lay"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def validate(parts, inventory):
    size = len(MAGIC) + 4 * len(parts) + sum(map(len, parts.values()))
    if list(parts) != list(PARTS) or size > LIMIT:
        raise ValueError("unexpected prediction inventory")
    for name, prefix in PARTS.items():
        data = parts[name]
        if not data.startswith(prefix):
            raise ValueError(f"{name} has a different format")
        if name == "notice.txt":
            text = data.decode("utf-8")
            if "CC BY-SA 4.0" not in text or "CC BY-SA 3.0" not in text:
                raise ValueError("attribution missing")
        elif len(data) < 52 or sha(data[:-32]) != data[-32:].hex():
            raise ValueError(f"{name} has an invalid checksum")
    if parts["lexical.dawg"][8:40].hex() != inventory:
        raise ValueError("different prefix inventory")
    binding = parts["forms.bin"][-32:] + parts["relations.bin"][-32:]
    first = len(PARTS["weights.bin"])
    if parts["weights.bin"][first:first + 64] != binding:
        raise ValueError("different ranking inventories")
    relation = parts["relations.bin"][-32:]
    for name in ("grammar.bin", "resolver.bin"):
        start = len(PARTS[name])
        data = parts[name]
        if data[start:start + 32] != relation or data[start + 40:start + 41] != b"\2":
            raise ValueError("different grammatical inventory or representation")
        words, roles = struct.unpack_from("<II", data, start + 32)
        width, first, second = (576, 320, 192) if name == "grammar.bin" else (768, 288, 144)
        # Each signed row has an f32 scale. The three affine layers have biases.
        rows = (words + 2 + 34 + 1123 + 3 * 8192) * 52
        layers = first * (width + 8) + second * (first + 8) + roles * (second + 8)
        if not (0 < words <= 500_000 and 0 < roles <= 512) or len(data) != start + 49 + rows + layers + 32:
            raise ValueError("invalid dense grammatical section length")
    start = len(PARTS["spelling.bin"])
    if parts["spelling.bin"][start:start + 64] != parts["grammar.bin"][-32:] + relation:
        raise ValueError("different spelling context")



def encode(parts, inventory):
    validate(parts, inventory)
    return MAGIC + b"".join(struct.pack("<I", len(p)) + p for p in parts.values())


def describe(data, parts):
    def info(part):
        return {"bytes": len(part), "sha256": sha(part)}

    return {**info(data), "sections": {k: info(v) for k, v in parts.items()}}


def verify(data, manifest):
    if manifest.get("schema") != MAGIC.decode() or not data.startswith(MAGIC) or len(data) > LIMIT:
        raise ValueError("invalid generation header")
    if manifest.get("license") != "CC-BY-SA-4.0":
        raise ValueError("unexpected prediction data license")
    p = len(MAGIC)
    sections = {}
    for name in PARTS:
        if p + 4 > len(data):
            raise ValueError("missing length")
        length, = struct.unpack_from("<I", data, p)
        p += 4
        if length > len(data) - p:
            raise ValueError("short section")
        sections[name] = data[p:p + length]
        p += length
    if p != len(data):
        raise ValueError("trailing bytes")
    validate(sections, manifest["inventory_sha256"])
    if describe(data, sections) != manifest["payload"]:
        raise ValueError("different package or section identity")
    return sections


def verified_v10_membership(data, manifest):
    """Terminal membership in the verified V10 set, for offline scoring only."""
    from functools import lru_cache

    graph = verify(data, manifest)["lexical.dawg"]
    # open_prefix/automaton.rs. Read little-endian records in place.
    size, slots = struct.unpack_from("<II", graph, 40)
    offset = 48 + 8 * size
    if not 2 <= size <= slots + 1 or offset + 4 * slots + 32 != len(graph):
        raise ValueError("invalid V10 dimensions")

    def state(i):
        return struct.unpack_from("<Q", graph, 48 + 8 * i)[0]

    terminal = 1 << 33
    if state(size - 1) & terminal:
        raise ValueError("terminal V10 root")

    @lru_cache(maxsize=65536)
    def contains(word):
        if not 1 <= len(word) <= 32:
            return False
        i = size - 1
        for char in word:
            if not ("а" <= char <= "я" or char == "ё"):
                return False
            bit = 1 << (32 if char == "ё" else ord(char) - ord("а"))
            node = state(i)
            if not node & bit:
                return False
            slot = (node >> 39) + (node & (bit - 1)).bit_count()
            if slot >= slots:
                raise ValueError("invalid V10 slot")
            child = struct.unpack_from("<I", graph, offset + 4 * slot)[0]
            if child >= i:
                raise ValueError("invalid V10 edge")
            i = child
        return bool(state(i) & terminal)

    return contains


def assemble(parts, metadata):
    """Package only an independently reviewed inventory of exact section bytes."""
    manifest = dict(metadata)
    if "payload" in manifest:
        raise ValueError("use the reviewed part identities, not an earlier payload")
    approved = manifest.pop("reviewed_sections", None)
    if not approved or approved != {k: sha(v) for k, v in parts.items()}:
        raise ValueError("sections differ from the reviewed training export")
    data = encode(parts, manifest["inventory_sha256"])
    manifest["payload"] = describe(data, parts)
    verify(data, manifest)
    return data, manifest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("payload", nargs="?", type=Path, default=DEFAULT)
    parser.add_argument("--assemble", type=Path, help="directory with all source sections")
    parser.add_argument("--metadata", type=Path, help="provenance with a reviewed_sections map of part names to SHA-256")
    args = parser.parse_args()
    file = args.payload
    meta = file.with_suffix(".json")
    if args.assemble is not None:
        if not args.metadata or file.exists() or meta.exists() or meta == file:
            parser.error("assemble in an empty staging directory with --metadata")
        manifest = json.loads(args.metadata.read_text(encoding="utf-8"))
        sections = {name: (args.assemble / name).read_bytes() for name in PARTS}
        data, manifest = assemble(sections, manifest)
        with file.open("xb") as f:
            f.write(data)
        with meta.open("x", encoding="utf-8") as f:
            json.dump(manifest, f, sort_keys=True, indent=2, ensure_ascii=False)
            f.write("\n")
    elif args.metadata:
        parser.error("--metadata requires --assemble")
    data = file.read_bytes()
    check = json.loads(meta.read_text(encoding="utf-8"))
    verify(data, check)
    print(f"{file.name} {len(data)} bytes sha256={sha(data)}")


if __name__ == "__main__":
    main()
