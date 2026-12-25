#!/usr/bin/env bash
# check versions.sh — standalone shell form of ../../../specs/run/wf/atomic/check.versions.yaml.
# The version gate: every part's `requires.families` against the
# families' releases
# 1 step(s).
# Optional (--flag, or environment variable): --workflow, --workload,
# --provider, --release, --strict, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
PROVIDER="${PROVIDER:-}"
RELEASE="${RELEASE:-}"
STRICT="${STRICT:-false}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --provider) PROVIDER="$2"; shift 2 ;;
    --release) RELEASE="$2"; shift 2 ;;
    --strict) STRICT="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: versions"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex prvd check versions --provider "${PROVIDER}" --release "${RELEASE}" --strict "${STRICT}"

log "check versions complete."
