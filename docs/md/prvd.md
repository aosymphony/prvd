---
kind: reference
---

# Providers

## Manifest parts, extension points, connections and the provider protocol — what prvd defines and checks

*Consumers: family maintainers declaring a provider part, operators keeping connections, authors of an external provider*

**aomation GmbH**

*Reference*

*Companion documents: [README](../../README.md) · family ao [provider-concept](../../../ao/docs/md/provider-concept.md) (the design and its rulings D1–D17)*

## 1. The idea in one paragraph

A **family** hosts **extension points** — slots with a versioned contract:
`wfen.runner@1` runs one workflow step on an outside system,
`snap.snapshot@1` takes a snapshot. A **provider** is everything the fleet
does with one outside system (SAP, Slurm, Veeam, NetApp ONTAP). It is
declared in **manifest parts**: one `specs/providers/<provider>.yaml` in
each family that holds code for it, beside that code. prvd joins the
parts by provider id; nothing moves out of the families — the providers
stay where they are. A **connection** is a
named instance of a **connection type**; its secrets are only referenced.
An **external** contribution is a program speaking the **provider
protocol**.

## 2. The manifest part

`specs/providers/<provider>.yaml`, in the family that holds the code; the
file is named after the provider.

| field | required | meaning |
|---|---|---|
| `provider` | yes | the product slug, lowercase kebab (`netapp-ontap`, `sap`) — never family-prefixed |
| `title`, `vendor`, `what` | of the provider | display; one part of a provider carries them (`check` refuses a provider none of whose parts does) |
| `class` | yes | the provider class — what kind of outside system it is, a key of the class list below; the parts of one provider name the same one |
| `also` | | further classes it is of too, never the primary one (`kubernetes`: `class: container`, `also: [workload]`) |
| `version` | yes | the provider's own semver for this part — never a crate version (crates stay at 1.0.0), never the product's |
| `supports` | | the product versions the part is written for, as the vendor names them (`PostgreSQL 16`, `vSphere 7.0–8.0`); an entry ending in ` (tested)` was proven by a real run; a `live` part that names `supports` names at least one tested entry, a `planned` or `stub` part names none |
| `state` | yes | `live` · `partial` · `planned` · `stub` |
| `licence` | yes | the licence of the part's code, the family's own: an SPDX identifier — `MIT` · `MPL-2.0` · `Apache-2.0` · `AGPL-3.0-only` — or `Proprietary` |
| `product_licence` | | the licence the VENDOR'S PRODUCT needs, whoever runs it — never the licence of the part's code: `product` (the product's key, lowercase kebab: an identifier, never a licence key), `kinds` (the ways the source names: `perpetual` · `subscription` · `evaluation` · `open-source` · `free`), `evaluation` `{possible, days, extensions, extension_days}`, `source` (the vendor's https address). What the source does not say is left out; one part of a provider records it. Without it the provider reads "not recorded", never "none needed". `aoex prvd show` prints it, `aoex prvd status --output json` carries it beside `connected`, and `aoex lics check providers` holds it against the licence register |
| `systems` | | onto ids the provider covers (`ontos-wl-slurm`) |
| `aliases` | | the id it has in each family's selection key (`disc: prot/veeam`, `migr-registry: net_backup`) |
| `connections` | | connection type ids (defined in prvd, §4) |
| `requires` | | `protocol: [1]` (required of an external contribution), `points: {wfen.runner: 1}`, `families: {wfen: ">=1.0.71"}` — a constraint of clauses joined by `,`: `>=1.1.70`, `>1.1`, `<2`, `<=2.0`, `=1.1.72` (or bare), `^1.1` (same major), `~1.1.70` (same major and minor); checked by `check versions` |
| `certification` | | `[{by, scenario, catalogue, version, status, valid_until, certificate, product_line, extproduct}]`, status `planned` · `in-test` · `certified` · `expired` — the certification records (§2a) |
| `install` | | `scope: local | shared` and `shareable: false` (§6) |
| `delivery` | | the forms it can be provided in: `container: {recipe: …}`, `vm: {recipe: …}`, `external: {}` (§9); not set = external only |
| `added_in` | | a drop-in's key: the family a provider added by hand was added in (`add provider --family <family>`, §6); that family's providers table lists it too; refused in a part shipped with a family |
| `settings` | | the provider's tunables in this family: keys of the settings catalogue of the family that holds the part (`<family>/specs/configs/settings.yaml`), e.g. `[snap.netapp.timeout-secs]`; `show` lists each with its label, default and variable, `check` refuses a key that catalogue does not declare (§4a) |
| `contributes` | yes | one entry per contribution, below |
| `docs`, `gui` | | repo-relative docs; form specs |

One contribution:

| field | meaning |
|---|---|
| `point` | `<family>.<point>`, optionally `@<contract>` |
| `name` | the selection key value in the host family (`runner: slurm` → `slurm`); a sub-selected runner names both (`db/postgresql` = `runner: db` + `DB_TYPE: postgresql`) |
| `load` | `builtin` with `crate:`, or `external` with `exec: {program, args}` |
| `protocol` | external only: a protocol version, or `line` (§5) |
| `operations`, `params` | what it offers; params are fleet vocabulary names |
| `edition` | `tiny` · `enterprise` |
| `state`, `note` | its own state (default: the part's), why |
| `service` | `pkgm.provisioner` only: `{runs, provides, endpoint}` |
| `limits` | external only: what one call may take — `{cpu_percent: 50, memory: 512MiB, tasks: 64, network: true}`; no network unless `network: true` (§5) |

An unknown key is an error, naming it. A typo never passes as a new field.

### Provider classes

The class says what kind of outside system a provider is. The list is `specs/catalogs/provider-classes.yaml`, written by hand and embedded in `prvd-manifest`:

- The hierarchy is class › subclass › product: storage › object › netapp-storagegrid.
- A part without a class, or with a key not in the list, is refused by `aoex prvd check`, by the fleet test and by `aoex prvd catalogue`.
- A class may list subclasses (key, title, what, fabrics); 14 of the 28 classes do.
- A part of a class with subclasses says `subclass: <key>`. A missing subclass, an unknown one, or one on a class without subclasses is refused.
- Two parts of one provider naming different classes or different subclasses are refused too. A provider with a second nature lists it in `also:`.
- The generated catalogue carries `class`, `subclass` and `also` on each provider. Its `classes:` list holds every class in display order with its fabrics and its providers, and each class's subclasses with their fabrics and providers.
- The GUI's Providers windows group their rows by class › subclass, in the order below.
- `aoex prvd list --class <key>` filters by class (the primary class or one in `also`); `--subclass <key>` narrows it to a subclass of the primary class. `aoex prvd show` names the subclass. `aoex prvd help classes` prints the list with the subclasses.
- `fabrics` maps discovered assets to classes and subclasses. An entry is a disc fabric family (`db`) or a fabric id (`db-pg`, `net-f5`); it matches that fabric and every id that continues it after a `-`. A moni watch identity counts by the word before `#` (`stor#fas1` → `stor`).
- A class's fabrics are families. A subclass's are more specific ids, or a family the whole of which is that subclass (`objstor`).
- The longest matching entry decides: `objstor-ceph-rgw` → storage › object; `stor-sys-hpe-clusterstor` → filesystem › distributed, over storage's `stor`.
- An asset matched only by its class's own fabrics gets the class's `default_subclass`; a class without one shows the asset as unspecified.
- A multiprotocol system keeps one default place and names the subclasses it may serve: a class's `multiprotocol:` list holds records of `fabrics` and `protocols` (subclass keys of the class, the default first, two or more).
- The multiprotocol records of storage: `stor-ontap`, `stor-sys-netapp-ontap` → nas, block, object; `stor-pure-fa`, `stor-sys-pure-flasharray` → block, nas; `stor-huawei-dorado`, `stor-sys-huawei-oceanstor-dorado` → block, nas, object; `objstor-ceph` → object, block, nas.
- The parser refuses a protocol that is not a subclass of the class, a record with fewer than two protocols, and a fabric whose default place is not one of its protocols.
- A reader (the dashboards' type sub-windows) shows an asset of such a fabric under every protocol disc discovered on it, one row per subclass; none discovered: under its default alone. `protocols_of_fabric` answers the list.
- disc's storage vendors (`aoex disc stor <vendor>`, fabric `stor-<vendor>`): ontap, pure-fb, hnas are nas; pure-fa, huawei-dorado, fujitsu-eternus are block; storagegrid, huawei-pacific, centera are object; spectrum-archive is tape; spectrum-protect is backup › software.
- An entry is listed once in the whole file; the crate refuses a second. A family no class fits is in `other`'s, with the reason in the file.
- The fabric is the discovery method, which several products may share. The product is an attribute of the discovered asset (its fingerprint), never the fabric.
- The migr and obsv dashboards show one sub-window per class, grouped by subclass, and place each discovered asset by its fabric (`prvd_manifest::class_of_fabric`, `subclass_of_fabric`).

One record per class, in display order. The providers column shows the fleet as the catalogue lists it; a class with subclasses lists its providers in the subclass table.

| key | icon | title | what it is | fabrics | subclasses | providers |
|---|---|---|---|---|---|---|
| `workflow` | ⟳ | Workflow systems | a workflow manager a step is handed to and followed in | `wf`, `bpms`, `rpa` | — | 59 (`aoex prvd list --class workflow`) (also: azure-data-factory, gitlab) |
| `workload` | ▤ | Workload systems | where a task runs | — | `hpc-batch`, `hosts`, `clusters` | 16, by subclass below (also: docker-swarm, ibm-code-engine, kubernetes, nomad, rancher-rke2, red-hat-openshift) |
| `container` | ⬡ | Container platforms | a container runtime or orchestrator managed as a platform | `ctr` | `oci`, `orchestrator`, `system`, `hpc`, `sandboxed`, `wasm`, `non-linux` | 28, by subclass below (also: firecracker, incus, kubevirt, lxd, openshift-virtualization, velero) |
| `cloud` | ☁ | Cloud and serverless | a public cloud's compute services | `cloud` | `compute`, `functions` | 12, by subclass below (also: aws-s3-glacier, azure-blob-storage, azure-local, google-cloud-storage, morpheus, openstack, s3) |
| `database` | ⛁ | Databases | a database a step runs SQL, a procedure or a command in | `db` | `relational`, `document`, `key-value`, `search`, `analytics`, `graph` | 41, by subclass below |
| `data-integration` | ⇶ | Data integration | an ETL or data-integration platform whose tasks and workflows are started and followed, or a converter that carries a schema and its data from one engine into another | `ipaas` | — | azure-data-factory, azure-logic-apps, informatica, make, microsoft-power-automate, n8n, opentext-application-center, ora2pg, zapier |
| `storage` | ▥ | Storage | a storage system | `stor` | `block`, `nas`, `object`, `tape`, `volume-manager` | 40, by subclass below |
| `filesystem` | ◰ | Filesystems | a filesystem, local or shared | `fs`, `filesystem` | `local`, `network`, `distributed` | 18, by subclass below |
| `backup` | ⛨ | Backup and protection | a backup or data-protection product whose jobs, copies and restores are driven | `prot` | `software`, `kubernetes` (default `software`) | 16, by subclass below |
| `virtualization` | ▣ | Virtualization | a hypervisor or virtualization manager | `virt` | `hypervisors`, `managers`, `kubernetes-based` (default `hypervisors`) | 25, by subclass below |
| `network` | ⇄ | Network | a network device | `net` | `switching`, `firewalls`, `load-balancers`, `fibre-channel` | 22, by subclass below |
| `dns-ipam` | ◎ | DNS and IPAM | a DNS service whose zones and records are read and written, or a network source of truth for addresses, prefixes and devices | — | `dns`, `ipam` | 8, by subclass below (also: google) |
| `facility` | ⏚ | Hardware and facility management | a server's management controller or a building's controller read out of band | `bmc`, `facility` | — | bacnet, modbus, redfish |
| `erp` | ◫ | ERP | an enterprise application system reached through its own interfaces | `erp` | — | sap |
| `itsm` | ☰ | ITSM and CMDB | an IT service management system | `itsm` | — | bmc-helix-itsm, jira-service-management, servicenow (also: jira) |
| `identity` | ⚿ | Identity and login | an identity provider an account logs in through, or a directory its users and groups are read from | `idp` | — | active-directory, auth0, authentik, entra, fido-mds, freeipa, gitlab, google, idra, keycloak, okta, openldap, pomerium, zitadel (also: vault-pki) |
| `secrets` | ⚷ | Secrets and certificates | a secrets store, a certificate authority, or a cryptography tool that signs, encrypts and verifies with its keys | — | — | acme, azure-key-vault, cert-manager, cyberark-ccp, cyberark-conjur, ejbca, gnupg, hashicorp-vault, kmip, microsoft-adcs, openbao, openssl, pkcs11, systemd-creds, vault-pki, venafi (also: freeipa) |
| `ai` | ✦ | AI and agents | a language-model API or an agent framework a step calls | — | — | anthropic, command, crewai, deepl, deepseek, google-gemini, langgraph, mistral, ollama, openai |
| `messaging` | ✉ | Messaging and notification | a message bus or a notification destination | `msg` | — | 28 (`aoex prvd list --class messaging`) |
| `monitoring` | ◔ | Monitoring and observability | a monitoring, metrics, logging or tracing system events and measurements are sent to or read from | `obsv` | — | checkmk, datadog, grafana, greptimedb, hitachi-ops-center-analyzer, influxdb-line-protocol, kibana, nagios-xi, opentelemetry-collector, perses, prometheus, prometheus-alertmanager, splunk, syslog, vector (also: elasticsearch, snmp) |
| `file-transfer` | ⇅ | File transfer | a managed file transfer system | `mftr` | — | axway-securetransport, bmc-control-m-mft, cleo-harmony, coviant-diplomat, globalscape-eft, ibm-aspera, ibm-connect-direct, ibm-sterling-file-gateway, jscape-mft-server, solarwinds-serv-u, stonebranch-udm |
| `security` | ☣ | Security scanning | a security scanner a package or a restore is checked by | — | `malware-scan` (default `malware-scan`) | 6, by subclass below (also: wiz) |
| `saas` | ✉ | SaaS applications | a business application its vendor runs as a service | `saas`, `app` | — | microsoft-365, wiz (also: jira) |
| `documents` | ✎ | Office and documents | an office suite, a document or OCR tool, a wiki, or a project planning tool whose documents are read, rendered or edited | — | `office`, `ocr-pdf`, `wiki`, `planning` | 9, by subclass below (also: microsoft-365) |
| `config-as-code` | ⚙ | Configuration and infrastructure as code | a configuration-management or infrastructure-as-code product whose definitions, runs and states are read, written or started | — | `configuration-management`, `infrastructure-as-code` | 12, by subclass below |
| `packages` | ⬚ | Packages and repositories | a package manager, a package repository or registry, or a content and subscription manager whose packages, repositories and entitlements are synced, served or read | — | `package-managers`, `repositories`, `content` | 7, by subclass below (also: helm) |
| `source-control` | ⑂ | Source control | a version control system or a source forge | — | — | git, github |
| `other` | • | Other | an outside system none of the classes above describes | `ao` | — | — |

One record per subclass, in display order.

| class › subclass | title | fabrics | providers |
|---|---|---|---|
| `workload` › `hpc-batch` | HPC and batch schedulers | `wl` | altair-grid-engine, aws-batch, azure-batch, google-batch, htcondor, lsf, moab, openpbs, pbs-pro, slurm |
| `workload` › `hosts` | Hosts | `host`, `inventory`, `connections` | linux, macos, microsoft-windows-server, openssh, solaris, windows |
| `workload` › `clusters` | Clusters | — | — |
| `container` › `oci` | OCI containers | `ctr-podman`, `ctr-docker` | containerd, cri-o, docker, oci-image, podman |
| `container` › `orchestrator` | Container orchestrators | `orc` | docker-swarm, kubernetes, nomad, rancher-rke2, red-hat-openshift |
| `container` › `system` | System containers | — | lxc, openvz, proxmox-lxc, systemd-nspawn |
| `container` › `hpc` | HPC and scientific containers | — | apptainer, charliecloud, enroot, podman-hpc, sarus, shifter |
| `container` › `sandboxed` | Sandboxed containers | — | gvisor, kata-containers |
| `container` › `wasm` | WebAssembly | — | spin, wasmedge, wasmtime |
| `container` › `non-linux` | Non-Linux containers | — | freebsd-jails, solaris-zones, windows-containers |
| `cloud` › `compute` | Cloud compute | `cloud-aws`, `cloud-azure`, `cloud-gcp` | aws, aws-cloudwatch, aws-ec2, aws-health, azure-monitor, azure-virtual-machines, gcp-monitoring, google-compute-engine |
| `cloud` › `functions` | Functions and serverless | `cloud-functions`, `cloud-lambda`, `cloud-run` | aws-lambda, azure-functions, gcp-cloud-run, ibm-code-engine |
| `database` › `relational` | Relational | `db-pg`, `db-edb`, `db-ora`, `db-db2`, `db-mysql`, `db-mariadb`, `db-mssql`, `db-informix`, `db-ase`, `db-sap-hana` | aws-aurora, aws-rds, azure-database-mysql, azure-database-postgresql, azure-sql, cockroachdb, edb-biganimal, edb-postgres-advanced-server, google-cloud-sql, ibm-db2, ibm-db2-zos, ibm-informix, mariadb, microsoft-sql-server, mysql, oracle-autonomous-database, oracle-database, postgresql, sap-ase, sap-hana, sap-maxdb |
| `database` › `document` | Document | `db-mongodb` | couchbase, mongodb, mongodb-atlas |
| `database` › `key-value` | Key-value and cache | `cache`, `db-cassandra` | apache-cassandra, aws-elasticache, aws-memorydb, azure-cache-for-redis, dragonfly, gcp-memorystore, hazelcast, keydb, memcached, redis, tikv, valkey |
| `database` › `search` | Search | — | elasticsearch, opensearch |
| `database` › `analytics` | Analytics | `db-greenplum` | clickhouse, greenplum |
| `database` › `graph` | Graph | — | neo4j |
| `storage` › `block` | Block arrays | `blk`, `stor-pure-fa`, `stor-huawei-dorado`, `stor-fujitsu-eternus`, `stor-sys-pure-flasharray`, `stor-sys-huawei-oceanstor-dorado` | dell-powerstore, dell-unity, fujitsu-eternus, hitachi-vsp, hitachi-vss, hpe-alletra, huawei-oceanstor-dorado, ibm-flashsystem, infinidat-infinibox, lenovo-thinksystem-de, pure-flasharray, smartmontools |
| `storage` › `nas` | NAS and scale-out file | `stor-ontap`, `stor-pure-fb`, `stor-hnas`, `stor-sys-netapp-ontap`, `stor-sys-dell-powerscale`, `stor-sys-hitachi-hnas`, `stor-sys-pure-flashblade`, `stor-sys-huawei-oceanstor-pacific` | dell-powerscale, hitachi-hnas, huawei-oceanstor-pacific, netapp-ontap, nutanix-files, pure-flashblade, qnap, qumulo |
| `storage` › `object` | Object storage | `objstor`, `stor-storagegrid`, `stor-huawei-pacific`, `stor-centera`, `fs-lnx-clt-ceph-rados` | aws-s3-glacier, azure-blob-storage, ceph, dell-centera, dell-ecs, google-cloud-storage, hitachi-hcp, minio, netapp-storagegrid, nvidia-aistore, rustfs, s3, s3-gateway |
| `storage` › `tape` | Tape | `stor-spectrum-archive` | ibm-storage-archive, ibm-tape-library, ltfs, oracle-storagetek, quantum-scalar, spectra-logic |
| `storage` › `volume-manager` | Volume managers | — | linux-lvm |
| `filesystem` › `local` | Local filesystems | — | btrfs, ext4, fs-utilities, openzfs, xfs |
| `filesystem` › `network` | Network filesystems | `fs-nfs`, `fs-smb`, `fs-cifs`, `fs-lnx-clt-smb`, `fs-lnx-srv-smb` | nfs, opentext-oes, plan9-9p, smb, sshfs, webdav |
| `filesystem` › `distributed` | Distributed filesystems | `fs-cephfs`, `fs-lustre`, `fs-lnx-srv-ceph`, `stor-sys-hpe-clusterstor`, `stor-sys-ddn-lustre` | beegfs, cephfs, ddn-lustre, hpe-clusterstor, ibm-storage-scale, lustre, weka |
| `backup` › `software` | Backup software | `stor-spectrum-protect` | acronis-cyber-protect, arcserve-udp, cohesity, commvault, datto, dell-avamar, dell-networker, druva, duplicacy, hpe-storeonce, ibm-storage-protect, rubrik, veeam, veritas-backup-exec, veritas-netbackup |
| `backup` › `kubernetes` | Kubernetes backup | — | velero |
| `virtualization` › `hypervisors` | Hypervisors | `virt-vsphere`, `virt-hyperv`, `virt-nutanix`, `virt-proxmox`, `virt-libvirt` | azure-local, citrix-xenserver, cloud-hypervisor, disk-image, firecracker, huawei-fusioncompute, incus, libvirt, lxd, microsoft-hyper-v, nutanix-ahv, proxmox-ve, sangfor-hci, scale-hypercore, vergeos, vmware-vsphere, vmware-workstation, xcp-ng |
| `virtualization` › `managers` | Virtualization managers | `virt-opennebula` | morpheus, opennebula, openstack, ovirt |
| `virtualization` › `kubernetes-based` | Kubernetes-based | `virt-kubevirt`, `virt-harvester`, `virt-openshift-virt`, `virt-ibm-ove` | harvester, kubevirt, openshift-virtualization |
| `network` › `switching` | Switches and routers | `fabric`, `net-arista`, `net-cisco`, `net-cumulus`, `net-huawei`, `net-juniper`, `net-sonic` | arista, cisco, cumulus, huawei-network, infiniband, juniper, lldpd, mikrotik, nvidia-gpu, nvme-of, roce, snmp, sonic |
| `network` › `firewalls` | Firewalls | `net-fortinet`, `net-palo-alto`, `net-sonicwall` | fortinet, nftables, palo-alto, sonicwall |
| `network` › `load-balancers` | Load balancers | `net-f5` | caddy, f5, haproxy |
| `network` › `fibre-channel` | Fibre Channel SAN switches | `fc` | brocade, cisco-mds |
| `dns-ipam` › `dns` | DNS services | — | azure, cloudflare, cloudns, infoblox, powerdns, rfc2136, route53 |
| `dns-ipam` › `ipam` | IPAM and DCIM | — | netbox |
| `security` › `malware-scan` | Malware scanners | — | clamav, eset-endpoint-linux, microsoft-defender-endpoint, sophos-protection-linux, trellix-endpoint-linux, yara |
| `documents` › `office` | Office suites and editors | — | collabora-online, libreoffice, onlyoffice-docs |
| `documents` › `ocr-pdf` | OCR and PDF tools | — | ocrmypdf, poppler, tesseract |
| `documents` › `wiki` | Wikis | — | wikijs |
| `documents` › `planning` | Project planning | — | jira, microsoft-project |
| `config-as-code` › `configuration-management` | Configuration management | `cm` | ansible, ansible-automation-hub, ansible-galaxy, chef, puppet, salt |
| `config-as-code` › `infrastructure-as-code` | Infrastructure as code | `iac` | aws-cloudformation, azure-bicep, hashicorp-terraform, helm, opentofu, pulumi |
| `packages` › `package-managers` | Package managers | — | cargo, dnf |
| `packages` › `repositories` | Package repositories | — | crates-io, pulp |
| `packages` › `content` | Content and subscription management | `cm-foreman`, `cm-satellite`, `cm-orcharhino` | candlepin, foreman-smart-proxy, katello |

A class with no provider yet stays in the list, so the next provider has its place. A new class is added to the file, with a reason.


## 2a The certification records

A certification record says who certifies a provider, for what, which provider version the certificate names, how far it is and until when it holds.

| Field | Must | Meaning |
|---|---|---|
| `by` | yes | who certifies (`SAP ICC`) |
| `scenario` | | the certifier's scenario (`S/4 HANA BC-XBP`) |
| `catalogue` | | the test catalogue (`BC-XBP 7.2`) |
| `version` | yes | the provider version the certificate names, a semantic version; a record in test, certified or expired names a version that exists — not later than the part's own; a planned record may name a coming one |
| `status` | yes | `planned` · `in-test` · `certified` · `expired` |
| `valid_until` | with `certified` and `expired` | the last day the certificate holds, `YYYY-MM-DD` |
| `certificate` | with `certified` | the certificate: its number, or where it is published |
| `product_line` | | the product the certificate names, as a product line (`AO Workflow and Workload Automation`) — never a release: a name that carries a release number is refused |
| `extproduct` | | the name the interface software identifies itself with to the certified system, where the certifier records one (SAP: the EXTPRODUCT of the XMI logon) |

- One record per certifier, scenario and catalogue; a key outside the table is refused.
- A record that breaks these rules is an error of its part (`aoex prvd check`).
- The status a record HAS on a day: its own, but a `certified` record past its `valid_until` is `expired`. `list certifications` and `show` say both when they differ.
- `aoex prvd check` on today's date: `certified` with `valid_until` within the days asked is a warning (expiring); past it, or recorded as `expired`, is a warning and an error with `--strict`; `certified` for another version than the part's own is a warning.
- The parts of a provider with a record share one version.
- The records are the part authors': they are written in the manifest part beside the certified code and released with it. No command changes a record at an installation — a certificate is a statement about a released artefact, not a setting of an estate.
- `aoex prvd test provider` prints the entry a passed conformance run gives (`status: in-test`); `certified` is the certifier's word.

## 3. Extension points

`specs/extension-points.yaml` in the hosting family:

```yaml
family: wfen
points:
  - id: wfen.runner
    contract: 1
    what: runs one workflow step on an outside system
    rust: wfen_lib_kernel_api::engine::TaskRunner
    protocol: {operations: [invoke, status, cancel, logs]}
    selection: "the step's `runner:`"
    external: false          # true once the host has an External<Point> adapter
```

The contract is an integer in data; no `v2` name goes into code. Only
system-facing points are declared (D11); mechanisms — archivers, walkers,
worklist planes — stay code.

## 4. Connections and secrets

A connection type, `prvd/specs/connections/<type>.yaml`, holds the
fields, the secret fields, variants (`sap`: `rfc`, `cloud`), the keys
refused inline beyond the secrets, and legacy directories. The 23 types:

- `sap`, `veeam`, `ssh`, `kubernetes`, `servicenow`, `informatica`;
- `stonebranch-uac`, `hcl-workload-automation`, `anow`, `automic`, `redwood`;
- `katello` — Foreman with Katello, Red Hat Satellite, orcharhino (`flavour`): the server's URL, the API user and password (or personal access token), the organizations, the server's CA; read by hlth's provider health;
- `keycloak` — a realm: the login client, the Admin REST API's service-account client, the claims; read by usrm;
- the OpenID Connect presets `entra`, `okta`, `authentik`, `zitadel`, `auth0`, `google`, `gitlab`, the alternatives to keycloak — the login client, the product's address (tenant, domain, base URL, application) and its claims; read by usrm, lib/src/presets.rs;
- `ibm-cloud` — an IBM Cloud account: the IAM API key (`api_key_file` · `api_key_env`), the region, IAM's token service; read by wlen's code-engine backend (`api_key = "connection:<name>"`);
- `obsv-api` — a system obsv polls through its API: the address and the login its product spec asks for; read by obsv's API collector;
- `vault` — HashiCorp Vault (KV v2 and PKI secrets engines, HTTP API): the address, the KV and PKI mounts, the login (`auth: token` or `approle`); a secret reference `vault:<name>/<path>#<field>` is read through it (wfen's credential objects, disc's probe credentials); usrm's vault-pki part uses its PKI side (tested against a stand-in, not against a real Vault or OpenBao).

Where a connection `<type>/<name>` is found, first match wins:

1. family-local — `$AO_HOME/config/<family>/connections/<type>/<name>.yaml`
2. shared — `$AO_HOME/config/connections/<type>/<name>.yaml` (`AO_CONNECTIONS_DIR`, the setting `prvd.connections.dir`, overrides the directory)
3. the type's `legacy_dirs` — `$AO_HOME/config/sap/<name>.yaml` …

The name: the `--connection` flag, else the step's `connection:` (or the
family's legacy key), else `AO_CONNECTION_<TYPE>`, else `default`.

**A secret is only ever referenced:**

| form | rule |
|---|---|
| `password_file: /appl/ao/secrets/sap/PRD.password` | mode 0600 or stricter; a looser file is refused (`chmod 600`); a relative file (`password_file: sap/PRD.password`) is read from the connection's own directory when it is there, else from the secrets directory (the setting `prvd.secrets.dir`, empty = `$AO_HOME/secrets`) |
| `password_env: AO_SAP_PRD_PASSWORD` | the engine's or service's environment, never a card step's |
| `password_ref: vault:<connection>/<path>#<field>` | one field of a KV v2 secret in HashiCorp Vault or OpenBao, read through the `vault` connection `<connection>` of the installation when the secret is needed (the one-word reference below; the reference safe's `vault-kv` backend reads as `safe://<connection>/<path>#<field>`); the vault connection's own token is never a `vault:` reference |
| `password_ref: safe://bao/kv/ao/connections/<type>/<name>#password` | the estate's secret store (OpenBao; on AO's own nodes it is installed but not initialised, so no secret of theirs is read this way yet), read when the secret is needed through safe's resolver: `aoex-safe resolve ref --reference <reference> --family prvd` (`AO_SAFE_BIN`, else `aoex-safe` in `AO_PLUGIN_DIR`, beside this program, on PATH) — the store from `$AO_HOME/config/safe/backends.yaml`, AO's policy (`get`) for the account this runs as, safe's audit line, the value over a pipe; `aoex safe move secrets` writes it in place of a `password_file:` line; inside safe's resolver no `safe://` reference is followed again |
| `password_ref: keyfile:/path` · `vault-kv:addr=…;path=…;field=…` | a secret store: `keyfile:` a 0600 file; `vault-kv:` one field of a KV v2 secret at `addr` (optional `mount=` — default `secret` —, `namespace=`, the token by `token_env=` — default `VAULT_TOKEN` — or `token_file=`), the same read as the `vault:` reference below; `vault-transit:` has no resolver |
| `password: …` | **refused**, naming the field |

- A key that looks like a secret (`password`, `token`, `api_key`, `client_secret`, `*_password` …) is refused inline even when the type does not list it.
- A plain field that merely ends in `_file` (`known_hosts_file`) stays a field.
- A `Secret` zeroizes on drop and prints as `Secret(***)`.
- A child process gets a secret in its own variable or a `SecretDir` file (0700 / 0600, removed after the run) — never on argv.
- `aoex prvd show connection` and `check connection` print a secret's form and target, never its value.

**One word, outside a connection file** (gap D5): an object that
is no connection — wfen's credential objects, disc's probe credentials —
references its secret as one word:

| reference | read from |
|---|---|
| `env:NAME` | a variable of the engine's or service's environment |
| `file:/path` | a file of mode 0600 or stricter (looser: refused) |
| `vault:<connection>/<path>#<field>` | one field of the latest version of a HashiCorp Vault **KV v2** secret, `GET /v1/<kv_mount>/data/<path>`, through the `vault` connection `<connection>` (`$AO_HOME/config/connections/vault/<connection>.yaml`: `address`, `namespace`, `kv_mount` default `secret`, `auth: token` with `token_env`/`token_file`, or `auth: approle` with `role_id` and `secret_id_*`); plain http only on the loopback; a private CA goes into the system trust store: `ca_file` is refused, it has no reader yet |

- `prvd-conn` parses it (`Reference`) and, with the feature `vault`, reads a KV v2 field (`vault::kv_read`, `vault::check`).
- `aoex prvd check secret --secret <ref>` says whether it can be read now (the value dropped unseen).
- `aoex prvd read secret --secret <ref>` writes the value into a pipe — never onto a terminal — for a host that hands it to its step by environment or a private file (wfen does: no family links prvd). It is a step, not a command: no card, not in `--help` — run as a card, the value would land in the engine's step output (the run record, its messages, the GUI's run view).
- `aoex prvd check connection --connection vault/<name>` also logs on (`auth/token/lookup-self`).
- An error names the HTTP status and Vault's own message, never the token.

## 4a. Settings

prvd's own settings, declared in `specs/configs/settings.yaml` and changed with `aoex cfgs set key --key <key> --value <value>`:

| setting | variable | default | read by |
|---|---|---|---|
| `prvd.connections.dir` | `AO_CONNECTIONS_DIR` | empty = `$AO_HOME/config/connections` | the connection resolver: the shared connections directory |
| `prvd.secrets.dir` | `AO_PRVD_SECRETS_DIR` | empty = `$AO_HOME/secrets` | the connection resolver: where a relative `<field>_file` is looked for when it is not beside the connection |
| `prvd.external.cancel-grace-secs` | `AO_PRVD_EXTERNAL_CANCEL_GRACE_SECS` | 30 (1 to 3600) | every call to an external program: the seconds between SIGTERM and SIGKILL |
| `prvd.external.allow` | `AO_PRVD_EXTERNAL_ALLOW` | `all` | every call to an external program: `all` · `enterprise` (only when the installation's edition, `AO_EDITION`, is enterprise) · `certified-only` (only a provider whose part carries a certification with the status `certified`); a program it does not admit is refused by name before it starts (PRVD3130E) |
| `prvd.external.changed` | `AO_PRVD_EXTERNAL_CHANGED` | `warn` | every admission of a provider and every call to an external program: `aoex prvd activate` records the SHA-256 checksum of the provider's programs; one that differs later is said (`warn`, PRVD3103W) or refused (`refuse`, PRVD3102E) until the provider is activated again |

- `prvd-conn` reads the first two (`secrets_dir`, `relative_secret_file`), `prvd-protocol` the last two (`policy::cancel_grace`, `policy::admit_external`).
- `aoex prvd probe` and `aoex prvd list items` read the external settings before they start a program; a host that calls an external contribution itself reads them through the same two functions.
- A value that is none of the allowed ones is said by name and nothing is started.

A provider's tunables are settings of the family that holds its part:

- the family declares them in its own settings catalogue (`<family>/specs/configs/settings.yaml`), where cfgs, the Configuration window and `aoex cfgs` find them;
- the part names their keys under `settings:`;
- `aoex prvd show --provider <provider>` lists each key with the family, the label, the default and the variable of an environment setting;
- `aoex prvd check` refuses a key the family's catalogue does not declare, and a part that names settings in a family without a catalogue;
- a drop-in's tunables are settings of the family whose tree holds it (`prvd` for a shared one).

## 5. The provider protocol

One process per call. The request is one JSON object on stdin; the events
are JSON Lines on stdout; stderr carries free diagnostics.

```json
{"protocol":1,"verb":"invoke","point":"wfen.runner","operation":"sap-xbp-job",
 "params":{"sap-xbp-job":"ZJOB"},"connection":{"type":"sap","name":"PRD"},
 "run":{"id":"r1","deadline_secs":3600},"attach":true}
```

| event | |
|---|---|
| `{"event":"log","stream":"out","line":"…"}` | a line of output |
| `{"event":"progress","pct":40,"msg":"…"}` | progress |
| `{"event":"output","key":"SAP_JOB","value":"…"}` | a named output |
| `{"event":"result","outcome":"ok","exit":0,"handle":"…","outputs":{},"error":{"id":"…","message":"…"}}` | the last event |

- Commands: `describe`, `check`, `invoke`, `status`, `cancel`, `logs`, `list`.
- Exit codes: 0 ok or warn · 1 failed · 2 usage or refused · 3 no such object or unsupported · 124 timed out · 130 cancelled.
- A request never carries a secret — a param named like one is refused before it is sent.
- Past its deadline the host sends SIGTERM; the provider aborts the remote work and exits 130 within the grace; then SIGKILL.
- A stdout line that is no event fails the call (strict framing).
- **Line mode** (`protocol: line`): the exit code plus `X_JOB=` / `X_STATUS=` / `X_OUTCOME=` lines, so a plain script can be a provider.
- `prvd-protocol` has both sides: `call` for the host, `serve` for the provider.
- THE LIMITS OF A CALL (`call_limited`, the contribution's `limits`): the program runs in a transient systemd scope of the caller's manager (`systemd-run --scope`, `--user` for an account) with `CPUQuota`, `MemoryMax` (no swap) and `TasksMax`, in the slice wlen governs when the host names one (`aoload-<class>.slice`, so wlen's caps apply above the call's own), and in a network namespace of its own (`unshare --net --map-root-user`: only a loopback that is down) unless `network: true`. Both wrappers exec the program: the host's SIGTERM and SIGKILL reach it. Limits that cannot be enforced (no `systemd-run` or `unshare` on the PATH) refuse the call — it never runs unlimited. Unit test `the_kernel_enforces_them_where_systemd_runs` reads the scope's `memory.max` and the namespace's interfaces from inside the program.
- The provider side in other languages: `sdk/python/ao_provider.py` (`serve(describe, handlers)`, the emitter `log` · `progress` · `output`, the answers `ok` · `warn` · `failed`; standard library only) and `sdk/go/aoprovider` (`Serve`, `Handlers`, `Emitter`, `OK` · `Warn` · `Failed`; standard library only); both answer a request without a handler `refused` with exit 3, a request that is not the protocol's `refused` with exit 2 (PRVD0002E), a handler that raises or panics `failed` with exit 1 (PRVD0006E); unit tests `sdk/python/test_ao_provider.py`, `sdk/go/aoprovider/provider_test.go`.
- `aoex prvd create part` scaffolds an external provider with either helper or as a line-mode script (§7).

**The uniform list path.** `list` asks a provider for its objects of one kind:

```json
{"protocol":1,"verb":"list","point":"wfen.runner","kind":"jobs","connection":{"type":"ssh","name":"batch"}}
{"event":"result","outcome":"ok","exit":0,"data":{"kind":"jobs","items":[{"id":"J-1","name":"nightly-load","state":"running"}]}}
```

- The kinds are `jobs`, `snapshots` and `instances`; a kind outside them is never sent.
- An item is an object; by convention it has an `id`, and a `name` and a `state` where the system has them; every other field is the system's own.
- `aoex prvd list items --provider <provider> [--family <family>] --kind <kind> [--point <point>] [--connection <type>/<name>] [--timeout <seconds>]` asks every external contribution of the provider and prints family, point, contribution, id, name and state; `--output json` carries each whole item.
- A built-in contribution is not asked: its family's own command lists its objects, and `aoex <family> list <kind>` is that family's spelling of the same list.
- `list items --kind instances` are the outside system's instances; `list instances` is the form this estate uses per provider (§9).
- `prvd-protocol` `list::list` is the host's call, `list::answer` and `list::items` the provider's answer.

**The operation `probe`.** `invoke` with `operation: probe` asks whether the system is reachable from here with the connection named — never a write:

```json
{"protocol":1,"verb":"invoke","point":"wfen.runner","operation":"probe","connection":{"type":"ssh","name":"batch"}}
{"event":"result","outcome":"ok","exit":0,"data":{"reachable":true,"detail":"the scheduler answers (version 9)"}}
```

- Not reachable: `outcome: failed`, exit 1, error `PRVD0005E`.
- `aoex prvd probe` calls it at every external contribution of a part, beside the tools and the connections; a failure fails the part's probe and names the contribution.
- A built-in contribution has no such operation: `probe` reports "probe operation: not offered" for it, and that is no failure.
- `prvd-protocol` `list::probe` is the host's call, `list::reachable` and `list::unreachable` the provider's answer.

**Not offered.** A program that offers no list of a kind, or no operation `probe`, answers `outcome: refused`, exit 3, error `PRVD0004E` (`list::not_offered`); the host reads that as "not offered", never as a failure.

**What is tested against what.** Both paths are tested against a stand-in program (`specs/test/cli/fixtures/standin-provider.sh`) that speaks the protocol; no family program serves them yet.

## 6. Install scope (D16)

| scope | installed in | visible to |
|---|---|---|
| local | `$AO_HOME/<family>/providers/<provider>/` | that family |
| shared | `$AO_HOME/prvd/providers/<provider>/` | every family whose point it fills |

- The default is derived: shared when the provider has parts in several families or fills points of several, else local.
- `install.scope` in a part overrides it.
- `shareable: false` forbids sharing (and a shared scope with it is an error).
- A family looks in its own `providers/` first.
- A part shipped with a family's specs needs no install at all.
- A provider no family ships is registered as a shared drop-in by `aoex prvd add provider`.
- A registered provider names the system only: `state: planned`, `delivery: {external: {}}`, `contributes: []` (a drop-in may contribute nothing; a part shipped with a family may not).
- How a registered provider is reached is its instance (§9): external, the endpoint, the credentials by reference.
- A provider added in a family (`aoex prvd add provider --family <family>`, `aoex prvd <family> add provider`, a family's providers table) names that family in its drop-in: `added_in: <family>`.
- The family named by `added_in` lists the provider in its providers table, besides family prvd's table, which lists every provider.
- It stays the one shared drop-in and the one instance: no copy is written into the family.
- Added without a family, or in family prvd, the drop-in has no `added_in` and the provider is listed in family prvd's table only.
- A drop-in is inactive until `aoex prvd activate --provider <id> --family <its family>`; the family of a shared drop-in is `prvd`.
- A family that hosts a point a shared drop-in fills decides on its own use of it too: `aoex prvd activate | deactivate | suspend | resume --provider <id> --family <family>` writes that family's record, `aoex prvd admit` obeys it and `aoex prvd audit` shows it; `aoex prvd status` lists the drop-in under `prvd` only.

**The scope as it is here.** `aoex prvd list` says per part, beside the scope its manifest declares (`scope`):

| column | meaning |
|---|---|
| `installed` | `family` — shipped with its family, built into its program; `local` — a drop-in of one family; `shared` — a drop-in in prvd's tree |
| `owner` | the family that holds the part; of a shared drop-in the family it was added in (`added_in`), else `prvd` |
| `users` | the families using it (`used_by` in JSON): the holder of a family's own part, and every installed family that hosts a point it fills and has not deactivated it, that activated it, or that records an instance of its own for it |

**Uninstall.** `aoex prvd uninstall --provider <provider> [--family <family>] [--purge true] [--dry-run true]` removes a provider's internal components from the installation:

- what goes is a drop-in's directory — its `provider.yaml`, its `bin/` programs and whatever else lies in it;
- a local provider goes for its family (`--family`; not needed when the provider is installed in one place only);
- a shared provider goes only when no installed family still uses it (the `users` above); else it is refused (exit 4, PRVD3111E) and the users are named; `--family <family>` is the family giving it up and is not counted;
- a part built into a family's program is refused by name (exit 4, PRVD3110E): `aoex uninstall --family <family>` removes the family with its parts;
- a provider AO runs as a container or VM is refused until `aoex prvd deprovision` (exit 4, PRVD3112E);
- its instance record and its connections stay; `--purge true` removes the instance record and the connections of the connection types only this provider names — a type another installed provider names keeps its connections, another family's own connections stay, and a secret file is never touched;
- while the provider keeps another part (a family's built-in part beside the drop-in), the instance and the connections stay even with `--purge true`;
- each family's record turns `uninstalled`: `aoex prvd status` shows it, `aoex prvd audit` has the transition with who did it and what was removed and kept;
- a provider installed again starts without its old decision: an external drop-in is inactive until it is activated;
- `--dry-run true` says what would be removed, what kept and the transitions, and changes nothing;
- the right is `provider-admin`.

A provider that `aoex prvd install` puts into the same two directories from a signed bundle is removed the same way; the families its install record counts as users are then the users a shared uninstall asks (that install is not built, §8).

**Share a connection.** `aoex prvd share connection --connection <type>/<name> --family <family> [--dry-run true]` makes a family's own connection the estate's:

- the file is moved — never copied — from `$AO_HOME/config/<family>/connections/<type>/` to the shared directory; one connection is left;
- a shared connection of that name refuses it (exit 4, PRVD3120E) and nothing moves;
- a secret the connection names by a relative file that lies beside it refuses it: name the file by an absolute path or put it into the secrets directory first;
- the family has no connection of that name of its own afterwards and resolves the shared one, as every family does;
- the move is one line of `$AO_DATA/state/prvd/instances.jsonl`; the right is `provider-admin`.

## 7. The command

| | |
|---|---|
| `aoex prvd list [--point P] [--state S] [--class C]` | one row per contribution, in the classes' order: provider, class, point, name, load, state, version, family, scope, installed, owner, users (§6); `--point snap.*` takes a family's points; `--class database` the providers of a class |
| `aoex prvd show --provider <provider>` | the provider joined from its parts, its class (and `also`), its connections, its settings (§4a), its certification records with the status each has today, the product line, the EXTPRODUCT, valid until and the days left |
| `aoex prvd list certifications [--provider <provider>] [--status S] [--expiring-within DAYS]` | one row per certification record of the parts: provider, family, certifier, scenario or catalogue, version, the status it has today, valid until with the days left, product line; `--status` filters by today's status, `--expiring-within` keeps the certified records whose `valid_until` lies within the days |
| `aoex prvd check [--provider <provider>] [--strict true] [--describe true] [--expiring-within DAYS]` | `--describe true`: THE DESCRIBE HANDSHAKE too — every external contribution's program (not a line-mode script) is asked `describe` and held against its part: a protocol in common with `requires.protocol` and the host, the provider's id, every point the part contributes to among the program's `points`; a program that does not start or answer is an error of its part. Each part's rules (a class from the list among them) and the joined ones — one class, one title, certified parts share one version, points that exist, contracts that match, a selection key claimed by one provider, connection types that exist, no family named like a prvd command; exit 1 on an error (`--strict`: on a warning too); the certification records on today's date: a certificate that expires within `--expiring-within DAYS` (default 90, setting `prvd.certification.expiring-days`) and a certificate for another version than the part's are warnings, an expired one is a warning and an error with `--strict` |
| `aoex prvd list connections [--type T]` · `connections types` · `show connection --connection T/N` · `check connection --connection T/N` | the connections; `check connection` reads every secret reference now and drops the value unseen (a `vault` connection: it also logs on) |
| `aoex prvd test provider --provider P [--program PATH] [--connection T/N] [--operation OP] [--point F.P] [--timeout S]` | THE CONFORMANCE KIT: the provider's program (its external contribution's `exec.program`, relative to its part's root, or `--program`) called with the protocol's verbs — describe (ok, a protocol the host speaks, the provider's id), a request of protocol 999 (refused, exit 2), a handle no call made (a result, never ok), check (with `--connection`), invoke (with `--operation`, against the stand-in the connection names), the framing of every answer; kept as `$AO_DATA/state/prvd/conformance/<P>.json`; every case passed: the part's certification entry (`status: in-test`) is printed; exit 1 when a case fails |
| `aoex prvd create part --provider P --point <family.point> --title T --vendor V --what TEXT --class C [--subclass S] [--operations a,b] [--language python\|go\|line] --dir DIR [--dry-run true]` | THE SCAFFOLD of an external provider in a family checkout or an author's directory: `specs/providers/<P>.yaml` (state planned, `requires.protocol: [1]`, one external contribution whose `exec.program` is relative to DIR) and `providers/<P>/` — `provider.py` with `ao_provider.py`, `main.go` with `go.mod` and `aoprovider/`, or `provider.sh` (line mode); a file that exists refuses the whole scaffold (exit 4); `--dry-run true` names the files and writes none |
| `aoex prvd check versions [--provider <provider>] [--release <release>] [--strict true]` | THE VERSION GATE: every part's `requires.families` judged against the family's release — in a checkout its cohort tag, in an installation the estate's release (`--release`, default this binary's); per requirement ok · outside · missing · unknown · bad-constraint; exit 1 when one is not ok (`unknown` only with `--strict`); `check` reports the same as findings; the fleet gate `check-provider-versions` (op/ao) runs it |
| `aoex prvd check secret --secret <ref>` · `read secret --secret <ref>` | a one-word secret reference (`env:` · `file:` · `vault:`): can it be read now (the value dropped unseen) · the value into a pipe, never a terminal (a step: no card) |
| `aoex prvd points [--exits true]` | the points the families host: id, contract, external adapter, what it is; `--exits`: the exit points of the families' activities instead (before · after · failed of every activity, and the declared stage points); a family with a flat surface names the activity of a call that names no command in its exits file (`flat_activity: extract` — `extr.extract.before`) |
| `aoex prvd catalogue --fleet-root <dir> [--out F] [--check true]` | the fleet catalogue, `specs/catalogs/providers.yaml` — generated, never edited; `--check` fails when it is stale |
| `aoex prvd catalogue --fleet-root <dir> --exits true [--out F] [--check true]` | the exit-point catalogue, `specs/catalogs/exits.yaml` |
| `aoex prvd catalogue --fleet-root <dir> --events true [--out F] [--check true]` | the event-type catalogue, `specs/catalogs/events.yaml`: every family's declared CloudEvents types (`specs/events/*.yaml`, checked: the type `ao.<family>.<noun>.<verb>`, the extensions, the example against its declaration), the `ao*` extensions, and every exit point as the type `ao.<point id>` (D20 of ao-wfen/docs/md/scheduling-design.md); a declared type that is an exit point is refused |
| `aoex prvd status [--provider <provider>]` | the lifecycle: one row per provider and family — its state here (available · installed · configured · ready · active · suspended · degraded · deactivated · uninstalled), the code's maturity (live · partial · planned · stub), the last probe and why it is not active |
| `aoex prvd activate --provider <provider>` | let a family use a provider; an external one starts inactive |
| `aoex prvd deactivate --provider <provider> [--reason R]` | stop a family using a provider until it is activated again |
| `aoex prvd suspend --provider <provider> --reason R [--until T]` | a run naming the provider is refused, a schedule naming it holds, until `resume` or `--until` (`30m`, `2h`, `3d`, `1w`, epoch seconds or an RFC 3339 time) |
| `aoex prvd resume --provider <provider>` | resume a suspended provider for a family |
| `aoex prvd probe [--provider <provider>]` | the vendor tools the part requires on `PATH`, its connections configured and their secrets readable, and the operation `probe` of each external contribution (is the system reachable, §5; a built-in one: not offered); the result is kept (an active provider whose probe fails reads degraded) and a change is audited; exit 1 when one failed |
| `aoex prvd list items --provider <provider> --kind jobs\|snapshots\|instances [--point P] [--connection T/N]` | the uniform list path (§5): the provider's objects of a kind, asked of its external programs; exit 1 when one did not answer, 3 no external contribution, 4 refused by `prvd.external.allow` |
| `aoex prvd uninstall --provider <provider> [--family F] [--purge true] [--dry-run true]` | remove a drop-in from the installation (§6): a local one for its family, a shared one only when no installed family still uses it; a built-in part is refused by name; the connections stay unless `--purge true`; audited |
| `aoex prvd share connection --connection T/N --family F [--dry-run true]` | move a family's own connection to the shared connections (§6); a same-named shared one refuses it |
| `aoex prvd admit --provider <name>` | the host's question before it uses a provider (a card's `runner:`, a `--vendor`, a scan engine): exit 0 yes, 4 refused (suspended or deactivated for the family, the reason on stderr) |
| `aoex prvd audit [--provider <provider>]` | the lifecycle's transitions: when, who, family, provider, from → to, why |
| `aoex prvd list instances [--all true]` · `show instance --provider <provider> [--probe true]` | the form this estate uses per provider (§9): the instances recorded, or one with what its parts offer and its health |
| `aoex prvd set instance --provider <provider> --form container\|vm\|external …` | record the form by hand; a form no part offers is refused |
| `aoex prvd provision --provider <provider> --form container\|vm --platform P` · `deprovision --provider <provider>` | AO runs it from the family's recipe (sdlc executes it through vcft or vvft) and records the instance · stops and removes it |
| `aoex prvd connect --provider <provider> --endpoint E --credentials <reference>` | an external system: its connection written, the secret by reference, the instance recorded |
| `aoex prvd add provider --id ID --title T --vendor V --class C [--subclass S] --what TEXT --endpoint URL [--credentials <reference>] [--dry-run true]` | register an outside system no family ships: the shared drop-in `prvd/providers/<id>/provider.yaml` and its instance (external, the endpoint, the credentials by reference) are written; inactive until `activate --provider <id> --family prvd`; an id that is taken is refused (exit 4), `--dry-run true` prints both files and writes nothing; with `--family <family>` the drop-in names the family it was added in (`added_in`) and that family's providers table lists it too |
| `aoex prvd discover provider --id <provider> [--product P] [--dry-run true]` | a provider added by hand (§7a): a product family disc has a discoverer for is discovered with its endpoint and its credentials reference; an unknown one is identified by disc, or only reached |
| `aoex prvd help [<topic>]` | forms, manifest, points, connections, secrets, protocol, scope, delivery, versions, classes |

Every command takes `--output text|json` (default json when `AO_MODE=agent`), `--fleet-root <dir>` (a checkout instead of the installation), `--home <dir>` (the installation, `$AO_HOME`) and `--family <family>`.

Both command forms (D17):

- `aoex prvd <family> <command>` and `aoex <family> prvd <command>` are one command; the dispatcher rewrites the second form.
- `--package <family>` is the third form.
- Each two-word command may be typed in the other order (`connections list` is `list connections`), in every form (clap `command_spec::syntax_order`).
- With a family, `list` shows the parts it holds and the providers of the points it hosts, and connections are found in its local directory first.

## 7a. Discover a provider added by hand

`aoex prvd discover provider --id <provider>` looks at what answers at the endpoint `add provider` recorded.

- The record is `$AO_HOME/prvd/providers/<provider>/provider.yaml`: `endpoint` and `credentials` (a reference, never a secret); what it does not say is read from the estate's instance.
- A product AO knows is one family disc contributes a discoverer for: the record's id, its `product`, or its title (same vendor and class) names a provider of the catalogue with a contribution to `disc.fabric`, `disc.step` or `disc.discoverer`.
- That discoverer runs: `aoex disc discover --kind K --product P --source <endpoint> --credentials <reference>`.
- disc resolves the reference and writes the assets where every discovery writes them.
- A storage array, a BMC, a Kubernetes API, a facility controller and an SNMP device need the endpoint and the reference alone.
- A driver fabric (`db`, `virt`, `ctr`, `wf`) and a registry discoverer read their own config: `$AO_HOME/config/providers/<provider>/discover.toml` or `discover.json`; without it the command says so and ends with exit 4.
- An unknown product is identified: `aoex disc identify address --address <host> [--credentials <reference>]` says what it is (server, storage, switch, file-server, management-board, unknown), its vendor, product, version, confidence and evidence.
- An identified product disc has a discoverer for is named as the next step: `discover provider --id <provider> --product <product>`.
- A disc without `identify` leaves the reach check: a TCP connection to the endpoint within 5 seconds — "reachable, no discovery for this product yet" or "not reachable: <reason>".
- The credentials reference is checked before a discoverer runs (`env:`, `file:`, `vault:` are read and the value dropped); the value is in no answer.
- `--dry-run true` reaches nothing and stores nothing: it names the discoverer and its call.
- `--output json` answers one object: `provider`, `endpoint`, `credentials` (the reference), `known`, `discoverer`, `state`, `message`, and `result` (disc's answer) or `identity` and `next`.

| State | Exit | Meaning |
|---|---|---|
| `discovered` | 0 | the discoverer ran |
| `identified` | 0 | disc says what answers at the endpoint |
| `reachable` | 0 | the endpoint accepts a connection; no discovery for this product yet |
| `planned` | 0 | a dry run |
| `unreachable` | 1 | the endpoint does not answer; the reason is in the message |
| `failed` | 1 | the credentials cannot be read, or the discoverer failed |
| `needs-config` | 4 | the discoverer reads a config that is not written |

## 8. What exists

| | |
|---|---|
| prvd | five library crates (`manifest`, `conn`, `protocol`, `lifecycle`, `bmc-redfish`), `aoex-prvd`, 23 connection types (keycloak and the seven OpenID Connect presets among them), the three catalogues, the conformance kit, the scaffold and the version gate |
| aoex | the D17 rewrite and the command gate |
| wfen | `specs/extension-points.yaml` (`wfen.runner`, `wfen.foreign-product`, `wfen.event-source`, `wfen.trigger`, `wfen.secret-backend`, `wfen.obsv-exporter`); 25 parts for the built-in runners and the foreign products (4 live, 6 partial, 15 stub: a stub is a runner the shipped program cannot reach); D14 — an unknown runner refused (WFEN4004E) |
| wlen | `specs/extension-points.yaml` (`wlen.backend`); the slurm, htcondor, openpbs, openssh and linux parts (live); the ibm-code-engine part (partial: built, tested against a local mock of the Code Engine API only) |
| usrm | `specs/extension-points.yaml` (`usrm.identity`, `usrm.directory`, `usrm.token`, `usrm.certificate`); the keycloak part; the entra, okta, authentik, zitadel, auth0, google and gitlab parts; the vault-pki part (partial: tested against a stand-in only) |
| snap | `specs/extension-points.yaml` (`snap.snapshot`, `snap.catalogue`); 33 parts — the storage arrays, the file systems and volume managers, the hypervisors and the backup products |
| prot | `specs/extension-points.yaml` (`prot.scanner`, `prot.drill-sandbox`, `prot.restore-target`, `prot.tier`, `prot.fs-check`); 82 parts — the malware scanners, the databases, the hypervisors and container platforms, the storage arrays, object storage and tape, the file-system utilities |
| secm | `specs/extension-points.yaml` (`secm.reader`, `secm.guest-source`); 22 parts; `secm.reader` is the one point that takes external contributions through the provider protocol |
| sapi | `specs/extension-points.yaml` (`sapi.cli`); the sap provider's main part (version 1.0.0, state partial, certification planned, not applied for) |
| every other family | its parts and their count: [`providers.md`](providers.md) |

Not built:

- `share` and `unshare` of a provider, `install` from a signed bundle;
- a family program that serves `list` and the operation `probe` (the stand-in program is the only one);
- `add connection`: `connect` writes the connection of an external system, every other connection file is written by hand;
- wfen's `ExternalRunner` with `aoex-sapi prvd`, and the external adapter of every other point but `secm.reader`;
- the parts of the families that hold none yet.

## 9. The delivery forms

A provider is provided as a container, as a VM, or as an external system; the concept is provider-concept §2.1f.

| form | AO runs it | through | the part names |
|---|---|---|---|
| `container` | yes | vcft, on a container platform | `delivery.container.recipe` |
| `vm` | yes | vvft, on a VM platform | `delivery.vm.recipe` |
| `external` | no: AO reaches its API | a connection (§4) | `delivery.external: {}` |

The recipe, `specs/provision/<provider>.<form>.yaml` in the part's family:

| field | form | meaning |
|---|---|---|
| `recipe` | both | the provider id |
| `form` | both | `container` or `vm` |
| `what` | both | one line for a person |
| `name` | both | the instance's default name; not set = `ao-<provider>` |
| `image` | both | the OCI image, pinned by a tag or a digest · the OS image `vmimage://{platform}/<pool>/<name>` |
| `command` | container | the command, as a shell line (an image whose entrypoint runs what it is given) |
| `args` | container | the arguments of the image's own entrypoint, as words; not with `command` |
| `ports` | both | published ports `[<address>:]<host>:<container>[/tcp\|udp]` · the guest's ports |
| `volumes` | container | mounts `<volume-or-path>:<path-inside>[:options]` |
| `env` | container | environment variables; never a secret |
| `secrets` | container | `<name>: {env, path, template, what}` — a private file mounted read-only at `path`, `env` the variable that names it; `template` the file's text with `{secret}` |
| `cpus`, `memory` | both | the sizing |
| `disks`, `nics` | vm | `<pool>:<size>[:<bus>]` · `<network>[:<model>]` |
| `cloud_init` | vm | the first boot: a `#cloud-config` file of the family |
| `settings` | both | `<name>: {default, what}` — what an operator may change; used as `{name}` |
| `health` | both | `kind: tcp \| http \| exec \| none`, `host`, `port`, `path`, `scheme`, `expect`, `command`, `timeout` |
| `endpoint` | both | how the provided system is reached |

- The built-in words of a value are `{name}`, `{platform}`, `{data}` and `{config}`.
- A key the schema does not know, a word that is no setting, an image that is not pinned, a secret in `env`, a recipe of another provider or form: `aoex prvd check` refuses each by name.
- `aoex prvd check` refuses a part whose recipe is not a file of its family.
- The instance file and where it is found are in [`configs.md`](configs.md); the commands in [`commands.md`](commands.md).

What AO runs, it also keeps running and current:

| command | what happens | by |
|---|---|---|
| `provision --persist auto\|true\|false` | `true`: the container is installed as a Podman quadlet — a systemd unit that starts it again after a reboot; `auto` (default): the estate's instance gets a unit where one can be installed — a container, this host's Podman (`podman:///user` a user unit, `podman:///system` a system unit), a unit directory the account writes — and the reason is said where not; a family's own instance gets none | `aoex sdlc provider install --persist` |
| `start` · `stop` | the container or VM started (health-checked) or stopped; a unit through systemd, another container through vcft, a VM through vvft | `aoex sdlc provider start \| --provider stop` |
| `update --image I` · `update --image previous` · `update --set tag=T` | the container made again from its recipe with a new pinned image, health-checked; not healthy: the image before is put back and checked, exit 1; the last 10 images an instance ran are kept (`aoex prvd show instance`), `previous` is the one before | `aoex sdlc provider update` |
| `deprovision` | the unit stopped and removed with the container | `aoex sdlc provider uninstall` |

- A stopped unit starts again with the next boot; `deprovision` removes it.
- A rootless unit starts at boot when the user lingers; the answer of `provision` says whether it does.
- An external system is never started, stopped or updated by AO: the three commands refuse it (exit 4).
- The unit's file, the update's steps and the health check's rules are in sdlc's [`commands.md`](../../../sdlc/docs/md/commands.md).

The credentials of an external system stay where they are kept:

- `connect --credentials vault:<connection>/<path>#<field>` writes the reference into the connection (`<field>_ref`), never a value.
- The secret is read through the `vault` connection when it is needed — `connect`'s health, `check connection`, `show instance --probe`, a family's use of the connection.
- A value changed in the vault is the value read next; nothing of AO is written.
- A vault that refuses is a failed health naming the vault connection and the HTTP status, never the token.
