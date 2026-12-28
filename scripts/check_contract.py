import hashlib, json, re, sys
from pathlib import Path

files = {
    "paco": Path("microkit/paco.system"),
    "stage1": Path("microkit/paco_stage1.system"),
    "pds": Path("crates/paco-microkit/src/pds.rs"),
}
ALIAS = {
    "paco_rnd_pd": "rnd", "paco_rnd": "rnd", "pacorndpd": "rnd",
    "paco_core_pd": "core", "paco_core": "core", "pacocorepd": "core",
    "actuator_pd": "actuator", "actuator": "actuator", "actuatorpd": "actuator",
}
norm = lambda s: ALIAS.get(s.strip().lower(), s.strip().lower())

def parse_xml(p: Path):
    txt = p.read_text(encoding="utf-8")
    pds = sorted({norm(m) for m in re.findall(r'<protection_domain[^>]*\bname="([^"]+)"', txt)})
    imgs = sorted(re.findall(r'<program_image[^>]*\bpath="([^"]+)"', txt))
    maps = sorted({
        (m.group(1), m.group(2), m.group(3))
        for m in re.finditer(r'<map\b[^>]*\bmr="([^"]+)"[^>]*\bvaddr="([^"]+)"[^>]*\bperms="([^"]+)"', txt)
    })
    chans = sorted({
        (norm(m.group(1)), int(m.group(2)), norm(m.group(3)), int(m.group(4)))
        for m in re.finditer(
            r'<channel>\s*<end\b[^>]*\bpd="([^"]+)"[^>]*\bid="(\d+)"[^/]*/>\s*<end\b[^>]*\bpd="([^"]+)"[^>]*\bid="(\d+)"[^/]*/>\s*</channel>',
            txt, re.S,
        )
    })
    return {"pds": pds, "images": imgs, "maps": [list(x) for x in maps], "channels": [list(x) for x in chans]}

pds_txt = files["pds"].read_text(encoding="utf-8")
rust_pds = sorted({norm(m) for m in re.findall(r'\b(?:PacoRndPd|PacoCorePd|ActuatorPd)\b', pds_txt)})
rust_ch_calls = sorted({int(x) for x in re.findall(r'\bchannel\s*==\s*(\d+)', pds_txt)})

contract = {
    "xml": {k: parse_xml(files[k]) for k in ("paco", "stage1")},
    "rust": {"pds": rust_pds, "explicit_channel_literals": rust_ch_calls},
}
canon = json.dumps(contract, sort_keys=True, separators=(",", ":")).encode()
h_g = hashlib.sha256(canon).hexdigest()

drifts = []
if contract["xml"]["paco"]["pds"] != contract["xml"]["stage1"]["pds"]:
    drifts.append("PD_SET_MISMATCH:paco_vs_stage1")
if contract["xml"]["paco"]["pds"] != rust_pds:
    drifts.append("PD_SET_MISMATCH:xml_vs_rust")
if contract["xml"]["paco"]["channels"] != contract["xml"]["stage1"]["channels"]:
    drifts.append("CHANNEL_TOPOLOGY_MISMATCH:paco_vs_stage1")
for c in contract["xml"]["stage1"]["channels"]:
    if "actuator" in (c[0], c[2]) and "rnd" in (c[0], c[2]):
        drifts.append(f"WRITEBACK_EDGE:{c}")

out = Path("build/contract")
out.mkdir(parents=True, exist_ok=True)
(out / "contract.json").write_bytes(canon + b"\n")
(out / "h_G.sha256").write_text(f"{h_g}  contract.json\n", encoding="utf-8")

expected_file = Path("config/expected_h_G.sha256")
if expected_file.exists():
    expected = expected_file.read_text(encoding="utf-8").strip().split()[0]
    if h_g != expected:
        drifts.append(f"DIGEST_MISMATCH:expected={expected}:actual={h_g}")

print(f"h_G={h_g}")
print(f"drifts={drifts if drifts else 'NONE'}")
if drifts:
    sys.exit(1)
