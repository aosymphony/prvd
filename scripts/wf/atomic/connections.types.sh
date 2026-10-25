#!/usr/bin/env bash
# connections types.sh — standalone shell form of ../../../specs/run/wf/atomic/connections.types.yaml.
# The connection types: id, title, secret fields, variants
# 1 step(s).
# Optional (--flag, or environment variable): --workflow, --workload
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: types"
timeout 28800 aoex prvd connections types

log "connections types complete."
