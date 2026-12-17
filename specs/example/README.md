# PRVD examples

What ships under `specs/example`: one runnable workflow per example (`wf/`) and the fixtures they use (`fixtures/`). This page is what the GUI's examples documents window shows for the prvd family.

- Every example runs in its own sandbox: `AO_HOME`, `AO_DATA` and `HOME` are directories of the run, and nothing is read from or written to an installation.
- The scratch installation (`fixtures/scratch-installation.sh`, the parts under `fixtures/installation/`): wfen hosting `wfen.runner`, prot hosting `prot.scanner`, three provider parts (Slurm, ClamAV and a fictitious external `remote-shell`) and one ssh connection.
- No outside system is contacted: a connection is read and its secret references checked, never used; the probe looks for tools on PATH (a stand-in `sbatch` of the run in `probe`); a container is run by vcft's podman stand-in (`start-stop-update`).
- Secret values are made by the run and never printed; names and addresses are fictitious: `192.0.2.10`, `192.0.2.20`, `192.0.2.21`.

## Run them

```sh
aoex sdlc run example --family prvd --list-only true        # the examples by name
aoex sdlc run example --family prvd           # every example, as a smoke test
aoex sdlc run example --family prvd --name lifecycle
```

## Providers and points — group `execute`

| Example | Command | What it shows |
|---|---|---|
| `help` | `help` | the whole text, the manifest part, secrets by reference, the classes; an unknown topic refused (exit 2) |
| `list-and-points` | `points`, `list` | the extension points and the provider × point matrix; narrowed by point, class, state and family; the JSON |
| `show` | `show` | one provider joined from its parts: a builtin one with a tested version, an external one with its connection; an unknown one refused |
| `check` | `check` | a clean installation; three broken parts (an undeclared point, a live part without a tested version, an external one without its protocol) refused by name |
| `catalogue` | `catalogue` | the provider catalogue of a scratch fleet generated, checked fresh, made stale by a new part (exit 1), regenerated |

## Connections and secrets — group `execute`

| Example | Command | What it shows |
|---|---|---|
| `connections` | `connections types`, `list connections`, `show connection`, `check connection` | the types; a Veeam connection with a 0600 file secret checks ok without printing it; a loose file and an inline secret refused |
| `secrets` | `check secret`, `read secret` | a file and an environment reference checked, one read into a pipe; a missing variable and a loose file refused |

## The lifecycle — groups `govern`, `prove`

| Example | Command | What it shows |
|---|---|---|
| `lifecycle` | `status`, `activate`, `suspend`, `admit`, `resume`, `deactivate`, `audit` | an external provider activated; a suspension with a reason (admit refuses, exit 4), resumed; a deactivation; the audit trail |
| `probe` | `probe` | Slurm without `sbatch` fails and reads degraded, with a stand-in passes; the audit of the change |
| `set-policy-get-policy` | `set policy`, `get policy` | a parameter policy of `list` set, shown and used with `--policy` |

## The container AO runs — group `govern`

| Example | Command | What it shows |
|---|---|---|
| `start-stop-update` | `stop`, `start`, `update` | a provider's container (provisioned through sdlc and vcft's stand-in podman) stopped with its data kept, started with health ok, updated to a new pinned tag — each first as a dry run; an update naming nothing new and an unpinned image refused (exit 2) |
