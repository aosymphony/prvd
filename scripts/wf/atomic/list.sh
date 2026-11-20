#!/usr/bin/env bash
# list.sh — standalone shell form of ../../../specs/run/wf/atomic/list.yaml.
# List the provider contributions to each extension point; `list
# connections`: the connections of the installation
# 1 step(s).
# Optional (--flag, or environment variable): --workflow, --workload,
# --class, --point, --state, --subclass, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
CLASS="${CLASS:-}"
POINT="${POINT:-}"
STATE="${STATE:-}"
SUBCLASS="${SUBCLASS:-}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --class) CLASS="$2"; shift 2 ;;
    --point) POINT="$2"; shift 2 ;;
    --state) STATE="$2"; shift 2 ;;
    --subclass) SUBCLASS="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: list"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex prvd list --class "${CLASS}" --point "${POINT}" --state "${STATE}" --subclass "${SUBCLASS}"

log "list complete."
