//! `aoex prvd` — THE PROVIDERS OF THE FLEET (ao-ao/docs/md/provider-concept.md,
//! ruled 2026-10-19).
//!
//! A provider is everything the fleet does with one outside system (SAP,
//! Veeam, Slurm …), declared in manifest parts that live beside the code in
//! the families that hold it. `aoex prvd` joins the parts: `list` the
//! provider × extension-point matrix, `show` one provider, `check` the
//! parts, `add provider` a provider registered at this installation (a
//! drop-in, inactive until activated), `connections` (list · types · show · check — never a secret),
//! `points` the extension points the families host, `catalogue` the fleet
//! catalogue a checkout generates.
//!
//! Where it reads: `--fleet-root <dir>` a checkout (`ao-*/specs/providers/`),
//! else the installation `$AO_HOME` (`<family>/specs/providers/`, the
//! drop-ins `<family>/providers/<p>/` and `prvd/providers/<p>/`).
//!
//! D17 — both command forms: `aoex prvd <family> <verb> …` and
//! `aoex <family> prvd <verb> …` (the dispatcher rewrites the second into
//! the first) are the same command; `--package <family>` is the third
//! spelling. The first word after `prvd` is a family id or a verb, so no
//! family is named like a verb (`check` refuses one).
//!
//! Output: text for a person, JSON for an agent — `--output json`,
//! `AO_OUTPUT=json` or `AO_MODE=agent`. Exit codes: 0 done, 1 failed (a
//! check with errors), 2 usage, 3 no such provider, family or connection.

mod add;
mod conform;
mod certs;
mod deliver;
mod discover;
mod external;
mod life;
mod scope;
mod scaffold;
mod spec;
mod uninstall;
#[cfg(test)]
mod prim_roots_diff;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{CommandFactory, Parser, Subcommand, ValueEnum};
use prvd_conn::{ConnError, ConnType, Resolver};
use prvd_manifest::{Catalogue, Finding, Level, Located};
use serde_json::{json, Value};

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/connections.rs"));
}

/// The providers of the fleet: manifests, connections, extension points.
///
/// A family hosts extension points; a provider (one outside system) fills
/// them with contributions declared in manifest parts beside the code.
/// `aoex prvd help` explains it in full.
#[derive(Parser)]
#[command(name = "aoex-prvd", bin_name = "aoex prvd", version, disable_help_subcommand = true)]
struct Cli {
    /// text (a person) or json (an agent); default text, or json when
    /// AO_MODE=agent.
    #[arg(long, global = true, env = "AO_OUTPUT", value_enum)]
    output: Option<Output>,
    /// Read a checkout of the fleet: the directory holding the ao-*
    /// repositories (their specs/providers/*.yaml and
    /// specs/extension-points.yaml). Not given: the installation.
    #[arg(long = "fleet-root", global = true, value_name = "FLEET_ROOT")]
    fleet: Option<PathBuf>,
    /// The installation to read; empty = $AO_HOME: every family's
    /// specs/providers/, the drop-ins <family>/providers/ and
    /// prvd/providers/, the connections under config/.
    #[arg(long, global = true, env = "AO_HOME", value_name = "DIR")]
    home: Option<PathBuf>,
    /// Only this family: the parts it holds and the providers of the points
    /// it hosts; its own connections are found first. `aoex prvd <family>
    /// …` and `aoex <family> prvd …` set it.
    #[arg(long, global = true, visible_alias = "package", value_name = "FAMILY")]
    family: Option<String>,
    #[command(subcommand)]
    command: Top,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Output {
    Text,
    Json,
}

#[derive(Subcommand)]
enum Top {
    /// Explain providers, or one topic in full.
    ///
    /// Explain providers: with no topic the whole of it; with a topic
    /// (forms, manifest, points, connections, secrets, protocol, scope,
    /// delivery, versions, classes) that part in full.
    Help { topic: Option<String> },
    /// List the provider contributions to each extension point; `list
    /// connections`: the connections of the installation.
    ///
    /// The provider × extension-point matrix: one row per contribution —
    /// provider, class, subclass, point, name, load, state, version, family,
    /// scope.
    #[command(args_conflicts_with_subcommands = true)]
    List {
        #[command(subcommand)]
        cmd: Option<ListCmd>,
        /// Only this point (`wfen.runner`), or a family's points (`snap.*`).
        #[arg(long, value_name = "POINT")]
        point: Option<String>,
        /// Only contributions in this state: live | partial | planned | stub.
        #[arg(long, value_name = "STATE")]
        state: Option<String>,
        /// Only providers of this class — the primary one or one it is also
        /// of: workflow | workload | database | identity | ai … (`aoex prvd
        /// help classes` lists them).
        #[arg(long, value_name = "CLASS")]
        class: Option<String>,
        /// Only providers of this subclass of --class (its primary class):
        /// storage › block | nas | object | tape … (`aoex prvd help
        /// classes` lists them).
        #[arg(long, value_name = "SUBCLASS", requires = "class")]
        subclass: Option<String>,
    },
    /// Show one provider with its connections, contributions and
    /// certification; `show connection`: one connection.
    ///
    /// One provider joined from its parts: what it is, its scope, the
    /// connection types and connections, every contribution with its
    /// family and version, its certification.
    #[command(args_conflicts_with_subcommands = true, subcommand_negates_reqs = true)]
    Show {
        #[command(subcommand)]
        cmd: Option<ShowCmd>,
        /// The provider id (`sap`, `slurm`, `veeam`).
        #[arg(long, value_name = "PROVIDER", required = true)]
        provider: Option<String>,
    },
    /// Check the provider parts and the rules that join them.
    ///
    /// Check the parts: the schema, each part's rules (a class from the
    /// class list, a subclass of it when it has subclasses), the joined rules (one class and one subclass per provider, one title, certified parts share one version, points that exist,
    /// contracts that match, a selection key claimed once, connection
    /// types that exist, no family named like a prvd verb). Exit 1 on an
    /// error. `check connection`, `check secret`: one connection, one
    /// secret reference.
    #[command(args_conflicts_with_subcommands = true)]
    Check {
        #[command(subcommand)]
        cmd: Option<CheckCmd>,
        /// Only this provider's findings.
        #[arg(long, value_name = "PROVIDER")]
        provider: Option<String>,
        /// A warning fails the check too.
        #[arg(long, value_name = "STRICT", action = clap::ArgAction::Set, default_value_t = false)]
        strict: bool,
        /// The DESCRIBE HANDSHAKE too: every external contribution's program is asked `describe` and held against its part (a protocol in common, the provider's id, its points).
        #[arg(long, value_name = "DESCRIBE", action = clap::ArgAction::Set, default_value_t = false)]
        describe: bool,
        /// A certificate that expires within these days is a warning (0:
        /// only on its last day); an expired one is a warning too, an
        /// error with --strict. Setting prvd.certification.expiring-days.
        #[arg(long = "expiring-within", env = "AO_PRVD_CERTIFICATION_EXPIRING_DAYS", value_name = "DAYS", default_value_t = prvd_manifest::certification::EXPIRING_DAYS)]
        expiring_within: i64,
    },
    /// The connection types (`connections types`); alone, the connections
    /// of the installation (`list connections`). Never prints a secret.
    Connections {
        #[command(subcommand)]
        cmd: Option<ConnCmd>,
    },
    /// Read one secret reference into a pipe — `read secret`.
    ///
    /// One secret reference — `env:NAME`, `file:/path` (0600) or
    /// `vault:<connection>/<path>#<field>` (a HashiCorp Vault KV v2 field,
    /// through the `vault` connection named): read it into a pipe (a host
    /// engine resolving a credential); `check secret` checks it. A MICRO
    /// COMMAND (`MICRO`): no card — a run of it as a card would put the
    /// value into the engine's step output; called directly by the services
    /// holding the right (role ao-service).
    Read {
        #[command(subcommand)]
        cmd: ReadCmd,
    },
    /// The extension points the families host: id, contract, external
    /// adapter, what it is. `--exits`: the EXIT POINTS of the families'
    /// activities instead (before · after · failed of every activity, and
    /// the declared stage points; user-exits.md §4.1).
    Points {
        /// The exit points instead of the extension points.
        #[arg(long, value_name = "EXITS", action = clap::ArgAction::Set, default_value_t = false)]
        exits: bool,
    },
    /// The fleet catalogue: every family's parts and points joined, as YAML
    /// (`--fleet-root` required). `--out` writes it; `--check` compares it with
    /// `--out` and fails when it is stale — regenerate it, never edit it.
    Catalogue {
        /// The file to write (or, with --check, to compare); empty = the
        /// catalogue printed on stdout (--check needs a file).
        #[arg(long, value_name = "FILE")]
        out: Option<PathBuf>,
        /// Compare with --out instead of writing; exit 1 when it differs.
        #[arg(long, value_name = "CHECK", action = clap::ArgAction::Set, default_value_t = false)]
        check: bool,
        /// The EXIT-POINT catalogue instead (`specs/catalogs/exits.yaml`):
        /// every family's activities and its declared `specs/exits/*.yaml`
        /// points, checked (ids of activities the surface has, veto only
        /// before the action, context fields in the parameter vocabulary).
        #[arg(long, value_name = "EXITS", action = clap::ArgAction::Set, default_value_t = false)]
        exits: bool,
        /// The EVENT-TYPE catalogue instead (`specs/catalogs/events.yaml`):
        /// every family's declared CloudEvents types (`specs/events/*.yaml`),
        /// checked (the type ao.<family>.<noun>.<verb>, the extensions, the
        /// example against its declaration), and the rule that every exit
        /// point is the type ao.<point id> (D20).
        #[arg(long, conflicts_with = "exits", value_name = "EVENTS", action = clap::ArgAction::Set, default_value_t = false)]
        events: bool,
    },
    /// Each provider's state at this installation, per family.
    ///
    /// THE LIFECYCLE (provider-concept §2.1c): one row per (provider,
    /// family) — its state here (available · installed · configured · ready
    /// · active · suspended · degraded · deactivated · uninstalled), the
    /// code's maturity (live · partial · planned · stub), the last probe and
    /// why it is not active. `--family` one family's; a PROVIDER one's.
    Status {
        /// Only this provider.
        #[arg(long, value_name = "PROVIDER")]
        provider: Option<String>,
    },
    /// Let a family use a provider (an external one starts inactive).
    Activate {
        /// The provider id or a word that selects it in the family.
        #[arg(long, value_name = "PROVIDER")]
        provider: String,
    },
    /// Stop a family using a provider until it is activated again.
    Deactivate {
        #[arg(long, value_name = "PROVIDER")]
        provider: String,
        /// Why (kept with the decision and in the audit trail); empty =
        /// none kept.
        #[arg(long)]
        reason: Option<String>,
    },
    /// Suspend a provider for a family: a run naming it is refused, a
    /// schedule naming it holds, until resumed (or --until).
    Suspend {
        #[arg(long, value_name = "PROVIDER")]
        provider: String,
        /// Why (kept with the suspension and in the audit trail).
        #[arg(long, required = true)]
        reason: Option<String>,
        /// When it ends by itself: 30m, 2h, 3d, 1w, epoch seconds or
        /// 2026-11-07T06:00:00Z.
        #[arg(long)]
        until: Option<String>,
    },
    /// Resume a suspended provider for a family.
    Resume {
        #[arg(long, value_name = "PROVIDER")]
        provider: String,
    },
    /// Probe a family's providers: their tools on PATH, their connections.
    ///
    /// The probe (§2.1a): the vendor tools the part requires on PATH, its
    /// connections configured and their secrets readable. The result is
    /// kept (an active provider whose probe fails reads degraded) and a
    /// change of result is audited. No PROVIDER: every part of the family
    /// (no --family: of the installation). Exit 1 when one failed.
    Probe {
        /// The provider; empty = every part of the family (no --family:
        /// of the installation).
        #[arg(long, value_name = "PROVIDER")]
        provider: Option<String>,
    },
    /// Discover: provider — what a provider added by hand holds.
    Discover {
        #[command(subcommand)]
        cmd: DiscoverCmd,
    },
    /// May the family use the provider this word selects now? Exit 0 yes, 4 refused.
    ///
    /// The host's question before it uses a provider (a card's `runner:`,
    /// a `--vendor`, a scan engine): refused when the provider is
    /// suspended or deactivated for the family, the reason on stderr.
    Admit {
        /// The word the host selects the provider by (`htcondor`, `ontap`, `clamav`).
        #[arg(long = "provider", value_name = "PROVIDER")]
        name: String,
    },
    /// The lifecycle's transitions: when, who, family, provider, from → to, why.
    Audit {
        /// Only this provider's transitions; empty = every provider's.
        #[arg(long, value_name = "PROVIDER")]
        provider: Option<String>,
    },
    /// Set: instance (the form this estate uses for a provider); `set
    /// policy` is the fleet policy's.
    Set {
        #[command(subcommand)]
        cmd: SetCmd,
    },
    /// Provide a provider as a container or a VM that AO runs.
    ///
    /// THE DELIVERY (provider-concept §2.1f): the recipe of the family that
    /// holds the provider's part (its `delivery.container` or `delivery.vm`)
    /// is executed by sdlc — the container is started through vcft, the VM
    /// through vvft, on the platform named — its health is checked and the
    /// instance is recorded
    /// ($AO_HOME/config/providers/<provider>/instance.yaml). Several
    /// families with a recipe: --family names the one that runs. Exit 1
    /// when it started but is not healthy, 4 refused (not offered in that
    /// form, already provided).
    Provision {
        /// The provider id (`postgresql`, `keycloak`).
        #[arg(long, value_name = "PROVIDER")]
        provider: String,
        /// The form AO runs it in.
        #[arg(long, value_enum)]
        form: deliver::RunForm,
        /// The platform it runs on: a vcft platform for a container
        /// (podman:///user, a registered platform), a vvft platform for a VM
        /// (libvirt:///session) — `aoex vcft list platforms`, `aoex vvft
        /// list platforms`.
        #[arg(long, value_name = "PLATFORM")]
        platform: String,
        /// The container's or VM's name; empty = the recipe's (ao-<provider>).
        #[arg(long, value_name = "NAME")]
        name: Option<String>,
        /// A setting of the recipe, <setting>=<value> (over the estate's
        /// settings.yaml and the recipe's default); repeatable.
        #[arg(long = "set", value_name = "SETTING")]
        set: Vec<String>,
        /// A secret of the recipe by reference, <secret>=file:/path (a
        /// private file, mode 0600); one not given is made once and kept in
        /// the provider's customization directory; repeatable.
        #[arg(long, value_name = "SECRET")]
        secret: Vec<String>,
        /// Where the instance is recorded: estate (every family's) or
        /// family (--family's own).
        #[arg(long, value_enum, default_value = "estate")]
        scope: deliver::ScopeArg,
        /// Does it survive a reboot? true = the container is installed as
        /// a Podman quadlet (a systemd unit: a user unit on podman:///user,
        /// a system unit on podman:///system); false = it runs until the
        /// host stops; auto (default) = the estate's instance gets a unit
        /// where one can be installed (a container, this host's Podman, a
        /// unit directory the account writes) and the reason is said where
        /// not; a family's own instance gets none.
        #[arg(long, value_enum, num_args = 0..=1, default_value = "auto", default_missing_value = "true", value_name = "PERSIST")]
        persist: deliver::PersistArg,
        /// true = change nothing: say what would be run (sdlc's calls of
        /// vcft or vvft) and recorded; false (default) = do it.
        #[arg(long, num_args = 0..=1, default_value = "false", default_missing_value = "true", action = clap::ArgAction::Set, value_name = "DRY_RUN")]
        dry_run: bool,
    },
    /// Start the container or VM AO runs for a provider.
    ///
    /// What `provision` started and `stop` (or its host) stopped is started
    /// again — a container installed as a unit through systemd, another
    /// through vcft, a VM through vvft (sdlc's `provider start`) — and its
    /// health check runs; the instance keeps the health. Exit 1 when it
    /// did not start or is not healthy, 3 no instance, 4 refused (an
    /// external system: AO does not run it).
    Start {
        #[arg(long, value_name = "PROVIDER")]
        provider: String,
        /// true = change nothing: say what would be run; false (default) =
        /// do it.
        #[arg(long, num_args = 0..=1, default_value = "false", default_missing_value = "true", action = clap::ArgAction::Set, value_name = "DRY_RUN")]
        dry_run: bool,
    },
    /// Stop the container or VM AO runs for a provider; its data stays.
    ///
    /// sdlc's `provider stop`: a unit is stopped through systemd (it starts
    /// again with the next boot — `deprovision` removes it), another
    /// container through vcft, a VM through vvft. The instance stays and
    /// says `stopped`. Exit 3 no instance, 4 refused (an external system).
    Stop {
        #[arg(long, value_name = "PROVIDER")]
        provider: String,
        /// true = change nothing: say what would be run; false (default) =
        /// do it.
        #[arg(long, num_args = 0..=1, default_value = "false", default_missing_value = "true", action = clap::ArgAction::Set, value_name = "DRY_RUN")]
        dry_run: bool,
    },
    /// Update the container AO runs for a provider to a new pinned image.
    ///
    /// The recipe runs again (sdlc's `provider update`) with the image
    /// named — a tag that is not `latest`, or a digest — or with new
    /// settings (--set tag=…); the recorded settings, secrets and volumes
    /// stay. Its health check decides: when the new container does not
    /// start or is not healthy, the image before is put back and checked
    /// (the ROLLBACK) and the exit code is 1. The images it ran are kept (the
    /// last ten, `show instance` lists them) and --image previous goes back. Exit 2 an image that is not
    /// pinned, 3 no instance, 4 refused (a VM, an external system).
    Update {
        #[arg(long, value_name = "PROVIDER")]
        provider: String,
        /// The new image, pinned: a tag that is not `latest`, or a digest
        /// (…@sha256:…); `previous` = the one that ran before the one that
        /// runs now; empty = the recipe's image with --set.
        #[arg(long, value_name = "IMAGE")]
        image: Option<String>,
        /// A setting of the recipe that changes, <setting>=<value>
        /// (tag=16.11-alpine); the others stay as recorded; repeatable.
        #[arg(long = "set", value_name = "SETTING")]
        set: Vec<String>,
        /// true = change nothing: say the image before and after and what
        /// would be run; false (default) = do it.
        #[arg(long, num_args = 0..=1, default_value = "false", default_missing_value = "true", action = clap::ArgAction::Set, value_name = "DRY_RUN")]
        dry_run: bool,
    },
    /// Stop and remove the container or VM AO runs for a provider.
    ///
    /// sdlc stops and deletes the container (vcft) or the VM (vvft) the
    /// instance names and closes its installation record; the instance file
    /// goes — the provider is external again — its settings stay.
    Deprovision {
        #[arg(long, value_name = "PROVIDER")]
        provider: String,
        /// true = its data goes too (the container's volumes, the VM's
        /// disks); false (default) = they stay.
        #[arg(long, num_args = 0..=1, default_value = "false", default_missing_value = "true", action = clap::ArgAction::Set, value_name = "PURGE")]
        purge: bool,
        /// true = change nothing: say what would be stopped and removed;
        /// false (default) = do it.
        #[arg(long, num_args = 0..=1, default_value = "false", default_missing_value = "true", action = clap::ArgAction::Set, value_name = "DRY_RUN")]
        dry_run: bool,
    },
    /// Connect a provider that runs outside AO: its endpoint and credentials.
    ///
    /// An EXTERNAL system (provider-concept §2.1f): AO does not run it, it
    /// reaches its API. The connection is written as an instance of the
    /// provider's connection type (ao-prvd specs/connections;
    /// $AO_HOME/config/connections/<type>/<name>.yaml) — the endpoint in
    /// its address field, the credentials ONLY by reference — and the
    /// instance is recorded as external. A provider with no connection type records
    /// the endpoint and the reference alone. Exit 1 when it is recorded but
    /// not reached.
    Connect {
        #[arg(long, value_name = "PROVIDER")]
        provider: String,
        /// Where the system answers: a URL or host:port.
        #[arg(long, value_name = "ENDPOINT")]
        endpoint: String,
        /// The credentials BY REFERENCE: env:NAME · file:/path (mode 0600)
        /// · vault:<connection>/<path>#<field> (a field of a KV v2 secret
        /// in HashiCorp Vault or OpenBao, read through that `vault`
        /// connection when needed) · a store reference (keyfile:… ·
        /// vault-kv:…) — never the secret; empty = the system asks for none.
        #[arg(long, value_name = "CREDENTIALS")]
        credentials: Option<String>,
        /// The connection type, when the provider is reached by several
        /// (`aoex prvd connections types`).
        #[arg(long = "type", value_name = "TYPE")]
        ty: Option<String>,
        /// The connection's name; empty = main.
        #[arg(long, value_name = "NAME")]
        name: Option<String>,
        /// A further field of the connection type, <field>=<value>
        /// (realm=ao, client_id=ao-gui); repeatable.
        #[arg(long, value_name = "FIELD")]
        field: Vec<String>,
        /// The type's secret field the credentials are; empty = its first.
        #[arg(long, value_name = "SECRET_FIELD")]
        secret_field: Option<String>,
        /// The type's field the endpoint is; empty = its address field
        /// (base_url, url, endpoint, address, server, host).
        #[arg(long, value_name = "ENDPOINT_FIELD")]
        endpoint_field: Option<String>,
        /// true = write an existing connection of that name again.
        #[arg(long, num_args = 0..=1, default_value = "false", default_missing_value = "true", action = clap::ArgAction::Set, value_name = "REPLACE")]
        replace: bool,
        /// Where the instance and the connection are recorded: estate or
        /// family (--family's own).
        #[arg(long, value_enum, default_value = "estate")]
        scope: deliver::ScopeArg,
        /// true = change nothing: say what would be written; false
        /// (default) = do it.
        #[arg(long, num_args = 0..=1, default_value = "false", default_missing_value = "true", action = clap::ArgAction::Set, value_name = "DRY_RUN")]
        dry_run: bool,
    },
    /// Add: provider (an outside system registered at this installation).
    Add {
        #[command(subcommand)]
        cmd: AddCmd,
    },
    /// Remove a provider's drop-in from this installation; its connections stay.
    ///
    /// THE STATE `uninstalled` (provider-concept §2.1c, D16): the
    /// provider's INTERNAL components leave the installation — its drop-in
    /// directory ($AO_HOME/<family>/providers/<provider>/, local; or
    /// $AO_HOME/prvd/providers/<provider>/, shared) with its manifest and
    /// programs. A LOCAL provider goes for its family (`--family`). A SHARED
    /// provider goes only when no installed family still uses it — a family
    /// that hosts a point it fills and has not deactivated it, one that
    /// activated it, one with an instance of its own — else it is refused
    /// and the users are named; `--family F` is the family giving it up. A
    /// part BUILT INTO a family's program is refused by name: `aoex
    /// uninstall --family <family>` removes the family with its parts. What
    /// AO runs for it is deprovisioned first. Its instance record and its
    /// connections stay unless --purge true; a connection whose type
    /// another installed provider names stays even then, and a secret file
    /// is never touched. Each family's record turns `uninstalled` and the
    /// transition is audited. Exit 3 no such provider here, 4 refused.
    Uninstall {
        /// The provider id.
        #[arg(long, value_name = "PROVIDER")]
        provider: String,
        /// true = its instance record and the connections only it names go
        /// too; false (default) = they stay.
        #[arg(long, num_args = 0..=1, default_value = "false", default_missing_value = "true", action = clap::ArgAction::Set, value_name = "PURGE")]
        purge: bool,
        /// true = change nothing: say what would be removed and what kept;
        /// false (default) = do it.
        #[arg(long, num_args = 0..=1, default_value = "false", default_missing_value = "true", action = clap::ArgAction::Set, value_name = "DRY_RUN")]
        dry_run: bool,
    },
    /// Share: connection (a family's own connection made the estate's).
    Share {
        #[command(subcommand)]
        cmd: ShareCmd,
    },
    /// Test: provider (the conformance kit — a provider program called with the protocol's verbs).
    Test {
        #[command(subcommand)]
        cmd: TestCmd,
    },
    /// Create: part (the scaffold of an external provider — its part and its program).
    Create {
        #[command(subcommand)]
        cmd: CreateCmd,
    },
}

#[derive(Subcommand)]
enum ShareCmd {
    /// Move a family's own connection to the shared connections.
    ///
    /// D16: the connection `<type>/<name>` of `--family`
    /// ($AO_HOME/config/<family>/connections/<type>/<name>.yaml) is MOVED —
    /// never copied — to the shared directory
    /// ($AO_HOME/config/connections/<type>/, or prvd.connections.dir): every
    /// family resolves it from then on, the family has none of that name of
    /// its own. Refused (exit 4): a shared connection of that name exists;
    /// the connection names a secret by a relative file that lies beside
    /// it. Exit 3: the family has no such connection of its own.
    Connection {
        /// `<type>/<name>` (`sap/PRD`).
        #[arg(long, value_name = "CONNECTION")]
        connection: String,
        /// true = change nothing: say the move; false (default) = do it.
        #[arg(long, num_args = 0..=1, default_value = "false", default_missing_value = "true", action = clap::ArgAction::Set, value_name = "DRY_RUN")]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
enum TestCmd {
    /// Run the conformance kit against a provider program.
    ///
    /// THE CONFORMANCE KIT: the provider's program (its external
    /// contribution's `exec.program`, or `--program`) is called with the
    /// verbs of the provider protocol and judged by what it answers —
    /// describe (ok, a protocol the host speaks, the provider's id), a
    /// request that is not the protocol's (refused, exit 2), a handle no
    /// call made (a result, never ok), check (with `--connection`), invoke
    /// (with `--operation`, against the stand-in `--connection` names), and
    /// the framing of every answer. The result is kept as
    /// `$AO_DATA/state/prvd/conformance/<provider>.json`; when every case
    /// passes it prints the part's certification entry (status in-test).
    /// Exit 1 when a case fails. Reads only: invoke runs only when asked.
    Provider {
        /// The provider id.
        #[arg(long, value_name = "PROVIDER")]
        provider: String,
        /// The program instead of the part's `exec.program`.
        #[arg(long, value_name = "PROGRAM")]
        program: Option<PathBuf>,
        /// The connection `check` and `invoke` name: `<type>/<name>` — a stand-in of the system.
        #[arg(long, value_name = "CONNECTION")]
        connection: Option<String>,
        /// The operation `invoke` runs; empty = invoke is not run.
        #[arg(long, value_name = "INVOKE_OPERATION")]
        operation: Option<String>,
        /// The point of `invoke`; default the external contribution's.
        #[arg(long, value_name = "POINT")]
        point: Option<String>,
        /// Seconds one call may take.
        #[arg(long, value_name = "TIMEOUT", default_value_t = 60)]
        timeout: u64,
    },
}

#[derive(Subcommand)]
enum CreateCmd {
    /// Scaffold an external provider: its manifest part and a program of the provider protocol.
    ///
    /// THE SCAFFOLD OF AN EXTERNAL PROVIDER in a family's tree or an
    /// author's directory (`--dir`): `specs/providers/<provider>.yaml` (the
    /// part: what it is, its class, state planned, requires.protocol [1],
    /// one external contribution to `--point` whose program is below) and
    /// `providers/<provider>/` — the program in `--language python`
    /// (provider.py and the helper ao_provider.py, standard library only),
    /// `go` (main.go, go.mod and the helper package aoprovider/) or `line`
    /// (provider.sh: exit code and X_…= marker lines). The helpers are the
    /// SDK's (prvd sdk/python, sdk/go). Exit 2 a provider id, point,
    /// class or language that does not hold; 4 refused — a file exists
    /// (nothing is overwritten). Nothing is written then.
    Part {
        /// The provider id: lowercase kebab (`acme-batch`).
        #[arg(long, value_name = "PROVIDER")]
        provider: String,
        /// The extension point it fills: `<family>.<point>` (`wfen.runner`; `aoex prvd points` lists them).
        #[arg(long, value_name = "POINT")]
        point: String,
        /// The name it is shown by (`Acme Batch`).
        #[arg(long, value_name = "TITLE")]
        title: String,
        /// Who makes the system (`Acme Corp`).
        #[arg(long, value_name = "PROVIDER_VENDOR")]
        vendor: String,
        /// What the system is, in one line.
        #[arg(long, value_name = "WHAT")]
        what: String,
        /// Its provider class (`aoex prvd help classes`).
        #[arg(long, value_name = "CLASS")]
        class: String,
        /// Its subclass of --class, when the class has subclasses.
        #[arg(long, value_name = "SUBCLASS")]
        subclass: Option<String>,
        /// The operations it offers at the point, comma-separated (`submit,cancel`); empty = the one operation `run`.
        #[arg(long, value_name = "OPERATIONS", value_delimiter = ',')]
        operations: Vec<String>,
        /// The program's language: python | go | line.
        #[arg(long, value_name = "LANGUAGE", default_value = "python", value_parser = ["python", "go", "line"])]
        language: String,
        /// Where: a family checkout or an author's directory.
        #[arg(long, value_name = "DIR")]
        dir: PathBuf,
        /// true = change nothing: name the files it would write; false (default) = write them.
        #[arg(long, num_args = 0..=1, default_value = "false", default_missing_value = "true", action = clap::ArgAction::Set, value_name = "DRY_RUN")]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
enum AddCmd {
    /// Register an outside system as a provider of this installation.
    ///
    /// A PROVIDER NO FAMILY SHIPS: the shared drop-in
    /// $AO_HOME/prvd/providers/<id>/provider.yaml is written — a manifest
    /// part that names the system (title, vendor, what, class, subclass;
    /// state planned, no contribution yet) — and how it is reached is
    /// recorded as its instance
    /// ($AO_HOME/config/providers/<id>/instance.yaml: external, the
    /// endpoint, the credentials ONLY by reference). `show`, `check` and
    /// `status` read it as every drop-in. ADDED IN A FAMILY (`--family
    /// <family>`, `aoex prvd <family> add provider`): the drop-in names it
    /// (`added_in: <family>`) and that family's providers table lists the
    /// provider too, besides family prvd's. It is INACTIVE until `aoex prvd
    /// activate --provider <id> --family prvd`. Exit 2 an id that is no
    /// provider id, a class or subclass outside the class list, an
    /// endpoint that names no host, credentials that are no reference; 4
    /// refused — the id is taken (a shipped provider, a drop-in, an
    /// instance). Nothing is written then.
    Provider {
        /// The new provider's id: lowercase kebab, the product's slug
        /// (`acme-flow`, `netapp-ontap`) — one no provider has yet.
        #[arg(long, value_name = "ID")]
        id: String,
        /// The name it is shown by (`Acme Flow`).
        #[arg(long, value_name = "TITLE")]
        title: String,
        /// Who makes the system (`Acme Corp`).
        #[arg(long, value_name = "PROVIDER_VENDOR")]
        vendor: String,
        /// What kind of outside system it is: a provider class — workflow |
        /// workload | storage | database | identity … (`aoex prvd help
        /// classes` lists them).
        #[arg(long, value_name = "CLASS")]
        class: String,
        /// Its subclass of --class (storage › block | nas | object …);
        /// required when the class has subclasses, empty = the class has
        /// none (`aoex prvd help classes`).
        #[arg(long, value_name = "SUBCLASS")]
        subclass: Option<String>,
        /// What the system is, in one line.
        #[arg(long, value_name = "WHAT")]
        what: String,
        /// Where the system answers: a URL or host:port.
        #[arg(long, value_name = "ENDPOINT")]
        endpoint: String,
        /// The credentials BY REFERENCE: env:NAME · file:/path (mode 0600)
        /// · vault:<connection>/<path>#<field> — never the secret; empty =
        /// the system asks for none.
        #[arg(long, value_name = "CREDENTIALS")]
        credentials: Option<String>,
        /// true = change nothing: say the files it would write (their
        /// paths and their YAML); false (default) = write them.
        #[arg(long, num_args = 0..=1, default_value = "false", default_missing_value = "true", action = clap::ArgAction::Set, value_name = "DRY_RUN")]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
enum DiscoverCmd {
    /// Discover what a provider added by hand holds, or say what answers at its endpoint.
    ///
    /// The provider `add provider` recorded
    /// ($AO_HOME/prvd/providers/<id>/provider.yaml: its endpoint, its
    /// credentials by reference). A PRODUCT AO KNOWS — family disc has a
    /// discoverer for it — is discovered: `aoex disc discover` runs against
    /// the endpoint with the credentials reference and writes the assets
    /// where every discovery writes them. AN UNKNOWN PRODUCT is identified
    /// (`aoex disc identify address`: what it is, its vendor and product)
    /// or, where disc does not identify, only reached: "reachable, no
    /// discovery for this product yet". A secret is never read into the
    /// answer. Exit 0 discovered, identified or reachable; 1 not reachable
    /// or the discoverer failed; 3 no such provider; 4 the discoverer needs
    /// a config that is not written
    /// ($AO_HOME/config/providers/<id>/discover.toml | discover.json).
    Provider {
        /// The provider id, as `add provider --id` named it.
        #[arg(long, value_name = "ID")]
        id: String,
        /// The product to discover it as — a provider id of the catalogue
        /// family disc has a discoverer for (`netapp-ontap`); empty = the
        /// product the record says (its id, its `product`, its title).
        #[arg(long, value_name = "PRODUCT")]
        product: Option<String>,
        /// true = reach nothing, store nothing: say which discoverer would
        /// run and its call; false (default) = do it.
        #[arg(long, num_args = 0..=1, default_value = "false", default_missing_value = "true", action = clap::ArgAction::Set, value_name = "DRY_RUN")]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
enum ListCmd {
    /// The provider instances: the form this estate uses per provider.
    ///
    /// One row per instance recorded
    /// ($AO_HOME/config/[<family>/]providers/<provider>/instance.yaml): provider, scope, form (container · vm ·
    /// external), the forms offered, health, where it runs, how it is
    /// reached.
    Instances {
        /// Every provider, also those with no instance recorded (external,
        /// the default).
        #[arg(long, num_args = 0..=1, default_value = "false", default_missing_value = "true", action = clap::ArgAction::Set, value_name = "ALL")]
        all: bool,
    },
    /// The connections: type, name, scope (local · shared · legacy), file.
    Connections {
        /// Only connections of this type.
        #[arg(long = "type", value_name = "TYPE")]
        ty: Option<String>,
    },
    /// A provider's objects of a kind, asked of its external programs.
    ///
    /// THE UNIFORM LIST PATH (provider-concept §2.6 `list`): every external
    /// contribution of the provider — a program speaking the provider
    /// protocol — is asked `list` with its point and the kind, and answers
    /// its items (id, name, state and whatever else the system says). A
    /// contribution that does not offer the kind says so (not a failure); a
    /// built-in contribution is not asked: its family's own command lists
    /// its objects (`aoex <family> list <kind>`). `--kind instances` are the
    /// outside system's instances — `list instances` is the form this
    /// estate uses per provider. The request names a connection only by
    /// reference. Exit 1 when a program did not answer, 3 no such provider
    /// or no external contribution, 4 refused (prvd.external.allow).
    Items {
        /// The provider id.
        #[arg(long, value_name = "PROVIDER")]
        provider: String,
        /// The kind of object.
        #[arg(long, value_enum, value_name = "KIND")]
        kind: external::Kind,
        /// Only the contributions to this point (`wfen.runner`), or a
        /// family's points (`snap.*`); empty = every point.
        #[arg(long, value_name = "POINT")]
        point: Option<String>,
        /// The connection the request names, `<type>/<name>`; empty = the
        /// one the fleet rule selects of the part's connection type.
        #[arg(long, value_name = "CONNECTION")]
        connection: Option<String>,
        /// Seconds one program may take.
        #[arg(long, value_name = "TIMEOUT", default_value_t = 60)]
        timeout: u64,
    },
    /// The certification records of the provider parts, as they stand today.
    ///
    /// One row per certification record of a manifest part: provider,
    /// family, certifier, scenario or catalogue, the provider version the
    /// certificate names, the status it has today (a certified record past
    /// its valid_until is expired), valid until and the days left, the
    /// product line. The records are the part authors'; nothing here
    /// changes one.
    Certifications {
        /// Only this provider's records.
        #[arg(long, value_name = "PROVIDER")]
        provider: Option<String>,
        /// Only records with this status today: planned | in-test |
        /// certified | expired.
        #[arg(long, value_name = "STATUS")]
        status: Option<String>,
        /// Only certified records whose valid_until lies within these days
        /// from today.
        #[arg(long = "expiring-within", value_name = "DAYS")]
        expiring_within: Option<i64>,
    },
}

#[derive(Subcommand)]
enum SetCmd {
    /// Record the form this estate uses for a provider, by hand.
    ///
    /// The instance of a provider
    /// ($AO_HOME/config/providers/<provider>/instance.yaml; --scope family:
    /// $AO_HOME/config/<family>/providers/<provider>/instance.yaml): the form — container, vm or external — and where it
    /// runs or how it is reached. Nothing is started or reached: `provision`
    /// runs a container or VM and records it, `connect` an external system.
    /// A form no part of the provider offers is refused (exit 4).
    Instance {
        #[arg(long, value_name = "PROVIDER")]
        provider: String,
        /// The form the estate uses.
        #[arg(long, value_enum)]
        form: deliver::AnyForm,
        /// container · vm: the vcft or vvft platform it runs on; empty = none
        /// (an external provider runs on no platform of AO's).
        #[arg(long, value_name = "PLATFORM")]
        platform: Option<String>,
        /// container · vm: the container or VM (<platform>/<name>); empty =
        /// none (external).
        #[arg(long, value_name = "TARGET")]
        target: Option<String>,
        /// How it is reached: a URL or host:port.
        #[arg(long, value_name = "ENDPOINT")]
        endpoint: Option<String>,
        /// external: the connection that reaches it, <type>/<name>; empty =
        /// none (reached by --endpoint and --credentials, or not yet).
        #[arg(long, value_name = "CONNECTION")]
        connection: Option<String>,
        /// external, no connection type: its credentials BY REFERENCE
        /// (env:NAME · file:/path · vault:<connection>/<path>#<field>); empty
        /// = none.
        #[arg(long, value_name = "CREDENTIALS")]
        credentials: Option<String>,
        /// Where it is recorded: estate (every family's) or family
        /// (--family's own).
        #[arg(long, value_enum, default_value = "estate")]
        scope: deliver::ScopeArg,
    },
}

#[derive(Subcommand)]
enum ShowCmd {
    /// The form this estate uses for one provider, and what it offers.
    ///
    /// One provider's instance: the forms its parts offer (container · vm ·
    /// external) with the families that hold a recipe, the form in use,
    /// where it runs or how it is reached, its health and who provided it.
    /// No instance recorded = external, the default.
    Instance {
        #[arg(long, value_name = "PROVIDER")]
        provider: String,
        /// Check it now: a container or VM through sdlc's record and its
        /// health check, an external system through its connection's
        /// secrets and a connect to its endpoint. Exit 1 when not healthy.
        #[arg(long, num_args = 0..=1, default_value = "false", default_missing_value = "true", action = clap::ArgAction::Set, value_name = "PROBE")]
        probe: bool,
    },
    /// One connection: its fields and how each secret is referenced (a
    /// file, a variable, a store) — never the secret.
    Connection {
        /// `<type>/<name>` (`sap/PRD`).
        #[arg(long, value_name = "CONNECTION")]
        connection: String,
    },
}

#[derive(Subcommand)]
enum CheckCmd {
    /// Check that one connection can be read and its secrets resolved.
    ///
    /// Check one connection: it reads, nothing is inline, every secret
    /// reference can be read now (the file private, the variable set).
    /// The value is dropped unseen.
    Connection {
        /// `<type>/<name>` (`sap/PRD`).
        #[arg(long, value_name = "CONNECTION")]
        connection: String,
    },
    /// Check that a secret can be read now, without showing it.
    ///
    /// Can it be read now? The value is read and dropped unseen; `ok` or
    /// why not (the variable unset, the file loose, the Vault answer).
    Secret {
        /// env:NAME · file:/path · vault:<connection>/<path>#<field>
        #[arg(long = "secret", value_name = "SECRET_REF")]
        reference: String,
    },
    /// The version gate: every part's `requires.families` against the families' releases.
    ///
    /// Every part that needs a family at a release (`requires: {families:
    /// {wfen: ">=1.1.70"}}`) is judged against the release the family is
    /// at: in a checkout (`--fleet-root`) its cohort tag, in an
    /// installation the estate's release (`--release`, default the release
    /// this binary was built from — one estate runs one cohort). State per
    /// requirement: ok, outside, missing (the family is not here), unknown
    /// (its release cannot be read), bad-constraint. Exit 1 when one is not
    /// ok; `unknown` only with `--strict true`. The fleet gate runs it
    /// (ao gate/check-provider-versions.sh).
    Versions {
        /// Only this provider's requirements.
        #[arg(long, value_name = "PROVIDER")]
        provider: Option<String>,
        /// The estate's release (an installation); default: this binary's.
        #[arg(long, value_name = "RELEASE")]
        release: Option<String>,
        /// An unknown release fails the check too.
        #[arg(long, value_name = "STRICT", action = clap::ArgAction::Set, default_value_t = false)]
        strict: bool,
    },
}

#[derive(Subcommand)]
enum ConnCmd {
    /// The connection types: id, title, secret fields, variants.
    Types,
}

#[derive(Subcommand)]
enum ReadCmd {
    /// Write a secret to a pipe for a host that needs it.
    ///
    /// Write the secret to stdout — no newline, never onto a terminal:
    /// for a host that reads it through a pipe and hands it to its step
    /// by environment or a private file.
    Secret {
        /// env:NAME · file:/path · vault:<connection>/<path>#<field>
        #[arg(long = "secret", value_name = "SECRET_REF")]
        reference: String,
    },
}

/// THE MICRO COMMANDS (ao-ao docs/md/steps.md): kept in the spec as
/// `micro: true`, never given a card; listed and called directly only with
/// the right `micro-commands`. `read secret` hands a value to the program that started it; as a
/// card its value would land in the engine's step output (the run record,
/// its messages, the GUI's run view).
pub(crate) const MICRO: &[&str] = &["read", "read secret"];

/// A failure and its exit code.
#[derive(Debug)]
struct Fail {
    code: u8,
    error: &'static str,
    message: String,
}

impl From<String> for Fail {
    fn from(message: String) -> Self {
        Fail { code: 1, error: "failed", message }
    }
}

fn usage(m: impl Into<String>) -> Fail {
    Fail { code: 2, error: "usage", message: m.into() }
}

fn not_found(m: impl Into<String>) -> Fail {
    Fail { code: 3, error: "not-found", message: m.into() }
}

/// The verbs as clap knows them (the hidden generators included).
fn verbs() -> Vec<String> {
    Cli::command().get_subcommands().map(|s| s.get_name().to_string()).collect()
}

/// The words the fleet's parse hook answers before clap
/// (`command_spec::clap_bridge::policy_args`): the policy (`set | get
/// policy`, `seed policies`, in either order), the results and their
/// deletion (`list | show | open | delete results`), the user exits —
/// never read as a family by D17.
const HOOK_VERBS: &[&str] = &["policy", "policies", "set", "get", "seed", "results", "open", "delete", "exits"];

/// The global options that take a value (the next word, unless `--x=v`).
const WITH_VALUE: &[&str] = &["--output", "--fleet-root", "--home", "--family", "--package"];

/// Where the command's words start: after the leading options and their
/// values (the family-first form's `--family F` among them).
fn command_start(argv: &[String]) -> usize {
    let mut i = 0;
    while i < argv.len() && argv[i].starts_with('-') && argv[i] != "--" {
        i += if WITH_VALUE.contains(&argv[i].as_str()) { 2 } else { 1 };
    }
    i.min(argv.len())
}

/// `path` is a command (or a group of commands) of prvd's clap tree, by
/// name or alias.
fn is_command_node(cmd: &clap::Command, path: &[&str]) -> bool {
    let mut cur = cmd;
    for w in path {
        match cur.get_subcommands().find(|s| s.get_name() == *w || s.get_all_aliases().any(|a| a == *w)) {
            Some(s) => cur = s,
            None => return false,
        }
    }
    !path.is_empty()
}

/// TWO SYNTAX ORDERS (ao-clap command_spec::syntax_order): a call typed in
/// the other order (`connections list`, `secret check`) is the command
/// (`list connections`, `check secret`) — the words after the leading
/// options normalized, with the process's own arguments. Two commands in the
/// other order: PRVD8130E, exit 2.
fn in_order(argv: Vec<String>) -> Vec<String> {
    let cmd = Cli::command();
    let off = command_start(&argv);
    match command_spec::syntax_order::normalize_or_exit("prvd", &argv[off..], &|p| is_command_node(&cmd, p)) {
        Ok(tail) => argv[..off].iter().cloned().chain(tail).collect(),
        Err(_) => argv,
    }
}

/// D17: `aoex-prvd <family> <verb> …` → `aoex-prvd --family <family> <verb> …`
/// (a family alone means `list`). The first word that is no option (nor an
/// option's value) is a verb or a family.
fn rewrite(argv: Vec<String>) -> Vec<String> {
    let mut known = verbs();
    known.extend(HOOK_VERBS.iter().map(|v| v.to_string()));
    let mut i = 0;
    while i < argv.len() {
        let a = &argv[i];
        if a == "--" {
            return argv;
        }
        if WITH_VALUE.contains(&a.as_str()) {
            i += 2;
            continue;
        }
        if a.starts_with('-') {
            i += 1;
            continue;
        }
        if known.iter().any(|v| v == a) {
            return argv;
        }
        let fam = a.strip_prefix("ao-").unwrap_or(a).to_string();
        let mut out: Vec<String> = argv[..i].to_vec();
        out.push("--family".into());
        out.push(fam);
        let rest = &argv[i + 1..];
        if !rest.iter().any(|r| !r.starts_with('-') && known.iter().any(|v| v == r)) && !rest.iter().any(|r| r == "--help" || r == "-h") {
            out.push("list".into());
        }
        out.extend(rest.iter().cloned());
        return out;
    }
    argv
}

/// The call with its former forms rewritten (command_spec::former, the table
/// this binary was built with); a warning on stderr for each, exit 2 for one
/// whose release is over.
fn former_forms(cmd: &clap::Command, argv: Vec<String>) -> Vec<String> {
    let call: Vec<String> = std::iter::once("aoex-prvd".to_string()).chain(argv).collect();
    match command_spec::former::rewrite_registered(&call, "prvd", &command_spec::command_path::ClapShape(cmd)) {
        Ok(r) => {
            for w in &r.warnings {
                eprintln!("{w}");
            }
            r.argv.into_iter().skip(1).collect()
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(2)
        }
    }
}

/// The call shows a help or the version, as the parser itself reads it (a
/// `--help` that is another option's value is none). The micro commands stay
/// with the check: their help is not everyone's.
fn only_shows(cmd: &clap::Command, argv: &[String]) -> bool {
    let words: Vec<&str> = argv[command_start(argv)..].iter().map(String::as_str).take_while(|a| !a.starts_with('-')).collect();
    if words.first() == Some(&"help") {
        return true;
    }
    if words.first().is_some_and(|w| MICRO.contains(w)) {
        return false;
    }
    let argv = command_spec::clap_bridge::hyphen_values(cmd, argv.to_vec());
    matches!(cmd.clone().try_get_matches_from(argv), Err(e) if matches!(e.kind(), clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion))
}

/// A step token that names a call (the engine's, for one secret it reads for a
/// step) is good for exactly that call: with any other, nothing runs.
fn made_for_this_call(argv: &[String]) {
    use command_spec::access_token as tok;
    let env = |k: &str| std::env::var(k).ok();
    if env(tok::TOKEN_ENV).is_none() {
        return;
    }
    let key = tok::load_key(&tok::key_path(&tok::ao_data_here()));
    if tok::step_verifies(key.as_deref(), &env, tok::now()).is_ok_and(|c| !c.argv.is_empty() && c.argv != tok::argv_hash(argv)) {
        eprintln!("aoex: access refused: the engine's proof is for another call");
        std::process::exit(3);
    }
}

/// Set for the one time prvd runs itself again with the call's own form.
const ONE_FORM_ENV: &str = "AO_PRVD_ONE_FORM";

/// THE CALL IN ONE FORM FOR EVERY READER: the access check reads the process's
/// own arguments, so a call typed family first or in a former form is run
/// again with the words the parser takes — what is checked is what runs.
/// Still another form then: refused, never run unchecked.
fn one_form(argv: Vec<String>) -> Vec<String> {
    let again = std::env::var_os(ONE_FORM_ENV).is_some();
    std::env::remove_var(ONE_FORM_ENV);
    if argv.iter().map(String::as_str).eq(std::env::args().skip(1).collect::<Vec<_>>().iter().map(String::as_str)) {
        return argv;
    }
    if again {
        eprintln!("aoex prvd: the call has no single form — name the command first (`aoex prvd <command> [options]`)");
        std::process::exit(2);
    }
    use std::os::unix::process::CommandExt;
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("aoex-prvd"));
    let e = std::process::Command::new(&exe).args(&argv).env(ONE_FORM_ENV, "1").exec();
    eprintln!("aoex prvd: {}: {e}", exe.display());
    std::process::exit(1)
}

fn main() -> ExitCode {
    if let Some(code) = command_spec::generate::answer(&spec::GENERATE, Cli::command) {
        return ExitCode::from(code);
    }
    // the release this binary was built from: `--version`, `info`, the GUI
    command_spec::release_main!();
    // THE MICRO COMMANDS (ao-ao docs/md/steps.md)
    command_spec::micro::declare(MICRO);
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let cmd = command_spec::micro::shaped(Cli::command()).no_binary_name(true);
    // both orders: the plain form, then the family-first form's words; then
    // the fleet policy: set | get policy, seed policies, --policy P | none, the
    // default policy (command_spec::clap_bridge::policy_args) — after D17's
    // rewrite, so `aoex prvd <family> <verb> --policy P` is one call too
    // THE FORMER FORMS (specs/run/cli/former.yaml): an old call — also in the
    // family-first form, once its family word is --family — is rewritten to
    // the new one, each old form named in a warning (refused from the
    // table's release)
    let argv = one_form(former_forms(&cmd, in_order(rewrite(in_order(argv)))));
    made_for_this_call(&argv);
    // THE COMMAND LINE IS CHECKED (command_spec::access) — before anything of
    // it runs: the micro level, then the right the spec declares. prvd parses
    // by itself, so it asks by itself.
    // A help or the version runs nothing and is shown to everyone, as before.
    let argv = if !only_shows(&cmd, &argv) && command_spec::access::gate_shaped("prvd", &spec::access_card, &command_spec::command_path::ClapShape(&cmd)) {
        std::env::args().skip(1).collect() // `--approval` taken off
    } else {
        argv
    };
    let argv = command_spec::clap_bridge::policy_args(&cmd, argv);
    // THE DRY RUN'S LATCH (AO_DRY_RUN, command_spec::dry_run): a change
    // with no dry run of its own is reported, not run — even told
    // `--dry-run false`; a read runs — prvd's reads are all the dry-run
    // registry's by their verb (ao-ao specs/catalogs/dry-run.yaml, carried by
    // the parser: `read secret` still hands its secret to the pipe);
    // `catalogue` is a change (`--out` writes the catalogue)
    let argv = command_spec::clap_bridge::dry_run_taken(&cmd, argv);
    // AN EMPTY VALUE IS "NOT GIVEN" (card rule 2): a card passes every flag
    // (`--name "${NAME}"`, `--dry-run "${DRY_RUN}"`) — `--flag ""` is not sent
    let argv = command_spec::clap_bridge::without_empty_values(argv);
    // A VALUE MAY BEGIN WITH `-` (an id, an offset, a number): handed to
    // clap as a value (command_spec::clap_bridge::hyphen_values)
    let argv = command_spec::clap_bridge::hyphen_values(&cmd, argv);
    let mut matches = command_spec::clap_bridge::policy_defaults(cmd, &argv).get_matches_from(argv);
    let cli = <Cli as clap::FromArgMatches>::from_arg_matches_mut(&mut matches).unwrap_or_else(|e| e.exit());
    // --home is the installation every reader of this run means: a
    // connection's `vault:` reference finds its vault connection there
    if let Some(h) = cli.home.as_ref().filter(|h| !h.as_os_str().is_empty()) {
        if fndn_prim::place::home_given(&|k| std::env::var(k).ok()).is_none() {
            std::env::set_var("AO_HOME", h);
        }
    }
    let json = match cli.output {
        Some(o) => o == Output::Json,
        None => std::env::var("AO_MODE").is_ok_and(|m| m.eq_ignore_ascii_case("agent")),
    };
    match run(&cli, json) {
        Ok(()) => ExitCode::SUCCESS,
        Err(f) => {
            if json {
                eprintln!("{}", json!({ "error": f.error, "message": f.message }));
            } else {
                eprintln!("aoex prvd: {}", f.message);
            }
            ExitCode::from(f.code)
        }
    }
}

fn run(cli: &Cli, json: bool) -> Result<(), Fail> {
    match &cli.command {
        Top::Help { topic } => help(topic.as_deref()),
        Top::List { cmd: Some(ListCmd::Connections { ty }), .. } => conn_list(cli, ty.as_deref(), json),
        Top::List { cmd: Some(ListCmd::Instances { all }), .. } => deliver::list(cli, *all, json),
        Top::List { cmd: Some(ListCmd::Items { provider, kind, point, connection, timeout }), .. } => {
            external::list_items(cli, &external::ListArgs { provider, kind: *kind, point: point.as_deref(), connection: connection.as_deref(), timeout: *timeout }, json)
        }
        Top::Uninstall { provider, purge, dry_run } => uninstall::uninstall(cli, &uninstall::Args { provider, purge: *purge, dry_run: *dry_run }, json),
        Top::Share { cmd: ShareCmd::Connection { connection, dry_run } } => scope::share_connection(cli, connection, *dry_run, json),
        Top::List { cmd: Some(ListCmd::Certifications { provider, status, expiring_within }), .. } => certs::list(cli, provider.as_deref(), status.as_deref(), *expiring_within, json),
        Top::Show { cmd: Some(ShowCmd::Instance { provider, probe }), .. } => deliver::show(cli, provider, *probe, json),
        Top::Set { cmd: SetCmd::Instance { provider, form, platform, target, endpoint, connection, credentials, scope } } => deliver::set(
            cli,
            &deliver::SetArgs { provider, form: *form, platform: platform.as_deref(), target: target.as_deref(), endpoint: endpoint.as_deref(), connection: connection.as_deref(), credentials: credentials.as_deref(), scope: Some(*scope) },
            json,
        ),
        Top::Provision { provider, form, platform, name, set, secret, scope, persist, dry_run } => deliver::provision(
            cli,
            &deliver::ProvisionArgs { provider, form: *form, platform, name: name.as_deref(), set, secret, scope: Some(*scope), persist: *persist, dry_run: *dry_run },
            json,
        ),
        Top::Start { provider, dry_run } => deliver::power(cli, provider, true, *dry_run, json),
        Top::Stop { provider, dry_run } => deliver::power(cli, provider, false, *dry_run, json),
        Top::Update { provider, image, set, dry_run } => deliver::update(cli, provider, image.as_deref(), set, *dry_run, json),
        Top::Deprovision { provider, purge, dry_run } => deliver::deprovision(cli, provider, *purge, *dry_run, json),
        Top::Connect { provider, endpoint, credentials, ty, name, field, secret_field, endpoint_field, replace, scope, dry_run } => deliver::connect(
            cli,
            &deliver::ConnectArgs {
                provider,
                endpoint,
                credentials: credentials.as_deref(),
                ty: ty.as_deref(),
                name: name.as_deref(),
                field,
                secret_field: secret_field.as_deref(),
                endpoint_field: endpoint_field.as_deref(),
                replace: *replace,
                scope: Some(*scope),
                dry_run: *dry_run,
            },
            json,
        ),
        Top::Test { cmd: TestCmd::Provider { provider, program, connection, operation, point, timeout } } => conform::provider(
            cli,
            &conform::Args { provider, program: program.as_deref(), connection: connection.as_deref(), operation: operation.as_deref(), point: point.as_deref(), timeout: *timeout },
            json,
        ),
        Top::Create { cmd: CreateCmd::Part { provider, point, title, vendor, what, class, subclass, operations, language, dir, dry_run } } => scaffold::part(
            &scaffold::Args { provider, point, title, vendor, what, class, subclass: subclass.as_deref(), operations, language, dir, dry_run: *dry_run },
            json,
        ),
        Top::Add { cmd: AddCmd::Provider { id, title, vendor, class, subclass, what, endpoint, credentials, dry_run } } => add::provider(
            cli,
            &add::AddArgs { id, title, vendor, class, subclass: subclass.as_deref(), what, endpoint, credentials: credentials.as_deref(), family: cli.family.as_deref(), dry_run: *dry_run },
            json,
        ),
        Top::List { cmd: None, point, state, class, subclass } => {
            list(cli, point.as_deref(), state.as_deref(), class.as_deref(), subclass.as_deref(), json)
        }
        Top::Show { cmd: Some(ShowCmd::Connection { connection }), .. } => conn_show(cli, connection, false, json),
        Top::Show { cmd: None, provider } => show(cli, provider.as_deref().unwrap_or_default(), json),
        Top::Status { provider } => life::status(cli, provider.as_deref(), json),
        Top::Activate { provider } => life::change(cli, prvd_lifecycle::Verb::Activate, provider, None, None, json),
        Top::Deactivate { provider, reason } => life::change(cli, prvd_lifecycle::Verb::Deactivate, provider, reason.as_deref(), None, json),
        Top::Suspend { provider, reason, until } => life::change(cli, prvd_lifecycle::Verb::Suspend, provider, reason.as_deref(), until.as_deref(), json),
        Top::Resume { provider } => life::change(cli, prvd_lifecycle::Verb::Resume, provider, None, None, json),
        Top::Probe { provider } => life::probe(cli, provider.as_deref(), json),
        Top::Discover { cmd: DiscoverCmd::Provider { id, product, dry_run } } => discover::discover(cli, id, product.as_deref(), *dry_run, json),
        Top::Admit { name } => life::admit(cli, name, json),
        Top::Audit { provider } => life::audit(cli, provider.as_deref(), json),
        Top::Check { cmd: Some(CheckCmd::Connection { connection }), .. } => conn_show(cli, connection, true, json),
        Top::Check { cmd: Some(CheckCmd::Secret { reference }), .. } => secret_check(cli, reference, json),
        Top::Check { cmd: Some(CheckCmd::Versions { provider, release, strict }), .. } => check_versions(cli, provider.as_deref(), release.as_deref(), *strict, json),
        Top::Check { cmd: None, provider, strict, describe, expiring_within } => check(cli, provider.as_deref(), *strict, *describe, *expiring_within, json),
        Top::Points { exits: false } => points(cli, json),
        Top::Points { exits: true } => exit_points(cli, json),
        Top::Catalogue { out, check, events: true, .. } => events_catalogue(cli, out.as_deref(), *check),
        Top::Catalogue { out, check, exits: false, .. } => catalogue(cli, out.as_deref(), *check),
        Top::Catalogue { out, check, exits: true, .. } => exits_catalogue(cli, out.as_deref(), *check),
        Top::Connections { cmd } => match cmd {
            None => conn_list(cli, None, json),
            Some(ConnCmd::Types) => conn_types(cli, json),
        },
        Top::Read { cmd: ReadCmd::Secret { reference } } => secret_read(cli, reference),
    }
}

fn emit(v: &Value) -> Result<(), Fail> {
    println!("{}", serde_json::to_string_pretty(v).map_err(|e| e.to_string())?);
    Ok(())
}

// ── reading ────────────────────────────────────────────────────────────

/// The catalogue the options name: a checkout (`--fleet-root`) or the
/// installation (`--home` / `AO_HOME`).
fn load(cli: &Cli) -> Result<(Catalogue, PathBuf), Fail> {
    let (cat, base) = if let Some(f) = &cli.fleet {
        if !f.is_dir() {
            return Err(usage(format!("--fleet-root {}: not a directory", f.display())));
        }
        (prvd_manifest::fleet(f), f.clone())
    } else if let Some(h) = cli.home.as_ref().filter(|h| !h.as_os_str().is_empty()) {
        if !h.is_dir() {
            return Err(usage(format!("AO_HOME {}: not a directory", h.display())));
        }
        (prvd_manifest::installed(h), h.clone())
    } else {
        return Err(usage("nothing to read: name a checkout with --fleet-root <dir>, or the installation with --home / AO_HOME"));
    };
    if let Some(fam) = &cli.family {
        if !cat.families.contains(fam) {
            return Err(not_found(format!(
                "no family `{fam}` in {} (families: {})",
                base.display(),
                cat.families.iter().cloned().collect::<Vec<_>>().join(", ")
            )));
        }
    }
    Ok((cat, base))
}

/// Every connection type known: ao-prvd's own (embedded), then the
/// installation's `prvd/specs/connections/`, then a checkout's
/// `ao-prvd/specs/connections/` — a later file wins.
fn types(cli: &Cli) -> Result<std::collections::BTreeMap<String, ConnType>, Fail> {
    let mut m = std::collections::BTreeMap::new();
    for (stem, text) in embedded::EMBEDDED {
        let t = ConnType::parse(text, &format!("(built in) {stem}.yaml")).map_err(|e| e.to_string())?;
        m.insert(t.ty.clone(), t);
    }
    let mut dirs = Vec::new();
    if let Some(h) = cli.home.as_ref().filter(|h| !h.as_os_str().is_empty()) {
        dirs.push(h.join("prvd").join("specs").join("connections"));
    }
    if let Some(f) = &cli.fleet {
        dirs.push(f.join("prvd").join("specs").join("connections"));
    }
    for d in dirs.into_iter().filter(|d| d.is_dir()) {
        m.extend(ConnType::load_dir(&d).map_err(|e| e.to_string())?);
    }
    Ok(m)
}

fn rel(p: &Path, base: &Path) -> String {
    p.strip_prefix(base).unwrap_or(p).display().to_string()
}

/// Does this part or contribution belong to the family filter?
fn in_family(cli: &Cli, l: &Located, point: &str) -> bool {
    match &cli.family {
        None => true,
        Some(f) => &l.family == f || point.split('.').next() == Some(f.as_str()),
    }
}

// ── list / show / check / points ───────────────────────────────────────

fn point_matches(filter: Option<&str>, point: &str) -> bool {
    let id = point.split('@').next().unwrap_or(point);
    match filter {
        None => true,
        Some(f) => match f.strip_suffix('*') {
            Some(prefix) => id.starts_with(prefix),
            None => id == f.split('@').next().unwrap_or(f),
        },
    }
}

fn list(cli: &Cli, point: Option<&str>, state: Option<&str>, class: Option<&str>, subclass: Option<&str>, json: bool) -> Result<(), Fail> {
    if let Some(c) = class {
        let Some(cls) = prvd_manifest::class(c) else {
            return Err(usage(format!("--class {c}: not a provider class — one of {}", prvd_manifest::class_keys())));
        };
        if let Some(s) = subclass {
            if cls.subclasses.is_empty() {
                return Err(usage(format!("--subclass {s}: class `{c}` has no subclasses")));
            }
            if cls.subclass(s).is_none() {
                return Err(usage(format!("--subclass {s}: not a subclass of `{c}` — one of {}", cls.subclass_keys())));
            }
        }
    }
    let (cat, base) = load(cli)?;
    let decisions = scope::store_of(cli);
    let home = cli.home.as_deref().filter(|h| !h.as_os_str().is_empty() && cli.fleet.is_none());
    let now = prvd_lifecycle::now();
    let mut rows = Vec::new();
    // the rows in the classes' order, then by provider id
    let order = |c: &Option<String>| c.as_deref().and_then(|k| prvd_manifest::classes().iter().position(|x| x.key == k)).unwrap_or(usize::MAX);
    let mut provs: Vec<_> = cat.providers().into_iter().collect();
    provs.sort_by(|(a, pa), (b, pb)| (order(&pa.class()), a).cmp(&(order(&pb.class()), b)));
    for (id, p) in provs {
        if class.is_some_and(|c| !p.in_class(c)) {
            continue;
        }
        // a subclass is of the primary class
        if subclass.is_some_and(|s| p.class().as_deref() != class || !p.in_subclass(s)) {
            continue;
        }
        let scope = p.scope().as_str();
        let pclass = p.class().unwrap_or_default();
        let psub = p.subclass().unwrap_or_default();
        let also: Vec<String> = p.also().into_iter().collect();
        for l in &p.parts {
            // D16 as it is here: where the part is installed, its owner, its users
            let here = scope::columns(&cat, &decisions, home, l, now);
            let users: Vec<&str> = here.users.iter().map(String::as_str).collect();
            for c in &l.part.contributes {
                let st = l.part.state_of(c).as_str();
                if !in_family(cli, l, &c.point) || !point_matches(point, &c.point) || state.is_some_and(|s| s != st) {
                    continue;
                }
                rows.push(json!({
                    "provider": id, "class": pclass, "subclass": psub, "also": also, "point": c.point, "name": c.name, "load": c.load.as_str(), "state": st,
                    "version": l.part.version, "supports": l.part.supports, "family": l.family, "scope": scope, "file": rel(&l.path, &base),
                    "installed": here.installed, "owner": here.owner, "users": users.join(" "), "used_by": users,
                }));
            }
        }
    }
    if json {
        return emit(&Value::Array(rows));
    }
    let cols = ["provider", "class", "subclass", "point", "name", "load", "state", "version", "family", "scope", "installed", "owner", "users"];
    print!("{}", table(&cols, &rows));
    println!("{} contribution(s)", rows.len());
    Ok(())
}

/// A plain table: one line per row, the columns as wide as their widest
/// value (rows are short — ids, never prose).
fn table(cols: &[&str], rows: &[Value]) -> String {
    let cell = |r: &Value, c: &str| match &r[c] {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        v => v.to_string(),
    };
    let w: Vec<usize> = cols.iter().map(|c| rows.iter().map(|r| cell(r, c).chars().count()).max().unwrap_or(0).max(c.len())).collect();
    let mut s = String::new();
    let line = |vals: Vec<String>| {
        let mut l = String::new();
        for (i, v) in vals.iter().enumerate() {
            if i + 1 == vals.len() {
                l.push_str(v);
            } else {
                l.push_str(&format!("{v:<width$}  ", width = w[i]));
            }
        }
        l.trim_end().to_string() + "\n"
    };
    s.push_str(&line(cols.iter().map(|c| c.to_uppercase()).collect()));
    for r in rows {
        s.push_str(&line(cols.iter().map(|c| cell(r, c)).collect()));
    }
    s
}

fn show(cli: &Cli, id: &str, json: bool) -> Result<(), Fail> {
    let (cat, base) = load(cli)?;
    let provs = cat.providers();
    let p = provs.get(id).ok_or_else(|| not_found(format!("no provider `{id}` — `aoex prvd list` shows them")))?;
    // the connections of its types, when there is an installation
    let mut conns = Vec::new();
    if let Some(h) = cli.home.as_ref().filter(|h| !h.as_os_str().is_empty() && cli.fleet.is_none()) {
        let all = types(cli)?;
        let mut r = Resolver::new(h, cli.family.as_deref());
        if let Some(d) = std::env::var_os("AO_CONNECTIONS_DIR").filter(|d| !d.is_empty()) {
            r.shared = PathBuf::from(d);
        }
        let ts: Vec<&ConnType> = p.connections().iter().filter_map(|t| all.get(t)).collect();
        for (t, n, s, _) in r.list(&ts) {
            conns.push(json!({ "type": t, "name": n, "scope": s.as_str() }));
        }
    }
    let mut contributions = Vec::new();
    // the certification records, each with the status it has today
    let certs = certs::of_provider(&cat, &base, id, cli.family.as_deref());
    for l in &p.parts {
        for c in &l.part.contributes {
            if !in_family(cli, l, &c.point) {
                continue;
            }
            contributions.push(json!({
                "point": c.point, "name": c.name, "load": c.load.as_str(), "state": l.part.state_of(c).as_str(),
                "version": l.part.version, "supports": l.part.supports, "family": l.family, "crate": c.krate, "exec": c.exec,
                "operations": c.operations, "edition": c.edition, "note": c.note, "file": rel(&l.path, &base),
            }));
        }
    }
    // the tunables: the settings of each part's family the part names
    let settings: Vec<Value> = p
        .parts
        .iter()
        .flat_map(|l| prvd_manifest::tunables::of(l).into_iter().map(move |t| (l.family.clone(), t)))
        .map(|(family, t)| {
            let mut v = serde_json::to_value(&t).unwrap_or(Value::Null);
            v["family"] = json!(family);
            v
        })
        .collect();
    let licences: BTreeSet<&str> = p.parts.iter().map(|l| l.part.licence.as_str()).collect();
    let v = json!({
        "provider": id, "title": p.title(), "vendor": p.vendor(), "what": p.what(),
        "class": p.class(), "class_title": p.class().and_then(|c| prvd_manifest::class(&c)).map(|c| c.title.clone()),
        "subclass": p.subclass(),
        "subclass_title": p.class().and_then(|c| prvd_manifest::class(&c)).zip(p.subclass()).and_then(|(c, s)| c.subclass(&s)).map(|s| s.title.clone()),
        "also": p.also(),
        "scope": p.scope().as_str(), "shareable": p.shareable(), "families": p.families(), "hosts": p.hosts(),
        "licence": licences, "product_licence": p.product_licence(), "supports": p.supports(), "connection_types": p.connections(), "connections": conns,
        "contributions": contributions, "certification": certs, "settings": settings,
    });
    if json {
        return emit(&v);
    }
    println!(
        "{id} — {} ({})",
        p.title().unwrap_or_else(|| "(no title)".into()),
        p.vendor().unwrap_or_else(|| "no vendor".into())
    );
    if let Some(w) = p.what() {
        println!("  {w}");
    }
    let class_line = |k: &str| prvd_manifest::class(k).map(|c| format!("{k} ({})", c.title)).unwrap_or_else(|| format!("{k} (not a provider class)"));
    match p.class() {
        Some(c) => {
            let also: Vec<String> = p.also().iter().map(|a| class_line(a)).collect();
            let sub = p
                .subclass()
                .map(|s| match prvd_manifest::class(&c).and_then(|cl| cl.subclass(&s)) {
                    Some(x) => format!(" › {s} ({})", x.title),
                    None => format!(" › {s} (not a subclass of it)"),
                })
                .unwrap_or_default();
            println!("  class {}{sub}{}", class_line(&c), if also.is_empty() { String::new() } else { format!(" · also {}", also.join(", ")) });
        }
        None => println!("  class — none named (`aoex prvd check` refuses it)"),
    }
    println!(
        "  scope {}{} · licence {} · parts in {}",
        p.scope().as_str(),
        if p.shareable() { "" } else { " (not shareable)" },
        licences.into_iter().collect::<Vec<_>>().join(", "),
        p.families().into_iter().collect::<Vec<_>>().join(", ")
    );
    match p.product_licence() {
        Some(l) => {
            let e = match &l.evaluation {
                None => "evaluation not recorded".to_string(),
                Some(e) if !e.possible => "no evaluation".into(),
                Some(e) => {
                    let mut w = vec![e.days.map(|d| format!("{d} day(s)")).unwrap_or_else(|| "length not recorded".into())];
                    w.extend(e.extensions.map(|n| format!("{n} extension(s)")));
                    w.extend(e.extension_days.map(|d| format!("{d} day(s) each")));
                    format!("evaluation possible: {}", w.join(", "))
                }
            };
            println!("  the product's licence: {} · {e} · {}", l.kinds.iter().map(|k| k.as_str()).collect::<Vec<_>>().join(" | "), l.source);
        }
        None => println!("  the product's licence: not recorded"),
    }
    if !p.supports().is_empty() {
        // the outside product's versions — `version` below is the part's own
        println!("  supports {}", p.supports().join(", "));
    }
    if !p.connections().is_empty() {
        let names: Vec<String> = conns.iter().map(|c| format!("{}/{} ({})", c["type"].as_str().unwrap_or(""), c["name"].as_str().unwrap_or(""), c["scope"].as_str().unwrap_or(""))).collect();
        println!(
            "  connection types {}{}",
            p.connections().into_iter().collect::<Vec<_>>().join(", "),
            if names.is_empty() { String::new() } else { format!(" · connections {}", names.join(", ")) }
        );
    }
    for t in &settings {
        let s = |k: &str| t[k].as_str().unwrap_or("");
        if t["declared"] == true {
            println!("  setting {} ({}) — {}, default {}{}", s("key"), s("family"), s("label"), if s("default").is_empty() { "empty" } else { s("default") }, if s("env").is_empty() { String::new() } else { format!(" · {}", s("env")) });
        } else {
            println!("  setting {} ({}) — not in the family's settings catalogue (`aoex prvd check` refuses it)", s("key"), s("family"));
        }
    }
    println!();
    print!("{}", table(&["point", "name", "load", "state", "version", "family"], &contributions));
    certs::print_block(&certs);
    Ok(())
}

fn check(cli: &Cli, provider: Option<&str>, strict: bool, describe: bool, expiring_within: i64, json: bool) -> Result<(), Fail> {
    let (cat, _) = load(cli)?;
    let types = types(cli)?;
    let known: BTreeSet<String> = types.keys().cloned().collect();
    let mut findings = cat.check(Some(&known));
    findings.extend(prvd_manifest::tunables::check(&cat));
    if describe {
        findings.extend(conform::describe_findings(&cat, provider, 30));
    }
    // the version gate: a requirement that is not met is an error, an unknown release a warning
    let estate = env!("AO_RELEASE");
    for r in cat.requirements(&|f| cat.release_of(f, estate)) {
        match r.state.as_str() {
            "ok" | "bad-constraint" => {} // a bad constraint is the part's own finding
            "unknown" => findings.push(Finding::warning(&r.part, r.message)),
            _ => findings.push(Finding::error(&r.part, r.message)),
        }
    }
    // the certification records on today's date: expiring, expired, another version
    findings.extend(certs::findings(&cat, expiring_within, strict));
    if let Some(p) = provider {
        let provs = cat.providers();
        let pv = provs.get(p).ok_or_else(|| not_found(format!("no provider `{p}`")))?;
        let files: BTreeSet<String> = pv.parts.iter().map(|l| l.path.display().to_string()).collect();
        let at = format!("provider {p}");
        findings.retain(|f| f.at == at || files.contains(&f.at));
    }
    if let Some(fam) = &cli.family {
        let files: BTreeSet<String> = cat.parts.iter().filter(|l| &l.family == fam).map(|l| l.path.display().to_string()).collect();
        let hosts: BTreeSet<String> = cat.hosts.iter().filter(|h| &h.family == fam).map(|h| h.path.display().to_string()).collect();
        let provs: BTreeSet<String> = cat.parts.iter().filter(|l| &l.family == fam).map(|l| format!("provider {}", l.part.provider)).collect();
        findings.retain(|f| files.contains(&f.at) || hosts.contains(&f.at) || provs.contains(&f.at));
    }
    let errors = findings.iter().filter(|f| f.level == Level::Error).count();
    let warnings = findings.len() - errors;
    let n_parts = cat.parts.iter().filter(|l| provider.is_none_or(|p| l.part.provider == p) && cli.family.as_ref().is_none_or(|f| &l.family == f)).count();
    if json {
        emit(&json!({ "parts": n_parts, "errors": errors, "warnings": warnings, "findings": findings }))?;
    } else {
        for f in &findings {
            println!("{f}");
        }
        println!("checked {n_parts} part(s), {} connection type(s): {errors} error(s), {warnings} warning(s)", known.len());
    }
    if errors > 0 || (strict && warnings > 0) {
        return Err(Fail { code: 1, error: "check-failed", message: format!("{errors} error(s), {warnings} warning(s)") });
    }
    Ok(())
}

fn check_versions(cli: &Cli, provider: Option<&str>, release: Option<&str>, strict: bool, json: bool) -> Result<(), Fail> {
    let (cat, base) = load(cli)?;
    let estate = release.unwrap_or(env!("AO_RELEASE"));
    if let Some(r) = release {
        prvd_manifest::versions::Release::parse(r).map_err(|e| usage(format!("--release: {e}")))?;
    }
    let mut reqs = cat.requirements(&|f| cat.release_of(f, estate));
    reqs.retain(|r| provider.is_none_or(|p| r.provider == p) && cli.family.as_ref().is_none_or(|f| cat.parts.iter().any(|l| &l.family == f && l.path.display().to_string() == r.part)));
    let bad = reqs.iter().filter(|r| r.state != "ok" && (strict || r.state != "unknown")).count();
    if json {
        emit(&json!({ "requirements": reqs, "failed": bad, "from": if cat.installation { "installation" } else { "checkout" } }))?;
    } else {
        let rows: Vec<Value> = reqs.iter().map(|r| json!({"provider": r.provider, "family": r.family, "requires": r.requires, "has": r.has.clone().unwrap_or_else(|| "-".into()), "state": r.state, "part": rel(Path::new(&r.part), &base)})).collect();
        if !rows.is_empty() {
            print!("{}", table(&["provider", "family", "requires", "has", "state", "part"], &rows));
        }
        for r in reqs.iter().filter(|r| r.state != "ok") {
            println!("{}: {}", rel(Path::new(&r.part), &base), r.message);
        }
        println!("{} requirement(s) of family releases: {} met, {bad} failed", reqs.len(), reqs.iter().filter(|r| r.state == "ok").count());
    }
    if bad > 0 {
        return Err(Fail { code: 1, error: "check-failed", message: format!("{bad} requirement(s) of family releases not met") });
    }
    Ok(())
}

fn points(cli: &Cli, json: bool) -> Result<(), Fail> {
    let (cat, base) = load(cli)?;
    let mut rows = Vec::new();
    for h in &cat.hosts {
        if cli.family.as_ref().is_some_and(|f| f != &h.family) {
            continue;
        }
        for p in &h.host.points {
            let filled = cat.parts.iter().flat_map(|l| l.part.contributes.iter()).filter(|c| c.point.split('@').next() == Some(p.id.as_str())).count();
            rows.push(json!({
                "point": p.id, "contract": p.contract, "external": p.external, "contributions": filled,
                "family": h.family, "what": p.what, "selection": p.selection, "rust": p.rust, "file": rel(&h.path, &base),
            }));
        }
    }
    if json {
        return emit(&Value::Array(rows));
    }
    print!("{}", table(&["point", "contract", "external", "contributions", "what"], &rows));
    println!("{} point(s)", rows.len());
    Ok(())
}

const CATALOGUE_HEAD: &str = "\
# THE FLEET'S PROVIDER CATALOGUE — GENERATED by `aoex prvd catalogue
# --fleet-root <dir> --out specs/catalogs/providers.yaml` from every family's
# specs/providers/*.yaml and specs/extension-points.yaml. Never edit it:
# regenerate it; `--check` fails when it is stale. Docs and gates read it;
# at run time `aoex prvd` joins the INSTALLED parts instead.
";

fn catalogue(cli: &Cli, out: Option<&Path>, check: bool) -> Result<(), Fail> {
    let Some(root) = &cli.fleet else {
        return Err(usage("catalogue reads a checkout: --fleet-root <dir> (the directory holding the ao-* repositories)"));
    };
    let (cat, _) = load(cli)?;
    let errors: Vec<String> = cat.findings.iter().filter(|f| f.level == Level::Error).map(|f| f.to_string()).collect();
    if !errors.is_empty() {
        return Err(Fail::from(format!("the parts do not read — `aoex prvd check --fleet-root {}` first:\n{}", root.display(), errors.join("\n"))));
    }
    let v = cat.to_value(Some(root));
    let text = format!("{CATALOGUE_HEAD}{}", serde_yaml::to_string(&v).map_err(|e| e.to_string())?);
    match (out, check) {
        (None, true) => Err(usage("--check compares with a file: --out <file>")),
        (None, false) => {
            print!("{text}");
            Ok(())
        }
        (Some(o), true) => {
            let have = std::fs::read_to_string(o).unwrap_or_default();
            if have == text {
                eprintln!("{} is current", o.display());
                Ok(())
            } else {
                Err(Fail { code: 1, error: "stale", message: format!("{} is stale — regenerate it: aoex prvd catalogue --fleet-root {} --out {}", o.display(), root.display(), o.display()) })
            }
        }
        (Some(o), false) => {
            if let Some(d) = o.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
            }
            std::fs::write(o, text).map_err(|e| format!("write {}: {e}", o.display()))?;
            eprintln!("wrote {} ({} provider(s), {} part(s))", o.display(), cat.providers().len(), cat.parts.len());
            Ok(())
        }
    }
}

const EXITS_HEAD: &str = "\
# THE FLEET'S EXIT-POINT CATALOGUE — GENERATED by `aoex prvd catalogue
# --exits --fleet-root <dir> --out specs/catalogs/exits.yaml` from every family's
# specs/run/cli/cli.yaml (its activities: each has the points <family>.
# <activity>.before | after | failed) and specs/exits/*.yaml (the declared
# points: documentation, context fields, veto, stage points). Never edit
# it: regenerate it; `--check` fails when it is stale (ao-ao/gate/
# check-exit-points.sh). user-exits.md §4.1.
";

/// The exit points of the checkout (`--fleet-root`) or of the installation.
fn exits_of(cli: &Cli) -> Result<(prvd_manifest::exits::ExitsCatalogue, PathBuf), Fail> {
    if let Some(f) = &cli.fleet {
        if !f.is_dir() {
            return Err(usage(format!("--fleet-root {}: not a directory", f.display())));
        }
        return Ok((prvd_manifest::exits::fleet(f), f.clone()));
    }
    let Some(h) = cli.home.as_ref().filter(|h| !h.as_os_str().is_empty()) else {
        return Err(usage("no --fleet-root and no --home / AO_HOME: nothing to read"));
    };
    // an installation: $AO_HOME/<family>/specs (the shipped trees)
    let mut cat = prvd_manifest::exits::ExitsCatalogue::default();
    let vocab = prvd_manifest::exits::vocabulary(&fndn_prim::place::vocabulary_in(&h.join("ao")));
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(h).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.join("specs").is_dir()).collect()).unwrap_or_default();
    dirs.sort();
    for d in dirs {
        let Some(fam) = d.file_name().and_then(|n| n.to_str()).map(str::to_string) else { continue };
        let (fx, f) = prvd_manifest::exits::read_family(&fam, &d.join("specs"), vocab.as_ref());
        cat.findings.extend(f);
        if !fx.activities.is_empty() {
            cat.families.push(fx);
        }
    }
    Ok((cat, h.clone()))
}

/// `catalogue --events`: the fleet's event types (scheduling design §3.5).
fn events_catalogue(cli: &Cli, out: Option<&Path>, check: bool) -> Result<(), Fail> {
    let Some(root) = &cli.fleet else {
        return Err(usage("catalogue --events reads a checkout: --fleet-root <dir> (the directory holding the ao-* repositories)"));
    };
    if !root.is_dir() {
        return Err(usage(format!("--fleet-root {}: not a directory", root.display())));
    }
    let mut cat = prvd_manifest::events::fleet(root);
    cat.check_exits(&prvd_manifest::exits::fleet(root));
    let errors: Vec<String> = cat.findings.iter().filter(|f| f.level == Level::Error).map(|f| f.to_string()).collect();
    if !errors.is_empty() {
        return Err(Fail::from(format!("the event types do not pass:\n{}", errors.join("\n"))));
    }
    let text = format!("{}{}", prvd_manifest::events::HEAD, serde_yaml::to_string(&cat.to_value(Some(root))).map_err(|e| e.to_string())?);
    match (out, check) {
        (None, true) => Err(usage("--check compares with a file: --out <file>")),
        (None, false) => {
            print!("{text}");
            Ok(())
        }
        (Some(o), true) => {
            if std::fs::read_to_string(o).unwrap_or_default() == text {
                eprintln!("{} is current", o.display());
                Ok(())
            } else {
                Err(Fail { code: 1, error: "stale", message: format!("{} is stale — regenerate it: aoex prvd catalogue --events true --fleet-root {} --out {}", o.display(), root.display(), o.display()) })
            }
        }
        (Some(o), false) => {
            if let Some(d) = o.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
            }
            std::fs::write(o, text).map_err(|e| format!("write {}: {e}", o.display()))?;
            eprintln!("wrote {} ({} event type(s), and the exit points as ao.<point id>)", o.display(), cat.types.len());
            Ok(())
        }
    }
}

fn exit_points(cli: &Cli, json: bool) -> Result<(), Fail> {
    let (cat, _) = exits_of(cli)?;
    let mut rows = Vec::new();
    for fx in &cat.families {
        if cli.family.as_ref().is_some_and(|f| f != &fx.family) {
            continue;
        }
        for p in fx.points() {
            rows.push(json!({
                "point": p.id, "family": fx.family, "veto": p.veto, "declared": p.declared,
                "context": p.context.keys().cloned().collect::<Vec<_>>().join(" "), "fires": p.fires,
            }));
        }
    }
    if json {
        return emit(&Value::Array(rows));
    }
    print!("{}", table(&["point", "veto", "declared", "context", "fires"], &rows));
    println!("{} exit point(s)", rows.len());
    Ok(())
}

fn exits_catalogue(cli: &Cli, out: Option<&Path>, check: bool) -> Result<(), Fail> {
    let Some(root) = &cli.fleet else {
        return Err(usage("catalogue --exits reads a checkout: --fleet-root <dir> (the directory holding the ao-* repositories)"));
    };
    let (cat, _) = exits_of(cli)?;
    let errors: Vec<String> = cat.findings.iter().filter(|f| f.level == Level::Error).map(|f| f.to_string()).collect();
    if !errors.is_empty() {
        return Err(Fail::from(format!("the exit points do not pass:\n{}", errors.join("\n"))));
    }
    let text = format!("{EXITS_HEAD}{}", serde_yaml::to_string(&cat.to_value(Some(root))).map_err(|e| e.to_string())?);
    let declared: usize = cat.families.iter().map(|f| f.declared.len()).sum();
    match (out, check) {
        (None, true) => Err(usage("--check compares with a file: --out <file>")),
        (None, false) => {
            print!("{text}");
            Ok(())
        }
        (Some(o), true) => {
            if std::fs::read_to_string(o).unwrap_or_default() == text {
                eprintln!("{} is current", o.display());
                Ok(())
            } else {
                Err(Fail { code: 1, error: "stale", message: format!("{} is stale — regenerate it: aoex prvd catalogue --exits true --fleet-root {} --out {}", o.display(), root.display(), o.display()) })
            }
        }
        (Some(o), false) => {
            if let Some(d) = o.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
            }
            std::fs::write(o, text).map_err(|e| format!("write {}: {e}", o.display()))?;
            eprintln!("wrote {} ({} famil(ies), {declared} declared point(s))", o.display(), cat.families.len());
            Ok(())
        }
    }
}

// ── connections ─────────────────────────────────────────────────────────

fn resolver(cli: &Cli) -> Result<Resolver, Fail> {
    let Some(h) = cli.home.as_ref().filter(|h| !h.as_os_str().is_empty()) else {
        return Err(usage("connections live in an installation: --home / AO_HOME"));
    };
    let mut r = Resolver::new(h, cli.family.as_deref());
    if let Some(d) = std::env::var_os("AO_CONNECTIONS_DIR").filter(|d| !d.is_empty()) {
        r.shared = PathBuf::from(d);
    }
    Ok(r)
}

// ── secret references ───────────────────────────────────────────────────

/// Read what a reference points at (env · file · vault KV v2).
fn read_reference(cli: &Cli, r: &prvd_conn::Reference) -> Result<prvd_conn::Secret, Fail> {
    use prvd_conn::{Reference, SecretRef};
    let fail = |e: ConnError| match e {
        ConnError::NotFound { .. } => not_found(e.to_string()),
        other => Fail::from(other.to_string()),
    };
    match r {
        Reference::Env(v) => SecretRef::Env(v.clone()).read().map_err(fail),
        Reference::File(p) => prvd_conn::secret_file(p).map_err(fail),
        Reference::Vault(k) => {
            let all = types(cli)?;
            let ty = all.get("vault").ok_or_else(|| not_found("no connection type `vault`"))?;
            let c = resolver(cli)?.resolve(ty, &k.connection).map_err(fail)?;
            prvd_conn::vault::kv_read(&c, &k.path, &k.field).map_err(fail)
        }
    }
}

fn secret_check(cli: &Cli, reference: &str, json: bool) -> Result<(), Fail> {
    let r = prvd_conn::Reference::parse(reference).map_err(|e| usage(e.to_string()))?;
    let res = read_reference(cli, &r).map(drop);
    if json {
        emit(&json!({ "reference": r.target(), "scheme": r.scheme(), "ok": res.is_ok(), "error": res.as_ref().err().map(|f| f.message.clone()) }))?;
    } else if res.is_ok() {
        println!("{} — ok, it can be read", r.target());
    }
    res
}

fn secret_read(cli: &Cli, reference: &str) -> Result<(), Fail> {
    use std::io::Write;
    let r = prvd_conn::Reference::parse(reference).map_err(|e| usage(e.to_string()))?;
    // THE CALLER'S TERMINAL COUNTS THROUGH THE ENGINE'S HAND-OVER: a typed
    // `read secret` runs as the engine's step, its stdout read through a pipe
    // and relayed to the caller's terminal — the pipe alone let the secret
    // onto the screen
    if command_spec::router::stdout_is_terminal() {
        return Err(usage("a secret is read into a pipe, never onto a terminal — `check secret` says whether it can be read"));
    }
    let s = read_reference(cli, &r)?;
    let mut out = std::io::stdout().lock();
    out.write_all(s.expose().as_bytes()).and_then(|_| out.flush()).map_err(|e| Fail::from(format!("stdout: {e}")))
}

fn conn_list(cli: &Cli, ty: Option<&str>, json: bool) -> Result<(), Fail> {
    let r = resolver(cli)?;
    let all = types(cli)?;
    let ts: Vec<&ConnType> = match ty {
        Some(t) => vec![all.get(t).ok_or_else(|| not_found(format!("no connection type `{t}` — `aoex prvd connections types` lists them")))?],
        None => all.values().collect(),
    };
    let rows: Vec<Value> = r
        .list(&ts)
        .into_iter()
        .map(|(t, n, s, p)| json!({ "type": t, "name": n, "scope": s.as_str(), "file": p.display().to_string() }))
        .collect();
    if json {
        return emit(&Value::Array(rows));
    }
    print!("{}", table(&["type", "name", "scope", "file"], &rows));
    println!("{} connection(s)", rows.len());
    Ok(())
}

fn conn_types(cli: &Cli, json: bool) -> Result<(), Fail> {
    let all = types(cli)?;
    let rows: Vec<Value> = all
        .values()
        .map(|t| {
            let mut secrets: Vec<String> = t.secrets.clone();
            for (_, v) in t.variants() {
                if let Ok(v) = v {
                    secrets.extend(v.secrets);
                }
            }
            secrets.sort();
            secrets.dedup();
            json!({
                "type": t.ty, "title": t.title, "secrets": secrets.join(" "),
                "variants": t.variants().into_iter().map(|(n, _)| n).collect::<Vec<_>>().join(" "),
                "legacy_dirs": t.legacy_dirs,
            })
        })
        .collect();
    if json {
        return emit(&Value::Array(rows));
    }
    print!("{}", table(&["type", "variants", "secrets", "title"], &rows));
    println!("{} type(s)", rows.len());
    Ok(())
}

fn conn_show(cli: &Cli, which: &str, probe: bool, json: bool) -> Result<(), Fail> {
    let Some((t, n)) = which.split_once('/') else {
        return Err(usage(format!("`{which}` is not <type>/<name> (sap/PRD)")));
    };
    let r = resolver(cli)?;
    let all = types(cli)?;
    let ty = all.get(t).ok_or_else(|| not_found(format!("no connection type `{t}`")))?;
    let c = r.resolve(ty, n).map_err(|e| match e {
        ConnError::NotFound { .. } => not_found(e.to_string()),
        other => Fail::from(other.to_string()),
    })?;
    let mut secrets = Vec::new();
    let mut bad = 0;
    for (field, rf) in &c.secrets {
        let state = if probe {
            match rf.probe() {
                Ok(()) => "ok".to_string(),
                Err(e) => {
                    bad += 1;
                    e.to_string()
                }
            }
        } else {
            String::new()
        };
        secrets.push(json!({ "field": field, "form": rf.form(), "target": rf.target(), "check": if probe { Some(state) } else { None } }));
    }
    // a vault connection: the server answers and the token is accepted
    if probe && c.ty == "vault" {
        let state = match prvd_conn::vault::check(&c) {
            Ok(()) => "ok".to_string(),
            Err(e) => {
                bad += 1;
                e.to_string()
            }
        };
        secrets.push(json!({ "field": "(server)", "form": "login", "target": c.str_field("address").unwrap_or(""), "check": Some(state) }));
    }
    let fields: serde_json::Map<String, Value> = c.fields.iter().map(|(k, v)| (k.clone(), serde_json::to_value(v).unwrap_or(Value::Null))).collect();
    let v = json!({
        "type": c.ty, "name": c.name, "scope": c.scope.as_str(), "file": c.path.display().to_string(),
        "variant": c.variant, "fields": fields, "secrets": secrets, "ok": bad == 0,
    });
    if json {
        emit(&v)?;
    } else {
        println!("{}/{} — {} ({})", c.ty, c.name, c.path.display(), c.scope.as_str());
        if let Some(var) = &c.variant {
            println!("  variant {var}");
        }
        for (k, val) in &fields {
            println!("  {k}: {}", match val {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            });
        }
        for s in &secrets {
            let chk = s["check"].as_str().map(|c| format!(" — {c}")).unwrap_or_default();
            println!("  secret {} by {} {}{chk}", s["field"].as_str().unwrap_or(""), s["form"].as_str().unwrap_or(""), s["target"].as_str().unwrap_or(""));
        }
        if probe {
            println!("{}", if bad == 0 { "ok — every secret reference can be read".to_string() } else { format!("{bad} secret reference(s) cannot be read") });
        }
    }
    if bad > 0 {
        return Err(Fail { code: 1, error: "check-failed", message: format!("{which}: {bad} secret reference(s) cannot be read") });
    }
    Ok(())
}

// ── help, man ───────────────────────────────────────────────────────────

const TOPICS: &[(&str, &str)] = &[
    ("forms", "\
BOTH COMMAND FORMS (D17)
  aoex prvd <family> <verb> …     the family's providers
  aoex <family> prvd <verb> …     the same command (the aoex dispatcher rewrites it)
  aoex prvd --package <family> …  the third spelling
  aoex prvd <verb> …              no family: fleet-wide
The first word after `prvd` is a family id or a verb, so no family is ever
named like a verb (help list show check connections points catalogue share
unshare install uninstall describe invoke status cancel logs): `check`
refuses one.
"),
    ("manifest", "\
THE MANIFEST PART — specs/providers/<provider>.yaml, in the family that holds the code
  provider      the product slug, lowercase kebab (netapp-ontap, sap) = the file's name
  title vendor what   display; one part of a provider carries them
  class         REQUIRED: what kind of outside system — workflow · workload · database ·
                identity · ai … (`aoex prvd help classes`); the parts of a provider agree
  subclass      REQUIRED when the class has subclasses, refused when it has none: one of
                the class's (storage › block · nas · object · tape · volume-manager);
                the parts of a provider agree
  also          further classes it is of too (kubernetes: class container, also [workload])
  version       the provider's own semver for the part (never a crate version,
                never the product's version — that is `supports`)
  supports      the product versions it is written and tested for, one entry per
                line or range (PostgreSQL 16, vSphere 7.0–8.0); ` (tested)` at the
                end = a real run proved it, the rest = written for (vendor docs).
                A live part names a tested one; a planned or stub part none
  state         live · partial · planned · stub
  licence       the licence of the part's code: an SPDX id — MIT · MPL-2.0 ·
                Apache-2.0 · AGPL-3.0-only — or Proprietary
  product_licence   the licence the VENDOR'S PRODUCT needs, whoever runs it (never the
                code's): product (its key, an identifier — never a licence key), kinds
                (perpetual · subscription · evaluation · open-source · free),
                evaluation {possible, days, extensions, extension_days}, source (the
                vendor's https address). Leave out what the source does not say; a
                provider without it reads \"not recorded\". In one part of the provider
  systems       ao-onto ids (ontos-prot-veeam)
  aliases       the id it has in each family's selection key (disc: prot/veeam)
  connections   connection type ids (ao-prvd/specs/connections/<type>.yaml)
  requires      protocol: [1] · points: {wfen.runner: 1} · families: {wfen: \">=1.0.71\"}
  certification [{by, scenario, catalogue, version, status, valid_until, certificate,
                product_line, extproduct}] — status planned · in-test · certified ·
                expired; certified names certificate and valid_until (YYYY-MM-DD); a
                certified record past valid_until is expired; product_line the
                product the certificate names, never a release. Written by the
                part's authors (`list certifications`, `check --expiring-within`)
  settings      the provider's tunables in this family: keys of the family's settings
                catalogue (specs/configs/settings.yaml) — [snap.netapp.timeout-secs];
                `show` lists them, `check` wants each one declared there
  install       scope: local | shared (default: shared when parts sit in several
                families, else local) · shareable: false forbids sharing
  contributes   [{point, name, load: builtin + crate | external + exec, protocol,
                operations, params, edition, state, note, service}]
"),
    ("points", "\
EXTENSION POINTS — specs/extension-points.yaml in the HOSTING family
  family: wfen
  points:
    - {id: wfen.runner, contract: 1, what: …, rust: …, protocol: {operations: […]},
       selection: \"card field `runner:`\", external: false}
A contribution names its point as <family>.<point>, optionally @<contract>
(wfen.runner@1); the contract is an integer in data, never a v2 in code.
`external: true` = the host has an External<Point> adapter that runs a
program speaking the provider protocol.
"),
    ("connections", "\
CONNECTIONS
  a type      ao-prvd/specs/connections/<type>.yaml: fields, secrets, variants, legacy_dirs
  local       $AO_HOME/config/<family>/connections/<type>/<name>.yaml (found first)
  shared      $AO_HOME/config/connections/<type>/<name>.yaml (AO_CONNECTIONS_DIR overrides)
  legacy      the type's legacy_dirs ($AO_HOME/config/sap/<name>.yaml …)
The name: --connection > the step's connection: > AO_CONNECTION_<TYPE> > default.
  aoex prvd list connections [--type T] · connections types · show connection T/N · check connection T/N
`show connection` and `check connection` never print a secret: a secret is shown as its form
and target (a file, a variable, a store reference).
"),
    ("secrets", "\
SECRETS — ONLY BY REFERENCE
  <field>_file: /appl/ao/secrets/sap/PRD.password   mode 0600 or stricter; looser is refused
                a relative file: beside the connection, else in prvd.secrets.dir
                (AO_PRVD_SECRETS_DIR; empty = $AO_HOME/secrets)
  <field>_env:  AO_SAP_PRD_PASSWORD                 the engine's or service's environment
  <field>_ref:  vault-kv:addr=…;path=…;field=…      a secret store (keyfile: now; vault planned)
  <field>: …    inline — REFUSED, naming the field
A step's env that carries a secret is refused by name. A child process gets
a secret in its own variable or a SecretDir file (0700/0600, removed after
the run) — never on argv.
ONE WORD, outside a connection file (wfen's credential objects, ao-disc's
probe credentials):
  env:NAME · file:/path (0600) · vault:<connection>/<path>#<field>
  vault: — one field of a HashiCorp Vault KV v2 secret's latest version,
  through the `vault` connection named (address, namespace, kv_mount, auth
  token | approle; plain http on the loopback only)
  aoex prvd check secret --secret <ref>   it can be read now (the value dropped unseen)
  aoex prvd read secret --secret <ref>    the value into a pipe — never a terminal (a step: no card)
"),
    ("protocol", "\
THE PROVIDER PROTOCOL (an external contribution: a program)
  one process per call · request: ONE JSON object on stdin
  events: JSON Lines on stdout — log · progress · output · result (last)
  verbs: describe · check · invoke · status · cancel · logs · list
  exit: 0 ok/warn · 1 failed · 2 usage/refused · 3 no such object/unsupported
        · 124 timed out · 130 cancelled
  cancel: SIGTERM, the provider aborts the remote work and exits 130 within
          the grace; then SIGKILL
  line mode (protocol: line): exit code + X_JOB= / X_STATUS= / X_OUTCOME= lines
A request never carries a secret — only a connection reference.
LIST: {verb: list, point, kind: jobs|snapshots|instances} → result.data.items
  aoex prvd list items --provider P [--family F] --kind K [--point POINT] [--connection T/N]
PROBE: the operation `probe` of invoke ({verb: invoke, point, operation: probe})
  → ok (the system is reachable) or failed PRVD0005E; `aoex prvd probe` calls it
A program that offers neither answers refused, exit 3 (PRVD0004E): not offered.
SETTINGS (aoex cfgs): prvd.external.cancel-grace-secs (default 30) the grace
after SIGTERM; prvd.external.allow all | enterprise | certified-only which
external providers may run (a refusal: PRVD3130E).
"),
    ("scope", "\
INSTALL SCOPE (D16)
  local   $AO_HOME/<family>/providers/<provider>/   that family only
  shared  $AO_HOME/prvd/providers/<provider>/       every family whose point it fills
A family looks in its own providers/ first, then the shared tree.
`shareable: false` in a manifest forbids sharing it.
`aoex prvd list` says per part: scope (what the manifest declares), installed
(family = built into its family's program · local · shared), owner (the
family that holds it; of a shared drop-in the family it was added in, else
prvd) and users (the families using it).
  aoex prvd uninstall --provider P [--family F] [--purge true] [--dry-run true]
removes a DROP-IN: a local one for its family; a shared one only when no
installed family still uses it (the users are named). A part built into a
family's program is refused: `aoex uninstall --family F`. The connections
stay unless --purge true; the transition is audited (`aoex prvd audit`).
CONNECTIONS have the same two scopes:
  aoex prvd share connection --connection T/N --family F [--dry-run true]
moves (never copies) the family's own connection to the shared directory; a
shared connection of that name refuses it.
A PROVIDER NO FAMILY SHIPS is registered as a shared drop-in:
  aoex prvd add provider --id ID --title T --vendor V --class C [--subclass S] --what TEXT --endpoint URL [--credentials env:NAME|file:/path|vault:<connection>/<path>#<field>] [--dry-run true]
It names the system (state planned, no contribution yet); how it is reached
is its instance (external: the endpoint, the credentials by reference). It
is inactive until `aoex prvd activate --provider ID --family prvd`.
"),
    ("delivery", "\
THE DELIVERY FORMS — how an estate gets a provider (provider-concept §2.1f)
  container     an OCI image AO runs through vcft, from the family's recipe
  vm            an OS image and its first boot AO runs through vvft, from the family's recipe
  external      it runs outside AO; AO reaches its API through a connection
A part declares them:
  delivery:
    container: {recipe: specs/provision/<provider>.container.yaml}
    vm:        {recipe: specs/provision/<provider>.vm.yaml}
    external:  {}
No `delivery:` = external only. A recipe is a file of the part's family
(image, ports, volumes, env, secrets, sizing, cloud_init, settings, health,
endpoint); `aoex prvd check` wants it there and sound.
THE INSTANCE — the form this estate uses per provider
  $AO_HOME/config/providers/<p>/instance.yaml            the estate's
  $AO_HOME/config/<family>/providers/<p>/instance.yaml   one family's own (it wins for it)
  none = external, the default
  aoex prvd list instances [--all true]
  aoex prvd show instance --provider <p> [--probe true]
  aoex prvd set instance --provider <p> --form container|vm|external [--platform P] [--target T] [--endpoint E] [--connection T/N]
  aoex prvd provision --provider <p> --form container|vm --platform <vcft or vvft platform> [--name N] [--set S=V] [--secret S=file:/path] [--persist auto|true|false] [--dry-run true]
  aoex prvd start --provider <p> [--dry-run true]
  aoex prvd stop --provider <p> [--dry-run true]
  aoex prvd update --provider <p> --image <pinned image> | --set tag=T [--dry-run true]
  aoex prvd deprovision --provider <p> [--purge true] [--dry-run true]
  aoex prvd connect --provider <p> --endpoint URL --credentials env:NAME|file:/path|vault:<connection>/<path>#<field> [--type T] [--name N] [--field F=V] [--dry-run true]
sdlc executes a recipe (aoex sdlc provider install | uninstall | start | stop |
update | status): the settings from the recipe,
$AO_HOME/config/[<family>/]providers/<p>/settings.yaml, AO_PROVIDER_<P>_<S>
and --set; a secret is a private file, never a value.
A UNIT (--persist): a container on this host's Podman is installed as a
Podman quadlet — a systemd unit that starts it again after a reboot (a user
unit on podman:///user, a system unit on podman:///system). auto, the
default, installs it for the estate's instance where it can.
AN UPDATE takes a pinned image (a tag that is not `latest`, or a digest),
checks the new container's health and puts the image before back when it is
not healthy (exit 1).
CREDENTIALS are a reference: vault:<connection>/<path>#<field> is one field
of a KV v2 secret (HashiCorp Vault, OpenBao) read through that `vault`
connection when it is needed — the connection holds the reference only.
"),
    ("versions", "\
VERSIONS
  cohort tag   vX.Y.Z — every repo; Cargo pins use only cohort tags
  crates       frozen at 1.0.0
  provider     the manifest's `version`, semver, bumped by hand; a certified
               provider's parts share one version. It is the PART's own
               version (0.1.0 partial, 1.0.0 live) — never the product's
  supports     the outside PRODUCT's versions the part is written for
               (`PostgreSQL 16`, `vSphere 7.0–8.0`); an entry ending in
               ` (tested)` was proven by a real run, the rest are written
               for from the vendor's documentation
  protocol     one integer; describe lists what a program speaks, the host
               picks the highest common one
  contract     one integer per extension point (wfen.runner@1)
"),
];

fn help(topic: Option<&str>) -> Result<(), Fail> {
    match topic {
        None => {
            println!("\
aoex prvd — the providers of the fleet

A family HOSTS extension points (wfen.runner, snap.snapshot …). A PROVIDER is
everything the fleet does with one outside system (SAP, Slurm, Veeam …),
declared in manifest parts beside the code in the families that hold it. A
CONNECTION is a named instance of a connection type; its secrets are only
referenced. An EXTERNAL contribution is a program speaking the provider
protocol.

  aoex prvd list [--point P] [--state S] [--class C [--subclass S]]   the provider × point matrix
  aoex prvd show --provider <provider>                one provider, joined from its parts
  aoex prvd check [--provider <provider>] [--strict true]  the parts, each and joined
  aoex prvd connections [list|types|show|check]
  aoex prvd list items --provider <provider> --kind jobs|snapshots|instances   the provider's objects, asked of its external programs
  aoex prvd uninstall --provider <provider> [--family F] [--purge true] [--dry-run true]   remove a drop-in
  aoex prvd share connection --connection T/N --family F [--dry-run true]   a family's connection made the estate's
  aoex prvd points [--exits true]               the points the families host (--exits true: the exit points)
  aoex prvd catalogue --fleet-root <dir> [--exits true|--events true] [--out F] [--check true]

Reads --fleet-root <dir> (a checkout), else --home / AO_HOME (the installation).
Topics: aoex prvd help <topic>");
            for (t, body) in TOPICS {
                println!("  {t:<12} {}", body.lines().next().unwrap_or("").to_lowercase());
            }
            println!("  {:<12} the provider classes — what kind of outside system each provider is", "classes");
            Ok(())
        }
        Some("classes") => {
            println!("THE PROVIDER CLASSES — what kind of outside system a provider is (ao-prvd specs/catalogs/provider-classes.yaml)");
            println!("The hierarchy is class › subclass › product. A part says `class: <key>` (required), `subclass: <key>` when");
            println!("its class has subclasses, and may add `also: [<key>, …]`; `aoex prvd list --class <key> [--subclass <key>]` filters.");
            println!("A discovered asset is placed by its fabric (disc's discovery type `<family>-<method>`): the longest matching");
            println!("entry decides (`db-pg` → database › relational, `objstor-ceph-rgw` → storage › object); a class's own entry");
            println!("gives its default subclass, else unspecified. The product is the asset's own attribute, never the fabric.");
            let w = prvd_manifest::classes()
                .iter()
                .flat_map(|c| std::iter::once(c.key.len()).chain(c.subclasses.iter().map(|s| s.key.len() + 2)))
                .max()
                .unwrap_or(0);
            for c in prvd_manifest::classes() {
                println!("  {} {:<w$}  {} — {}", c.icon, c.key, c.title, c.what);
                if !c.fabrics.is_empty() {
                    println!("    {:<w$}  discovered as: {}", "", c.fabrics.join(", "));
                }
                for s in &c.subclasses {
                    let dflt = if c.default_subclass.as_deref() == Some(s.key.as_str()) { " (the default)" } else { "" };
                    println!("    › {:<w2$}  {}{dflt} — {}", s.key, s.title, s.what, w2 = w.saturating_sub(2));
                    if !s.fabrics.is_empty() {
                        println!("    {:<w$}  discovered as: {}", "", s.fabrics.join(", "));
                    }
                }
                for m in &c.multiprotocol {
                    println!("    {:<w$}  multiprotocol: {} may serve {}", "", m.fabrics.join(", "), m.protocols.join(" · "));
                }
            }
            Ok(())
        }
        Some(t) => match TOPICS.iter().find(|(n, _)| *n == t) {
            Some((_, body)) => {
                print!("{body}");
                Ok(())
            }
            None => Err(usage(format!("no help topic `{t}` — {}, classes", TOPICS.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")))),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clap_tree_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn every_verb_is_a_prvd_verb_and_no_family_can_take_one() {
        for v in verbs() {
            assert!(prvd_manifest::PRVD_VERBS.contains(&v.as_str()), "verb {v} is missing from PRVD_VERBS (the family gate)");
        }
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn both_forms_are_one_command() {
        assert_eq!(rewrite(s(&["wfen", "list"])), s(&["--family", "wfen", "list"]));
        assert_eq!(rewrite(s(&["ao-wfen", "show", "--provider", "slurm"])), s(&["--family", "wfen", "show", "--provider", "slurm"]));
        assert_eq!(rewrite(s(&["wfen"])), s(&["--family", "wfen", "list"]));
        assert_eq!(rewrite(s(&["--output", "json", "wfen", "points"])), s(&["--output", "json", "--family", "wfen", "points"]));
        assert_eq!(rewrite(s(&["list", "--point", "wfen.runner"])), s(&["list", "--point", "wfen.runner"]));
        assert_eq!(rewrite(s(&["--package", "wfen", "list"])), s(&["--package", "wfen", "list"]));
        assert_eq!(rewrite(s(&["wfen", "--help"])), s(&["--family", "wfen", "--help"]));
        let c = Cli::try_parse_from(["aoex-prvd", "--package", "snap", "points"]).unwrap();
        assert_eq!(c.family.as_deref(), Some("snap"));
    }

    /// THE FLEET POLICY (user-ruled 2026-10-23: "policies can be defined
    /// for all families which have a cli"): the parse hook's words are no
    /// family to D17 (in either order), and the cli spec carries `set |
    /// get policy` with the commands a policy may be set for — what the
    /// installer's `seed policies` and the GUI read — and the lifecycle's
    /// permissions.
    #[test]
    fn the_fleet_policy_is_a_prvd_command() {
        for a in [
            &["seed", "policies", "--spec", "/x/cli.yaml"][..],
            &["policy", "seed", "--spec", "/x/cli.yaml"],
            &["get", "policy"],
            &["policy", "get"],
            &["set", "policy", "--command", "list"],
            &["results"],
            &["open", "results"],
        ] {
            assert_eq!(rewrite(s(a)), s(a), "{a:?}");
        }
        let y = command_spec::generate::specs_cli(&spec::GENERATE, Cli::command()).unwrap();
        let spec = command_spec::CommandSpec::load_str(&y).unwrap();
        let set = &spec.commands.subcommands["set"].subcommands["policy"];
        assert!(set.by_command.contains_key("list") && set.by_command.contains_key("activate"), "{:?}", set.by_command.keys());
        assert!(!set.by_command.contains_key("policy") && !set.by_command.contains_key("gen-man"));
        assert!(spec.commands.subcommands["get"].subcommands["policy"].params.contains_key("command"));
        assert_eq!(spec.commands.subcommands["activate"].permission.as_deref(), Some("provider-admin"));
        assert_eq!(spec.commands.subcommands["status"].permission.as_deref(), Some("read"));
        let man = command_spec::clap_bridge::with_policy(Cli::command(), "prvd");
        let p = |v: &str| man.find_subcommand(v).and_then(|c| c.find_subcommand("policy")).is_some();
        assert!(p("set") && p("get"), "the policy's man pages");
        // `read secret` IS A MICRO COMMAND (no card, never a run's output):
        // marked in the spec, out of the policy's commands and out of the
        // public help; no hidden command left (MICRO is the declaration)
        assert_eq!(command_spec::micro::hidden_paths(&Cli::command()), Vec::<String>::new());
        let read = &spec.commands.subcommands["read"];
        assert!(read.micro && read.subcommands["secret"].micro, "read secret is a micro command");
        assert!(!set.by_command.contains_key("read secret"), "a micro command takes no policy");
        let help = command_spec::micro::public(Cli::command(), &MICRO.iter().map(|p| p.to_string()).collect::<Vec<_>>()).render_long_help().to_string();
        assert!(!help.lines().any(|l| l.trim_start().starts_with("read ")), "read is not in --help: {help}");
    }

    #[test]
    fn the_other_order_is_the_command_in_both_forms() {
        let cmd = Cli::command();
        let canonical = |a: &[&str]| {
            let a = s(a);
            let off = command_start(&a);
            command_spec::syntax_order::canonical("prvd", &a[off..], &|p| is_command_node(&cmd, p)).map(|t| a[..off].iter().cloned().chain(t).collect::<Vec<_>>())
        };
        assert_eq!(canonical(&["connections", "list", "--type", "sap"]).unwrap(), s(&["list", "connections", "--type", "sap"]));
        assert_eq!(canonical(&["types", "connections"]).unwrap(), s(&["connections", "types"]));
        assert_eq!(canonical(&["secret", "check", "--secret", "env:X"]).unwrap(), s(&["check", "secret", "--secret", "env:X"]));
        // the object in its other number
        assert_eq!(canonical(&["connections", "show", "--connection", "sap/PRD"]).unwrap(), s(&["show", "connection", "--connection", "sap/PRD"]));
        assert_eq!(canonical(&["connections", "check", "--connection", "sap/PRD"]).unwrap(), s(&["check", "connection", "--connection", "sap/PRD"]));
        // after the leading options: the family-first form's words too
        assert_eq!(canonical(&["--output", "json", "--family", "wfen", "connections", "list"]).unwrap(), s(&["--output", "json", "--family", "wfen", "list", "connections"]));
        assert_eq!(rewrite(s(&["wfen", "list", "connections"])), s(&["--family", "wfen", "list", "connections"]));
        // the canonical order, a provider, a family: as typed
        for a in [&["list", "connections"][..], &["show", "--provider", "sap"], &["check", "--provider", "slurm"], &["wfen", "list"], &["help", "connections"], &["read", "secret", "--secret", "env:X"]] {
            assert_eq!(canonical(a).unwrap(), s(a), "{a:?}");
        }
        assert_eq!(command_start(&s(&["--fleet-root=/x", "list"])), 1);
        assert_eq!(command_start(&s(&["--home"])), 1);
        // in_order over a call that is not this process's: the same words
        assert_eq!(in_order(s(&["secret", "read", "--secret", "env:X"])), s(&["read", "secret", "--secret", "env:X"]));
    }

    #[test]
    fn point_filters() {
        assert!(point_matches(Some("wfen.runner"), "wfen.runner@1"));
        assert!(point_matches(Some("wfen.*"), "wfen.foreign-product"));
        assert!(!point_matches(Some("wfen.runner"), "wfen.runners"));
        assert!(point_matches(None, "x.y"));
    }

    #[test]
    fn the_built_in_connection_types_parse() {
        assert!(!embedded::EMBEDDED.is_empty());
        for (stem, text) in embedded::EMBEDDED {
            let t = ConnType::parse(text, stem).unwrap();
            assert_eq!(&t.ty, stem);
        }
    }
}
