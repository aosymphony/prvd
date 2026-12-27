---
kind: reference
topic: scripts
---

# PRVD scripts

*The shell entry point of AO Providers and the shell forms of its cards. The commands themselves are in [`commands.md`](commands.md).*

## The entry point

- `scripts/aoex.sh` delegates every command to the fleet driver: [the entry point](../../../ao/docs/md/scripts.md#the-entry-point).

## The shell forms of the cards

- `scripts/wf/atomic/<command>.sh` — the standalone shell form of a generated card of `specs/run/wf/atomic/`, the compiled command as plain shell, for a host without the workflow engine.
- They are written from the cards by `ao/scripts/build/gen-wf-scripts.py` and are never edited by hand; the card is the source.
- Every one of the 40 cards has one, named like the card (`list.connections.yaml` → `list.connections.sh`).
- `read secret` is a step and has neither a card nor a script.

## The generators are commands

- The three generated catalogues are written by `aoex prvd catalogue`, not by a script ([`results.md`](results.md)).
- PRVD has no `specs/provision/`: it provisions no provider; the providers stay in their families ([`providers.md`](providers.md)).
