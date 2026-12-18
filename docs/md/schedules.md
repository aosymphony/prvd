---
kind: reference
topic: schedules
---

# PRVD schedules

*AO Providers ships no schedule, and no card of it carries `scheduled:`. Schedules, calendars and triggers are the workflow engine's ([`wfen/docs/md/schedules.md`](../../../wfen/docs/md/schedules.md)); PRVD decides whether a schedule that names a provider fires.*

## A suspended provider holds its schedules

- `aoex prvd suspend --provider <provider> --family F --reason R [--until T]` — every schedule of a card of F that names the provider holds (WFEN4015W) until `resume` or until `T`.
- `T` is `30m`, `2h`, `3d`, `1w`, epoch seconds or an RFC 3339 time.
- A held slot is not fired and is not a failure; the next slot after the resume fires as usual.
- `deactivate` holds them too, until `activate`.

## Scheduling a PRVD command

- A PRVD card (`probe`, `check`, `catalogue`) can be bound to a schedule like any family's command, through the workflow engine's schedule map: `aoex wfen schedule map assign --family prvd --command <card> --schedule S`.
- PRVD ships no such assignment.

## In the GUI

- Schedules → Time → Schedule list: the schedules.
- Providers → Overview: the providers and their states.
