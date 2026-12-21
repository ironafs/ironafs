<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# How the SHA-256 vectors were made

`sha256_seeded.txt` and `sha256_fixed.txt` were made by hand, outside the
cargo graph, by two independent tools: OpenSSL's `dgst` and `shasum`. A row
is written only when both give the same digest. No build step, test or
xtask command writes these files.

- Date: 2026-12-20.
- Machine: macOS 27.2.1, arm64.
- `openssl version`: OpenSSL 4.1.1 1 Dec 2026.
- `shasum --version`: 6.02 (Perl `Digest::SHA` 6.02).
- `python3 --version`: Python 3.15.3.

Commands, from a scratch copy of the program below (never from this
directory), each output appended under its file's header comment:

```
python3 -I gen.py seeded
python3 -I gen.py fixed
```

The seeded messages are the first `length` bytes of the `SeededRng` stream
for the row's seed (`ironafs-test-support`): the little-endian bytes of
successive SplitMix64 outputs. The `assert` ties the program to
SplitMix64's known answer for seed 0. If the two tools disagree, the
program stops.

The program:

```python
import subprocess, sys
M = (1 << 64) - 1
def stream(seed, n):            # SplitMix64, little-endian bytes
    s, out = seed, bytearray()
    while len(out) < n:
        s = (s + 0x9e3779b97f4a7c15) & M
        z = s
        z = ((z ^ (z >> 30)) * 0xbf58476d1ce4e5b9) & M
        z = ((z ^ (z >> 27)) * 0x94d049bb133111eb) & M
        z ^= z >> 31
        out += z.to_bytes(8, "little")
    return bytes(out[:n])
def tool(cmd, data):
    r = subprocess.run(cmd, input=data, capture_output=True, check=True)
    return r.stdout.split()[0].decode("ascii")
def both(m):
    a = tool(["openssl", "dgst", "-sha256", "-r"], m)
    b = tool(["shasum", "-a", "256", "-b", "-"], m)
    if a != b:
        sys.exit("tools disagree")
    return a
assert stream(0, 8) == (0xe220a8397b1dcdaf).to_bytes(8, "little")
mode = sys.argv[1]
if mode == "seeded":
    for n in list(range(0, 258)) + [1 << 20, (1 << 20) + 1]:
        print(f"{n}\t{n}\t{both(stream(n, n))}")
elif mode == "fixed":
    for h in ["", "49726f6e414653", bytes(range(0x77)).hex()]:
        print(f"hex\t{h}\t{both(bytes.fromhex(h))}")
    for b, c in [(0x00, 64), (0xff, 128), (0x5a, 1000003)]:
        print(f"repeat\t{b:02x}\t{c}\t{both(bytes([b]) * c)}")
```
