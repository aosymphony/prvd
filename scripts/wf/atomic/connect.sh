#!/usr/bin/env bash
# connect.sh — standalone shell form of ../../../specs/run/wf/atomic/connect.yaml.
# Connect a provider that runs outside AO: its endpoint and
# credentials
# 1 step(s).
# Required (export as environment variables): PROVIDER, ENDPOINT
# Optional (--flag, or environment variable): --workflow, --workload,
# --credentials, --type, --name, --field, --secret-field, --endpoint-
# field, --replace, --scope, --dry-run, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${PROVIDER:?required — set the PROVIDER environment variable}"
: "${ENDPOINT:?required — set the ENDPOINT environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
CREDENTIALS="${CREDENTIALS:-}"
TYPE="${TYPE:-}"
NAME="${NAME:-}"
FIELD="${FIELD:-}"
SECRET_FIELD="${SECRET_FIELD:-}"
ENDPOINT_FIELD="${ENDPOINT_FIELD:-}"
REPLACE="${REPLACE:-false}"
SCOPE="${SCOPE:-estate}"
DRY_RUN="${DRY_RUN:-false}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --credentials) CREDENTIALS="$2"; shift 2 ;;
    --type) TYPE="$2"; shift 2 ;;
    --name) NAME="$2"; shift 2 ;;
    --field) FIELD="$2"; shift 2 ;;
    --secret-field) SECRET_FIELD="$2"; shift 2 ;;
    --endpoint-field) ENDPOINT_FIELD="$2"; shift 2 ;;
    --replace) REPLACE="$2"; shift 2 ;;
    --scope) SCOPE="$2"; shift 2 ;;
    --dry-run) DRY_RUN="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: connect"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex prvd connect --provider "${PROVIDER}" --endpoint "${ENDPOINT}" --credentials "${CREDENTIALS}" --type "${TYPE}" --name "${NAME}" --field "${FIELD}" --secret-field "${SECRET_FIELD}" --endpoint-field "${ENDPOINT_FIELD}" --replace "${REPLACE}" --scope "${SCOPE}" --dry-run "${DRY_RUN}"

log "connect complete."
