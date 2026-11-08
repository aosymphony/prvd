---
kind: reference
topic: configs
---

# PRVD configs

*What configures AO Providers: its one setting, the environment variables it reads, the connection files and where its state is kept. Connections are not settings: they are named objects with secrets referenced, never inline ([`prvd.md`](prvd.md) §4).*

## The setting

| Setting | Variable | Default | Meaning |
|---|---|---|---|
| `prvd.connections.dir` | `AO_CONNECTIONS_DIR` | empty = `$AO_HOME/config/connections` | the directory of the shared connections, `<dir>/<type>/<name>.yaml` |

- Declared in `specs/configs/settings.yaml` (group `connections`, scope estate, store `ao-env`).
- Changed with `aoex cfgs set prvd.connections.dir <dir>` or in the GUI's Configuration window.

## The environment variables

| Variable | Meaning |
|---|---|
| `AO_HOME` | the installation `aoex prvd` reads (`--home`) |
| `AO_DATA` | where the lifecycle is kept: the variable, else `$AO_HOME/config/ao.env`, else `/dat/ao` |
| `AO_CONNECTIONS_DIR` | the shared connections directory |
| `AO_CONNECTION_<TYPE>` | the connection name of a type when no flag or step names one, else `default` |
| `AO_OUTPUT`, `AO_MODE` | `--output text\|json`; json when `AO_MODE=agent` |
| `AO_ACCOUNT`, `AO_USER` | who a lifecycle transition is recorded for (else `USER`, `LOGNAME`) |

## Where a connection is found

First match wins:

1. family-local — `$AO_HOME/config/<family>/connections/<type>/<name>.yaml`;
2. shared — `$AO_HOME/config/connections/<type>/<name>.yaml`, or under `prvd.connections.dir`;
3. the type's legacy directories — `$AO_HOME/config/sap/<name>.yaml` ….

- A secret is a reference: `<field>_file` (mode 0600), `<field>_env` or `<field>_ref`; an inline secret is refused by name.

## The files it ships

| File | What it is |
|---|---|
| `specs/connections/<type>.yaml` | the 21 connection types |
| `specs/catalogs/provider-classes.yaml` | the 18 provider classes, by hand |
| `specs/catalogs/providers.yaml`, `events.yaml`, `exits.yaml` | the generated catalogues ([`results.md`](results.md)) |
| `specs/deploy/host/repo.conf` | `CLASS=substrate`, `BINS="aoex-prvd"`, `INSTALL_STEPS="bin man specs docs"` |

## Where its state is kept

| Path | Holds |
|---|---|
| `$AO_DATA/state/prvd/lifecycle.json` | the decisions per (provider, family): active · suspended · deactivated, and the last probe |
| `$AO_DATA/state/prvd/audit.jsonl` | one line per transition |
| `$AO_HOME/<family>/providers/<provider>/` | a provider installed for one family (local scope) |
| `$AO_HOME/prvd/providers/<provider>/` | a provider shared by every family whose point it fills |
