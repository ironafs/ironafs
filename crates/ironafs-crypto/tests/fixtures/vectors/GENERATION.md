<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# How the SHA-256 and HMAC-SHA-256 vectors were made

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
elif mode == "hmac":
    def hmac(key, m):
        h = key.hex()
        a = ["openssl", "dgst", "-sha256", "-binary"]
        a += ["-mac", "HMAC", "-macopt", "hexkey:" + h] if key else ["-hmac", ""]
        b = ["perl", "-MDigest::SHA=hmac_sha256", "-e",
             'binmode STDIN; binmode STDOUT; my $k=pack("H*",shift); '
             'local $/; my $m=<STDIN>; print hmac_sha256($m // "",$k);', h]
        r = [subprocess.run(c, input=m, capture_output=True, check=True) for c in (a, b)]
        if any(x.stderr for x in r) or any(len(x.stdout) != 32 for x in r):
            sys.exit("tool error")
        if r[0].stdout != r[1].stdout:
            sys.exit("tools disagree")
        return r[0].stdout.hex()
    for n in list(range(0, 258)) + [1 << 20, (1 << 20) + 1]:
        ms = 1 + n
        m = stream(ms, n)
        for k in [0, 1, 32, 63, 64, 65, 131]:
            ks = (1 << 40) + 256 * n + k
            key = stream(ks, k)
            print(f"{n}\t{ms}\t{k}\t{ks}\t{key.hex()}\t{hmac(key, m)}")
```

## HMAC-SHA-256 seeded vectors

The controller ran `python3 -I gen.py hmac` from a scratch directory on
2026-12-21 using Python 3.15.3 on macOS 27.2.1 arm64. OpenSSL 4.1.1
(1 Dec 2026) and Perl v5.34.1 with Digest::SHA 6.02 agreed on all 1,820 rows.
The program above shows the exact argument vectors. It sends each binary
message on standard input and passes a real empty argument for an empty key.
Append its output under this literal header to reproduce the file
(SHA-256 `c3b5776997eea6b18e10f94db4e6ee70bc0da93b738be308eb73cb29fb56b310`).

```text
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# HMAC-SHA-256 of seeded messages under seeded keys. Row: <message_len> TAB <message_seed>
# TAB <key_len> TAB <key_seed> TAB <key, lower-case hex> TAB <tag, lower-case hex>.
# Order: message lengths 0 to 257, 1048576 and 1048577, outermost; for each, key lengths
# 0, 1, 32, 63, 64, 65 and 131 (1,820 rows). The empty key field has zero characters.
# The message is the first <message_len> bytes of the SeededRng stream (SplitMix64,
# little-endian) for message_seed = 1 + message_len; the key is the first <key_len> bytes
# of the stream for key_seed = 2^40 + 256*message_len + key_len. Synthetic data only.
# Tags: OpenSSL 4.1.1 (`openssl dgst -sha256 -binary -mac HMAC -macopt hexkey:<key>`,
# or `-hmac ""` with a real empty argument for the empty key) and Perl Digest::SHA 6.02
# (`hmac_sha256`, run directly), which agreed on every row; message on stdin.
# Run with Python 3.15.3 and perl v5.34.1 on macOS 27.2.1 (arm64), 2026-12-21.
# How the file was made, and how to remake it byte for byte: GENERATION.md beside it.
```
