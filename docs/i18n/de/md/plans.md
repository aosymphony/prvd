---
kind: reference
topic: plans
translated_from: {source: md/plans.md, sha256: f3c1969f92aa3f013aab9e964f9c6cd7445d8b4e5bcd094e59293b44a8e31b37, lang: de}
---

# PRVD-Pläne

*AO Providers liefert keinen Plan und plant nichts Eigenes: Seine Kommandos sind schnelle Lesezugriffe und Entscheidungen, keine geplante Arbeit. Pläne gehören der Workflow-Engine ([`wfen/docs/md/plans.md`](../../../wfen/docs/md/plans.md)); PRVD ändert über den Lebenszyklus eines Providers, was in ihnen steht.*

## Wie der Lebenszyklus eines Providers den Plan erreicht

- Eine Karte, deren Schritt einen Provider nennt, der für seine Familie ausgesetzt oder deaktiviert ist, läuft nicht: Ihr Lauf wird abgewiesen, bevor ein Schritt beginnt (WFEN4014E).
- Ein Zeitplan einer solchen Karte hält an (WFEN4015W): Der Termin wird nicht ausgelöst und ist kein Fehler; der nächste Termin nach `resume` wird wie gewohnt ausgelöst.
- `suspend --until T` endet von selbst bei `T`, so lässt sich ein Wartungsfenster eines fremden Systems im Voraus setzen.

## So sehen Sie es

```sh
aoex wfen plan --hours 24          # what runs in the next 24 hours
aoex prvd status --family wlen     # which of wlen's providers are not active, and why
```

- GUI: Plans → Definitions, Plans → Schedule map; Providers → Overview für die Zustände der Provider.
