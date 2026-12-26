#!/usr/bin/env python3
"""Zero-dependency LS-01 PACO wire & gate sanity check."""

FRAME_SPECS = {
    "tripwire": 1,
    "plc": 27,
    "telemetry": 108,
    "mesh_rnd": 109,
    "receipt": 160,
}

def evaluate_gate(revoked: bool, replay: bool, expired: bool,
                  schema_ok: bool, bounds_ok: bool, wallet_ok: bool, sig_ok: bool) -> str:
    if revoked or replay or expired:
        return "REVOKE"
    if not (schema_ok and bounds_ok and wallet_ok and sig_ok):
        return "STOP"
    return "PROCEED"

def check_lengths(lengths: dict) -> list[str]:
    errors = []
    for name, expected in FRAME_SPECS.items():
        got = lengths.get(name)
        if got != expected:
            errors.append(f"{name}: expected {expected} B, got {got} B")
    if lengths.get("telemetry") == lengths.get("mesh_rnd"):
        errors.append("profile collision: telemetry and mesh_rnd must stay disjoint")
    return errors

if __name__ == "__main__":
    sample = {"tripwire": 1, "plc": 27, "telemetry": 108, "mesh_rnd": 109, "receipt": 160}
    errs = check_lengths(sample)
    assert not errs, f"Wire check failed: {errs}"
    assert evaluate_gate(True, False, False, True, True, True, True) == "REVOKE"
    assert evaluate_gate(False, False, False, False, True, True, True) == "STOP"
    assert evaluate_gate(False, False, False, True, True, True, True) == "PROCEED"
    print("OK: wire contracts locked, REVOKE > STOP > PROCEED verified.")
