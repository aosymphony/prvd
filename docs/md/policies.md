---
kind: reference
topic: policies
---

# PRVD policies

*The stored, named parameters of `aoex prvd`, and what governs a provider. prvd's parameter policies are the fleet policy (clap `policy-lib`), the same model, store and precedence as in [every family](../../../ao/docs/md/policies.md#parameter-policies-in-every-family). What governs a provider is its lifecycle decision per family, the rights that guard it, and the rules `aoex prvd check` holds the parts to.*

## Parameter policies

- The commands a policy may be set for: every command of `aoex prvd` (`aoex prvd get policy --command "<command>"` shows one's).
- Each command's default policy holds its parameters' defaults; the installer seeds it (`aoex-prvd policy seed`).

```sh
# the contributions of one class in one state, under a name
aoex prvd set policy --command list --name storage-live --class storage --state live
aoex prvd list --policy storage-live

aoex prvd get policy --command list --name storage-live
```

## Storage

- `$AO_DATA/prvd/policies/<command>/versions/` — every version set, kept.

## The lifecycle decisions

| Command | Permission | Decision |
|---|---|---|
| `aoex prvd activate --provider <provider> --family F` | provider-admin | active; the checksums of an external provider's programs are recorded, and activating it again accepts changed ones |
| `aoex prvd deactivate --provider <provider> --family F [--reason R]` | provider-admin | deactivated |
| `aoex prvd suspend --provider <provider> --family F --reason R [--until T]` | provider-admin | suspended, until resumed or until `T` |
| `aoex prvd resume --provider <provider> --family F` | provider-operator | active again |

- The permissions are named in each command's card (`permission:`); the rights are usrm's.
- Every decision is kept in `$AO_DATA/state/prvd/lifecycle.json` and every transition is a line of `$AO_DATA/state/prvd/audit.jsonl` (`aoex prvd audit`).

## The rules a part is held to

- `aoex prvd check`: one class per provider, one title, certified parts share one version, points that exist, contracts that match, a selection key claimed by one provider, connection types that exist, no family named like a prvd command.
- A secret is never inline in a connection: a key that looks like a secret is refused by name ([`prvd.md`](prvd.md) §4).
- `shareable: false` in a part forbids sharing it ([`prvd.md`](prvd.md) §6).
