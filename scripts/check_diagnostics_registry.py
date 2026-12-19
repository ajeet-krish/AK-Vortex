#!/usr/bin/env python3
"""Check that emitted CLI codes are registered in schema/diagnostics-v1.json."""
from __future__ import annotations
import json, re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "crates" / "vortex-cli" / "src"

def main() -> int:
    registry = json.loads((ROOT / "schema" / "diagnostics-v1.json").read_text())
    codes = {entry["code"]: entry for entry in registry["codes"]}
    emitted = set()
    all_text = ""
    for path in sorted(SRC.glob("*.rs")):
        text = path.read_text(encoding="utf-8", errors="replace")
        all_text += text
        for pattern in (
            r'(?:invalid_with|resource)\(\s*"([a-z0-9_]+)"',
            r'issue\(\s*"([a-z0-9_]+)"',
            r'code:\s*"([a-z0-9_]+)"',
        ):
            for match in re.finditer(pattern, text):
                emitted.add(match.group(1))
        for match in re.finditer(r'"(oscillatory_forces|force_not_converged)"', text):
            emitted.add(match.group(1))
    # check codes are also declared in checks.rs literals; scan Diagnostic code fields and check codes
    missing = sorted(c for c in emitted if c not in codes)
    unreferenced = sorted(c for c in codes if f'"{c}"' not in all_text)
    if missing:
        print(f"FAIL: emitted codes missing from registry: {missing}")
    if unreferenced:
        print(f"FAIL: registry codes never referenced in source: {unreferenced}")
    if missing or unreferenced:
        return 1
    print(f"OK: {len(emitted)} emitted codes covered by {len(codes)} registry entries")
    return 0

if __name__ == "__main__":
    sys.exit(main())
