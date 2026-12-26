---
kind: reference
topic: results
---

# PRVD results

*What AO Providers' commands leave behind, in the three classes of results: outputs, statuses and events. PRVD declares no results of its own: it has no `specs/run/results.yaml` and its cards carry no `results:`. Its message catalogue is `specs/msgs/messages.yaml`: PRVD0002E to PRVD0006E (the provider protocol), PRVD3100E and PRVD3101E (an admission refused: suspended, deactivated), PRVD3110E to PRVD3113E (uninstall), PRVD3120E and PRVD3121E (sharing a connection), PRVD3130E (an external program not admitted).*

## Outputs

| Command | Result | Where |
|---|---|---|
| `catalogue --fleet-root <dir> --out F` | **the fleet provider catalogue** | `specs/catalogs/providers.yaml` |
| `catalogue --fleet-root <dir> --events true --out F` | **the event-type catalogue** | `specs/catalogs/events.yaml` |
| `catalogue --fleet-root <dir> --exits true --out F` | **the exit-point catalogue** | `specs/catalogs/exits.yaml` |
| `read secret --secret <ref>` | the secret's value | a pipe only, never a terminal; a step, no card — never a run's output |
| `list`, `show`, `points`, `connections …`, `help` | a report | stdout (`--output json` for an agent) |

- The three catalogues are generated, never edited; `--check true` compares and exits 1 when one is stale.

## Statuses

- **check** — the parts and their joined rules: ok, warnings, errors (exit 1).
- **a provider's state per family** — available · installed · configured · ready · active · suspended · degraded · deactivated · uninstalled (`status`).
- **probe** — the vendor tools on PATH, the connections and their secrets readable: ok or failed; an active provider whose probe fails reads degraded.
- **admit** — yes (exit 0) or refused (exit 4, the reason on stderr).
- **check connection**, **check secret** — readable now or why not; the value dropped unseen.

## Events

- `$AO_DATA/state/prvd/audit.jsonl` — one line per lifecycle transition: when, who, family, provider, from, to, why; a probe that turns ready ↔ probe failed is a transition too (`aoex prvd audit`).
- Every transition is also a notice to the shared notifier (ntfr; `AO_NOTIFY_BIN`, else family ntfr's binary by the fleet's one search order (`AOEX_NTFR_BIN`, beside the program, `$AO_HOME/bin`, `AO_PLUGIN_DIR`, `PATH`; `fndn_prim::call::ntfr`)), routed by `$AO_HOME/config/prvd/notify.toml`: `prvd.provider.suspended` (warning), `.resumed` (info, resolves the suspension), `.deactivated` (warning), `.activated` (info), `.degraded` (error: a probe failed), `.ready` (info, resolves it). The fields: `provider`, `family`, `by`, `from`, `to`. `AO_PRVD_NOTIFY=off` switches them off. Their CloudEvents types `ao.prvd.provider.*` are declared in `specs/events/provider.yaml`.
- The refusals a lifecycle decision causes are the hosts' messages: WFEN4014E (a run refused), WFEN4015W (a schedule held), PROT3100E; each keeps prvd's sentence. `aoex prvd admit` answers with prvd's own id (PRVD3100E suspended, PRVD3101E deactivated; exit 4).
