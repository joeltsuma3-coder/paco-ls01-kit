# paco-ls01-kit

Deterministic dual-plane edge workspace for LS-01 PACO — separating untrusted proposal logic from fail-closed admission, `no_std` isolation stubs, and verifiable Flight-v2 release artifacts.

> *Verify, don't trust:* Pin the release tag, recompute the digest, and inspect the gates before granting authority.

## Architectural Thesis

Probabilistic models should never share an authority boundary with actuation. `paco-ls01-kit` separates proposal generation from deterministic verification so failures degrade to no-op / quarantine rather than silent state corruption.

| Plane / Surface | Location | Role | Boundary Posture |
| :--- | :--- | :--- | :--- |
| Proposal / R&D | `crates/paco-rnd/` | Candidate generation, PQC frame and receipt formatting, shadow-mode harnesses | Untrusted input; no direct actuation authority |
| Core Referee | `crates/paco-core/` | Admission checks, invariant enforcement, Flight-v2 receipt handling | Deterministic policy boundary |
| Microkit Contract | `microkit/`, `crates/paco-microkit/` | 3-PD topology stubs (`Rnd`, `Core`, `Actuator`) and contract checks | Pinned contract; SDK synthesis gated |
| Tooling & Gates | `tools/`, `scripts/`, `config/`, `.github/workflows/` | Offline verification, static audits, and CI enforcement | Reproducible checks |

## Claims & Verification Posture

Senior reviewers should be able to distinguish what is enforced today from what remains scoped or gated:

- **Enforced in CI:** Workspace `no_std` checks on `aarch64-unknown-none`, static `forbid(unsafe_code)` audits, and contract-drift verification through `scripts/check_contract.py` and `scripts/check_rust_gate.py`.
- **Pinned contract digest:** Topology contract state is tracked against the canonical digest `b4e3692d8bb08661e3a512b4806293e4987a3fb124230c7026a6ac07f17524f4`. Verify it against `config/` and `scripts/check_contract.py` before trusting a release tag.
- **Explicitly gated / out of scope:** Full Microkit SDK synthesis (`microkit-sdk-synth`) remains gated until `MICROKIT_SDK_IMAGE` is configured. Passing software gates does not establish bare-metal silicon enforcement or formal proof.

## Quick Start

```bash
git clone https://github.com/joeltsuma3-coder/paco-ls01-kit.git
cd paco-ls01-kit

# Local contract and static Rust gates
python3 scripts/check_contract.py
python3 scripts/check_rust_gate.py

# Locked workspace check (requires the aarch64-unknown-none target)
cargo check --workspace --locked --target aarch64-unknown-none
cargo test --workspace --locked
