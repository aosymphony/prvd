//! `gen-specs-cli`: the CLI surface spec `specs/run/cli/cli.yaml`, generated
//! from the live clap tree in the fleet's shape (family, binary, about,
//! commands → parameters / positionals / commands). ao-prvd pins nothing of
//! the fleet, so this is its own small walker rather than ao-clap's
//! command-spec bridge; the shape is the same.

use std::collections::BTreeMap;

use serde::Serialize;

#[derive(Serialize, Default)]
struct Node {
    #[serde(skip_serializing_if = "Option::is_none")]
    about: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    about_long: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    parameters: BTreeMap<String, Param>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    positionals: Vec<Positional>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    commands: BTreeMap<String, Node>,
    /// THE PERMISSION THE COMMAND NEEDS (ao-user's vocabulary): carried into
    /// its generated card's `permission:`, which the router asks ao-user for
    #[serde(skip_serializing_if = "Option::is_none")]
    permission: Option<String>,
}

/// THE LIFECYCLE'S RIGHTS (provider-concept §2.1c): who changes what a
/// family may use is provider-admin, who brings it back or probes it is
/// provider-operator; the readers need read
fn permission_of(verb: &str) -> Option<&'static str> {
    match verb {
        "activate" | "deactivate" | "suspend" => Some("provider-admin"),
        "resume" | "probe" => Some("provider-operator"),
        "status" | "admit" | "audit" => Some("read"),
        _ => None,
    }
}

#[derive(Serialize)]
struct Param {
    #[serde(skip_serializing_if = "Option::is_none")]
    help: Option<String>,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    ty: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    default: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    env: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    required: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    possible_values: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    aliases: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    global: bool,
}

#[derive(Serialize)]
struct Positional {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    help: Option<String>,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    ty: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    required: bool,
}

#[derive(Serialize)]
struct Spec {
    family: String,
    binary: String,
    #[serde(flatten)]
    root: Node,
}

fn text(s: Option<&clap::builder::StyledStr>) -> Option<String> {
    s.map(|s| s.to_string().trim().to_string()).filter(|s| !s.is_empty())
}

fn ty(a: &clap::Arg, possible: bool) -> Option<String> {
    use clap::ArgAction::*;
    match a.get_action() {
        SetTrue | SetFalse | Count | Help | HelpShort | HelpLong | Version => return None,
        _ => {}
    }
    if possible {
        return Some("enum".into());
    }
    let id = a.get_value_parser().type_id();
    let is_path = id == clap::value_parser!(std::path::PathBuf).type_id();
    Some(if is_path { "path" } else { "string" }.into())
}

fn node(cmd: &clap::Command) -> Node {
    let mut n = Node { about: text(cmd.get_about()), about_long: text(cmd.get_long_about()), ..Default::default() };
    for a in cmd.get_arguments() {
        if a.is_hide_set() {
            continue;
        }
        let flag = !a.get_action().takes_values();
        let possible: Vec<String> = if flag { Vec::new() } else { a.get_possible_values().iter().map(|p| p.get_name().to_string()).collect() };
        if a.is_positional() {
            n.positionals.push(Positional { name: a.get_id().to_string(), help: text(a.get_help()), ty: ty(a, !possible.is_empty()), required: a.is_required_set() });
            continue;
        }
        let Some(long) = a.get_long() else { continue };
        if long == "help" || long == "version" {
            continue;
        }
        n.parameters.insert(
            long.to_string(),
            Param {
                help: text(a.get_help()),
                ty: ty(a, !possible.is_empty()),
                value: if flag { None } else { a.get_value_names().and_then(|v| v.first()).map(|v| v.to_string()) },
                default: if flag { None } else { a.get_default_values().first().map(|v| v.to_string_lossy().into_owned()) },
                env: a.get_env().map(|e| e.to_string_lossy().into_owned()),
                required: a.is_required_set(),
                possible_values: possible,
                aliases: a.get_visible_aliases().unwrap_or_default().iter().map(|s| s.to_string()).collect(),
                global: a.is_global_set(),
            },
        );
    }
    for sub in cmd.get_subcommands() {
        if sub.is_hide_set() {
            continue;
        }
        let mut child = node(sub);
        child.permission = permission_of(sub.get_name()).map(String::from);
        n.commands.insert(sub.get_name().to_string(), child);
    }
    n
}

/// The spec as YAML, with its header.
pub fn yaml(cmd: &clap::Command, family: &str, binary: &str) -> Result<String, String> {
    let s = Spec { family: family.into(), binary: binary.into(), root: node(cmd) };
    let body = serde_yaml::to_string(&s).map_err(|e| e.to_string())?;
    Ok(format!(
        "# `{family}` — CLI surface spec: the valid commands at every level (a\n\
         # level's children live under its `commands:` wrapper) and every\n\
         # parameter (help/type/default/env/possible values).\n\
         # Generated by the binary's gen-specs-cli verb from the live clap tree —\n\
         # the Rust source stays the single definition. Regenerate after any CLI\n\
         # surface change (like gen-man).\n{body}"
    ))
}
