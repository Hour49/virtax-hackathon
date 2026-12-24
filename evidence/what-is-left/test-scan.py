"""Tests scan.php on made-up core files, in the class app's PHP image. No virtax, no root."""
import json
import pathlib
import struct
import subprocess
import tempfile

MARK = "m4rker-0123456789abcdef"
MIB = 1 << 20


def core(parts):  # (physical, bytes)
    head = bytearray(64)
    head[:5] = b"\x7fELF\x02"
    struct.pack_into("<Q", head, 32, 64)
    struct.pack_into("<H", head, 56, len(parts))
    at, table, body = 64 + 56 * len(parts), b"", b""
    for physical, data in parts:
        table += struct.pack("<IIQQQQQQ", 1, 4, at + len(body), 0, physical, len(data), len(data), 0)
        body += data
    return bytes(head) + table + body


def put(size, *places):
    data = bytearray(size)
    for place in places:
        data[place:place + len(MARK)] = MARK.encode()
    return bytes(data)


NO = (1 << 64) - 1
edge = MIB - 5
cases = [("nothing there", [(0, put(3 * MIB))], 0), ("one", [(0, put(3 * MIB, 700))], 1),
         ("across two pieces", [(0, put(3 * MIB, edge))], 1), ("just before and after an edge", [(0, put(3 * MIB, MIB - len(MARK), MIB))], 2),
         ("at the very end", [(0, put(2 * MIB, 2 * MIB - len(MARK)))], 1), ("in the second part", [(0, put(MIB)), (MIB, put(MIB, 9))], 1),
         ("not in a map of the kernel", [(NO, put(MIB, 9)), (0, put(MIB))], 0),
         ("only the tail, as in the scanner itself", [(0, put(MIB)[:50] + MARK[1:].encode() + bytes(MIB))], 0)]
here, bad = pathlib.Path(__file__).resolve().parent, 0
with tempfile.TemporaryDirectory() as folder:
    for i, (_, parts, _) in enumerate(cases):
        (pathlib.Path(folder) / f"{i}.core").write_bytes(core(parts))
    loop = f'for i in $(seq 0 {len(cases) - 1}); do php /s/scan.php {MARK[0]} {MARK[1:]} /c/$i.core; done'
    out = subprocess.run(["docker", "run", "--rm", "--network", "none", "-v", f"{here}:/s:ro", "-v", f"{folder}:/c:ro",
                          "php:8.5-apache", "sh", "-c", loop], capture_output=True, text=True, check=True).stdout.splitlines()
for (name, _, wanted), line in zip(cases, out, strict=True):
    got = json.loads(line)
    ok = got["found"] == wanted and not got["parts_not_read"]
    bad += not ok
    print("ok    " if ok else "FAILED", name, got)
raise SystemExit(bad)
