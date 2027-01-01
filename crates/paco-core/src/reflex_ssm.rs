#![forbid(unsafe_code)]

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(transparent)]
pub struct FixedQ16(pub i32);

impl FixedQ16 {
    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self(1 << 16);
    pub const BAND_15_PCT: Self = Self(0x2666);

    #[inline]
    pub const fn from_i32_sat(v: i32) -> Self {
        Self(v.saturating_mul(Self::ONE.0))
    }

    #[inline]
    pub const fn mul_sat(self, rhs: Self) -> Self {
        let wide = (self.0 as i64).saturating_mul(rhs.0 as i64);
        let shifted = wide >> 16;
        if shifted > i32::MAX as i64 {
            Self(i32::MAX)
        } else if shifted < i32::MIN as i64 {
            Self(i32::MIN)
        } else {
            Self(shifted as i32)
        }
    }

    #[inline]
    pub const fn add_sat(self, rhs: Self) -> Self {
        Self(self.0.saturating_add(rhs.0))
    }

    #[inline]
    pub const fn sub_sat(self, rhs: Self) -> Self {
        Self(self.0.saturating_sub(rhs.0))
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PhysicsEnvelope<const S: usize> {
    pub min_state: [FixedQ16; S],
    pub max_state: [FixedQ16; S],
    pub max_delta_per_tick: [FixedQ16; S],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DeterministicSsm<const S: usize, const I: usize, const A: usize> {
    pub a_matrix: [[FixedQ16; S]; S],
    pub b_matrix: [[FixedQ16; I]; S],
    pub k_policy: [[FixedQ16; S]; A],
    pub envelope: PhysicsEnvelope<S>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TripKind {
    StateEnvelope,
    StateDelta,
    ExternalActionBand,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GuardVerdict<const A: usize> {
    Approved([FixedQ16; A]),
    InvariantTrip {
        kind: TripKind,
        axis: usize,
        fallback: [FixedQ16; A],
    },
}

impl<const S: usize, const I: usize, const A: usize> DeterministicSsm<S, I, A> {
    pub fn step(
        &self,
        current_state: &mut [FixedQ16; S],
        sensor_input: &[FixedQ16; I],
        proposed_external_action: Option<&[FixedQ16; A]>,
        safe_harbor_action: [FixedQ16; A],
    ) -> GuardVerdict<A> {
        let mut next_state = [FixedQ16::ZERO; S];

        for row in 0..S {
            let mut acc = FixedQ16::ZERO;
            for col in 0..S {
                acc = acc.add_sat(self.a_matrix[row][col].mul_sat(current_state[col]));
            }
            for col in 0..I {
                acc = acc.add_sat(self.b_matrix[row][col].mul_sat(sensor_input[col]));
            }

            if acc < self.envelope.min_state[row] || acc > self.envelope.max_state[row] {
                return GuardVerdict::InvariantTrip {
                    kind: TripKind::StateEnvelope,
                    axis: row,
                    fallback: safe_harbor_action,
                };
            }

            let delta = FixedQ16(acc.0.saturating_sub(current_state[row].0).abs());
            if delta > self.envelope.max_delta_per_tick[row] {
                return GuardVerdict::InvariantTrip {
                    kind: TripKind::StateDelta,
                    axis: row,
                    fallback: safe_harbor_action,
                };
            }

            next_state[row] = acc;
        }

        *current_state = next_state;

        let mut action = [FixedQ16::ZERO; A];
        match proposed_external_action {
            Some(ext) => {
                for a in 0..A {
                    let mut policy_ref = FixedQ16::ZERO;
                    for s in 0..S {
                        policy_ref = policy_ref.add_sat(self.k_policy[a][s].mul_sat(next_state[s]));
                    }
                    let tol = FixedQ16(policy_ref.mul_sat(FixedQ16::BAND_15_PCT).0.abs());
                    let low = policy_ref.sub_sat(tol);
                    let high = policy_ref.add_sat(tol);
                    if ext[a] < low || ext[a] > high {
                        return GuardVerdict::InvariantTrip {
                            kind: TripKind::ExternalActionBand,
                            axis: a,
                            fallback: safe_harbor_action,
                        };
                    }
                    action[a] = ext[a];
                }
            }
            None => {
                for a in 0..A {
                    let mut acc = FixedQ16::ZERO;
                    for s in 0..S {
                        acc = acc.add_sat(self.k_policy[a][s].mul_sat(next_state[s]));
                    }
                    action[a] = acc;
                }
            }
        }

        GuardVerdict::Approved(action)
    }
}

#[cfg(test)]
mod furnace_tests {
    use super::*;

    #[test]
    fn extrema_do_not_panic_or_wrap() {
        let a = FixedQ16(i32::MIN);
        let b = FixedQ16(i32::MAX);
        let _ = a.mul_sat(b);
        let _ = FixedQ16(i32::MIN).sub_sat(FixedQ16::ONE);
        let _ = FixedQ16(i32::MAX).add_sat(FixedQ16::ONE);
    }

    #[test]
    fn trips_on_delta_and_external_band() {
        let ssm = DeterministicSsm::<1, 1, 1> {
            a_matrix: [[FixedQ16::ZERO]],
            b_matrix: [[FixedQ16::ONE]],
            k_policy: [[FixedQ16::ONE]],
            envelope: PhysicsEnvelope {
                min_state: [FixedQ16(-100_000)],
                max_state: [FixedQ16(100_000)],
                max_delta_per_tick: [FixedQ16(10_000)],
            },
        };
        let mut state = [FixedQ16::ZERO];
        let fallback = [FixedQ16::ZERO];

        let delta_trip = ssm.step(&mut state, &[FixedQ16(20_000)], None, fallback);
        assert_eq!(
            delta_trip,
            GuardVerdict::InvariantTrip {
                kind: TripKind::StateDelta,
                axis: 0,
                fallback,
            }
        );

        let mut state_ok = [FixedQ16::ZERO];
        let sensor_in = FixedQ16(5_000);
        let band_trip = ssm.step(
            &mut state_ok,
            &[sensor_in],
            Some(&[FixedQ16(sensor_in.0.saturating_mul(2))]),
            fallback,
        );
        assert_eq!(
            band_trip,
            GuardVerdict::InvariantTrip {
                kind: TripKind::ExternalActionBand,
                axis: 0,
                fallback,
            }
        );
    }
}
