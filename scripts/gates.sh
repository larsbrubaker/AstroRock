#!/usr/bin/env bash
# Entry point for GFG-Engine's downstream game checks.
set -euo pipefail
cd "$(dirname "$0")/.."
exec bash scripts/pre-commit-check.sh
