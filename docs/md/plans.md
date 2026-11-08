---
kind: reference
topic: plans
---

# PRVD plans

*AO Providers ships no plan and plans nothing of its own: its commands are quick reads and decisions, not scheduled work. Plans are the workflow engine's ([`ao-wfen/docs/md/plans.md`](../../../ao-wfen/docs/md/plans.md)); PRVD changes what stands in them through a provider's lifecycle.*

## How a provider's lifecycle reaches the plan

- A card whose step names a provider suspended or deactivated for its family does not run: its run is refused before any step starts (WFEN4014E).
- A schedule of such a card holds (WFEN4015W): the slot is not fired and is not a failure; the next slot after `resume` fires as usual.
- `suspend --until T` ends by itself at `T`, so a maintenance window of an outside system can be set ahead.

## Seeing it

```sh
aoex wfen plan --hours 24          # what runs in the next 24 hours
aoex prvd status --family wlen     # which of wlen's providers are not active, and why
```

- GUI: Plans → Definitions, Plans → Schedule map; Providers → Overview for the providers' states.
