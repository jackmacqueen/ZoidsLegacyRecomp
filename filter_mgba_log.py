#!/usr/bin/env python3
"""Filter known per-frame noise from mGBA logs.

Usage:
  python3 filter_mgba_log.py                 # paste log, then press Ctrl-D
  python3 filter_mgba_log.py path/to/log.txt # read from file
  wl-paste | python3 filter_mgba_log.py      # pipe from clipboard
"""

import re
import sys

KNOWN_NOISE_PATTERNS = [
    # Direct Sound A/B FIFO DMA (0x040000A0 / 0x040000A4)
    re.compile(r"GBA DMA:\s+Starting DMA [12]\s+0x[0-9A-Fa-f]+\s+->\s+0x040000A[04]\b"),
    # Per-frame Shadow OAM -> OAM DMA (0x0300027C -> 0x07000000)
    re.compile(r"GBA DMA:\s+Starting DMA 3\s+0x0300027C\s+->\s+0x07000000\b"),
]


def is_noise(line: str) -> bool:
    return any(pat.search(line) for pat in KNOWN_NOISE_PATTERNS)


def main() -> None:
    if len(sys.argv) > 1 and sys.argv[1] != "-":
        with open(sys.argv[1], "r", encoding="utf-8", errors="replace") as f:
            lines = f.readlines()
    else:
        if sys.stdin.isatty():
            print("Paste mGBA log below, then press Ctrl-D on a new line:", file=sys.stderr)
        lines = sys.stdin.readlines()

    prev = None
    repeat = 0
    kept = 0
    stripped = 0

    def flush_prev() -> None:
        nonlocal prev, repeat
        if prev is None:
            return
        if repeat > 1:
            print(f"{prev}  (x{repeat})")
        else:
            print(prev)
        prev = None
        repeat = 0

    for raw in lines:
        line = raw.rstrip("\r\n")
        if not line.strip():
            continue
        if is_noise(line):
            stripped += 1
            continue
        kept += 1
        if line == prev:
            repeat += 1
        else:
            flush_prev()
            prev = line
            repeat = 1

    flush_prev()
    print(f"\n--- Kept {kept} line(s), stripped {stripped} known noise line(s) ---", file=sys.stderr)


if __name__ == "__main__":
    main()
