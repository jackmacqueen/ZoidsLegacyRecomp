#!/usr/bin/env python3
"""Generate compile_commands.json so clangd can analyse the decomp and shim C.

Mirrors the flags in build.rs: decomp files use -std=gnu89 with the decomp
`tools/` and `src/` include dirs; native_shims use -std=gnu11. The database
points at the real vendor sources (not the preprocessed OUT_DIR copies), so
diagnostics land on the files that are actually edited.

Usage: python3 tools/gen_compile_commands.py
"""
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DECOMP = ROOT / "vendor" / "ZoidsLegacyDecomp"
SHIMS = ROOT / "native_shims"
CLANG = "clang"

DECOMP_FLAGS = ["-std=gnu89", "-include", "stdint.h", "-Wall", "-Wno-unused", "-Wno-int-conversion",
                "-Wno-unknown-pragmas", "-Wno-comment", "-Wno-parentheses",
                "-I" + str(DECOMP / "tools"), "-I" + str(DECOMP / "src")]
SHIM_FLAGS = ["-std=gnu11", "-Wall", "-Wextra", "-I" + str(SHIMS)]


def compiled_decomp_sources():
    text = (ROOT / "build.rs").read_text()
    block = re.search(r"DECOMP_M1_SOURCES: &\[&str\] = &\[(.*?)\];", text, re.S).group(1)
    return {DECOMP / "src" / m for m in re.findall(r'"([^"]+\.c)"', block)}


def entry(path, flags):
    return {"directory": str(ROOT), "file": str(path),
            "arguments": [CLANG, *flags, "-c", str(path)]}


def main():
    compiled = compiled_decomp_sources()
    entries = []
    # Every decomp file gets an entry (so unported files can be opened while
    # porting); compiled ones come first.
    all_decomp = sorted((DECOMP / "src").rglob("*.c"))
    for path in sorted(p for p in all_decomp if p in compiled) + [p for p in all_decomp if p not in compiled]:
        entries.append(entry(path, DECOMP_FLAGS))
    for path in sorted(SHIMS.glob("*.c")):
        entries.append(entry(path, SHIM_FLAGS))
    (ROOT / "compile_commands.json").write_text(json.dumps(entries, indent=2) + "\n")
    print(f"wrote compile_commands.json: {len(entries)} entries ({len(compiled)} compiled decomp files)")


if __name__ == "__main__":
    main()
