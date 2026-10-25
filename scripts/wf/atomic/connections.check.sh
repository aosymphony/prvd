#!/usr/bin/env bash
# connections check.sh — standalone shell form of ../../../specs/run/wf/atomic/connections.check.yaml.
# Check one connection: it reads, nothing is inline, every secret
# reference can be read now (the file private, the variable set). The
# value is dropped unseen
# 1 step(s).
# Required (export as environment variables): CONNECTION
# Optional (--flag, or environment variable): --workflow, --workload
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${CONNECTION:?required — set the CONNECTION environment variable}"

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

log "Step 1/1: check"
timeout 28800 aoex prvd connections check "${CONNECTION}"

log "connections check complete."
