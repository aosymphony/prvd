#!/usr/bin/env bash
# catalogue.sh — standalone shell form of ../../../specs/run/wf/atomic/catalogue.yaml.
# The fleet catalogue: every family's parts and points joined, as YAML
# (`--fleet-root` required). `--out` writes it; `--check` compares it
# with `--out` and fails when it is stale — regenerate it, never edit
# it
# 1 step(s).
# Optional (--flag, or environment variable): --workflow, --workload,
# --file, --check, --exits, --events, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
FILE="${FILE:-}"
CHECK="${CHECK:-false}"
EXITS="${EXITS:-false}"
EVENTS="${EVENTS:-false}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --file) FILE="$2"; shift 2 ;;
    --check) CHECK="$2"; shift 2 ;;
    --exits) EXITS="$2"; shift 2 ;;
    --events) EVENTS="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: catalogue"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex prvd catalogue --out "${FILE}" --check "${CHECK}" --exits "${EXITS}" --events "${EVENTS}"

log "catalogue complete."
