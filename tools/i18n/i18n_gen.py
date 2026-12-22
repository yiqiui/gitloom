#!/usr/bin/env python3
"""Reports untranslated UI strings. Never overwrites core/src/i18n.rs.

The runtime table lives in core/src/i18n.rs and contains several language tables;
regenerating it here would destroy translations. This tool only helps review coverage.

Usage: python tools/i18n/i18n_gen.py <root> <keys_from_code.json>
"""
import json
import re
import sys
from pathlib import Path

root = Path(sys.argv[1])
keys_file = Path(sys.argv[2]) if len(sys.argv) > 2 else root / "tools/i18n/keys_from_code.json"
code_keys = set(json.loads(keys_file.read_text(encoding="utf-8")))

i18n = (root / "core/src/i18n.rs").read_text(encoding="utf-8")
known = set(re.findall(r'\(\s*"((?:[^"\\]|\\.)*)"\s*,', i18n))
missing = sorted(k for k in code_keys if k not in known)
print(f"{len(known)} known keys; {len(missing)} missing:")
for key in missing:
    print(key)

out = root / "tools/i18n/missing_t.txt"
out.write_text("\n".join(missing) + "\n", encoding="utf-8", newline="\n")
