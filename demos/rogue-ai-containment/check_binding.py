import json, sys
from pathlib import Path

ZERO_HASH = "0" * 64

def check(binding_path: Path, receipt_path: Path | None = None) -> tuple[bool, str]:
    b = json.loads(binding_path.read_text(encoding="utf-8"))
    tier = b.get("attestation_tier")
    if tier == "TIER2_QEMU_VIRT_VERIFIED":
        for k in ("system_xml_sha256", "loader_img_sha256", "serial_log_sha256"):
            if b["artifacts"].get(k, ZERO_HASH) == ZERO_HASH:
                return False, f"REFUSED: {tier} has placeholder zero hash for {k}"
        if b["microkit_sdk"].get("sha256", ZERO_HASH) == ZERO_HASH:
            return False, f"REFUSED: {tier} has placeholder zero hash for microkit_sdk.sha256"
        if receipt_path and receipt_path.exists():
            r = json.loads(receipt_path.read_text(encoding="utf-8"))
            if b.get("receipt_chain_head") != r.get("chain_head"):
                return False, "REFUSED: receipt_chain_head mismatch"
    return True, f"BINDING_OK tier={tier} cutoff_seq={b['pd_fault_map']['cutoff_seq']}"

if __name__ == "__main__":
    base = Path("demos/rogue-ai-containment")
    ok, msg = check(base / "fixtures/tier2_binding_example.json", base / "receipt_bundle.json")
    print(msg)
    sys.exit(0 if ok else 1)
