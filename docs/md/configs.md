---
kind: reference
topic: configs
---

# PRVD configs

*What configures AO Providers: its five settings, the environment variables it reads, the connection files and where its state is kept. Connections are not settings: they are named objects with secrets referenced, never inline ([`prvd.md`](prvd.md) §4).*

## The settings

| Setting | Variable | Default | Meaning |
|---|---|---|---|
| `prvd.connections.dir` | `AO_CONNECTIONS_DIR` | empty = `$AO_HOME/config/connections` | the directory of the shared connections, `<dir>/<type>/<name>.yaml` |
| `prvd.secrets.dir` | `AO_PRVD_SECRETS_DIR` | empty = `$AO_HOME/secrets` | the estate's secrets directory: where a connection's relative `<field>_file` is read from when it is not beside the connection |
| `prvd.external.cancel-grace-secs` | `AO_PRVD_EXTERNAL_CANCEL_GRACE_SECS` | 30 | the seconds an external provider's program has after SIGTERM before SIGKILL (1 to 3600) |
| `prvd.external.allow` | `AO_PRVD_EXTERNAL_ALLOW` | `all` | which external providers may run: `all` · `enterprise` · `certified-only` |
| `prvd.external.changed` | `AO_PRVD_EXTERNAL_CHANGED` | `warn` | a program that is not the one that was activated: `warn` · `refuse` (until the provider is activated again) |
| `prvd.certification.expiring-days` | `AO_PRVD_CERTIFICATION_EXPIRING_DAYS` | 90 | the days before a certificate's `valid_until` from which `aoex prvd check` reports it as expiring; `--expiring-within DAYS` sets it for one call |

- Declared in `specs/configs/settings.yaml` (groups `connections`, `runs`, `security`, `certification`; scope estate, store `ao-env`).
- Changed with `aoex cfgs set key --key <key> --value <value>` or in the GUI's Configuration window.
- What reads each one: [`prvd.md`](prvd.md) §4a.
- A provider's own tunables are settings of the family that holds its part; the part names their keys (`settings:`).

## The environment variables

| Variable | Meaning |
|---|---|
| `AO_HOME` | the installation `aoex prvd` reads (`--home`) |
| `AO_DATA` | where the lifecycle is kept: the variable, else `$AO_HOME/config/ao.env`, else `/dat/ao` |
| `AO_CONNECTIONS_DIR` | the shared connections directory |
| `AO_PRVD_SECRETS_DIR` | the estate's secrets directory |
| `AO_PRVD_EXTERNAL_CANCEL_GRACE_SECS`, `AO_PRVD_EXTERNAL_ALLOW`, `AO_PRVD_EXTERNAL_CHANGED` | the settings of external providers |
| `AO_EDITION` | the installation's edition, read when `prvd.external.allow` is `enterprise` |
| `AO_PRVD_CERTIFICATION_EXPIRING_DAYS` | the days before a certificate's end from which `check` reports it |
| `AO_CONNECTION_<TYPE>` | the connection name of a type when no flag or step names one, else `default` |
| `AO_OUTPUT`, `AO_MODE` | `--output text\|json`; json when `AO_MODE=agent` |
| `AO_ACCOUNT`, `AO_USER` | who a lifecycle transition is recorded for (else `USER`, `LOGNAME`) |
| `AO_PRVD_SDLC` | the program `provision`, `deprovision`, `start`, `stop` and `update` call instead of `aoex sdlc` (its leading words) |

## Where a connection is found

First match wins:

1. family-local — `$AO_HOME/config/<family>/connections/<type>/<name>.yaml`;
2. shared — `$AO_HOME/config/connections/<type>/<name>.yaml`, or under `prvd.connections.dir`;
3. the type's legacy directories — `$AO_HOME/config/sap/<name>.yaml` ….

- A secret is a reference: `<field>_file` (mode 0600), `<field>_env` or `<field>_ref`; an inline secret is refused by name.

## Where a provider's instance is found

The form this estate uses for a provider; first match wins:

1. family — `$AO_HOME/config/<family>/providers/<provider>/instance.yaml`;
2. estate — `$AO_HOME/config/providers/<provider>/instance.yaml`.

- No file means external: the default, nothing recorded.
- `form` is `container`, `vm` or `external`.
- A container or VM names `platform` (the vcft or vvft platform), `target`, the recipe's `family` and `recipe`, and its `endpoint`.
- An external system names its `endpoint` and its `connection` (`<type>/<name>`), or `credentials` as a reference where it has no connection type.
- `health` (ok · failed · stopped · unknown, when, why) and `provisioned` (when, by whom) are written by `provision` and `connect`; `start`, `stop` and `update` write the health again.
- It is written by `set instance`, `provision`, `connect` and `add provider`, removed by `deprovision`; an AO update never touches it.
- The unit of a container that survives a reboot is not in it: sdlc's installation record names it (`aoex sdlc provider status --provider <provider> --output json`, `persist`).
- A connection `connect` writes holds the credentials as a reference: `<field>_env`, `<field>_file`, or `<field>_ref` for `vault:<connection>/<path>#<field>` and the store references.
- The same directory holds the provider's `settings.yaml` (the values of its recipe's settings) and `secrets/` (the secret files sdlc made, the directory mode 0700).

## The files it ships

| File | What it is |
|---|---|
| `specs/connections/<type>.yaml` | the 23 connection types |
| `specs/catalogs/provider-classes.yaml` | the 28 provider classes and their subclasses, by hand |
| `specs/catalogs/providers.yaml`, `events.yaml`, `exits.yaml` | the generated catalogues ([`results.md`](results.md)) |
| `specs/deploy/host/repo.conf` | `CLASS=substrate`, `BINS="aoex-prvd"`, `INSTALL_STEPS="bin man specs docs"` |

## Where its state is kept

| Path | Holds |
|---|---|
| `$AO_DATA/state/prvd/lifecycle.json` | the decisions per (provider, family): active · suspended · deactivated, and the last probe |
| `$AO_DATA/state/prvd/audit.jsonl` | one line per transition |
| `$AO_DATA/state/prvd/instances.jsonl` | one line per change of an instance: set instance, provision, deprovision, start, stop, update (updated · rolled back · failed), connect, add provider |
| `$AO_DATA/state/prvd/discover/<provider>.json` | the last answer of `discover provider` for a provider: state, message, the discoverer, disc's result or the identity |
| `$AO_DATA/state/prvd/discover.jsonl` | one line per `discover provider` run: when, who, provider, state, message |
| `$AO_HOME/config/providers/<provider>/discover.toml` · `discover.json` | the config a driver fabric or a registry discoverer reads when `discover provider` runs it (the operator's file; secrets by reference) |
| `$AO_HOME/<family>/providers/<provider>/` | a provider installed for one family (local scope) |
| `$AO_HOME/prvd/providers/<provider>/` | a provider shared by every family whose point it fills |

<!-- GENERATED by ao-ao/scripts/build/gen-firewall-docs.py — do not edit; source: specs/deploy/host/ports.yaml -->
## Firewall configuration

The ports the prvd family listens on, and what opens them.
The zone, the GUI and REST port blocks, the services `ao-gui` and `ao-api`, and opening or checking a port by hand are the same for every family: [the fleet's firewall](../../../ao/docs/md/firewall.md).

| port | proto | what | binds by default | opened by |
|---|---|---|---|---|
| 7830 | tcp | the GUI (its port P in `$AO_DATA/ao/guip-ports.map`) | 127.0.0.1 (`AO_GUIP_HOST`) | service `ao-gui` |

- 7830 is the reference host's value of P.
<!-- END GENERATED firewall -->
