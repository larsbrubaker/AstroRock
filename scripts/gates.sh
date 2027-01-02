#!/usr/bin/env bash
# Entry point for GFG-Engine's downstream game checks.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ "${GITHUB_ACTIONS:-}" == true ]]; then
    cargo update -p tinybvh-rust -p crash-report
fi
exec bash scripts/pre-commit-check.sh
