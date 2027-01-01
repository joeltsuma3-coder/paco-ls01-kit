BOARD ?= qemu_virt_aarch64
SYSTEM_SPEC ?= microkit/paco_stage1.system
MICROKIT_TOOL ?= $(MICROKIT_SDK)/bin/microkit
BUILD_DIR ?= build
TARGET ?= aarch64-unknown-none
LOADER_IMG := $(BUILD_DIR)/loader.img
TRACE_OUT := $(BUILD_DIR)/actual_trace.log
EXPECTED_TRACE := verification/expected_trace.log
EXPECTED_HASHES := verification/SHA256SUMS

.PHONY: all rust-build loader demo verify-trace lock-hashes clean

all: loader

rust-build:
	cargo test --workspace --locked

rust-target:
	cargo build --workspace --locked --target $(TARGET) --release

# Requires MICROKIT_SDK and a Microkit system description (.system) to pack loader.img.
# Keep intake.env at DRAFT_UNVERIFIED until this target succeeds with real SDK artifacts.
loader: rust-build
	@if [ -z "$${MICROKIT_SDK:-}" ] || [ ! -d "$${MICROKIT_SDK:-}" ]; then \
		echo "ERROR: MICROKIT_SDK is not set or missing. Cannot assemble $(LOADER_IMG)." >&2; \
		exit 2; \
	fi
	@mkdir -p "$(BUILD_DIR)"
	@test -x "$(MICROKIT_TOOL)" || { echo "ERROR: $(MICROKIT_TOOL) not executable" >&2; exit 2; }
	@test -f "$(SYSTEM_SPEC)" || { echo "ERROR: $(SYSTEM_SPEC) missing" >&2; exit 2; }
	"$(MICROKIT_TOOL)" "$(SYSTEM_SPEC)" --search-path "$(BUILD_DIR):$(MICROKIT_SDK)/board/$(BOARD)/lib" --board "$(BOARD)" --output "$(LOADER_IMG)" --report "$(BUILD_DIR)/report.txt"
	@test -f "$(LOADER_IMG)"

$(LOADER_IMG): loader

demo:
	@./scripts/run-demo.sh

verify-trace:
	@test -f "$(EXPECTED_TRACE)" && test -f "$(TRACE_OUT)"
	@diff -u "$(EXPECTED_TRACE)" "$(TRACE_OUT)" && \
		echo "EXACT MATCH: Serial trace is bit-for-bit identical to reference."

lock-hashes:
	@mkdir -p verification
	@test -f "$(LOADER_IMG)"
	@sha256sum "$(LOADER_IMG)" > "$(EXPECTED_HASHES)"
	@cp "$(TRACE_OUT)" "$(EXPECTED_TRACE)"
	@echo "Locked $(EXPECTED_HASHES) and $(EXPECTED_TRACE)"

clean:
	rm -rf "$(BUILD_DIR)"
