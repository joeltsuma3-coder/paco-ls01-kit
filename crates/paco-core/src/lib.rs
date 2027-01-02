#![no_std]
#![forbid(unsafe_code)]

pub const TRIPWIRE_LEN: usize = 1;
pub const PLC_LEN: usize = 27;
pub const TELEMETRY_LEN: usize = 108;
pub const MESH_RND_LEN: usize = 109;
pub const RECEIPT_LEN: usize = 160;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Decision {
    Proceed = 1,
    Stop = 2,
    Revoke = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GateInput {
    pub revoked_latch: bool,
    pub nonce_replayed: bool,
    pub expired: bool,
    pub schema_ok: bool,
    pub bounds_ok: bool,
    pub wallet_ok: bool,
    pub sig_ok: bool,
}

/// Strict precedence: REVOKE > STOP > PROCEED.
pub const fn evaluate_gate(g: GateInput) -> Decision {
    if g.revoked_latch || g.nonce_replayed || g.expired {
        return Decision::Revoke;
    }
    if !g.schema_ok || !g.bounds_ok || !g.wallet_ok || !g.sig_ok {
        return Decision::Stop;
    }
    Decision::Proceed
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EpochState {
    pub epoch: u64,
    pub seq: u64,
    pub last_wall_s: i64,
    pub skew_tolerance_s: i64,
}

pub fn check_monotonic_epoch(
    st: &mut EpochState,
    next_epoch: u64,
    next_seq: u64,
    wall_s: i64,
) -> Result<(), &'static str> {
    if wall_s < st.last_wall_s.saturating_sub(st.skew_tolerance_s) {
        return Err("CLOCK_ROLLBACK");
    }
    let valid_adv = if next_epoch > st.epoch {
        true
    } else if next_epoch == st.epoch {
        next_seq > st.seq
    } else {
        false
    };
    if !valid_adv {
        return Err("NON_MONOTONIC_EPOCH_OR_REPLAY");
    }
    st.epoch = next_epoch;
    st.seq = next_seq;
    st.last_wall_s = wall_s;
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JournalSlot {
    pub seq: u64,
    pub crc: u32,
    pub chain_hash: u64,
    pub intact: bool,
}

pub fn select_active_slot<'a>(
    a: &'a JournalSlot,
    b: &'a JournalSlot,
    expected_prev_hash: u64,
) -> Option<&'a JournalSlot> {
    let a_ok = a.intact && a.chain_hash == expected_prev_hash;
    let b_ok = b.intact && b.chain_hash == expected_prev_hash;
    match (a_ok, b_ok) {
        (true, true) => Some(if a.seq >= b.seq { a } else { b }),
        (true, false) => Some(a),
        (false, true) => Some(b),
        (false, false) => None,
    }
}

pub fn verify_wire_lengths(
    tripwire: &[u8],
    plc: &[u8],
    telemetry: &[u8],
    receipt: &[u8],
) -> bool {
    tripwire.len() == TRIPWIRE_LEN
        && plc.len() == PLC_LEN
        && telemetry.len() == TELEMETRY_LEN
        && receipt.len() == RECEIPT_LEN
}
pub mod witness;

#[cfg(feature = "experimental-ssm")]
pub mod reflex_ssm;

#[cfg(feature = "experimental-ssm")]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GuardedStepError {
    GateRevoked,
    GateStopped,
    Epoch(&'static str),
    PhysicsTrip(crate::reflex_ssm::TripKind),
}

#[cfg(feature = "experimental-ssm")]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ActuatorReceipt<const A: usize> {
    pub epoch: u64,
    pub seq: u64,
    pub action: [crate::reflex_ssm::FixedQ16; A],
    pub tripped: bool,
    pub trip_kind: Option<crate::reflex_ssm::TripKind>,
}

#[cfg(feature = "experimental-ssm")]
pub fn guarded_epoch_step<const S: usize, const I: usize, const A: usize>(
    gate: GateInput,
    epoch_state: &mut EpochState,
    next_epoch: u64,
    next_seq: u64,
    wall_s: i64,
    ssm: &crate::reflex_ssm::DeterministicSsm<S, I, A>,
    ssm_state: &mut [crate::reflex_ssm::FixedQ16; S],
    sensor_input: &[crate::reflex_ssm::FixedQ16; I],
    proposed_external_action: Option<&[crate::reflex_ssm::FixedQ16; A]>,
    safe_harbor_action: [crate::reflex_ssm::FixedQ16; A],
) -> Result<ActuatorReceipt<A>, GuardedStepError> {
    match evaluate_gate(gate) {
        Decision::Revoke => return Err(GuardedStepError::GateRevoked),
        Decision::Stop => return Err(GuardedStepError::GateStopped),
        Decision::Proceed => {}
    }

    let mut candidate_epoch = *epoch_state;
    check_monotonic_epoch(&mut candidate_epoch, next_epoch, next_seq, wall_s)
        .map_err(GuardedStepError::Epoch)?;

    let mut candidate_ssm_state = *ssm_state;
    let verdict = ssm.step(
        &mut candidate_ssm_state,
        sensor_input,
        proposed_external_action,
        safe_harbor_action,
    );

    match verdict {
        crate::reflex_ssm::GuardVerdict::Approved(action) => {
            *epoch_state = candidate_epoch;
            *ssm_state = candidate_ssm_state;
            Ok(ActuatorReceipt {
                epoch: candidate_epoch.epoch,
                seq: candidate_epoch.seq,
                action,
                tripped: false,
                trip_kind: None,
            })
        }
        crate::reflex_ssm::GuardVerdict::InvariantTrip { kind, fallback, .. } => {
            Ok(ActuatorReceipt {
                epoch: candidate_epoch.epoch,
                seq: candidate_epoch.seq,
                action: fallback,
                tripped: true,
                trip_kind: Some(kind),
            })
        }
    }
}

pub mod keystone;
