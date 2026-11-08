---
kind: reference
topic: policies
---

# PRVD policies

*AO Providers has no parameter policies: `aoex prvd` has no `policy` verb and its calls take no `--policy`. What governs a provider here is its lifecycle decision per family, the rights that guard it, and the rules `aoex prvd check` holds the parts to.*

## The lifecycle decisions

| Command | Permission | Decision |
|---|---|---|
| `aoex prvd activate <provider> --family F` | provider-admin | active |
| `aoex prvd deactivate <provider> --family F [--reason R]` | provider-admin | deactivated |
| `aoex prvd suspend <provider> --family F --reason R [--until T]` | provider-admin | suspended, until resumed or until `T` |
| `aoex prvd resume <provider> --family F` | provider-operator | active again |

- The permissions are named in each verb's card (`permission:`); the rights are ao-user's.
- Every decision is kept in `$AO_DATA/state/prvd/lifecycle.json` and every transition is a line of `$AO_DATA/state/prvd/audit.jsonl` (`aoex prvd audit`).

## The rules a part is held to

- `aoex prvd check`: one class per provider, one title, certified parts share one version, points that exist, contracts that match, a selection key claimed by one provider, connection types that exist, no family named like a prvd verb.
- A secret is never inline in a connection: a key that looks like a secret is refused by name ([`prvd.md`](prvd.md) §4).
- `shareable: false` in a part forbids sharing it ([`prvd.md`](prvd.md) §6).

## Parameter policies elsewhere

- The families that use providers keep their own parameter policies (for example [pkmg's](../../../ao-pkmg/docs/md/policies.md)).
