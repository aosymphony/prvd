---
kind: manifesto
area: common
translated_from: {source: md/manifesto.md, sha256: 6ca8cec4388d52bf6f0d7777a79b63191ad81af3a651b55963e6a9e1407c3906, lang: de}
---

# Das Provider-Manifest

*Den Provider steuern, nicht seinen Host.*

`prvd` ist das Substrat, das die Provider der Flotte zusammenführt: das Manifest-Schema, die Verbindungen und Secret-Referenzen, das Provider-Protokoll außerhalb des Prozesses und den Katalog jedes externen Systems, mit dem die Flotte arbeitet. Es steht unter dem AO-Manifest und dem Substrat-Credo. Bei dieser Arbeit haben wir zu schätzen gelernt:

- **Die eigene Schnittstelle des Providers** mehr als Zugang zu seiner Maschine
- **Den neben seinem Code deklarierten Provider** mehr als ein zentrales Register von Kopien
- **Secrets per Referenz** mehr als Secrets in Dateien
- **Ein Protokoll für jedes externe Programm** mehr als einen Adapter je Aufruf

## Thesen

- **1** Ein Provider ist alles, was die Flotte mit einem externen System tut.
  - **1.1** SAP, Slurm, Veeam, ein Storage-Array: Jedes ist ein Provider, welche Familien es auch nutzen.
- **2** AO steuert den Provider über das, was der Provider anbietet.
  - **2.1** Seine API, sein Kommando, sein Protokoll. Keine Shell auf dem Host, auf dem er gerade läuft.
  - **2.2** Wo er lebt, kann sich ändern. Wie er gesteuert wird, nicht.
- **3** Provider bleiben in ihren Familien.
  - **3.1** Jede Familie deklariert, was sie mit einem Provider tut, neben dem Code, der es tut.
  - **3.2** prvd führt die Teile zusammen und prüft sie; es verschiebt nichts.
  - **3.3** Jede Familie wählt ihre Provider für ihren eigenen Zweck.
- **4** Eine Familie bietet Erweiterungspunkte an; ein Provider füllt sie.
  - **4.1** Jeder Punkt hat einen versionierten Vertrag, gepflegt von der Familie, die ihn anbietet.
- **5** Ein Secret wird nie dort geschrieben, wo es benutzt wird.
  - **5.1** Eine Verbindung nennt ihr Secret: eine Datei, eine Variable, einen Vault-Eintrag. Es wird nie ausgegeben.
- **6** Ein externer Provider spricht ein Protokoll.
  - **6.1** Eine Anfrage hinein, Ereignisse heraus, ein bekannter Exit. Jede Sprache kann es sprechen.
- **7** Der Katalog zeigt jeden Provider gegen jeden Punkt, wie er steht.
  - **7.1** Was deklariert und nicht gebaut ist, wird als solches gezeigt.

## Maximen

1. *Wer den Host steuert, besitzt die Probleme des Providers ebenso wie seine Kräfte.*
2. *Ein einmal kopiertes Secret ist ein überall kopiertes Secret.*
