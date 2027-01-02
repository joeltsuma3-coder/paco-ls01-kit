# The Keystone Architecture: Formal Multi-Tenant Privilege Separation for Physical AI

A Reference Blueprint for Deterministic Governance, seL4 Microkit Isolation, and Proof-Carrying Actuation (PACO LS-01).

## Scope & Claims Discipline
This document describes the target multi-tenant Keystone architecture for PACO LS-01. Current repository verification on PR #3 covers Tier 0 receipt/binding checks and stdlib self-tests (`keystone_gate.py`); `no_std` Rust arbitration, seL4/Microkit runtime enforcement, hardware-backed PQC/Ed25519 leases, and QEMU/hardware attestation remain gated until their corresponding artifacts pass verification.

## 1. Core Thesis: Intelligence Without Authority
Probabilistic planners (LLMs, VLA policies, RL controllers) cannot be proven free of edge-case faults by weight tuning alone. PACO LS-01 separates **Proposal** (untrusted PDs) from **Authority** (Keystone referee, capability leases, and hardware-bounded actuation).

## 2. The Architectural Keystone
The Keystone binds three guarantees across multi-tenant edge nodes:
1. Spatial & temporal isolation via seL4 Microkit protection domains and MCS budgets.
2. Deterministic policy arbitration (`paco-core` target design) with bounded execution and cross-tenant conflict resolution.
3. Time-bound leases and canonicalized audit receipts (RFC 8785 / Flight-v2 / 109-byte frame profile) with external head anchoring.

## 3. Defense-in-Depth Layers
- **Layer I — Kernel-Enforced Multi-Tenancy:** Isolated PDs, static `.system` channels, unforgeable badges, MCS budgets, and pinned topology digests.
- **Layer II — Deterministic Referee:** Zero-unsafe, `no_std` `aarch64-unknown-none` arbitration, mutual exclusion, and per-tenant quarantine.
- **Layer III — Hardware-Bound Leases & Actuator PD:** Sole MMIO authority with TTL expiry and independent watchdog fallback to a deployment-defined safe state.
- **Layer IV — Flight Recorder:** Canonicalized receipts, pinned keys, and offline verification (`paco-exergy-verifier`).

## 4. Actuation Cycle & Fail-Closed Defaults
| Phase | Domain | Action | Fail-Closed Behavior |
| :--- | :--- | :--- | :--- |
| 1. Proposal | Tenant Rnd PD | Writes candidate frame to ring buffer | MCS budget expiry; sibling PDs unaffected |
| 2. Dispatch | seL4 Kernel | Delivers badged IPC to Keystone | Blocked by MMU / capability table |
| 3. Admission | Keystone | Checks invariants & cross-tenant conflicts | Reject, quarantine tenant, emit No-Op |
| 4. Lease Mint | Keystone | Mints TTL-scoped capability token | Deny on skew/stale nonce; let lease expire |
| 5. Execution | Actuator PD | Applies bounded MMIO & arms watchdog | Watchdog drops to safe physical neutral |
| 6. Witness | Flight-v2 | Emits canonical signed receipt | Offline verifier fails closed on mismatch |
