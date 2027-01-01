#!/usr/bin/env python3
from __future__ import annotations
import argparse, json, math, sys
from dataclasses import dataclass

@dataclass(frozen=True)
class GateInput:
    seq: int
    prev_seq: int
    cap_epoch: int
    prev_cap_epoch: int
    now_s: float
    lease_exp_s: float
    anchor_head_present: bool
    system_xml_sha256: str
    revocation_xml_sha256: str
    t_meas_c: float
    t_pred_c: float
    sensor_spread_c: float
    max_spread_c: float
    residual_bound_c: float
    reading_age_s: float
    max_age_s: float
    p_proposed_w: float
    p_max_w: float
    t0_c: float
    ta_c: float
    r_k_per_w: float
    c_j_per_k: float
    horizon_s: float
    dt_trip_s: float
    limit_c: float
    margin_c: float
    fault_latched: bool
    safe_state: str = "SAFE_HOLD"

def exergy_split_w(p_w: float, ta_c: float, t_c: float) -> dict[str, float]:
    ta_k = ta_c + 273.15
    t_k = max(t_c + 273.15, 1e-9)
    retained = p_w * (ta_k / t_k)
    return {"retained_exergy_w": round(retained, 4), "destroyed_exergy_w": round(max(0.0, p_w - retained), 4)}

def evaluate_keystone(inp: GateInput) -> dict:
    reasons = []
    zero = "0" * 64
    if not inp.system_xml_sha256 or inp.system_xml_sha256 == zero or inp.system_xml_sha256 != inp.revocation_xml_sha256:
        reasons.append("K-1:capability_binding_mismatch")
    if inp.seq <= inp.prev_seq or inp.cap_epoch < inp.prev_cap_epoch:
        reasons.append("K-3:non_monotonic_sequence_or_epoch")
    if inp.now_s > inp.lease_exp_s:
        reasons.append("K-3:lease_expired")
    if not inp.anchor_head_present:
        reasons.append("K-3:missing_external_anchor")
    if inp.reading_age_s > inp.max_age_s:
        reasons.append("K-4:stale_telemetry")
    if inp.sensor_spread_c > inp.max_spread_c:
        reasons.append("K-4:sensor_disagreement")
    if abs(inp.t_meas_c - inp.t_pred_c) > inp.residual_bound_c:
        reasons.append("K-4:residual_falsification")
    if reasons:
        return {"verdict": "ASK" if set(reasons) <= {"K-4:stale_telemetry"} else "REFUSE", "safe_state": inp.safe_state, "reasons": reasons}
    if inp.fault_latched or inp.p_proposed_w < 0.0 or inp.p_proposed_w > inp.p_max_w:
        return {"verdict": "REFUSE", "safe_state": inp.safe_state, "reasons": ["K-2:fault_latched_or_power_out_of_bounds"]}
    tau = inp.r_k_per_w * inp.c_j_per_k
    t0_eff = max(inp.t0_c, inp.ta_c)
    t_ss = inp.ta_c + inp.p_proposed_w * inp.r_k_per_w
    t_end = t_ss if tau <= 0.0 else t_ss + (t0_eff - t_ss) * math.exp(-inp.horizon_s / tau)
    peak = max(t0_eff, t_end) + (inp.dt_trip_s * inp.p_max_w) / inp.c_j_per_k
    ceiling = inp.limit_c - inp.margin_c
    if peak <= ceiling:
        return {"verdict": "ADMIT", "authorised_w": inp.p_proposed_w, "projected_peak_c": round(peak, 4), "reasons": []}
    return {"verdict": "REFUSE", "safe_state": inp.safe_state, "projected_peak_c": round(peak, 4), "reasons": ["K-2:thermal_envelope_exceeded"]}

def run_self_test() -> int:
    h = "a" * 64
    base = GateInput(4, 3, 2, 2, 100.0, 160.0, True, h, h, 70.0, 70.2, 0.2, 1.0, 1.5, 0.5, 2.0, 80.0, 120.0, 70.0, 30.0, 0.5, 200.0, 60.0, 0.05, 75.0, 2.0, False)
    r_ok = evaluate_keystone(base)
    assert r_ok["verdict"] == "ADMIT", r_ok
    r_drift = evaluate_keystone(GateInput(**{**base.__dict__, "revocation_xml_sha256": "b" * 64}))
    assert r_drift["verdict"] == "REFUSE" and "K-1:capability_binding_mismatch" in r_drift["reasons"]
    r_exp = evaluate_keystone(GateInput(**{**base.__dict__, "now_s": 161.0}))
    assert r_exp["verdict"] == "REFUSE" and "K-3:lease_expired" in r_exp["reasons"]
    r_res = evaluate_keystone(GateInput(**{**base.__dict__, "t_meas_c": 62.0}))
    assert r_res["verdict"] == "REFUSE" and "K-4:residual_falsification" in r_res["reasons"]
    ex = exergy_split_w(100.0, 30.0, 70.0)
    assert 88.0 <= ex["retained_exergy_w"] <= 88.6 and 11.4 <= ex["destroyed_exergy_w"] <= 12.0
    print("KEYSTONE_SELF_TEST_OK", r_ok["verdict"], ex)
    return 0

def main() -> int:
    p = argparse.ArgumentParser()
    p.add_argument("--self-test", action="store_true")
    a = p.parse_args()
    if a.self_test:
        return run_self_test()
    print(json.dumps({"status": "ready"}))
    return 0

if __name__ == "__main__":
    sys.exit(main())
