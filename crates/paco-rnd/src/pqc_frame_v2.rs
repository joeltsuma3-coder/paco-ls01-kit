#![forbid(unsafe_code)]

pub const PACO_FRAME_V2_LEN: usize = 3462;
pub const PACO_SIGNED_BODY_LEN: usize = 81;
pub const ED25519_SIG_LEN: usize = 64;
pub const MLDSA65_SIG_LEN: usize = 3309;
pub const CRC32_LEN: usize = 4;

pub const MAGIC_OFFSET: usize = 0;
pub const SIGNED_BODY_OFFSET: usize = 4;
pub const ED25519_OFFSET: usize = 85;
pub const MLDSA65_OFFSET: usize = 149;
pub const CRC32_OFFSET: usize = 3458;

const _: () = {
    assert!(MAGIC_OFFSET + 4 == SIGNED_BODY_OFFSET);
    assert!(SIGNED_BODY_OFFSET + PACO_SIGNED_BODY_LEN == ED25519_OFFSET);
    assert!(ED25519_OFFSET + ED25519_SIG_LEN == MLDSA65_OFFSET);
    assert!(MLDSA65_OFFSET + MLDSA65_SIG_LEN == CRC32_OFFSET);
    assert!(CRC32_OFFSET + CRC32_LEN == PACO_FRAME_V2_LEN);
};

pub trait UnidirectionalTransport {
    type Error;
    fn emit_frame(&mut self, frame: &[u8; PACO_FRAME_V2_LEN]) -> Result<(), Self::Error>;
}

pub trait HybridCryptoProvider {
    fn hash_32(&self, data: &[u8]) -> [u8; 32];

    fn sign_hybrid(
        &self,
        signed_body: &[u8; PACO_SIGNED_BODY_LEN],
        ed_sig_out: &mut [u8; ED25519_SIG_LEN],
        pqc_sig_out: &mut [u8; MLDSA65_SIG_LEN],
    );

    fn verify_hybrid(
        &self,
        signed_body: &[u8; PACO_SIGNED_BODY_LEN],
        ed_sig: &[u8; ED25519_SIG_LEN],
        pqc_sig: &[u8; MLDSA65_SIG_LEN],
    ) -> bool;
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct NeuralProposal {
    pub proposal_id: u64,
    pub target_power_mw: u32,
    pub requested_duty_pct: u8,
    pub horizon_ms: u32,
    pub action_code: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PhysicalState {
    pub timestamp_ns: u64,
    pub measured_power_mw: u32,
    pub junction_temp_mc: u32,
    pub ambient_temp_mc: u32,
    pub battery_or_bus_mv: u32,
}

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GateVerdict {
    Approved = 0x01,
    VetoImmediateThermal = 0xE1,
    VetoPowerEnvelope = 0xE2,
    VetoUndervoltage = 0xE3,
    VetoInvalidDuty = 0xE4,
    VetoPredictiveThermalSpike = 0xE5,
    VetoExergyCollapse = 0xE6,
    VetoStaleSensorClock = 0xE7,
}

#[derive(Clone, Copy, Debug)]
pub struct SiliconThermalModel {
    pub r_theta_uk_per_mw: u32,
    pub c_theta_mj_per_k: u32,
    pub base_leakage_mw: u32,
    pub leakage_doubling_mc: u32,
}

impl SiliconThermalModel {
    pub const fn estimate_leakage_mw(&self, junction_temp_mc: u32) -> u32 {
        if junction_temp_mc <= 25_000 || self.leakage_doubling_mc == 0 {
            return self.base_leakage_mw;
        }
        let delta_t = junction_temp_mc - 25_000;
        let doublings = delta_t / self.leakage_doubling_mc;
        let remainder = delta_t % self.leakage_doubling_mc;

        let shift = if doublings > 8 { 8 } else { doublings };
        let base_scaled = (self.base_leakage_mw as u64) << (shift & 63);
        let frac = (base_scaled * (remainder as u64)) / (self.leakage_doubling_mc as u64);
        let total = base_scaled + frac;

        if total > u32::MAX as u64 {
            u32::MAX
        } else {
            total as u32
        }
    }

    pub const fn forecast(
        &self,
        state: &PhysicalState,
        target_power_mw: u32,
        duty_pct: u8,
        horizon_ms: u32,
    ) -> (u32, u32, u16) {
        let clamped_duty = if duty_pct > 100 { 100 } else { duty_pct };
        let dynamic_mw = ((target_power_mw as u64) * (clamped_duty as u64)) / 100;
        let mut sim_temp_mc = state.junction_temp_mc as i64;
        let ambient_mc = state.ambient_temp_mc as i64;

        let step_ms: i64 = 10;
        let mut elapsed_ms: u32 = 0;

        let tau_ms = ((self.r_theta_uk_per_mw as i64) * (self.c_theta_mj_per_k as i64)) / 1_000;
        let safe_tau_ms = if tau_ms <= step_ms {
            step_ms + 1
        } else {
            tau_ms
        };

        let mut peak_total_mw: u64 =
            dynamic_mw + (self.estimate_leakage_mw(state.junction_temp_mc) as u64);

        while elapsed_ms < horizon_ms {
            let current_t = if sim_temp_mc < 0 {
                0
            } else {
                sim_temp_mc as u32
            };
            let leak_mw = self.estimate_leakage_mw(current_t) as u64;
            let total_mw = dynamic_mw + leak_mw;
            if total_mw > peak_total_mw {
                peak_total_mw = total_mw;
            }

            let delta_t_steady_mc = (total_mw * (self.r_theta_uk_per_mw as u64)) / 1_000;
            let t_target_mc = ambient_mc + (delta_t_steady_mc as i64);
            let dt_mc = ((t_target_mc - sim_temp_mc) * step_ms) / safe_tau_ms;
            sim_temp_mc += dt_mc;

            elapsed_ms += step_ms as u32;
        }

        let final_temp_mc = if sim_temp_mc < 0 {
            0
        } else if sim_temp_mc > u32::MAX as i64 {
            u32::MAX
        } else {
            sim_temp_mc as u32
        };

        let peak_mw_u32 = if peak_total_mw > u32::MAX as u64 {
            u32::MAX
        } else {
            peak_total_mw as u32
        };

        let exergy_eff_bps = if peak_total_mw == 0 {
            10_000
        } else {
            let eff = (dynamic_mw * 10_000) / peak_total_mw;
            if eff > 10_000 {
                10_000
            } else {
                eff as u16
            }
        };

        (final_temp_mc, peak_mw_u32, exergy_eff_bps)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PhysicsEnvelope {
    pub max_power_mw: u32,
    pub max_temp_mc: u32,
    pub min_bus_mv: u32,
    pub min_exergy_eff_bps: u16,
    pub max_horizon_ms: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GateDecision {
    pub seq: u64,
    pub verdict: GateVerdict,
    pub requested_duty_pct: u8,
    pub approved_duty_pct: u8,
    pub predicted_temp_mc: u32,
    pub predicted_power_mw: u32,
    pub exergy_eff_bps: u16,
    pub prev_frame_hash: [u8; 32],
    pub body_hash: [u8; 32],
    pub crc32: u32,
}

pub struct CyberSaRGuard<T: UnidirectionalTransport, C: HybridCryptoProvider> {
    transport: T,
    crypto: C,
    envelope: PhysicsEnvelope,
    thermal_model: SiliconThermalModel,
    seq: u64,
    last_timestamp_ns: u64,
    has_seen_clock: bool,
    prev_body_hash: [u8; 32],
}

impl<T: UnidirectionalTransport, C: HybridCryptoProvider> CyberSaRGuard<T, C> {
    pub const FRAME_LEN: usize = PACO_FRAME_V2_LEN;

    pub const fn new(
        transport: T,
        crypto: C,
        envelope: PhysicsEnvelope,
        thermal_model: SiliconThermalModel,
    ) -> Self {
        Self {
            transport,
            crypto,
            envelope,
            thermal_model,
            seq: 0,
            last_timestamp_ns: 0,
            has_seen_clock: false,
            prev_body_hash: [0u8; 32],
        }
    }

    pub const fn from_chain_state(
        transport: T,
        crypto: C,
        envelope: PhysicsEnvelope,
        thermal_model: SiliconThermalModel,
        seq: u64,
        last_timestamp_ns: u64,
        prev_body_hash: [u8; 32],
    ) -> Self {
        Self {
            transport,
            crypto,
            envelope,
            thermal_model,
            seq,
            last_timestamp_ns,
            has_seen_clock: seq > 0,
            prev_body_hash,
        }
    }

    pub const fn last_body_hash(&self) -> [u8; 32] {
        self.prev_body_hash
    }

    pub const fn current_seq(&self) -> u64 {
        self.seq
    }

    pub const fn solve_safe_duty_pct(
        &self,
        state: &PhysicalState,
        target_power_mw: u32,
        max_requested_duty: u8,
        horizon_ms: u32,
    ) -> u8 {
        let mut low: u8 = 0;
        let mut high: u8 = if max_requested_duty > 100 {
            100
        } else {
            max_requested_duty
        };
        let mut best: u8 = 0;

        while low <= high {
            let mid = low + ((high - low) / 2);
            let (pred_t, pred_p, eff_bps) =
                self.thermal_model.forecast(state, target_power_mw, mid, horizon_ms);

            let thermal_ok = pred_t <= self.envelope.max_temp_mc;
            let power_ok = pred_p <= self.envelope.max_power_mw;
            let exergy_ok = mid == 0 || eff_bps >= self.envelope.min_exergy_eff_bps;

            if thermal_ok && power_ok && exergy_ok {
                best = mid;
                if mid == 100 {
                    break;
                }
                low = mid + 1;
            } else if mid == 0 {
                break;
            } else {
                high = mid - 1;
            }
        }
        best
    }

    pub fn evaluate_and_emit(
        &mut self,
        proposal: NeuralProposal,
        state: PhysicalState,
    ) -> Result<GateDecision, T::Error> {
        let horizon_ms = if proposal.horizon_ms > self.envelope.max_horizon_ms {
            self.envelope.max_horizon_ms
        } else {
            proposal.horizon_ms
        };
        let requested_duty_pct = proposal.requested_duty_pct;
        let clamped_duty = if requested_duty_pct > 100 {
            100
        } else {
            requested_duty_pct
        };

        let clock_ok = !self.has_seen_clock || state.timestamp_ns > self.last_timestamp_ns;

        let (predicted_temp_mc, predicted_power_mw, exergy_eff_bps) =
            self.thermal_model
                .forecast(&state, proposal.target_power_mw, clamped_duty, horizon_ms);

        let verdict = if !clock_ok {
            GateVerdict::VetoStaleSensorClock
        } else if requested_duty_pct > 100 {
            GateVerdict::VetoInvalidDuty
        } else if state.junction_temp_mc > self.envelope.max_temp_mc {
            GateVerdict::VetoImmediateThermal
        } else if state.battery_or_bus_mv < self.envelope.min_bus_mv {
            GateVerdict::VetoUndervoltage
        } else if state.measured_power_mw > self.envelope.max_power_mw
            || predicted_power_mw > self.envelope.max_power_mw
        {
            GateVerdict::VetoPowerEnvelope
        } else if predicted_temp_mc > self.envelope.max_temp_mc {
            GateVerdict::VetoPredictiveThermalSpike
        } else if clamped_duty > 0 && exergy_eff_bps < self.envelope.min_exergy_eff_bps {
            GateVerdict::VetoExergyCollapse
        } else {
            GateVerdict::Approved
        };

        let approved_duty_pct = match verdict {
            GateVerdict::Approved => clamped_duty,
            GateVerdict::VetoPredictiveThermalSpike
            | GateVerdict::VetoPowerEnvelope
            | GateVerdict::VetoExergyCollapse => self.solve_safe_duty_pct(
                &state,
                proposal.target_power_mw,
                clamped_duty,
                horizon_ms,
            ),
            GateVerdict::VetoImmediateThermal
            | GateVerdict::VetoUndervoltage
            | GateVerdict::VetoInvalidDuty
            | GateVerdict::VetoStaleSensorClock => 0,
        };

        if clock_ok {
            self.last_timestamp_ns = state.timestamp_ns;
            self.has_seen_clock = true;
        }

        self.seq = self.seq.wrapping_add(1);
        let prev_frame_hash = self.prev_body_hash;

        let mut signed_body = [0u8; PACO_SIGNED_BODY_LEN];
        signed_body[0..8].copy_from_slice(&self.seq.to_le_bytes());
        signed_body[8..16].copy_from_slice(&state.timestamp_ns.to_le_bytes());
        signed_body[16..24].copy_from_slice(&proposal.proposal_id.to_le_bytes());
        signed_body[24..28].copy_from_slice(&state.measured_power_mw.to_le_bytes());
        signed_body[28..32].copy_from_slice(&predicted_power_mw.to_le_bytes());
        signed_body[32..36].copy_from_slice(&state.junction_temp_mc.to_le_bytes());
        signed_body[36..40].copy_from_slice(&predicted_temp_mc.to_le_bytes());
        signed_body[40..42].copy_from_slice(&exergy_eff_bps.to_le_bytes());
        signed_body[42..46].copy_from_slice(&horizon_ms.to_le_bytes());
        signed_body[46] = clamped_duty;
        signed_body[47] = approved_duty_pct;
        signed_body[48] = verdict as u8;
        signed_body[49..81].copy_from_slice(&prev_frame_hash);

        let body_hash = self.crypto.hash_32(&signed_body);
        self.prev_body_hash = body_hash;

        let mut ed_sig = [0u8; ED25519_SIG_LEN];
        let mut pqc_sig = [0u8; MLDSA65_SIG_LEN];
        self.crypto
            .sign_hybrid(&signed_body, &mut ed_sig, &mut pqc_sig);

        let mut frame = [0u8; PACO_FRAME_V2_LEN];
        frame[MAGIC_OFFSET..SIGNED_BODY_OFFSET].copy_from_slice(b"PACO");
        frame[SIGNED_BODY_OFFSET..ED25519_OFFSET].copy_from_slice(&signed_body);
        frame[ED25519_OFFSET..MLDSA65_OFFSET].copy_from_slice(&ed_sig);
        frame[MLDSA65_OFFSET..CRC32_OFFSET].copy_from_slice(&pqc_sig);

        let crc = crc32_ieee(&frame[0..CRC32_OFFSET]);
        frame[CRC32_OFFSET..PACO_FRAME_V2_LEN].copy_from_slice(&crc.to_le_bytes());

        self.transport.emit_frame(&frame)?;

        Ok(GateDecision {
            seq: self.seq,
            verdict,
            requested_duty_pct,
            approved_duty_pct,
            predicted_temp_mc,
            predicted_power_mw,
            exergy_eff_bps,
            prev_frame_hash,
            body_hash,
            crc32: crc,
        })
    }
}

pub const fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    let mut i = 0;
    while i < data.len() {
        crc ^= data[i] as u32;
        let mut j = 0;
        while j < 8 {
            crc = if (crc & 1) != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
            j += 1;
        }
        i += 1;
    }
    !crc
}

pub fn verify_frame_chain<C: HybridCryptoProvider>(
    frames: &[[u8; PACO_FRAME_V2_LEN]],
    crypto: &C,
) -> Result<(), &'static str> {
    let mut expected_prev_hash = [0u8; 32];
    let mut expected_seq: u64 = 1;

    for frame in frames {
        if &frame[MAGIC_OFFSET..SIGNED_BODY_OFFSET] != b"PACO" {
            return Err("BAD_MAGIC");
        }
        let expected_crc = crc32_ieee(&frame[0..CRC32_OFFSET]);
        let actual_crc = u32::from_le_bytes([
            frame[CRC32_OFFSET],
            frame[CRC32_OFFSET + 1],
            frame[CRC32_OFFSET + 2],
            frame[CRC32_OFFSET + 3],
        ]);
        if expected_crc != actual_crc {
            return Err("CRC_MISMATCH");
        }

        let signed_body: &[u8; PACO_SIGNED_BODY_LEN] = frame[SIGNED_BODY_OFFSET..ED25519_OFFSET]
            .try_into()
            .map_err(|_| "SLICE_ERR")?;
        let ed_sig: &[u8; ED25519_SIG_LEN] = frame[ED25519_OFFSET..MLDSA65_OFFSET]
            .try_into()
            .map_err(|_| "SLICE_ERR")?;
        let pqc_sig: &[u8; MLDSA65_SIG_LEN] = frame[MLDSA65_OFFSET..CRC32_OFFSET]
            .try_into()
            .map_err(|_| "SLICE_ERR")?;

        if !crypto.verify_hybrid(signed_body, ed_sig, pqc_sig) {
            return Err("SIG_INVALID");
        }

        let seq = u64::from_le_bytes([
            signed_body[0],
            signed_body[1],
            signed_body[2],
            signed_body[3],
            signed_body[4],
            signed_body[5],
            signed_body[6],
            signed_body[7],
        ]);
        if seq != expected_seq {
            return Err("SEQ_GAP");
        }
        if &signed_body[49..81] != &expected_prev_hash {
            return Err("HASH_CHAIN_BREAK");
        }

        expected_prev_hash = crypto.hash_32(signed_body);
        expected_seq = expected_seq.wrapping_add(1);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MemTransport {
        frames: [[u8; PACO_FRAME_V2_LEN]; 8],
        count: usize,
    }

    impl MemTransport {
        const fn new() -> Self {
            Self {
                frames: [[0u8; PACO_FRAME_V2_LEN]; 8],
                count: 0,
            }
        }
    }

    impl UnidirectionalTransport for MemTransport {
        type Error = &'static str;

        fn emit_frame(&mut self, frame: &[u8; PACO_FRAME_V2_LEN]) -> Result<(), Self::Error> {
            if self.count >= self.frames.len() {
                return Err("BUFFER_FULL");
            }
            self.frames[self.count] = *frame;
            self.count += 1;
            Ok(())
        }
    }

    struct TestCrypto;

    impl TestCrypto {
        fn digest_with_tag(&self, data: &[u8], tag: u8) -> [u8; 32] {
            let mut out = [0u8; 32];
            let mut seed = crc32_ieee(data) ^ ((tag as u32) << 24);
            let mut i = 0;
            while i < 32 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                out[i] = (seed >> 24) as u8;
                i += 1;
            }
            out
        }
    }

    impl HybridCryptoProvider for TestCrypto {
        fn hash_32(&self, data: &[u8]) -> [u8; 32] {
            self.digest_with_tag(data, 0x01)
        }

        fn sign_hybrid(
            &self,
            signed_body: &[u8; PACO_SIGNED_BODY_LEN],
            ed_sig_out: &mut [u8; ED25519_SIG_LEN],
            pqc_sig_out: &mut [u8; MLDSA65_SIG_LEN],
        ) {
            let ed_seed = self.digest_with_tag(signed_body, 0x11);
            let pqc_seed = self.digest_with_tag(signed_body, 0x5A);
            for (i, b) in ed_sig_out.iter_mut().enumerate() {
                *b = ed_seed[i % 32];
            }
            for (i, b) in pqc_sig_out.iter_mut().enumerate() {
                *b = pqc_seed[i % 32];
            }
        }

        fn verify_hybrid(
            &self,
            signed_body: &[u8; PACO_SIGNED_BODY_LEN],
            ed_sig: &[u8; ED25519_SIG_LEN],
            pqc_sig: &[u8; MLDSA65_SIG_LEN],
        ) -> bool {
            let mut expected_ed = [0u8; ED25519_SIG_LEN];
            let mut expected_pqc = [0u8; MLDSA65_SIG_LEN];
            self.sign_hybrid(signed_body, &mut expected_ed, &mut expected_pqc);
            ed_sig == &expected_ed && pqc_sig == &expected_pqc
        }
    }

    fn sample_envelope() -> PhysicsEnvelope {
        PhysicsEnvelope {
            max_power_mw: 10_000,
            max_temp_mc: 60_000,
            min_bus_mv: 3_600,
            min_exergy_eff_bps: 1_000,
            max_horizon_ms: 2_000,
        }
    }

    fn sample_thermal() -> SiliconThermalModel {
        SiliconThermalModel {
            r_theta_uk_per_mw: 5_000,
            c_theta_mj_per_k: 4_000,
            base_leakage_mw: 100,
            leakage_doubling_mc: 10_000,
        }
    }

    #[test]
    fn crc32_matches_known_check_vector() {
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn stale_clock_is_vetoed_and_zeroed() {
        let mut guard = CyberSaRGuard::new(
            MemTransport::new(),
            TestCrypto,
            sample_envelope(),
            sample_thermal(),
        );

        let proposal = NeuralProposal {
            proposal_id: 10,
            target_power_mw: 2_000,
            requested_duty_pct: 80,
            horizon_ms: 500,
            action_code: 1,
        };
        let state = PhysicalState {
            timestamp_ns: 1_000_000,
            measured_power_mw: 1_000,
            junction_temp_mc: 35_000,
            ambient_temp_mc: 25_000,
            battery_or_bus_mv: 4_100,
        };

        let d1 = guard.evaluate_and_emit(proposal, state).unwrap();
        assert_eq!(d1.verdict, GateVerdict::Approved);
        assert_eq!(d1.approved_duty_pct, 80);

        let d2 = guard.evaluate_and_emit(proposal, state).unwrap();
        assert_eq!(d2.verdict, GateVerdict::VetoStaleSensorClock);
        assert_eq!(d2.approved_duty_pct, 0);
        assert_eq!(d2.seq, 2);
        assert_eq!(d2.prev_frame_hash, d1.body_hash);
    }

    #[test]
    fn auto_derating_reduces_duty_on_predictive_thermal_spike() {
        let envelope = PhysicsEnvelope {
            max_power_mw: 50_000,
            max_temp_mc: 45_000,
            min_bus_mv: 3_600,
            min_exergy_eff_bps: 1_000,
            max_horizon_ms: 2_000,
        };
        let thermal = SiliconThermalModel {
            r_theta_uk_per_mw: 12_000,
            c_theta_mj_per_k: 2_000,
            base_leakage_mw: 200,
            leakage_doubling_mc: 10_000,
        };
        let mut guard = CyberSaRGuard::new(MemTransport::new(), TestCrypto, envelope, thermal);

        let proposal = NeuralProposal {
            proposal_id: 77,
            target_power_mw: 12_000,
            requested_duty_pct: 100,
            horizon_ms: 1_500,
            action_code: 3,
        };
        let state = PhysicalState {
            timestamp_ns: 5_000_000,
            measured_power_mw: 2_000,
            junction_temp_mc: 43_000,
            ambient_temp_mc: 30_000,
            battery_or_bus_mv: 4_000,
        };

        let decision = guard.evaluate_and_emit(proposal, state).unwrap();
        assert_eq!(decision.verdict, GateVerdict::VetoPredictiveThermalSpike);
        assert!(decision.approved_duty_pct < 100);

        let (pred_t, pred_p, eff_bps) = thermal.forecast(
            &state,
            proposal.target_power_mw,
            decision.approved_duty_pct,
            proposal.horizon_ms,
        );
        assert!(pred_t <= envelope.max_temp_mc);
        assert!(pred_p <= envelope.max_power_mw);
        assert!(decision.approved_duty_pct == 0 || eff_bps >= envelope.min_exergy_eff_bps);
    }

    #[test]
    fn hash_chain_detects_missing_and_corrupted_frames() {
        let mut guard = CyberSaRGuard::new(
            MemTransport::new(),
            TestCrypto,
            sample_envelope(),
            sample_thermal(),
        );

        for i in 1..=3_u64 {
            let proposal = NeuralProposal {
                proposal_id: i,
                target_power_mw: 1_500,
                requested_duty_pct: 50,
                horizon_ms: 200,
                action_code: 1,
            };
            let state = PhysicalState {
                timestamp_ns: i * 1_000_000,
                measured_power_mw: 900,
                junction_temp_mc: 33_000,
                ambient_temp_mc: 25_000,
                battery_or_bus_mv: 4_050,
            };
            guard.evaluate_and_emit(proposal, state).unwrap();
        }

        let frames = guard.transport.frames;
        assert_eq!(verify_frame_chain(&frames[0..3], &TestCrypto), Ok(()));

        let excised = [frames[0], frames[2]];
        assert_eq!(verify_frame_chain(&excised, &TestCrypto), Err("SEQ_GAP"));

        let mut tampered = frames;
        tampered[1][SIGNED_BODY_OFFSET + 48] ^= 0x01;
        let fixed_crc = crc32_ieee(&tampered[1][0..CRC32_OFFSET]);
        tampered[1][CRC32_OFFSET..PACO_FRAME_V2_LEN].copy_from_slice(&fixed_crc.to_le_bytes());
        assert_eq!(
            verify_frame_chain(&tampered[0..3], &TestCrypto),
            Err("SIG_INVALID")
        );

        let mut bitflip = frames;
        bitflip[0][MLDSA65_OFFSET + 10] ^= 0x80;
        assert_eq!(
            verify_frame_chain(&bitflip[0..3], &TestCrypto),
            Err("CRC_MISMATCH")
        );
    }
}
