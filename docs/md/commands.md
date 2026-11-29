---
kind: reference
topic: commands
---

# PRVD commands

*Every command of AO Providers, the framework that joins the families' provider parts: the catalogue, the connections and secrets, and a provider's lifecycle at an installation. The concepts behind them are in [`prvd.md`](prvd.md).*

Sources:

- `cli/src/main.rs`, `cli/src/life.rs` and `cli/src/deliver.rs` — the clap tree of `aoex-prvd`;
- `specs/run/cli/cli.yaml` — the generated surface spec;
- `specs/run/wf/atomic/` — the generated cards.

## The verbs

| Command | Sub-command | Card group | Permission | What it does |
|---|---|---|---|---|
| `help [topic]` | | execute | — | providers explained; topics: forms, manifest, points, connections, secrets, protocol, scope, delivery, versions, classes |
| `list` | | execute | — | one row per contribution: provider, class, point, name, load, state, version, family, scope; `--point`, `--state`, `--class` |
| `show <provider>` | | execute | — | one provider joined from its parts: class, scope, connections, contributions, certification |
| `check [<provider>]` | | execute | — | each part's rules and the joined rules; exit 1 on an error, `--strict` on a warning too |
| `connections` | `list` (default) · `types` · `show T/N` · `check T/N` | execute | — | the connections of the installation; never prints a secret |
| `secret` | `check <ref>` · `read <ref>` | execute | — | one reference `env:NAME` · `file:/path` · `vault:<conn>/<path>#<field>`: readable now, or its value into a pipe |
| `points` | | execute | — | the extension points the families host; `--exits` the exit points of the families' activities |
| `catalogue` | | execute | — | the fleet catalogue (`--fleet-root` required); `--events`, `--exits` the other two catalogues; `--out F`, `--check` |
| `status [<provider>]` | | survey | read | each provider's state per family at this installation, the code's maturity, the last probe |
| `activate <provider>` | | govern | provider-admin | lets a family use a provider (an external one starts inactive) |
| `deactivate <provider>` | | govern | provider-admin | stops a family using it until activated again; `--reason` |
| `suspend <provider>` | | govern | provider-admin | a run naming it is refused, a schedule naming it holds; `--reason`, `--until` |
| `resume <provider>` | | govern | provider-operator | ends a suspension |
| `probe [<provider>]` | | prove | provider-operator | the vendor tools on PATH, the connections and their secrets; exit 1 when one failed |
| `admit <name>` | | survey | read | the host's question before it uses a provider: exit 0 yes, 4 refused |
| `audit [<provider>]` | | survey | read | the lifecycle's transitions: when, who, family, provider, from → to, why |
| `list instances` | | survey | read | the form this estate uses per provider: one row per instance recorded; `--all` every provider, those with none shown as external (the default) |
| `show instance <provider>` | | survey | read | the forms offered with the families that hold a recipe, the form in use, where it runs or how it is reached, its health; `--probe` checks it now |
| `set instance <provider>` | | govern | provider-admin | records the form by hand: `--form container\|vm\|external`, `--platform`, `--target`, `--endpoint`, `--connection`, `--credentials` (a reference), `--scope estate\|family` |
| `provision <provider>` | | govern | provider-admin | AO runs it: `--form container\|vm --platform P`; the family's recipe executed by sdlc through vcft or vvft, the instance recorded, its health checked; `--name`, `--set`, `--secret`, `--scope`, `--persist auto\|true\|false` (a container as a unit that starts again after a reboot; `auto` = the estate's instance, where a unit can be installed), `--dry-run` |
| `deprovision <provider>` | | govern | provider-admin | the container or VM stopped and removed (its unit too), the instance file gone; `--purge` its data too, `--dry-run` |
| `start <provider>` | | govern | provider-operator | the container or VM AO runs started (its unit, or its engine) and its health checked; the instance keeps the health; `--dry-run` |
| `stop <provider>` | | govern | provider-operator | the same stopped; the instance stays and says `stopped`, the data stays; `--dry-run` |
| `update <provider>` | | govern | provider-admin | the container made again from its recipe with a new pinned image: `--image` (a tag that is not `latest`, or a digest) or `--set tag=…`; health-checked, the image before put back when the new one is not healthy (exit 1); `--dry-run` |
| `connect <provider>` | | govern | provider-admin | an external system: `--endpoint`, `--credentials` (a reference: `env:NAME`, `file:/path`, `vault:<connection>/<path>#<field>`, a store reference), `--type`, `--name`, `--field`, `--secret-field`, `--endpoint-field`, `--replace`, `--scope`, `--dry-run` |
| `policy` | `set` · `get` | govern | — | a parameter policy of one command, as its next version; the stored policies, or one ([`policies.md`](policies.md)) |

## Global flags

| Flag | Meaning |
|---|---|
| `--output text\|json` (`AO_OUTPUT`) | a person or an agent; json when `AO_MODE=agent` |
| `--fleet-root DIR` | read a checkout of the fleet instead of the installation |
| `--home DIR` (`AO_HOME`) | the installation to read |
| `--family F` (alias `--package`) | one family: its parts and the providers of the points it hosts; its own connections first |

- `aoex prvd <family> <verb>` and `aoex <family> prvd <verb>` are one command: the dispatcher rewrites the second form.
- The lifecycle verbs act on one family's use of a provider: they need `--family` (or a family word).
- A two-word command may be typed in the other order: `connections list` is `list connections`, `secret check` is `check secret`, `connections show` is `show connection` (the object in its other number) — the family-first form too (`aoex prvd wfen list connections`).
- Two commands in the other order are refused: PRVD8130E, exit 2.
- `provision`, `deprovision`, `start`, `stop`, `update` and `connect` have a dry run of their own (`--dry-run`, or `AO_DRY_RUN`): what would be run and recorded is said, nothing is started or written.
- `set instance` has none: under `AO_DRY_RUN` it is reported and not run.
- A card passes every flag; a flag given an empty value is not given.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | done |
| 1 | failed: a check with errors, a probe that failed, a secret that cannot be read, a provider provisioned, started or connected that is not healthy, an update that was rolled back |
| 2 | usage: a credentials value that is no reference, an update that names no change or an image that is not pinned, a unit asked on a platform that holds none |
| 3 | no such provider, family or connection |
| 4 | refused: `admit` (suspended or deactivated), a delivery form no part offers, a provider already provided, `start` · `stop` · `update` of a provider AO does not run (an external system, an instance recorded by hand), `update` of a VM |

## The cards

- `specs/run/wf/atomic/` — 28 generated atomic cards, one per compiled sub-command (`policy.set` and `policy.get` among them); PRVD has no `specs/run/wf/base/`.
- They are written by `ao/scripts/build/gen-atomic-cards.py` from `specs/run/cli/cli.yaml`; never edited by hand.
- `policy` is added by the fleet's parse hook: it is not a clap verb of `aoex-prvd`, `aoex prvd policy --help` shows it ([`policies.md`](policies.md)).
