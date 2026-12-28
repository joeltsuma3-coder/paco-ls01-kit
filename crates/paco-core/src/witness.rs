/// Result of cross-checking host claimed energy against independent bare-metal ADC measurements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WitnessVerdict {
    CoSignApproved { approved_duty_pct: u8 },
    VetoPhysicalContradiction,
    VetoCausalTimeout,
    VetoHardwareLatchTripped,
}

/// Independent physical measurements sampled directly by the bare-metal witness MCU's ADC.
#[derive(Debug, Clone, Copy)]
pub struct WitnessAdcSample {
    pub measured_bus_mv: u32,
    pub measured_current_ma: u32,
    pub integration_window_ms: u32,
    pub rtt_elapsed_us: u32,
}

/// Claim sent by the host application processor (Die A) to the bare-metal witness (Die B).
#[derive(Debug, Clone, Copy)]
pub struct HostExecutionClaim {
    pub seq: u64,
    pub claimed_power_mw: u32,
    pub requested_duty_pct: u8,
    pub host_key_share: [u8; 32],
    pub body_hash: [u8; 32],
}

/// Bare-metal Physical Witness & Fail-Safe Actuator Controller (Die B).
pub struct PacoPhysicalWitness {
    witness_key_share: [u8; 32],
    max_rtt_us: u32,
    energy_tolerance_mwh_bps: u32,
    fault_latched: bool,
    safe_duty_clamp_pct: u8,
}

impl PacoPhysicalWitness {
    pub const fn new(
        witness_key_share: [u8; 32],
        max_rtt_us: u32,
        energy_tolerance_mwh_bps: u32,
    ) -> Self {
        Self {
            witness_key_share,
            max_rtt_us,
            energy_tolerance_mwh_bps,
            fault_latched: false,
            safe_duty_clamp_pct: 0,
        }
    }

    pub fn evaluate_and_cosign(
        &mut self,
        claim: &HostExecutionClaim,
        adc: &WitnessAdcSample,
        ephemeral_key_out: &mut [u8; 32],
    ) -> WitnessVerdict {
        if self.fault_latched {
            self.zeroize_key(ephemeral_key_out);
            return WitnessVerdict::VetoHardwareLatchTripped;
        }

        if adc.rtt_elapsed_us > self.max_rtt_us {
            self.trip_failsafe(ephemeral_key_out);
            return WitnessVerdict::VetoCausalTimeout;
        }

        let measured_power_mw =
            (adc.measured_bus_mv as u64 * adc.measured_current_ma as u64) / 1000;
        let claimed_power_mw = claim.claimed_power_mw as u64;

        let diff_mw = measured_power_mw.abs_diff(claimed_power_mw);
        let max_allowed_diff =
            (measured_power_mw.max(1) * self.energy_tolerance_mwh_bps as u64) / 10_000;

        if diff_mw > max_allowed_diff {
            self.trip_failsafe(ephemeral_key_out);
            return WitnessVerdict::VetoPhysicalContradiction;
        }

        for i in 0..32 {
            ephemeral_key_out[i] = claim.host_key_share[i] ^ self.witness_key_share[i];
        }

        self.safe_duty_clamp_pct = claim.requested_duty_pct;

        WitnessVerdict::CoSignApproved {
            approved_duty_pct: claim.requested_duty_pct,
        }
    }

    pub fn trip_failsafe(&mut self, ephemeral_key_out: &mut [u8; 32]) {
        self.fault_latched = true;
        self.safe_duty_clamp_pct = 0;
        self.zeroize_key(ephemeral_key_out);
    }

    #[inline(never)]
    pub fn zeroize_key(&self, buf: &mut [u8; 32]) {
        buf.fill(0);
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
    }

    pub const fn current_actuator_duty(&self) -> u8 {
        if self.fault_latched {
            0
        } else {
            self.safe_duty_clamp_pct
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_claim() -> HostExecutionClaim {
        HostExecutionClaim {
            seq: 1,
            claimed_power_mw: 10_000,
            requested_duty_pct: 50,
            host_key_share: [0x11; 32],
            body_hash: [0x22; 32],
        }
    }

    fn sample_adc() -> WitnessAdcSample {
        WitnessAdcSample {
            measured_bus_mv: 5_000,
            measured_current_ma: 2_000, // 10_000 mW
            integration_window_ms: 10,
            rtt_elapsed_us: 250,
        }
    }

    #[test]
    fn approves_matching_energy_and_reconstructs_key() {
        let mut witness = PacoPhysicalWitness::new([0x33; 32], 1_000, 500);
        let mut key = [0xAA; 32];
        let verdict = witness.evaluate_and_cosign(&sample_claim(), &sample_adc(), &mut key);
        assert_eq!(verdict, WitnessVerdict::CoSignApproved { approved_duty_pct: 50 });
        assert_eq!(witness.current_actuator_duty(), 50);
        assert_eq!(key, [0x22; 32]);
    }

    #[test]
    fn vetoes_and_latches_on_energy_contradiction() {
        let mut witness = PacoPhysicalWitness::new([0x33; 32], 1_000, 500);
        let mut key = [0xAA; 32];
        let mut adc = sample_adc();
        adc.measured_current_ma = 500; // 2_500 mW vs 10_000 mW claimed
        assert_eq!(
            witness.evaluate_and_cosign(&sample_claim(), &adc, &mut key),
            WitnessVerdict::VetoPhysicalContradiction
        );
        assert_eq!(key, [0; 32]);
        assert_eq!(witness.current_actuator_duty(), 0);
        assert_eq!(
            witness.evaluate_and_cosign(&sample_claim(), &sample_adc(), &mut key),
            WitnessVerdict::VetoHardwareLatchTripped
        );
    }

    #[test]
    fn vetoes_causal_timeout() {
        let mut witness = PacoPhysicalWitness::new([0x33; 32], 500, 500);
        let mut key = [0xAA; 32];
        let mut adc = sample_adc();
        adc.rtt_elapsed_us = 900;
        assert_eq!(
            witness.evaluate_and_cosign(&sample_claim(), &adc, &mut key),
            WitnessVerdict::VetoCausalTimeout
        );
        assert_eq!(witness.current_actuator_duty(), 0);
    }
}
