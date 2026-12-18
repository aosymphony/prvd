#!/usr/bin/env bash
# show instance.sh — standalone shell form of ../../../specs/run/wf/atomic/show.instance.yaml.
# The form this estate uses for one provider, and what it offers
# 1 step(s).
# Required (export as environment variables): PROVIDER
# Optional (--flag, or environment variable): --workflow, --workload,
# --probe, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${PROVIDER:?required — set the PROVIDER environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
PROBE="${PROBE:-false}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --probe) PROBE="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: instance"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex prvd show instance --provider "${PROVIDER}" --probe "${PROBE}"

log "show instance complete."
