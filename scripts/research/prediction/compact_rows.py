"""Export representation 2 from the reviewed R705 sections without fitting weights."""
import argparse
import hashlib
import json
from pathlib import Path
import struct

import package


SOURCE_SHA256 = "f5c8cbf406e53818ff7ca67c91d7a6c749f4c6acd3181578d25db388ee6eba10"
META_SHA256 = "8822725f3fa19562fc29642be6eedcc81c88879c984afb76b8d348fbd759ff65"
ROW = 4 + 48
BAND = 8192


def seal(body):
    return body + hashlib.sha256(body).digest()


def compact(section, magic):
    body = section[:-32]
    if not body.startswith(magic) or seal(body) != section:
        raise ValueError("unrecognized projection")
    count, _, version = struct.unpack_from("<IIB", body, len(magic) + 32)
    if version != 1:
        raise ValueError("expected hashed short projections")
    start = len(magic) + 32 + 17 + (count + 2) * ROW
    tail = start + 2 * BAND * ROW
    if tail > len(body):
        raise ValueError("truncated hash bands")

    def get(band, code):
        slot = (code * 2_654_435_761 & 0xFFFF_FFFF) >> 19
        pos = start + (BAND * band + slot) * ROW
        return body[pos:pos + ROW]

    first = b"".join(get(0, last) for last in range(34))
    second = get(1, 0) + b"".join(
        get(1, 37 * before + last) for before in range(34) for last in range(1, 34)
    )
    header = bytearray(body[:start])
    header[len(magic) + 40] = 2
    return seal(bytes(header) + first + second + body[tail:])


def export(source, output):
    data = source.read_bytes()
    if package.sha(data) != SOURCE_SHA256 or not data.startswith(package.MAGIC):
        raise ValueError("use the reviewed R705 payload")
    raw_metadata = source.with_suffix(".json").read_bytes()
    if package.sha(raw_metadata) != META_SHA256:
        raise ValueError("use the reviewed R705 metadata")
    meta = json.loads(raw_metadata)
    pieces = {}
    i = len(package.MAGIC)
    for name in package.PARTS:
        length, = struct.unpack_from("<I", data, i)
        i += 4
        pieces[name] = data[i:i + length]
        i += length
    if i != len(data) or package.describe(data, pieces) != meta["payload"]:
        raise ValueError("unexpected source sections")
    for name in ("grammar.bin", "resolver.bin"):
        pieces[name] = compact(pieces[name], package.PARTS[name])
    start = len(package.PARTS["spelling.bin"])
    old = pieces["spelling.bin"]
    pieces["spelling.bin"] = seal(
        old[:start] + pieces["grammar.bin"][-32:] + old[start + 32:-32]
    )
    package.validate(pieces, meta["inventory_sha256"])
    output.mkdir()
    for name, blob in pieces.items():
        (output / name).write_bytes(blob)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("source", type=Path)
    cli.add_argument("output", type=Path)
    args = cli.parse_args()
    export(args.source, args.output)
