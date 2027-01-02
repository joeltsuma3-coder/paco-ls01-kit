SHELL := /bin/bash
.DEFAULT_GOAL := help

SDK_LOCK ?= sdk/microkit.lock.env
SDK_CACHE_ROOT ?= .cache/microkit
ATTEST_DIR ?= artifacts/tier2-qemu
TARGET ?= aarch64-unknown-none

.PHONY: help sdk-check sdk-verify tier2-check tier2-attest clean-attest

help:
@echo "Targets: sdk-check, sdk-verify, tier2-check, tier2-attest, clean-attest"

sdk-check:
@test -f "$(SDK_LOCK)" || { echo "MISSING_SDK_LOCK: $(SDK_LOCK)"; exit 2; }
@set -a && . "$(SDK_LOCK)" && set +a; \
: "$${MICROKIT_SDK_VERSION:?missing MICROKIT_SDK_VERSION}"; \
: "$${MICROKIT_SDK_SHA256:?missing MICROKIT_SDK_SHA256}"; \
test "$${MICROKIT_SDK_SHA256}" != "REPLACE_WITH_SHA256_HEX" || { echo "UNPINNED_SDK_SHA256"; exit 2; }; \
echo "SDK_LOCK_OK version=$${MICROKIT_SDK_VERSION} sha256=$${MICROKIT_SDK_SHA256}"

sdk-verify: sdk-check
@set -a && . "$(SDK_LOCK)" && set +a; \
ARCHIVE="$${MICROKIT_SDK_ARCHIVE:-$(SDK_CACHE_ROOT)/microkit-sdk-$${MICROKIT_SDK_VERSION}.tar.gz}"; \
test -f "$$ARCHIVE" || { echo "MISSING_SDK_ARCHIVE: $$ARCHIVE"; exit 2; }; \
echo "$${MICROKIT_SDK_SHA256}  $$ARCHIVE" | sha256sum -c -; \
DEST="$(SDK_CACHE_ROOT)/$${MICROKIT_SDK_SHA256}"; \
mkdir -p "$$DEST" "$(ATTEST_DIR)"; \
tar -xzf "$$ARCHIVE" -C "$$DEST" --strip-components=1; \
printf 'MICROKIT_SDK=%s\nSDK_SHA256=%s\n' "$$DEST" "$${MICROKIT_SDK_SHA256}" > "$(ATTEST_DIR)/sdk.env"

tier2-check:
cargo check -p paco-core --target "$(TARGET)" --locked
python3 demos/rogue-ai-containment/test_k1_binding_drift.py

tier2-attest: sdk-verify tier2-check
@set -a && . "$(ATTEST_DIR)/sdk.env" && set +a; \
test -n "$${MICROKIT_SDK:-}" && test -d "$$MICROKIT_SDK"; \
: "$${QEMU_ATTEST_CMD:?set QEMU_ATTEST_CMD to run QEMU/Microkit and write serial.log}"; \
SERIAL_LOG="$(ATTEST_DIR)/serial.log"; \
LOADER_META="$(ATTEST_DIR)/loader.txt"; \
eval "$$QEMU_ATTEST_CMD" > "$$SERIAL_LOG"; \
test -s "$$SERIAL_LOG"; \
sha256sum "$$SERIAL_LOG" > "$(ATTEST_DIR)/serial.log.sha256"; \
git rev-parse HEAD > "$(ATTEST_DIR)/git.sha"; \
{ echo "sdk_sha256=$${SDK_SHA256}"; echo "target=$(TARGET)"; cat "$(ATTEST_DIR)/serial.log.sha256"; } > "$$LOADER_META"; \
echo "TIER2_ATTEST_BUNDLE_READY dir=$(ATTEST_DIR)"

clean-attest:
rm -rf "$(ATTEST_DIR)"
