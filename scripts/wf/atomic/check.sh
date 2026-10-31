#!/usr/bin/env bash
# check.sh — standalone shell form of ../../../specs/run/wf/atomic/check.yaml.
# Check the parts: the schema, each part's rules (a class from the
# class list), the joined rules (one class per provider, one title,
# certified parts share one version, points that exist, contracts that
# match, a selection key claimed once, connection types that exist, no
# family named like a prvd verb). Exit 1 on an error
# 1 step(s).
# Optional (--flag, or environment variable): --workflow, --workload,
# --strict, --provider
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
STRICT="${STRICT:-false}"
PROVIDER="${PROVIDER:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --strict) STRICT="$2"; shift 2 ;;
    --provider) PROVIDER="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: check"
timeout 28800 aoex prvd check --strict "${STRICT}" "${PROVIDER}"

log "check complete."
