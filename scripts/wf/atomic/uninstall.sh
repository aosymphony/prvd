#!/usr/bin/env bash
# uninstall.sh — standalone shell form of ../../../specs/run/wf/atomic/uninstall.yaml.
# Remove a provider's drop-in from this installation; its connections
# stay
# 1 step(s).
# Required (export as environment variables): PROVIDER
# Optional (--flag, or environment variable): --workflow, --workload,
# --purge, --dry-run, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${PROVIDER:?required — set the PROVIDER environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
PURGE="${PURGE:-false}"
DRY_RUN="${DRY_RUN:-false}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --purge) PURGE="$2"; shift 2 ;;
    --dry-run) DRY_RUN="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: uninstall"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex prvd uninstall --provider "${PROVIDER}" --purge "${PURGE}" --dry-run "${DRY_RUN}"

log "uninstall complete."
