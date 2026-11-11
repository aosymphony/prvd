---
kind: manifesto
area: common
---

# The Providers Manifesto

*Control the provider, not its host.*

`prvd` is the substrate that joins the fleet's providers: the manifest schema, the connections and secret references, the out-of-process provider protocol and the catalogue of every outside system the fleet works with. It answers to the AO manifesto and to the substrate creed. Doing its work, we have come to value:

- **The provider's own interface** over access to its machine
- **The provider declared beside its code** over a central registry of copies
- **Secrets by reference** over secrets in files
- **One protocol for every outside program** over an adapter per call

*What we value less is not thrown away; it serves. But appearances multiply without end, and only two things are infinite: the universe and human stupidity. The work is finite. Where the endless meets the finite, the finite decides.*

**Substance decides; appearance serves.**

## Propositions

- **1** A provider is everything the fleet does with one outside system.
  - **1.1** SAP, Slurm, Veeam, a storage array: each is one provider, whatever families use it.
- **2** AO controls the provider through what the provider offers.
  - **2.1** Its API, its command, its protocol. Not a shell on the host it happens to run on.
  - **2.2** Where it lives may change. How it is controlled does not.
- **3** Providers stay in their families.
  - **3.1** Each family declares what it does with a provider, beside the code that does it.
  - **3.2** prvd joins the parts and checks them; it moves nothing.
  - **3.3** Each family chooses its providers for its own purpose.
- **4** A family hosts extension points; a provider fills them.
  - **4.1** Every point has a versioned contract, kept by the family that hosts it.
- **5** A secret is never written where it is used.
  - **5.1** A connection names its secret: a file, a variable, a vault entry. It is never printed.
- **6** An external provider speaks one protocol.
  - **6.1** One request in, events out, a known exit. Any language can speak it.
- **7** The catalogue shows every provider against every point, as it stands.
  - **7.1** What is declared and not built is shown as such.

## Maxims

1. *Whoever controls the host owns the provider's problems as well as its powers.*
2. *A secret copied once is a secret copied everywhere.*
