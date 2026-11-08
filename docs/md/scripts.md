---
kind: reference
topic: scripts
---

# PRVD scripts

*The shell entry point of AO Providers and the shell forms of its cards. The commands themselves are in [`commands.md`](commands.md).*

## The entry point

- `scripts/aoex.sh` — the family's one shell entry point over every developer verb: `run`, `install`, `uninstall`, `verify`, `generate`, `list`, `example`, `test`.
- It delegates to the fleet driver in `ao-ao/scripts`; every argument passes through (`--help` for the surface).

```sh
scripts/aoex.sh prvd install host      # install the family on this host
scripts/aoex.sh prvd verify host       # every installed file as written
```

## The shell forms of the cards

- `scripts/wf/atomic/<command>.sh` — the standalone shell form of a generated card of `specs/run/wf/atomic/`, the compiled command as plain shell, for a host without the workflow engine.
- They are written from the cards by `ao-ao/scripts/build/gen-wf-scripts.py` and are never edited by hand; the card is the source.
- 12 of the 20 cards have one:

| Script | Card |
|---|---|
| `atomic/help.sh`, `list.sh`, `show.sh`, `check.sh`, `points.sh` | the catalogue's readers |
| `atomic/connections.list.sh`, `connections.types.sh`, `connections.show.sh`, `connections.check.sh` | `connections …` |
| `atomic/secret.check.sh`, `secret.read.sh` | `secret …` |
| `atomic/catalogue.sh` | `catalogue` |

- The lifecycle cards (`status`, `activate`, `deactivate`, `suspend`, `resume`, `probe`, `admit`, `audit`) have no shell form yet; regenerating the scripts writes them.

## The generators are commands

- The three generated catalogues are written by `aoex prvd catalogue`, not by a script ([`results.md`](results.md)).
- PRVD has no `specs/provision/`: it provisions no provider; the providers stay in their families ([`providers.md`](providers.md)).
