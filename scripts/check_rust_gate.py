import re, sys
from pathlib import Path

ROOT = Path(".")
SKIP_DIRS = {"target", ".git", "build"}
CRATE_DIRS = [
    p.parent for p in ROOT.rglob("Cargo.toml")
    if not (set(p.parts) & SKIP_DIRS)
]

if not CRATE_DIRS:
    print("ERROR: no Cargo.toml manifests found")
    sys.exit(1)

failures = []
for cdir in sorted(set(CRATE_DIRS)):
    rs_files = [
        f for f in cdir.rglob("*.rs")
        if not (set(f.parts) & SKIP_DIRS)
    ]
    lib_or_main = [f for f in rs_files if f.name in ("lib.rs", "main.rs")]
    entry_text = "\n".join(f.read_text(encoding="utf-8") for f in lib_or_main)

    if not re.search(r"#!\[\s*no_std\s*\]", entry_text):
        failures.append(f"MISSING_NO_STD:{cdir}")
    if not re.search(r"#!\[\s*forbid\s*\(\s*unsafe_code\s*\)\s*\]", entry_text):
        failures.append(f"MISSING_FORBID_UNSAFE:{cdir}")

    for f in rs_files:
        txt = f.read_text(encoding="utf-8")
        if re.search(r"\b(?:std::|alloc::)", txt):
            failures.append(f"FORBIDDEN_STD_OR_ALLOC_PATH:{f}")
        if re.search(r"(?m)^\s*(?:pub\s+)?unsafe\s+(?:fn|trait|impl)\b|\bunsafe\s*\{", txt):
            failures.append(f"UNSAFE_ITEM_OR_BLOCK:{f}")

print(f"crates_checked={len(set(CRATE_DIRS))}")
if failures:
    for item in failures:
        print(f"FAIL:{item}")
    sys.exit(1)
print("rust_gate=PASS")
