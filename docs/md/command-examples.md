---
kind: reference
title: PRVD — examples of every command
---

# PRVD: examples of every command

36 commands, 93 examples. Find the task in the list, copy the call, change the names.

Names, paths and addresses are examples (`example.com`, `192.0.2.x`, `/srv/demo`). A secret is always a reference (`safe://…`, `file:…`, `env:…`), never a value.

What stands behind an example:

- **tested in** a scenario: the test suite runs a call with these parameters; names and paths are replaced here. *Needs the real system* means the scenario runs only where that system is present.
- **checked against the command's parameters**: every name and value is accepted, but nobody ran this call in a test.

Every parameter of a command: `aoex prvd <command> --help`. The tests: [`tests.md`](tests.md).

## Find a task

**Look** (see, changing nothing)

| You want to | Command |
|---|---|
| The certification records of the provider parts, as they stand today | [`list certifications`](#prvd-list-certifications) |
| The connections | [`list connections`](#prvd-list-connections) |
| One connection | [`show connection`](#prvd-show-connection) |
| The connection types | [`connections types`](#prvd-connections-types) |
| The provider instances | [`list instances`](#prvd-list-instances) |
| The form this estate uses for one provider, and what it offers | [`show instance`](#prvd-show-instance) |
| A provider's objects of a kind, asked of its external programs | [`list items`](#prvd-list-items) |
| List the provider contributions to each extension point | [`list`](#prvd-list) |
| Show one provider with its connections, contributions and certification | [`show`](#prvd-show) |
| Each provider's state at this installation, per family | [`status`](#prvd-status) |
| The fleet catalogue | [`catalogue`](#prvd-catalogue) |
| The extension points the families host | [`points`](#prvd-points) |

**Check** (judge whether it is right)

| You want to | Command |
|---|---|
| Check that one connection can be read and its secrets resolved | [`check connection`](#prvd-check-connection) |
| Run the conformance kit against a provider program | [`test provider`](#prvd-test-provider) |
| Discover what a provider added by hand holds, or say what answers at its endpoint | [`discover provider`](#prvd-discover-provider) |
| Check that a secret can be read now, without showing it | [`check secret`](#prvd-check-secret) |
| The version gate | [`check versions`](#prvd-check-versions) |
| Check the provider parts and the rules that join them | [`check`](#prvd-check) |
| Probe a family's providers | [`probe`](#prvd-probe) |
| The lifecycle's transitions | [`audit`](#prvd-audit) |

**Run** (start or steer work)

| You want to | Command |
|---|---|
| Start the container or VM AO runs for a provider | [`start`](#prvd-start) |
| Stop the container or VM AO runs for a provider | [`stop`](#prvd-stop) |
| Resume a suspended provider for a family | [`resume`](#prvd-resume) |
| Suspend a provider for a family | [`suspend`](#prvd-suspend) |

**Make & delete** (AO makes something new, or deletes it)

| You want to | Command |
|---|---|
| Scaffold an external provider | [`create part`](#prvd-create-part) |

**Add & remove** (an existing thing in or out of a list)

| You want to | Command |
|---|---|
| Register an outside system as a provider of this installation | [`add provider`](#prvd-add-provider) |
| Connect a provider that runs outside AO | [`connect`](#prvd-connect) |

**Change** (change something that exists)

| You want to | Command |
|---|---|
| Record the form this estate uses for a provider, by hand | [`set instance`](#prvd-set-instance) |
| Move a family's own connection to the shared connections | [`share connection`](#prvd-share-connection) |
| Let a family use a provider | [`activate`](#prvd-activate) |
| Stop a family using a provider until it is activated again | [`deactivate`](#prvd-deactivate) |

**Decide** (approve, sign, hand over)

| You want to | Command |
|---|---|
| May the family use the provider this word selects now? Exit 0 yes, 4 refused | [`admit`](#prvd-admit) |

**Install** (put software in place or take it away)

| You want to | Command |
|---|---|
| Provide a provider as a container or a VM that AO runs | [`provision`](#prvd-provision) |
| Remove a provider's drop-in from this installation | [`uninstall`](#prvd-uninstall) |
| Stop and remove the container or VM AO runs for a provider | [`deprovision`](#prvd-deprovision) |
| Update the container AO runs for a provider to a new pinned image | [`update`](#prvd-update) |

## Look

### prvd list certifications

**The certification records of the provider parts, as they stand today**

```sh
aoex prvd list certifications
```

Result: The text `4 certification record(s)`. Tested in [`certifications`](../../specs/test/cli/wf/certifications.yaml).

**Only one state**

```sh
aoex prvd list certifications --status expired
```

Shows: `--status`. Result: The text `1 certification record(s)`. Tested in [`certifications`](../../specs/test/cli/wf/certifications.yaml).

**Only certified records whose valid_until lies within these days from today**

```sh
aoex prvd list certifications --expiring-within 7
```

Shows: `--expiring-within`. Result: The text `no certification record matches`. Tested in [`certifications`](../../specs/test/cli/wf/certifications.yaml).

**The answer as JSON, for a script; Only this provider's records**

```sh
aoex prvd list certifications --provider alpha --output json
```

Shows: `--provider`, `--output json`. Tested in [`certifications`](../../specs/test/cli/wf/certifications.yaml).

### prvd list connections

**The connections**

```sh
aoex prvd list connections
```

Result: The text `0 connection(s)`. Tested in [`lifecycle-probe-catalogue`](../../specs/test/cli/wf/lifecycle-probe-catalogue.yaml).

**Only connections of this type; only one family**

```sh
aoex prvd list connections --type ssh --family wfen
```

Shows: `--type`, `--family`. Tested in [`share-connection`](../../specs/test/cli/wf/share-connection.yaml).

### prvd show connection

**One connection**

```sh
aoex prvd show connection --connection demo
```

Checked against the command's parameters.

### prvd connections types

**The connection types**

```sh
aoex prvd connections types
```

Tested in [`lifecycle-probe-catalogue`](../../specs/test/cli/wf/lifecycle-probe-catalogue.yaml).

**The answer as JSON, for a script**

```sh
aoex prvd connections types --output json
```

Shows: `--output json`. Tested in [`lifecycle-probe-catalogue`](../../specs/test/cli/wf/lifecycle-probe-catalogue.yaml).

### prvd list instances

**The provider instances**

```sh
aoex prvd list instances
```

Result: The text `no provider instance is recorded`. Tested in [`delivery-instances`](../../specs/test/cli/wf/delivery-instances.yaml).

**All of them**

```sh
aoex prvd list instances --all true
```

Shows: `--all true`. Tested in [`delivery-instances`](../../specs/test/cli/wf/delivery-instances.yaml).

### prvd show instance

**The form this estate uses for one provider, and what it offers**

```sh
aoex prvd show instance --provider acme
```

Result: The text `can be provided as container · vm · external`. Tested in [`delivery-provision`](../../specs/test/cli/wf/delivery-provision.yaml).

**Check it now: a container or VM through sdlc's record and its health check**

```sh
aoex prvd show instance --provider acme --probe true
```

Shows: `--probe true`. Result: The text `probe now ok`. Tested in [`delivery-provision`](../../specs/test/cli/wf/delivery-provision.yaml).

**The answer as JSON, for a script**

```sh
aoex prvd show instance --provider acme-s3 --output json
```

Shows: `--output json`. Result: JSON with `form` = `external`, `endpoint` = `https://s3.example.com`, `credentials` = `env:ACME_S3_SECRET`. Tested in [`add-provider`](../../specs/test/cli/wf/add-provider.yaml).

### prvd list items

**A provider's objects of a kind, asked of its external programs**

```sh
aoex prvd list items --provider acme --kind snapshots
```

Result: The text `before-upgrade`. Tested in [`external-probe-list`](../../specs/test/cli/wf/external-probe-list.yaml).

**For kind `jobs`; the answer as JSON, for a script**

```sh
aoex prvd list items --provider acme --kind jobs --connection ssh/batch --output json
```

Shows: `--kind jobs`, `--connection`, `--output json`. Result: The text `"connection": "ssh/batch"`. Tested in [`external-probe-list`](../../specs/test/cli/wf/external-probe-list.yaml).

**For kind `instances`**

```sh
aoex prvd list items --provider acme --kind instances
```

Shows: `--kind instances`. Result: The text `wfen.runner acme: a list of instances is not offered`. Tested in [`external-probe-list`](../../specs/test/cli/wf/external-probe-list.yaml).

**Only one family**

```sh
aoex prvd list items --provider acme --family wfen --kind jobs
```

Shows: `--family`. Tested in [`external-probe-list`](../../specs/test/cli/wf/external-probe-list.yaml).

**A call that is refused**

```sh
aoex prvd list items --provider acme --kind jobs
```

Shows: a call the command does not accept. Result: The text `certified-only`. Tested in [`external-probe-list`](../../specs/test/cli/wf/external-probe-list.yaml).

### prvd list

**List the provider contributions to each extension point**

```sh
aoex prvd list
```

Result: The text `slurm`. Tested in [`check-installation`](../../specs/test/cli/wf/check-installation.yaml).

**Only one state**

```sh
aoex prvd list --state live
```

Shows: `--state`. Checked against the command's parameters.

**Only this point**

```sh
aoex prvd list --point wfen.runner
```

Shows: `--point`. Tested in [`share-connection`](../../specs/test/cli/wf/share-connection.yaml).

**The answer as JSON, for a script; only one family**

```sh
aoex prvd list --point 'snap.*' --family snap --output json
```

Shows: `--family`, `--output json`. Tested in `snap:providers-manifest`.

### prvd show

**Show one provider with its connections, contributions and certification**

```sh
aoex prvd show --provider acme
```

Result: The text `setting wfen.acme.timeout-secs (wfen) — Acme call timeout, default 60 · AO_WFEN_ACME_TIMEOUT_SECS`. Tested in [`external-probe-list`](../../specs/test/cli/wf/external-probe-list.yaml).

**The answer as JSON, for a script**

```sh
aoex prvd show --provider acme-s3 --output json
```

Shows: `--output json`. Result: JSON with `title` = `Acme`, `vendor` = `Acme`, `class` = `storage`. Tested in [`add-provider`](../../specs/test/cli/wf/add-provider.yaml).

**Read a checkout of the fleet**

```sh
aoex prvd --fleet-root /srv/demo/fleet show --provider slurm
```

Shows: `--fleet-root`. Result: The text `slurm` and `wfen.runner`. Tested in [`lifecycle-probe-catalogue`](../../specs/test/cli/wf/lifecycle-probe-catalogue.yaml).

### prvd status

**Each provider's state at this installation, per family**

```sh
aoex prvd status
```

Result: JSON; its fields include `providers[].state`, `providers[].load`, `providers[].decision`. Checked against the command's parameters.

**The answer as JSON, for a script; Only this provider**

```sh
aoex prvd status --provider acme-s3 --output json
```

Shows: `--provider`, `--output json`. Result: JSON with `providers.0.family` = `prvd`, `providers.0.state` = `configured`, `providers.0.load` = `external`. Tested in [`add-provider`](../../specs/test/cli/wf/add-provider.yaml).

**Only one family**

```sh
aoex prvd status --family wfen
```

Shows: `--family`. Result: JSON; its fields include `providers[].state`, `providers[].load`, `providers[].decision`. Tested in [`lifecycle-probe-catalogue`](../../specs/test/cli/wf/lifecycle-probe-catalogue.yaml).

### prvd catalogue

**The fleet catalogue**

```sh
aoex prvd catalogue
```

Checked against the command's parameters.

**Compare with --out instead of writing; Read a checkout of the fleet**

```sh
aoex prvd catalogue --fleet-root /srv/demo/fleet --out /srv/demo/providers.yaml --check true
```

Shows: `--fleet-root`, `--out`, `--check true`. Result: The text `is current`. Tested in [`lifecycle-probe-catalogue`](../../specs/test/cli/wf/lifecycle-probe-catalogue.yaml).

### prvd points

**The extension points the families host**

```sh
aoex prvd points
```

Result: The text `wfen.runner`. Tested in [`check-installation`](../../specs/test/cli/wf/check-installation.yaml).

## Check

### prvd check connection

**Check that one connection can be read and its secrets resolved**

```sh
aoex prvd check connection --connection sap/PRD
```

Result: The text `secret password by file`. Tested in [`connections-secret-refs`](../../specs/test/cli/wf/connections-secret-refs.yaml).

### prvd test provider

**Run the conformance kit against a provider program**

```sh
aoex prvd test provider --provider acme
```

Result: The result is kept as `$AO_DATA/state/prvd/conformance/<provider>.json`; when every case passes it prints the part's certification entry (status in-test). Checked against the command's parameters.

**The program instead of the part's `exec.program`**

```sh
aoex prvd test provider --provider acme --program /srv/demo/program
```

Shows: `--program`. Checked against the command's parameters.

**The connection `check` and `invoke` name**

```sh
aoex prvd test provider --provider acme --connection demo
```

Shows: `--connection`. Checked against the command's parameters.

### prvd discover provider

**Discover what a provider added by hand holds, or say what answers at its endpoint**

```sh
aoex prvd discover provider --id acme-box
```

Result: The text `acme-box: reachable, no discovery for this product yet`. Tested in [`discover-provider`](../../specs/test/cli/wf/discover-provider.yaml).

**The answer as JSON, for a script**

```sh
aoex prvd discover provider --id filer-lab --output json
```

Shows: `--output json`. Result: The text `"state": "discovered"` and `"assets": 3`. Tested in [`discover-provider`](../../specs/test/cli/wf/discover-provider.yaml).

**See what would happen, and change nothing**

```sh
aoex prvd discover provider --id filer-lab --dry-run true
```

Shows: `--dry-run true`. Result: The text `would discover with disc's stor-ontap (netapp-ontap)`. Tested in [`discover-provider`](../../specs/test/cli/wf/discover-provider.yaml).

**The product to discover it as**

```sh
aoex prvd discover provider --id acme-box --product netapp-ontap
```

Shows: `--product`. Result: The text `acme-box: discovered with disc's stor-ontap (netapp-ontap)`. Tested in [`discover-provider`](../../specs/test/cli/wf/discover-provider.yaml).

### prvd check secret

**Check that a secret can be read now, without showing it**

```sh
aoex prvd check secret --secret safe://demo/secret
```

Result: The text `ok, it can be read`. Tested in [`connect-vault-live`](../../specs/test/cli/wf/connect-vault-live.yaml) (needs the real system).

**A call that is refused**

```sh
aoex prvd check secret --secret env:PRVD_SCENARIO_UNSET_X
```

Shows: a call the command does not accept. Result: The text `PRVD_SCENARIO_UNSET_X is not set`. Tested in [`connections-secret-refs`](../../specs/test/cli/wf/connections-secret-refs.yaml).

### prvd check versions

**The version gate**

```sh
aoex prvd check versions
```

Result: Exit 1 when one is not ok; `unknown` only with `--strict true`. Checked against the command's parameters.

**Only this provider's requirements**

```sh
aoex prvd check versions --provider acme
```

Shows: `--provider`. Checked against the command's parameters.

**A call that is refused**

```sh
aoex prvd check versions --release latest
```

Shows: a call the command does not accept. Result: The text `no release`. Tested in [`check-versions`](../../specs/test/cli/wf/check-versions.yaml).

### prvd check

**Check the provider parts and the rules that join them**

```sh
aoex prvd check
```

Result: Exit 1 on an error. Tested in [`add-provider`](../../specs/test/cli/wf/add-provider.yaml).

**The answer as JSON, for a script; Only this provider's findings**

```sh
aoex prvd check --provider acme-s3 --output json
```

Shows: `--provider`, `--output json`. Result: JSON with `parts` = `1`, `errors` = `0`. Tested in [`add-provider`](../../specs/test/cli/wf/add-provider.yaml).

### prvd probe

**Probe a family's providers**

```sh
aoex prvd probe --family wfen
```

Shows: `--family`. Result: Exit 1 when one failed. Tested in [`lifecycle-probe-catalogue`](../../specs/test/cli/wf/lifecycle-probe-catalogue.yaml).

**The provider; empty = every part of the family (no --family: of the installation)**

```sh
aoex prvd probe --provider acme --family wfen
```

Shows: `--provider`. Result: The text `wfen.runner acme: probe operation: ok — the stand-in scheduler answers (connection ssh/batch)`. Tested in [`external-probe-list`](../../specs/test/cli/wf/external-probe-list.yaml).

**The answer as JSON, for a script**

```sh
aoex prvd probe --provider slurm --family wfen --output json
```

Shows: `--output json`. Tested in [`lifecycle-probe-catalogue`](../../specs/test/cli/wf/lifecycle-probe-catalogue.yaml).

### prvd audit

**The lifecycle's transitions**

```sh
aoex prvd audit --provider acme
```

Shows: `--provider`. Result: The text `connections and instance kept`. Tested in [`uninstall-provider`](../../specs/test/cli/wf/uninstall-provider.yaml).

## Run

### prvd start

**Start the container or VM AO runs for a provider**

```sh
aoex prvd start --provider acme
```

Result: The text `acme: the container podman:///user/ao-acme is started — health ok`. Tested in [`delivery-provision`](../../specs/test/cli/wf/delivery-provision.yaml).

**See what would happen, and change nothing**

```sh
aoex prvd start --provider acme --dry-run true
```

Shows: `--dry-run true`. Result: The text `would run: systemctl --user start ao-acme.service`. Tested in [`delivery-unit`](../../specs/test/cli/wf/delivery-unit.yaml).

### prvd stop

**Stop the container or VM AO runs for a provider**

```sh
aoex prvd stop --provider acme
```

Result: The text `acme: the container podman:///user/ao-acme is stopped — its instance and its data stay`. Tested in [`delivery-provision`](../../specs/test/cli/wf/delivery-provision.yaml).

**See what would happen, and change nothing**

```sh
aoex prvd stop --provider acme --dry-run true
```

Shows: `--dry-run true`. Result: What it would do; nothing is changed. Tested in [`delivery-provision`](../../specs/test/cli/wf/delivery-provision.yaml).

### prvd resume

**Resume a suspended provider for a family**

```sh
aoex prvd resume --provider slurm
```

Checked against the command's parameters.

**Only one family**

```sh
aoex prvd resume --provider slurm --family wfen
```

Shows: `--family`. Result: The text `suspended → active`. Tested in [`lifecycle-probe-catalogue`](../../specs/test/cli/wf/lifecycle-probe-catalogue.yaml).

### prvd suspend

**Suspend a provider for a family**

```sh
aoex prvd suspend --provider slurm --reason 'planned maintenance'
```

Checked against the command's parameters.

**Only one family**

```sh
aoex prvd suspend --provider slurm --family wfen --reason 'cluster maintenance'
```

Shows: `--family`. Result: The text `active → suspended`. Tested in [`lifecycle-probe-catalogue`](../../specs/test/cli/wf/lifecycle-probe-catalogue.yaml).

## Make & delete

### prvd create part

**Scaffold an external provider**

```sh
aoex prvd create part \
  --provider acme-batch \
  --point wfen.runner \
  --title 'Acme Batch' \
  --vendor Acme \
  --what 'a batch scheduler' \
  --class workload \
  --subclass hpc-batch \
  --operations submit,cancel \
  --dir /srv/demo/fam
```

Shows: `--provider`, `--point`, `--title`, `--vendor`, `--what`. Result: The text `wrote 3 file(s)`. Tested in [`create-part`](../../specs/test/cli/wf/create-part.yaml).

**See what would happen, and change nothing**

```sh
aoex prvd create part \
  --provider acme-batch \
  --point wfen.runner \
  --title 'Acme Batch' \
  --vendor Acme \
  --what 'a batch scheduler' \
  --class workload \
  --subclass hpc-batch \
  --operations submit,cancel \
  --dir /srv/demo/fam \
  --dry-run true
```

Shows: `--dry-run true`. Result: The text `DRY RUN: nothing changed — create part acme-batch: would write 3 file(s)`. Tested in [`create-part`](../../specs/test/cli/wf/create-part.yaml).

**For language `go`**

```sh
aoex prvd create part \
  --provider acme-batch \
  --point wfen.runner \
  --title 'Example for the documentation' \
  --vendor Acme \
  --what 'a batch scheduler' \
  --class workload \
  --dir /srv/demo/work \
  --language go
```

Shows: `--language go`. Checked against the command's parameters.

**For language `line`**

```sh
aoex prvd create part \
  --provider acme-batch \
  --point wfen.runner \
  --title 'Example for the documentation' \
  --vendor Acme \
  --what 'a batch scheduler' \
  --class workload \
  --dir /srv/demo/work \
  --language line
```

Shows: `--language line`. Checked against the command's parameters.

**A call that is refused**

```sh
aoex prvd create part \
  --provider acme-batch \
  --point wfen.runner \
  --title 'Acme Batch' \
  --vendor Acme \
  --what 'a batch scheduler' \
  --class workload \
  --subclass hpc-batch \
  --language line \
  --dir /srv/demo/fam
```

Shows: a call the command does not accept. Result: The text `overwrites nothing`. Tested in [`create-part`](../../specs/test/cli/wf/create-part.yaml).

## Add & remove

### prvd add provider

**Register an outside system as a provider of this installation**

```sh
aoex prvd add provider \
  --id Acme_Two \
  --title 'Example for the documentation' \
  --vendor Acme \
  --class workflow \
  --what two \
  --endpoint https://two.example.com
```

Result: Exit 2 an id that is no provider id, a class or subclass outside the class list, an endpoint that names no host, credentials that are no reference; 4 refused — the id is taken (a shipped provider, a drop-in, an instance). Tested in [`add-provider`](../../specs/test/cli/wf/add-provider.yaml).

**The answer as JSON, for a script; Its subclass of --class**

```sh
aoex prvd add provider \
  --id acme-s3 \
  --title 'Acme S3' \
  --vendor 'Acme Corp' \
  --class storage \
  --subclass object \
  --what 'an object store' \
  --endpoint https://s3.example.com \
  --credentials env:ACME_S3_SECRET \
  --output json
```

Shows: `--subclass`, `--credentials`, `--output json`. Result: JSON with `written` = `true`, `active` = `false`. Tested in [`add-provider`](../../specs/test/cli/wf/add-provider.yaml).

**See what would happen, and change nothing**

```sh
aoex prvd add provider \
  --id acme-s3 \
  --title 'Acme S3' \
  --vendor 'Acme Corp' \
  --class storage \
  --subclass object \
  --what 'an object store' \
  --endpoint https://s3.example.com \
  --credentials env:ACME_S3_SECRET \
  --dry-run true \
  --output json
```

Shows: `--dry-run true`. Result: JSON with `written` = `false`, `part.class` = `storage`. Tested in [`add-provider`](../../specs/test/cli/wf/add-provider.yaml).

### prvd connect

**Connect a provider that runs outside AO**

```sh
aoex prvd connect \
  --provider keycloak \
  --endpoint https://api.example.com \
  --credentials env:KC_CASE_SECRET \
  --field realm=ao \
  --field client_id=ao-gui
```

Shows: `--provider`, `--endpoint`, `--credentials`, `--field`. Result: The text `connected as an external system` and `health ok`. Tested in [`delivery-instances`](../../specs/test/cli/wf/delivery-instances.yaml).

**See what would happen, and change nothing**

```sh
aoex prvd connect \
  --provider keycloak \
  --endpoint https://api.example.com \
  --credentials env:KC_CASE_SECRET \
  --field realm=ao \
  --dry-run true
```

Shows: `--dry-run true`. Result: What it would do; nothing is changed. Tested in [`delivery-instances`](../../specs/test/cli/wf/delivery-instances.yaml).

**For scope `family`: --family's own**

```sh
aoex prvd connect --provider keycloak --endpoint https://api.example.com --scope family
```

Shows: `--scope family`. Checked against the command's parameters.

**The connection type, when the provider is reached by several**

```sh
aoex prvd connect --provider keycloak --endpoint https://api.example.com --type sap
```

Shows: `--type`. Checked against the command's parameters.

## Change

### prvd set instance

**Record the form this estate uses for a provider, by hand**

```sh
aoex prvd set instance --provider postgresql --form external --endpoint db2.example.com:5432
```

Shows: `--provider`, `--form external`, `--endpoint`. Result: A form no part of the provider offers is refused (exit 4). Tested in [`delivery-instances`](../../specs/test/cli/wf/delivery-instances.yaml).

**For form `container`; platform: container · vm**

```sh
aoex prvd set instance \
  --provider postgresql \
  --form container \
  --platform podman:///user \
  --target podman:///user/pg1 \
  --endpoint 192.0.2.10:5432
```

Shows: `--form container`, `--platform`, `--target`. Result: The text `external (default) → container`. Tested in [`delivery-instances`](../../specs/test/cli/wf/delivery-instances.yaml).

**For form `vm`**

```sh
aoex prvd set instance --provider postgresql --form vm
```

Shows: `--form vm`. Checked against the command's parameters.

### prvd share connection

**Move a family's own connection to the shared connections**

```sh
aoex prvd share connection --connection demo
```

Result: Refused (exit 4): a shared connection of that name exists; the connection names a secret by a relative file that lies beside it. Checked against the command's parameters.

**See what would happen, and change nothing**

```sh
aoex prvd share connection --connection ssh/batch --family wfen --dry-run true
```

Shows: `--family`, `--dry-run true`. Result: The text `DRY RUN: nothing moved`. Tested in [`share-connection`](../../specs/test/cli/wf/share-connection.yaml).

**A call that is refused**

```sh
aoex prvd share connection --connection ssh/batch --family wfen
```

Shows: a call the command does not accept. Result: The text `shared already`. Tested in [`share-connection`](../../specs/test/cli/wf/share-connection.yaml).

### prvd activate

**Let a family use a provider**

```sh
aoex prvd activate --provider acme --family wfen
```

Shows: `--provider`, `--family`. Result: The text `its programs as they are now are recorded`. Tested in [`external-probe-list`](../../specs/test/cli/wf/external-probe-list.yaml).

### prvd deactivate

**Stop a family using a provider until it is activated again**

```sh
aoex prvd deactivate --provider slurm --family wfen --reason 'no licence yet'
```

Shows: `--provider`, `--family`, `--reason`. Result: The text `slurm in wfen: active → deactivated — no licence yet`. Tested in [`lifecycle-probe-catalogue`](../../specs/test/cli/wf/lifecycle-probe-catalogue.yaml).

## Decide

### prvd admit

**May the family use the provider this word selects now? Exit 0 yes, 4 refused**

```sh
aoex prvd admit --provider acme --family wfen
```

Shows: `--provider`, `--family`. Result: May the family use the provider this word selects now? Exit 0 yes, 4 refused. Tested in [`external-probe-list`](../../specs/test/cli/wf/external-probe-list.yaml).

## Install

### prvd provision

**Provide a provider as a container or a VM that AO runs**

```sh
aoex prvd provision --provider acme --form container --platform podman:///user
```

Result: Exit 1 when it started but is not healthy, 4 refused (not offered in that form, already provided). Checked against the command's parameters.

**For form `vm`; by its name**

```sh
aoex prvd provision --provider acme --form vm --platform libvirt:///session --name ao-acme-vm
```

Shows: `--form vm`, `--name`. Result: The text `provided as a vm — libvirt:///session/ao-acme-vm` and `health ok — it runs`. Tested in [`delivery-provision`](../../specs/test/cli/wf/delivery-provision.yaml).

**See what would happen, and change nothing**

```sh
aoex prvd provision \
  --provider acme \
  --form container \
  --platform podman:///user \
  --set port=24100 \
  --dry-run true
```

Shows: `--set`, `--dry-run true`. Result: The text `would run: systemctl --user start ao-acme.service`. Tested in [`delivery-unit`](../../specs/test/cli/wf/delivery-unit.yaml).

**It runs until the host stops**

```sh
aoex prvd provision \
  --provider acme \
  --form container \
  --platform podman:///user \
  --persist false \
  --set port=24000
```

Shows: `--persist false`. Result: The text `provided as a container — podman:///user/ao-acme` and `health ok`. Tested in [`delivery-provision`](../../specs/test/cli/wf/delivery-provision.yaml).

**For scope `family`: --family's own; only one family**

```sh
aoex prvd \
  --family cert provision \
  --provider acme \
  --form container \
  --platform podman:///user \
  --scope family \
  --dry-run true
```

Shows: `--family`, `--scope family`. Result: The text `would run: systemctl --user start ao-acme.service`. Tested in [`delivery-unit`](../../specs/test/cli/wf/delivery-unit.yaml).

### prvd uninstall

**Remove a provider's drop-in from this installation**

```sh
aoex prvd uninstall --provider omni
```

Result: Exit 3 no such provider here, 4 refused. Checked against the command's parameters.

**See what would happen, and change nothing**

```sh
aoex prvd uninstall --provider acme --family wfen --dry-run true --output json
```

Shows: `--family`, `--dry-run true`, `--output json`. Result: The text `"uninstalled": false` and `"scope": "local"`. Tested in [`uninstall-provider`](../../specs/test/cli/wf/uninstall-provider.yaml).

**Its instance record and the connections only it names go too**

```sh
aoex prvd uninstall --provider omni --family wfen --purge true
```

Shows: `--purge true`. Result: The text `provider omni is uninstalled from prvd (shared)` and `omni in snap: deactivated → uninstalled`. Tested in [`uninstall-provider`](../../specs/test/cli/wf/uninstall-provider.yaml).

### prvd deprovision

**Stop and remove the container or VM AO runs for a provider**

```sh
aoex prvd deprovision --provider acme
```

Result: The text `it is external again`. Tested in [`delivery-provision`](../../specs/test/cli/wf/delivery-provision.yaml).

**See what would happen, and change nothing**

```sh
aoex prvd deprovision --provider acme --dry-run true
```

Shows: `--dry-run true`. Result: The text `would run: systemctl --user stop ao-acme.service`. Tested in [`delivery-unit`](../../specs/test/cli/wf/delivery-unit.yaml).

### prvd update

**Update the container AO runs for a provider to a new pinned image**

```sh
aoex prvd update --provider acme
```

Result: Exit 2 an image that is not pinned, 3 no instance, 4 refused (a VM, an external system). Checked against the command's parameters.

**See what would happen, and change nothing**

```sh
aoex prvd update --provider acme --set tag=2.7.0 --dry-run true
```

Shows: `--set`, `--dry-run true`. Result: The text `would be updated: ghcr.io/letsencrypt/pebble:2.6.0 → ghcr.io/letsencrypt/pebble:2.7.0`. Tested in [`delivery-provision`](../../specs/test/cli/wf/delivery-provision.yaml).

**The new image, pinned**

```sh
aoex prvd update --provider acme --image ghcr.io/letsencrypt/pebble:2.8.0
```

Shows: `--image`. Result: The text `→ ghcr.io/letsencrypt/pebble:2.8.0 — health ok`. Tested in [`delivery-unit-live`](../../specs/test/cli/wf/delivery-unit-live.yaml) (needs the real system).

## Without an example

- `delete policy`, `get policy`, `set policy`: the same in every family
