# Rogue-AI Containment PoC (Draft Contract)

- **Tier 0 (Termux / Host):** Deterministic policy gate, fault scenarios, canonicalized transition receipts, and offline verifier.
- **Tier 2 (Linux/CI + MICROKIT_SDK):** `ai_worker_pd`, `policy_guard_pd`, `monitor_pd`, and `actuator_pd` on `qemu_virt_aarch64` emitting the serial trace bound to the receipt bundle.
