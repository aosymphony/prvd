#!/usr/bin/env bash
# The scratch installation every prvd example starts from: the run's own
# AO_HOME and AO_DATA (never an installation), two families (wfen, prot) with
# one extension point each, three provider parts (fixtures/installation/) and
# one shared ssh connection to a documentation address.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
: "${AO_HOME:?}" "${AO_DATA:?}"
mkdir -p "${WORK:-$AO_DATA/work}" "$AO_DATA" "${HOME:?}" "$AO_HOME/config/connections/ssh" "$AO_HOME/secrets"
cp -R "$here/installation/." "$AO_HOME/"
printf 'host: 192.0.2.10\nuser: aorun\nidentity: %s/secrets/build01.id\n' "$AO_HOME" > "$AO_HOME/config/connections/ssh/build01.yaml"
exit 0
