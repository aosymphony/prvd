#!/usr/bin/env bash
# share connection.sh — standalone shell form of ../../../specs/run/wf/atomic/share.connection.yaml.
# Move a family's own connection to the shared connections
# 1 step(s).
# Required (export as environment variables): CONNECTION
# Optional (--flag, or environment variable): --workflow, --workload,
# --dry-run, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${CONNECTION:?required — set the CONNECTION environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
DRY_RUN="${DRY_RUN:-false}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --dry-run) DRY_RUN="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: connection"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex prvd share connection --connection "${CONNECTION}" --dry-run "${DRY_RUN}"

log "share connection complete."
