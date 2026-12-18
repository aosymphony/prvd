#!/usr/bin/env bash
# show connection.sh — standalone shell form of ../../../specs/run/wf/atomic/show.connection.yaml.
# One connection: its fields and how each secret is referenced (a
# file, a variable, a store) — never the secret
# 1 step(s).
# Required (export as environment variables): CONNECTION
# Optional (--flag, or environment variable): --workflow, --workload,
# --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${CONNECTION:?required — set the CONNECTION environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: connection"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex prvd show connection --connection "${CONNECTION}"

log "show connection complete."
