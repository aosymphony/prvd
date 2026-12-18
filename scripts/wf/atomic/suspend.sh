#!/usr/bin/env bash
# suspend.sh — standalone shell form of ../../../specs/run/wf/atomic/suspend.yaml.
# Suspend a provider for a family: a run naming it is refused, a
# schedule naming it holds, until resumed (or --until)
# 1 step(s).
# Required (export as environment variables): PROVIDER, REASON
# Optional (--flag, or environment variable): --workflow, --workload,
# --until, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${PROVIDER:?required — set the PROVIDER environment variable}"
: "${REASON:?required — set the REASON environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
UNTIL="${UNTIL:-}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --until) UNTIL="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: suspend"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex prvd suspend --provider "${PROVIDER}" --reason "${REASON}" --until "${UNTIL}"

log "suspend complete."
