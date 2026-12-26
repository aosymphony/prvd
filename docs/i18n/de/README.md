---
translated_from: {source: ../README.md, sha256: b69b0e249d92c5c1178a8c1ce8eab3c6778b3a6d82fe119a5a00e87cfeaac7c6, lang: de}
---

# prvd — Provider

**Ein externes System, alles, was die Flotte damit tut, deklariert neben
dem Code, der es tut.**

- Eine Familie *beherbergt* Erweiterungspunkte (`wfen.runner`, `snap.snapshot`, `emit.emitter` …).
- Ein *Provider* — SAP, Slurm, Veeam, NetApp ONTAP — füllt sie mit *Beiträgen*, deklariert in *Manifestteilen*: eine `specs/providers/<provider>.yaml` in jeder Familie, die Code dafür hält.
- prvd ist das Framework, das sie verbindet: das Manifestschema, die gemeinsamen Verbindungstypen und Secret-Referenzen, das Provider-Protokoll außerhalb des Prozesses, der Flottenkatalog und `aoex prvd`.
- Die Provider bleiben, wo sie sind, damit das Framework nie ein großes Repo wird.
- Das Design ist [ao/docs/md/provider-concept.md](../ao/docs/md/provider-concept.md).

> **Substrat · gemeinsam** · Oberflächen: **CLI** (`aoex-prvd`) + **Bibliotheken** (`prvd-manifest`, `prvd-conn`, `prvd-protocol`, `prvd-lifecycle`, `prvd-lib-bmc-redfish`)

## Die Crates

| Crate | was es ist |
|---|---|
| `prvd-manifest` | ein Teil (`specs/providers/<p>.yaml`) und eine Host-Datei (`specs/extension-points.yaml`): parsen, validieren, in einem Checkout (`fleet`) oder einer Installation (`installed`) finden, nach Provider-ID verbinden (`Catalogue`) und die verbundenen Regeln prüfen |
| `prvd-conn` | Verbindungstypen (`specs/connections/<type>.yaml`) und Verbindungen: wo eine liegt (zuerst familienlokal, dann gemeinsam, dann die alten Verzeichnisse des Typs), Secrets nur per Referenz (`<field>_file` 0600 · `<field>_env` · `<field>_ref`; inline mit Namen abgewiesen), `Secret` (genullt, nie ausgegeben), `SecretDir`; Ein-Wort-Referenzen `env:` · `file:` · `vault:<connection>/<path>#<field>` (`Reference`) und, mit dem Feature `vault`, Lesezugriffe auf HashiCorp Vault KV v2 (`vault::kv_read`) |
| `prvd-protocol` | das Provider-Protokoll: eine JSON-Anfrage auf stdin, JSON-Lines-Ereignisse auf stdout, Exit-Codes 0 · 1 · 2 · 3 · 124 · 130; `call` (die Seite des Hosts, mit Frist, SIGTERM und Schonfrist) und `serve` (die Seite des Providers) |
| `prvd-lifecycle` | der Zustand eines Providers je Familie (active · suspended · deactivated …), die Zulassung, nach der ein Host vor einem Lauf fragt, das Audit der Übergänge |
| `prvd-lib-bmc-redfish` | der gemeinsame Client des Management-Controllers eines Servers (Redfish): disc liest damit, das Fencing von vvft ruft ihn auf; getestet gegen Mockups |
| `aoex-prvd` | das Kommando |

**Abhängigkeitsrichtung.**

- prvd hängt von keiner Familie ab: Seine Blatt-Crates kommen nur von crates.io.
- `aoex-prvd` linkt `command-spec` von clap für die beiden Syntaxreihenfolgen, ohne dessen Feature `exits` (das, das `prvd-manifest` linkt).
- Familien hängen von seinen Blatt-Crates ab, wie von base.
- Die Verträge bleiben bei ihren Hosts (`TaskRunner` in wfen, `SnapshotProvider` in fndn).
- Kein Zyklus von Tag-Festlegungen kann entstehen.

## Das Kommando

```
aoex prvd list [--point P] [--state S] [--class C]   the provider × extension-point matrix, by class
aoex prvd show --provider <provider>                  one provider joined from its parts
aoex prvd check [--provider <provider>] [--strict true]    the parts, each and joined; exit 1 on an error
aoex prvd test provider --provider P [--operation OP]    the conformance kit against the provider's program
aoex prvd create part --provider P --point F.P … --dir D   the scaffold of an external provider (python, go or line)
aoex prvd check versions [--provider P] [--release R]     the version gate: requires.families against the families' releases
aoex prvd list connections · connections types · show|check connection --connection T/N   never prints a secret
aoex prvd check secret --secret <ref>               env:N · file:/p · vault:<conn>/<path>#<field>
aoex prvd read secret --secret <ref>                the value, only into a pipe (a step: no card)
aoex prvd points                           the extension points the families host
aoex prvd catalogue --fleet-root <dir> [--out F] [--check true]   the fleet catalogue
aoex prvd catalogue --fleet-root <dir> --events true [--out F] [--check true]   the event-type catalogue (specs/catalogs/events.yaml)
aoex prvd status · activate · deactivate · suspend · resume · probe · admit · audit    a provider's lifecycle per family
aoex prvd add provider · connect · provision · start · stop · update · deprovision · uninstall    a provider of this estate
aoex prvd help [forms|manifest|points|connections|secrets|protocol|scope|delivery|versions|classes]
```

Was es liest:

- `--fleet-root <dir>`: einen Checkout (`op/<family>/specs/providers/`, `cl/<family>/specs/providers/`);
- sonst die Installation `$AO_HOME`: `<family>/specs/providers/`, die Drop-ins `<family>/providers/<p>/` und `prvd/providers/<p>/`.

**Beide Kommandoformen (D17):**

- `aoex prvd <family> list` und `aoex <family> prvd list` sind ein Kommando; der `aoex`-Dispatcher schreibt das zweite in das erste um.
- `--package <family>` ist die dritte Schreibweise.
- Das erste Wort nach `prvd` ist eine Familien-ID oder ein Kommando, daher darf keine Familie wie ein Kommando heißen: `check` und der Dispatcher weisen eine solche ab.
- Ein Kommando aus zwei Wörtern darf in der anderen Reihenfolge eingegeben werden (`connections list` ist `list connections`), in jeder Form.

Exit-Codes: 0 erledigt · 1 fehlgeschlagen (eine Prüfung mit Fehlern, ein Secret, das nicht
gelesen werden kann) · 2 Bedienung · 3 kein solcher Provider, keine solche Familie oder Verbindung.

## Was hier liegt

```
prvd/
├── lib/manifest/       prvd-manifest
├── lib/conn/           prvd-conn
├── lib/protocol/       prvd-protocol
├── lib/lifecycle/      prvd-lifecycle
├── lib/bmc-redfish/    prvd-lib-bmc-redfish
├── sdk/                the provider's side of the protocol in Python and Go
├── cli/                aoex-prvd (man/ generated)
├── specs/connections/  the connection types (sap, veeam, ssh, kubernetes,
│                        servicenow, informatica, vault, the identity providers,
│                        the five foreign workflow products …: 23)
├── specs/catalogs/provider-classes.yaml   the provider classes (workflow, workload, database …) — by hand
├── specs/catalogs/providers.yaml   the fleet catalogue — GENERATED, never edited
├── specs/catalogs/events.yaml      the event-type catalogue — GENERATED, never edited
├── specs/catalogs/exits.yaml       the exit-point catalogue — GENERATED, never edited
├── specs/configs/settings.yaml     prvd's five settings
├── specs/run/cli/cli.yaml          the CLI spec — GENERATED
└── docs/md/prvd.md                 the reference
```

Nach einer Änderung neu erzeugen:

- `scripts/aoex.sh prvd generate specs-cli`
- `scripts/aoex.sh prvd generate man`
- `aoex-prvd catalogue --fleet-root <fleet> --out specs/catalogs/providers.yaml`

## Status

Gebaut:

- die Bibliotheks-Crates und das Kommando;
- 23 Verbindungstypen und die drei Katalog-Generatoren;
- der Lebenszyklus je Familie, die Lieferformen (Container, VM, extern), das Konformitäts-Kit, das Gerüst, die Versionssperre (`check versions`, vom Gate der Flotte ausgeführt) und der Handshake `describe` (`check --describe true`);
- die Teile von 42 Familien, darunter die Runner von wfen und der Hauptteil des SAP-Providers (sapi).

Nicht gebaut:

- `share` und `unshare` eines Providers, `install` aus einem signierten Bundle (`share connection` ist gebaut);
- `add connection`: `connect` schreibt die Verbindung eines externen Systems, jede andere wird von Hand geschrieben;
- `ExternalRunner` von wfen und `aoex-sapi prvd`: Der eine Punkt, der externe Programme über das Protokoll aufruft, ist `secm.reader` von secm, getestet gegen Ersatz.

## Doku

[docs/md/prvd.md](docs/md/prvd.md) — die Referenz: Teile, Punkte,
Verbindungen, Secrets, das Protokoll, Geltungsbereiche, der Katalog.

## Diagramme

- Jedes Bild unten erzeugt `aoex diag` aus einer Quelle, die AO hält — nie von Hand gezeichnet; `aoex diag export --docs` auf dieser Seite zeichnet sie neu, und die Gate-Prüfung check-doc-diagrams der Flotte schlägt bei einem veralteten Bild fehl.
- Die Begriffe: Ein DAG (gerichteter azyklischer Graph) hat Pfeile in eine Richtung und keinen Pfad, der zurückführt — eine Karte, eine Build-Reihenfolge, eine Kette; ein DG (gerichteter Graph) darf einen haben — die Abhängigkeiten der Familien, ein Netzwerk, ein Zustandsautomat.

- Als UML-Komponente: was sie nutzt, wer sie nutzt, die Daemons, die sie mitbringt.

<!-- diag:view uml_component_prvd -->
![UML: prvd — Komponenten](docs/diagrams/types/uml_component_prvd.svg)
