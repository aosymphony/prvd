#!/usr/bin/env bash
# deactivate.sh — standalone shell form of ../../../specs/run/wf/atomic/deactivate.yaml.
# Stop a family using a provider until it is activated again
# 1 step(s).
# Required (export as environment variables): PROVIDER
# Optional (--flag, or environment variable): --workflow, --workload,
# --reason, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${PROVIDER:?required — set the PROVIDER environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
REASON="${REASON:-}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --reason) REASON="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: deactivate"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex prvd deactivate --provider "${PROVIDER}" --reason "${REASON}"

log "deactivate complete."
