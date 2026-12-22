#!/usr/bin/env python3
"""Makes model.bin, the language model inside the plugin, which is too big to keep in git.

    python3 fetch.py [folder that has model.safetensors and tokenizer.json already]

Downloads potion-base-32M by Minish Lab (MIT, 130 MB) and cuts it down to 11 MB: the first 160 numbers of
each row, which are the most telling, each in one byte, with a scale for the row. `Model::read` in
src/model.rs says how the file is laid out. Everything is checked against the hashes below, so the file is
the same wherever it is made.
"""

import hashlib
import json
import struct
import sys
import urllib.request
from array import array
from pathlib import Path

SOURCE = "https://huggingface.co/minishlab/potion-base-32M/resolve/1e5a03f8eeb2c98b928fbbd846f22f816360919f"
FILES = {
    "model.safetensors": "99f6c33204c9231a7391871b7a3c91409b532c8f587a9ea44fc282303d8dec28",
    "tokenizer.json": "7d75cbc54318138807c401b0f0c9721117c628b39de8e8e0edb6cb17e0ee7d18",
}
MADE = "e1007832c8096129aff6185ed9d8d16cde650735fb1719b678cd332de280ae15"
NUMBERS = 160


def checked(data, sha256, name):
    got = hashlib.sha256(data).hexdigest()
    if got != sha256:
        sys.exit(f"{name} isn't the file expected: sha256 {got}, not {sha256}")
    return data


def get(name):
    if len(sys.argv) > 1:
        data = (Path(sys.argv[1]) / name).read_bytes()
    else:
        print(f"Downloading {name}", flush=True)
        with urllib.request.urlopen(f"{SOURCE}/{name}", timeout=120) as answer:
            data = answer.read()
    return checked(data, FILES[name], name)


def main():
    out = Path(__file__).with_name("model.bin")
    if out.exists() and hashlib.sha256(out.read_bytes()).hexdigest() == MADE:
        print(f"{out} is there already")
        return

    raw = get("model.safetensors")
    size = struct.unpack("<Q", raw[:8])[0]
    table = json.loads(raw[8 : 8 + size])["embeddings"]
    count, wide = table["shape"]
    pieces = json.loads(get("tokenizer.json"))["model"]["vocab"]
    names = sorted(pieces, key=pieces.get)
    assert table["dtype"] == "F32" and [pieces[n] for n in names] == list(range(count))

    scales, rows = array("f"), array("b")
    for i in range(count):
        at = 8 + size + table["data_offsets"][0] + i * wide * 4
        row = struct.unpack_from(f"<{NUMBERS}f", raw, at)
        scale = max(max(map(abs, row)), 1e-12) / 127
        scales.append(scale)
        rows.extend([round(x / scale) for x in row])
    if sys.byteorder == "big":
        scales.byteswap()

    head = b"LWMEAN1\n" + struct.pack("<II", count, NUMBERS)
    made = head + scales.tobytes() + rows.tobytes() + "\n".join(names).encode()
    out.write_bytes(checked(made, MADE, out.name))
    print(f"{out}: {count} pieces, {NUMBERS} numbers each, {len(made):,} bytes")


if __name__ == "__main__":
    main()
