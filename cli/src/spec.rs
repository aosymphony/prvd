//! What prvd adds to the CLI surface spec `specs/run/cli/cli.yaml`, generated
//! from the live clap tree through ao-clap's command-spec bridge, as every
//! family's — with the fleet policy's `set | get policy` (the commands a
//! policy may be set for) synthesized beside prvd's own verbs, and each
//! lifecycle verb's permission.

/// THE LIFECYCLE'S RIGHTS (provider-concept §2.1c): who changes what a
/// family may use is provider-admin, who brings it back or probes it is
/// provider-operator; the readers need read
fn permission_of(verb: &str) -> Option<&'static str> {
    match verb {
        "activate" | "deactivate" | "suspend" => Some("provider-admin"),
        "resume" | "probe" => Some("provider-operator"),
        "status" | "admit" | "audit" => Some("read"),
        // THE DELIVERY'S RIGHTS (§2.1f): who decides how the estate gets a
        // provider — runs it, removes it, connects it — is provider-admin
        "provision" | "deprovision" | "connect" | "update" => Some("provider-admin"),
        // who removes a provider's internal components from the installation
        "uninstall" => Some("provider-admin"),
        // who starts and stops what AO runs for a provider is its operator
        "start" | "stop" => Some("provider-operator"),
        _ => None,
    }
}

/// The rights of the two-word commands: (verb, object) → permission.
fn permission_of_pair(verb: &str, object: &str) -> Option<&'static str> {
    match (verb, object) {
        ("set", "instance") => Some("provider-admin"),
        // who registers an outside system as a provider of the installation
        ("add", "provider") => Some("provider-admin"),
        ("list", "instances") | ("show", "instance") => Some("read"),
        // the uniform list path asks the outside system: it changes nothing
        ("list", "items") => Some("provider-operator"),
        // who makes a family's own connection the estate's
        ("share", "connection") => Some("provider-admin"),
        ("list", "certifications") => Some("read"),
        // who looks at what a provider holds: it reaches the outside system
        // and records what it found, it changes nothing of the estate's
        ("discover", "provider") => Some("provider-operator"),
        _ => None,
    }
}

/// The right a call needs, for the access check: the one the spec declares
/// (the same two tables). A command they do not name keeps the check's default.
pub fn access_card(verbs: &[String], _: &[String]) -> Option<String> {
    let verb = verbs.first()?;
    // a micro command: who may call it directly is who may run it
    if crate::MICRO.contains(&verbs.join(" ").as_str()) {
        return Some(format!("permission: {}\n", command_spec::micro::PERMISSION));
    }
    let right = verbs.get(1).and_then(|object| permission_of_pair(verb, object)).or_else(|| permission_of(verb))?;
    Some(format!("permission: {right}\n"))
}

/// What the generator of the man pages and the CLI spec knows of prvd
/// (`AO_GENERATE`, command_spec::generate): the micro commands, the rights.
pub const GENERATE: command_spec::generate::Family = command_spec::generate::Family {
    adjust: permissions,
    ..command_spec::generate::Family::new("prvd", "aoex-prvd", crate::MICRO)
};

/// each lifecycle command's right, written into the spec
fn permissions(spec: &mut command_spec::CommandSpec) {
    for (name, node) in spec.commands.subcommands.iter_mut() {
        if let Some(p) = permission_of(name) {
            node.permission = Some(p.to_string());
        }
        for (object, sub) in node.subcommands.iter_mut() {
            if let Some(p) = permission_of_pair(name, object) {
                sub.permission = Some(p.to_string());
            }
        }
    }
}
