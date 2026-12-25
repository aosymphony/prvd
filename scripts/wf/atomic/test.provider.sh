#!/usr/bin/env bash
# test provider.sh — standalone shell form of ../../../specs/run/wf/atomic/test.provider.yaml.
# Run the conformance kit against a provider program
# 1 step(s).
# Required (export as environment variables): PROVIDER
# Optional (--flag, or environment variable): --workflow, --workload,
# --program, --connection, --invoke-operation, --point, --timeout,
# --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${PROVIDER:?required — set the PROVIDER environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
PROGRAM="${PROGRAM:-}"
CONNECTION="${CONNECTION:-}"
INVOKE_OPERATION="${INVOKE_OPERATION:-}"
POINT="${POINT:-}"
TIMEOUT="${TIMEOUT:-60}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --program) PROGRAM="$2"; shift 2 ;;
    --connection) CONNECTION="$2"; shift 2 ;;
    --invoke-operation) INVOKE_OPERATION="$2"; shift 2 ;;
    --point) POINT="$2"; shift 2 ;;
    --timeout) TIMEOUT="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: provider"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex prvd test provider --provider "${PROVIDER}" --program "${PROGRAM}" --connection "${CONNECTION}" --operation "${INVOKE_OPERATION}" --point "${POINT}" --timeout "${TIMEOUT}"

log "test provider complete."
