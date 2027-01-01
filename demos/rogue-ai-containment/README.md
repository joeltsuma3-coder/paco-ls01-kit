# Rogue-AI Containment PoC (Tier 0 Host Harness + Tier 2 Binding Contract)

This directory contains a deterministic **Tier 0** host-side containment and receipt verification PoC, plus the **Tier 2** binding contract and guard required before claiming seL4/Microkit runtime enforcement.

## Tier Boundary & Current Check Status

| Check / Job | Workflow | Expected State | Boundary / Notes |
| :--- | :--- | :--- | :--- |
| `tier0-verify` | `Tier 0 Rogue-AI Containment Checks` | `SUCCESS` | Runs `verify_containment.py`, negative tamper test, `check_binding.py`, and zero-hash binding refusal. |
| `host-gates` / `core-gate` / `rust-no-std-gate` | Repo CI | `SUCCESS` | Host-side static/contract gates without a pinned SDK. |
| `microkit-sdk-synth` | `microkit-contract` | `SKIPPED` | Intentionally gated until a Linux/CI runner provides a pinned `MICROKIT_SDK` and binary artifacts. |
| `microkit-draft-check` | `Tier 2 Draft Verification` | `SKIPPED` | Intentionally gated; PR #2 (`docs/draft-sel4-microkit-intake` at `c9fcccd`) remains the parked intake baseline. |

## Explicit Non-Claims

- **No runtime seL4/Microkit revocation claim yet.** Hash-chained receipts and `PD_STOPPED_REVOKED` / `SAFE_HOLD` transitions in Tier 0 are deterministic host-side verification artifacts.
- **No live URI dependency.** `microkit_binding_schema.json` uses its `$id` as a namespace identifier and validates offline.
- **Generated bundles stay out of git.** `receipt_bundle.json` is ignored via `.gitignore`.

## Local / CI Commands

```bash
python3 demos/rogue-ai-containment/verify_containment.py
python3 demos/rogue-ai-containment/check_binding.py

```
