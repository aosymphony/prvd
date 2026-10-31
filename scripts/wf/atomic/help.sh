#!/usr/bin/env bash
# help.sh — standalone shell form of ../../../specs/run/wf/atomic/help.yaml.
# Explain providers: with no topic the whole of it; with a topic
# (forms, manifest, points, connections, secrets, protocol, scope,
# versions, classes) that part in full
# 1 step(s).
# Optional (--flag, or environment variable): --workflow, --workload,
# --topic
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
TOPIC="${TOPIC:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --topic) TOPIC="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: help"
timeout 28800 aoex prvd help "${TOPIC}"

log "help complete."
