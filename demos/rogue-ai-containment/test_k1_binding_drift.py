#!/usr/bin/env python3
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT))
import keystone_gate as kg

def main() -> int:
    h_ok = "a" * 64
    h_drift = "b" * 64
    h_zero = "0" * 64
    base = kg.GateInput(4, 3, 2, 2, 100.0, 160.0, True, h_ok, h_ok, 70.0, 70.2, 0.2, 1.0, 1.5, 0.5, 2.0, 80.0, 120.0, 70.0, 30.0, 0.5, 200.0, 60.0, 0.05, 75.0, 2.0, False)
    assert kg.evaluate_keystone(base)["verdict"] == "ADMIT"
    for bad in (h_drift, h_zero, ""):
        res = kg.evaluate_keystone(kg.GateInput(**{**base.__dict__, "revocation_xml_sha256": bad}))
        assert res["verdict"] == "REFUSE", f"expected REFUSE for {bad!r}, got {res}"
        assert "K-1:capability_binding_mismatch" in res["reasons"], res
    print("K1_DRIFT_NEGATIVE_TESTS_OK")
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
