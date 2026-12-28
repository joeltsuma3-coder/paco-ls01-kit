import re, sys
from pathlib import Path

ROOT = Path(".")
SKIP_DIRS = {"target", ".git", "build", "bin"}
CRATE_DIRS = sorted({
    p.parent for p in ROOT.rglob("Cargo.toml")
    if not (set(p.parts) & {"target", ".git", "build"})
})

if not CRATE_DIRS:
    print("ERROR: no Cargo.toml manifests found")
    sys.exit(1)

failures = set()
for cdir in CRATE_DIRS:
    src_dir = cdir / "src"
    if not src_dir.exists():
        continue

    lib_rs = src_dir / "lib.rs"
    if lib_rs.exists():
        lib_txt = lib_rs.read_text(encoding="utf-8")
        if not re.search(r"#!\[\s*no_std\s*\]", lib_txt):
            failures.add(f"MISSING_NO_STD:{cdir}")
        if not re.search(r"#!\[\s*forbid\s*\(\s*unsafe_code\s*\)\s*\]", lib_txt):
            failures.add(f"MISSING_FORBID_UNSAFE:{cdir}")

    rs_files = sorted({
        f for f in src_dir.rglob("*.rs")
        if not (set(f.relative_to(src_dir).parts) & SKIP_DIRS)
    })
    for f in rs_files:
        txt = f.read_text(encoding="utf-8")
        if re.search(r"\b(?:std::|alloc::)", txt):
            failures.add(f"FORBIDDEN_STD_OR_ALLOC_PATH:{f}")
        if re.search(r"(?m)^\s*(?:pub\s+)?unsafe\s+(?:fn|trait|impl)\b|\bunsafe\s*\{", txt):
            failures.add(f"UNSAFE_ITEM_OR_BLOCK:{f}")

print(f"crates_checked={len(CRATE_DIRS)}")
if failures:
    for item in sorted(failures):
        print(f"FAIL:{item}")
    sys.exit(1)
print("rust_gate=PASS")
