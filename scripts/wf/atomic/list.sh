#!/usr/bin/env bash
# list.sh — standalone shell form of ../../../specs/run/wf/atomic/list.yaml.
# The provider × extension-point matrix: one row per contribution —
# provider, class, point, name, load, state, version, family, scope
# 1 step(s).
# Optional (--flag, or environment variable): --workflow, --workload,
# --class, --point, --state
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
CLASS="${CLASS:-}"
POINT="${POINT:-}"
STATE="${STATE:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --class) CLASS="$2"; shift 2 ;;
    --point) POINT="$2"; shift 2 ;;
    --state) STATE="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: list"
timeout 28800 aoex prvd list --class "${CLASS}" --point "${POINT}" --state "${STATE}"

log "list complete."
