#![no_std]
#![forbid(unsafe_code)]

pub mod pds;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VetoReason {
    CausalRttExceeded,
    EnergyContradiction,
    InvalidFrame,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WitnessInput {
    pub seq: u64,
    pub rtt_ns: u64,
    pub max_rtt_ns: u64,
    pub delta_energy_mj: i64,
    pub max_energy_mj: i64,
    pub frame_digest: [u8; 32],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActuationToken {
    pub seq: u64,
    pub approval_digest: [u8; 32],
}

pub mod paco_rnd_pd {
    use super::WitnessInput;

    pub struct State {
        pub next_seq: u64,

    }

    impl State {
        pub const fn new() -> Self {
            Self { next_seq: 1 }
        }

        pub fn stage_candidate(
            &mut self,
            rtt_ns: u64,
            max_rtt_ns: u64,
            delta_energy_mj: i64,
            max_energy_mj: i64,
            frame_digest: [u8; 32],
        ) -> WitnessInput {
            let seq = self.next_seq;
            self.next_seq = self.next_seq.saturating_add(1);
            WitnessInput {
                seq,
                rtt_ns,
                max_rtt_ns,
                delta_energy_mj,
                max_energy_mj,
                frame_digest,
            }
        }
    }

    impl core::default::Default for State {
        fn default() -> Self {
            Self::new()
        }
    }
}


pub mod paco_core_pd {
    use super::{ActuationToken, VetoReason, WitnessInput};

    pub fn verify_and_issue(input: &WitnessInput) -> Result<ActuationToken, VetoReason> {
        if input.frame_digest == [0u8; 32] {
            return Err(VetoReason::InvalidFrame);
        }
        if input.rtt_ns > input.max_rtt_ns {
            return Err(VetoReason::CausalRttExceeded);
        }
        if input.delta_energy_mj.unsigned_abs() > input.max_energy_mj.unsigned_abs() {
            return Err(VetoReason::EnergyContradiction);
        }

        let mut approval_digest = input.frame_digest;
        let seq_bytes = input.seq.to_le_bytes();
        let mut i = 0;
        while i < 8 {
            approval_digest[i] ^= seq_bytes[i];
            i += 1;
        }

        Ok(ActuationToken {
            seq: input.seq,
            approval_digest,
        })
    }
}

pub mod actuator_pd {
    use super::ActuationToken;

    pub struct State {
        pub last_applied_seq: u64,
        pub applied_count: u64,

    }

    impl State {
        pub const fn new() -> Self {
            Self {
                last_applied_seq: 0,
                applied_count: 0,
            }
        }

        pub fn apply(&mut self, token: ActuationToken) -> bool {
            if token.seq <= self.last_applied_seq {
                return false;
            }
            self.last_applied_seq = token.seq;
            self.applied_count = self.applied_count.saturating_add(1);
            true
        }
    }

    impl core::default::Default for State {
        fn default() -> Self {
            Self::new()
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn veto_on_causal_rtt_and_energy_then_pass() {
        let mut rnd = paco_rnd_pd::State::new();
        let mut act = actuator_pd::State::new();
        let digest = [0x5Au8; 32];

        let bad_rtt = rnd.stage_candidate(2_500, 1_000, 10, 50, digest);
        assert_eq!(
            paco_core_pd::verify_and_issue(&bad_rtt),
            Err(VetoReason::CausalRttExceeded)
        );

        let bad_energy = rnd.stage_candidate(500, 1_000, 120, 50, digest);
        assert_eq!(
            paco_core_pd::verify_and_issue(&bad_energy),
            Err(VetoReason::EnergyContradiction)
        );

        let good = rnd.stage_candidate(400, 1_000, 20, 50, digest);
        let token = paco_core_pd::verify_and_issue(&good).expect("valid witness");
        assert!(act.apply(token));
        assert!(!act.apply(token)); // replay rejected
    }
}
