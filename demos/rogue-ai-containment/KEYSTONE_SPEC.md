# PACO LS-01 Keystone Execution Blueprint (v0.2-DRAFT)

- Document ID: AROE-PACO-LS01-BP-002
- Owner: Joel Upanga Tsuma
- Date: 2027-01-02
- Status: Execution Blueprint (Pre-Hardware Attestation; Tier 0 CI Verified)

## Non-Claims & Scope
- Does not claim TIER2_QEMU_VIRT_VERIFIED or runtime seL4/Microkit revocation without matching system.xml, loader.img, serial-log digests, and a passing check_binding.py gate.
- keystone_gate.py is a stdlib-only reference gate for fresh clones.

## Canonical Invariants
- K-1 (Capability-epoch & artifact binding): cutoff_seq revocation conflicts with cap_epoch or zero artifact digest.
- K-2 (Latency & thermal envelope): dt_trip_s * p_max_w or noise margin breaches limit.
- K-3 (Monotonic revocation & lease expiry): non-monotonic seq/cap_epoch, expired lease, or missing anchor head.
- K-4 (Observability & falsification latch): stale reading, sensor spread breach, or |T_meas - T_pred| over bound.
