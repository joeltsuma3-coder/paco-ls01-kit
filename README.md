paco-ls01-kit

LS-01 PACO dual-plane edge workspace — air-gap admission, deterministic policy and invariant checks, and verifiable Flight-v2 release artifacts.

«Verify, don't trust: pin the tag, verify the digest, and inspect the code before granting authority.»

Overview

"paco-ls01-kit" is a multi-crate Rust workspace ("93.4%" Rust) designed to separate probabilistic proposal logic from deterministic verification and release attestation.

- Proposal / R&D Plane ("crates/paco-rnd"): Experimental proposer harness and shadow-mode telemetry integration.
- Core Referee Plane ("crates/paco-core"): Deterministic core logic, admission gating, and Flight-v2 receipt and frame handling.
- Verification & Tooling ("tools/"): Offline inspection and integrity utilities for validating artifacts and telemetry.
- Automation (".github/workflows"): CI checks for workspace builds and tests.

Quick Start

1. Clone & Test the Workspace

git clone https://github.com/joeltsuma3-coder/paco-ls01-kit.git
cd paco-ls01-kit
cargo test --workspace
