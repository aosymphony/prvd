#!/usr/bin/env bash
# create part.sh — standalone shell form of ../../../specs/run/wf/atomic/create.part.yaml.
# Scaffold an external provider: its manifest part and a program of
# the provider protocol
# 1 step(s).
# Required (export as environment variables): PROVIDER, POINT, TITLE,
# PROVIDER_VENDOR, WHAT, CLASS, DIR
# Optional (--flag, or environment variable): --workflow, --workload,
# --subclass, --operations, --language, --dry-run, --time-limit,
# --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${PROVIDER:?required — set the PROVIDER environment variable}"
: "${POINT:?required — set the POINT environment variable}"
: "${TITLE:?required — set the TITLE environment variable}"
: "${PROVIDER_VENDOR:?required — set the PROVIDER_VENDOR environment variable}"
: "${WHAT:?required — set the WHAT environment variable}"
: "${CLASS:?required — set the CLASS environment variable}"
: "${DIR:?required — set the DIR environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
SUBCLASS="${SUBCLASS:-}"
OPERATIONS="${OPERATIONS:-}"
LANGUAGE="${LANGUAGE:-python}"
DRY_RUN="${DRY_RUN:-false}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --subclass) SUBCLASS="$2"; shift 2 ;;
    --operations) OPERATIONS="$2"; shift 2 ;;
    --language) LANGUAGE="$2"; shift 2 ;;
    --dry-run) DRY_RUN="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: part"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex prvd create part --provider "${PROVIDER}" --point "${POINT}" --title "${TITLE}" --vendor "${PROVIDER_VENDOR}" --what "${WHAT}" --class "${CLASS}" --subclass "${SUBCLASS}" --operations "${OPERATIONS}" --language "${LANGUAGE}" --dir "${DIR}" --dry-run "${DRY_RUN}"

log "create part complete."
