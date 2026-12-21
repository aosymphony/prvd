#!/usr/bin/env bash
# add provider.sh — standalone shell form of ../../../specs/run/wf/atomic/add.provider.yaml.
# Register an outside system as a provider of this installation
# 1 step(s).
# Required (export as environment variables): ID, TITLE,
# PROVIDER_VENDOR, CLASS, WHAT, ENDPOINT
# Optional (--flag, or environment variable): --workflow, --workload,
# --subclass, --credentials, --dry-run, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${ID:?required — set the ID environment variable}"
: "${TITLE:?required — set the TITLE environment variable}"
: "${PROVIDER_VENDOR:?required — set the PROVIDER_VENDOR environment variable}"
: "${CLASS:?required — set the CLASS environment variable}"
: "${WHAT:?required — set the WHAT environment variable}"
: "${ENDPOINT:?required — set the ENDPOINT environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
SUBCLASS="${SUBCLASS:-}"
CREDENTIALS="${CREDENTIALS:-}"
DRY_RUN="${DRY_RUN:-false}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --subclass) SUBCLASS="$2"; shift 2 ;;
    --credentials) CREDENTIALS="$2"; shift 2 ;;
    --dry-run) DRY_RUN="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: provider"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex prvd add provider --id "${ID}" --title "${TITLE}" --vendor "${PROVIDER_VENDOR}" --class "${CLASS}" --subclass "${SUBCLASS}" --what "${WHAT}" --endpoint "${ENDPOINT}" --credentials "${CREDENTIALS}" --dry-run "${DRY_RUN}"

log "add provider complete."
