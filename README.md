# ao-prvd — providers

**One outside system, everything the fleet does with it, declared beside
the code that does it.**

- A family *hosts* extension points (`wfen.runner`, `snap.snapshot`, `emit.emitter` …).
- A *provider* — SAP, Slurm, Veeam, NetApp ONTAP — fills them with *contributions*, declared in *manifest parts*: one `specs/providers/<provider>.yaml` in each family that holds code for it.
- ao-prvd is the framework that joins them: the manifest schema, the shared connection types and secret references, the out-of-process provider protocol, the fleet catalogue and `aoex prvd`.
- The providers stay where they are, so the framework never becomes one big repo.
- The design is [ao-ao/docs/md/provider-concept.md](../ao/docs/md/provider-concept.md).

> **substrate · shared** · surfaces: **CLI** (`aoex-prvd`) + **libraries** (`prvd-manifest`, `prvd-conn`, `prvd-protocol`)

## The crates

| crate | what it is |
|---|---|
| `prvd-manifest` | a part (`specs/providers/<p>.yaml`) and a host file (`specs/extension-points.yaml`): parse, validate, find them in a checkout (`fleet`) or an installation (`installed`), join them by provider id (`Catalogue`) and check the joined rules |
| `prvd-conn` | connection types (`specs/connections/<type>.yaml`) and connections: where one lives (family-local first, then shared, then the type's legacy directories), secrets only by reference (`<field>_file` 0600 · `<field>_env` · `<field>_ref`; inline refused by name), `Secret` (zeroized, never printed), `SecretDir`; one-word references `env:` · `file:` · `vault:<connection>/<path>#<field>` (`Reference`) and, with the feature `vault`, HashiCorp Vault KV v2 reads (`vault::kv_read`) |
| `prvd-protocol` | the provider protocol: one JSON request on stdin, JSON Lines events on stdout, exit codes 0 · 1 · 2 · 3 · 124 · 130; `call` (the host's side, with deadline, SIGTERM and grace) and `serve` (the provider's side) |
| `aoex-prvd` | the command |

**Dependency direction.**

- ao-prvd depends on no family: its leaf crates are crates.io only.
- `aoex-prvd` links ao-clap's `command-spec` for the two syntax orders, without its `exits` feature (the one that links `prvd-manifest`).
- Families depend on its leaf crates, as on ao-base.
- The contracts stay with their hosts (`TaskRunner` in wfen, `SnapshotProvider` in fndn).
- No tag-pin cycle can form.

## The command

```
aoex prvd list [--point P] [--state S] [--class C]   the provider × extension-point matrix, by class
aoex prvd show --provider <provider>                  one provider joined from its parts
aoex prvd check [--provider <provider>] [--strict true]    the parts, each and joined; exit 1 on an error
aoex prvd test provider --provider P [--operation OP]    the conformance kit against the provider's program
aoex prvd create part --provider P --point F.P … --dir D   the scaffold of an external provider (python, go or line)
aoex prvd check versions [--provider P] [--release R]     the version gate: requires.families against the families' releases
aoex prvd list connections · connections types · show|check connection T/N   never prints a secret
aoex prvd check secret --secret <ref>               env:N · file:/p · vault:<conn>/<path>#<field>
aoex prvd read secret --secret <ref>                the value, only into a pipe (a step: no card)
aoex prvd points                           the extension points the families host
aoex prvd catalogue --fleet-root <dir> [--out F] [--check true]   the fleet catalogue
aoex prvd catalogue --fleet-root <dir> --events true [--out F] [--check true]   the event-type catalogue (specs/catalogs/events.yaml)
aoex prvd help [forms|manifest|points|connections|secrets|protocol|scope|versions|classes]
```

What it reads:

- `--fleet-root <dir>`: a checkout (`ao-*/specs/providers/`);
- else the installation `$AO_HOME`: `<family>/specs/providers/`, the drop-ins `<family>/providers/<p>/` and `prvd/providers/<p>/`.

**Both command forms (D17):**

- `aoex prvd <family> list` and `aoex <family> prvd list` are one command; the `aoex` dispatcher rewrites the second into the first.
- `--package <family>` is the third spelling.
- The first word after `prvd` is a family id or a verb, so no family may be named like a verb: `check` and the dispatcher refuse one.
- A two-word command may be typed in the other order (`connections list` is `list connections`), in every form.

Exit codes: 0 done · 1 failed (a check with errors, a secret that cannot be
read) · 2 usage · 3 no such provider, family or connection.

## What lives here

```
ao-prvd/
├── lib/manifest/       prvd-manifest
├── lib/conn/           prvd-conn
├── lib/protocol/       prvd-protocol
├── cli/                aoex-prvd (man/ generated)
├── specs/connections/  the connection types (sap, veeam, ssh, kubernetes,
│                        servicenow, informatica, the five foreign WLA products)
├── specs/catalogs/provider-classes.yaml   the provider classes (workflow, workload, database …) — by hand
├── specs/catalogs/providers.yaml   the fleet catalogue — GENERATED, never edited
├── specs/catalogs/events.yaml      the event-type catalogue — GENERATED, never edited
├── specs/configs/settings.yaml     prvd's settings (prvd.connections.dir)
├── specs/run/cli/cli.yaml          the CLI spec — GENERATED
└── docs/md/prvd.md                 the reference
```

Regenerate after a change:

- `scripts/aoex.sh prvd generate specs-cli`
- `scripts/aoex.sh prvd generate man`
- `aoex-prvd catalogue --fleet-root <fleet> --out specs/catalogs/providers.yaml`

## Status

Wave 1 of the provider concept is built:

- the three crates and the command;
- the connection types of wave 1;
- the catalogue generator;
- wfen's parts for its built-in runners (`wfen/specs/providers/`);
- the SAP provider's main part (ao-sapi).

It is built outside the fleet directory and moves in with its GitHub repository.

Planned:

- `share` / `unshare` / `install`;
- `connections add`;
- the version gate `check-provider-versions`;
- the external `describe` handshake in `check`;
- wfen's `ExternalRunner` and `aoex-sapi prvd`.

## Docs

[docs/md/prvd.md](docs/md/prvd.md) — the reference: parts, points,
connections, secrets, the protocol, scopes, the catalogue.

## Diagrams

- Every picture below is generated by `aoex diag` from a source AO holds — never drawn by hand; `aoex diag export --docs` on this page redraws them, and the fleet gate check-doc-diagrams fails on a stale one.
- The terms: a DAG (directed acyclic graph) has arrows one way and no path that comes back — a card, a build order, a chain; a DG (directed graph) may have one — the families' needs, a network, a state machine.

- As a UML component: what it uses, what uses it, the daemons it ships.

<!-- diag:view uml_component_prvd -->
![UML: prvd — components](docs/diagrams/types/uml_component_prvd.svg)
