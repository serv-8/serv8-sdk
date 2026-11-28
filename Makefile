# SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
# SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
# SPDX-FileCopyrightText: Copyright Contributors to the Serv8:SDK
# SPDX-License-Identifier: Apache-2.0

# Makefile - serv8-sdk/ workspace (the bank8-sdk/hotel8-sdk pattern).
#
# The workspace carries wire contracts only, so every target runs offline:
# no database, no TLS material, no platform dependency.

SHELL := /bin/bash
CARGO ?= cargo

.PHONY: help build test lint fmt clean vendor-check

help: ## Show this help
	@echo "serv8-sdk/ workspace"
	@grep -E '^[a-z-]+:.*?## .*$$' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-14s\033[0m %s\n", $$1, $$2}'

build: ## Build every crate
	$(CARGO) build --workspace --offline

test: ## Run the contract test suite
	$(CARGO) test --workspace --offline

lint: ## Clippy, warnings are errors
	$(CARGO) clippy --workspace --all-targets --offline -- -D warnings

fmt: ## Format every crate
	$(CARGO) fmt --all

clean: ## Remove build output
	$(CARGO) clean

vendor-check: ## Prove the workspace builds with no network access
	$(CARGO) build --workspace --offline --locked
