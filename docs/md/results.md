---
kind: reference
topic: results
---

# PRVD results

*What AO Providers' commands leave behind, in the three classes of results: outputs, statuses and events. PRVD declares no results of its own: it has no `specs/run/results.yaml`, its cards carry no `results:`, and it has no message catalogue (`specs/msgs/`).*

## Outputs

| Command | Result | Where |
|---|---|---|
| `catalogue --fleet <dir> --out F` | **the fleet provider catalogue** | `specs/catalogs/providers.yaml` |
| `catalogue --fleet <dir> --events --out F` | **the event-type catalogue** | `specs/catalogs/events.yaml` |
| `catalogue --fleet <dir> --exits --out F` | **the exit-point catalogue** | `specs/catalogs/exits.yaml` |
| `secret read <ref>` | the secret's value | a pipe only, never a terminal |
| `list`, `show`, `points`, `connections …`, `help` | a report | stdout (`--output json` for an agent) |

- The three catalogues are generated, never edited; `--check` compares and exits 1 when one is stale.

## Statuses

- **check** — the parts and their joined rules: ok, warnings, errors (exit 1).
- **a provider's state per family** — available · installed · configured · ready · active · suspended · degraded · deactivated · uninstalled (`status`).
- **probe** — the vendor tools on PATH, the connections and their secrets readable: ok or failed; an active provider whose probe fails reads degraded.
- **admit** — yes (exit 0) or refused (exit 4, the reason on stderr).
- **connections check**, **secret check** — readable now or why not; the value dropped unseen.

## Events

- `$AO_DATA/state/prvd/audit.jsonl` — one line per lifecycle transition: when, who, family, provider, from, to, why; a probe that turns ready ↔ probe failed is a transition too (`aoex prvd audit`).
- The refusals a lifecycle decision causes are the hosts' messages: WFEN4014E (a run refused), WFEN4015W (a schedule held), PROT3100E.
