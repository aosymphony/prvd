#!/usr/bin/env bash
# set instance.sh — standalone shell form of ../../../specs/run/wf/atomic/set.instance.yaml.
# Record the form this estate uses for a provider, by hand
# 1 step(s).
# Required (export as environment variables): PROVIDER, FORM
# Optional (--flag, or environment variable): --workflow, --workload,
# --platform, --target, --endpoint, --connection, --credentials,
# --scope, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${PROVIDER:?required — set the PROVIDER environment variable}"
: "${FORM:?required — set the FORM environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
PLATFORM="${PLATFORM:-}"
TARGET="${TARGET:-}"
ENDPOINT="${ENDPOINT:-}"
CONNECTION="${CONNECTION:-}"
CREDENTIALS="${CREDENTIALS:-}"
SCOPE="${SCOPE:-estate}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --platform) PLATFORM="$2"; shift 2 ;;
    --target) TARGET="$2"; shift 2 ;;
    --endpoint) ENDPOINT="$2"; shift 2 ;;
    --connection) CONNECTION="$2"; shift 2 ;;
    --credentials) CREDENTIALS="$2"; shift 2 ;;
    --scope) SCOPE="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: instance"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex prvd set instance --provider "${PROVIDER}" --form "${FORM}" --platform "${PLATFORM}" --target "${TARGET}" --endpoint "${ENDPOINT}" --connection "${CONNECTION}" --credentials "${CREDENTIALS}" --scope "${SCOPE}"

log "set instance complete."
