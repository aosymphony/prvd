#!/usr/bin/env bash
# stop.sh — standalone shell form of ../../../specs/run/wf/atomic/stop.yaml.
# Stop the container or VM AO runs for a provider; its data stays
# 1 step(s).
# Required (export as environment variables): PROVIDER
# Optional (--flag, or environment variable): --workflow, --workload,
# --dry-run, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${PROVIDER:?required — set the PROVIDER environment variable}"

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

log "Step 1/1: stop"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex prvd stop --provider "${PROVIDER}" --dry-run "${DRY_RUN}"

log "stop complete."
