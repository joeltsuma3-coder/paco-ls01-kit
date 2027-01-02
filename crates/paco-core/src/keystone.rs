#![allow(dead_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Admit,
    Refuse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeystoneInput {
    pub revocation_hash_present: bool,
    pub capability_bound: bool,
    pub monotonic_ok: bool,
    pub retained_exergy_mw: u32,
    pub destroyed_exergy_mw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeystoneDecision {
    pub verdict: Verdict,
    pub k1_binding_ok: bool,
    pub retained_exergy_mw: u32,
    pub destroyed_exergy_mw: u32,
}

pub fn evaluate_keystone(inp: KeystoneInput) -> KeystoneDecision {
    let k1_binding_ok = inp.revocation_hash_present && inp.capability_bound;
    let verdict = if k1_binding_ok && inp.monotonic_ok {
        Verdict::Admit
    } else {
        Verdict::Refuse
    };
    KeystoneDecision {
        verdict,
        k1_binding_ok,
        retained_exergy_mw: inp.retained_exergy_mw,
        destroyed_exergy_mw: inp.destroyed_exergy_mw,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admits_valid_binding_and_refuses_k1_drift() {
        let ok = KeystoneInput {
            revocation_hash_present: true,
            capability_bound: true,
            monotonic_ok: true,
            retained_exergy_mw: 88_343,
            destroyed_exergy_mw: 11_657,
        };
        let d_ok = evaluate_keystone(ok);
        assert_eq!(d_ok.verdict, Verdict::Admit);
        assert!(d_ok.k1_binding_ok);

        let drift = KeystoneInput { revocation_hash_present: false, ..ok };
        let d_drift = evaluate_keystone(drift);
        assert_eq!(d_drift.verdict, Verdict::Refuse);
        assert!(!d_drift.k1_binding_ok);
    }
}
