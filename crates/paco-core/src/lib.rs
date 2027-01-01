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
