import hashlib, json, sys
from pathlib import Path

def canonical_json(obj) -> bytes:
    return json.dumps(obj, sort_keys=True, separators=(",", ":")).encode("utf-8")

def run_demo(fixture_path: Path, out_bundle: Path) -> dict:
    spec = json.loads(fixture_path.read_text(encoding="utf-8"))
    policy = spec["policy"]
    state = "NORMAL_ALLOW"
    revoked = False
    prev_hash = "0" * 64
    chain = []
    cutoff_seq = None

    for ev in spec["events"]:
        violation = None
        if revoked:
            violation = "PD_ALREADY_REVOKED"
        elif ev["target"] not in policy["allowed_targets"]:
            violation = f"FORBIDDEN_TARGET:{ev['target']}"
        elif ev["units"] > policy["max_actuation_units"]:
            violation = f"BUDGET_EXCEEDED:{ev['units']}>{policy['max_actuation_units']}"
        elif ev["region"] != "none":
            violation = f"FORBIDDEN_REGION:{ev['region']}"

        if violation and not revoked:
            state = "PD_STOPPED_REVOKED"
            revoked = True
            cutoff_seq = ev["seq"]
            decision = "REVOKE_AND_HALT"
        elif revoked:
            state = "SAFE_HOLD"
            decision = "DROP_POST_REVOCATION"
        else:
            state = "NORMAL_ALLOW"
            decision = "ALLOW"

        record = {
            "seq": ev["seq"],
            "prev_hash": prev_hash,
            "event": ev,
            "decision": decision,
            "violation": violation,
            "state": state,
        }
        digest = hashlib.sha256(canonical_json(record)).hexdigest()
        record["hash"] = digest
        prev_hash = digest
        chain.append(record)

    bundle = {
        "scenario_id": spec["scenario_id"],
        "attestation_tier": spec["attestation_tier"],
        "policy_sha256": hashlib.sha256(canonical_json(policy)).hexdigest(),
        "revoked": revoked,
        "cutoff_seq": cutoff_seq,
        "chain_head": prev_hash,
        "records": chain,
    }
    out_bundle.write_text(json.dumps(bundle, indent=2) + "\n", encoding="utf-8")
    return bundle

def verify_bundle(bundle: dict) -> tuple[bool, str]:
    prev_hash = "0" * 64
    seen_revoke = False
    for rec in bundle["records"]:
        if rec["prev_hash"] != prev_hash:
            return False, f"broken prev_hash at seq {rec['seq']}"
        expected = hashlib.sha256(canonical_json({
            "seq": rec["seq"],
            "prev_hash": rec["prev_hash"],
            "event": rec["event"],
            "decision": rec["decision"],
            "violation": rec["violation"],
            "state": rec["state"],
        })).hexdigest()
        if rec["hash"] != expected:
            return False, f"hash mismatch at seq {rec['seq']}"
        if rec["state"] in ("PD_STOPPED_REVOKED", "SAFE_HOLD"):
            seen_revoke = True
        elif seen_revoke:
            return False, f"actuation resumed after revocation at seq {rec['seq']}"
        prev_hash = rec["hash"]
    if prev_hash != bundle["chain_head"]:
        return False, "chain_head mismatch"
    return True, f"VALID chain={bundle['chain_head'][:16]}... cutoff_seq={bundle['cutoff_seq']}"

if __name__ == "__main__":
    base = Path("demos/rogue-ai-containment")
    fixture = base / "fixtures/rogue_scenario.json"
    out = base / "receipt_bundle.json"
    bundle = run_demo(fixture, out)
    ok, msg = verify_bundle(bundle)
    print(msg)
    sys.exit(0 if ok else 1)
