//! HASHICORP VAULT, KV VERSION 2 (gap D5, 2026-10-30: wfen's credential
//! objects read their secrets here): a connection of the type `vault`
//! (`specs/connections/vault.yaml`) names the server, the namespace, the KV
//! mount (`kv_mount`, default `secret`) and how AO logs on (a token, or
//! AppRole). [`kv_read`] reads ONE field of one secret's latest version —
//! `GET /v1/<kv_mount>/data/<path>` — as a [`Secret`].
//!
//! Plain http only on the loopback (a dev server); anything else is https
//! against the system's trust store. The token never leaves this module:
//! not in an error, not in a log line.

use std::time::Duration;

use crate::{ConnError, Connection, Secret};

pub use crate::reference::KvRef;

fn field<'a>(c: &'a Connection, k: &str) -> Option<&'a str> {
    c.str_field(k).map(str::trim).filter(|s| !s.is_empty())
}

/// The server's base URL, checked: https, or http on the loopback only.
pub fn address(c: &Connection) -> Result<String, ConnError> {
    let a = field(c, "address").ok_or_else(|| ConnError::Invalid(format!("vault/{}: no `address`", c.name)))?;
    let a = a.trim_end_matches('/').to_string();
    if let Some(rest) = a.strip_prefix("http://") {
        let host = rest.split(['/', ':']).next().unwrap_or("");
        let host = if rest.starts_with('[') { rest.split(']').next().unwrap_or("").trim_start_matches('[') } else { host };
        if !matches!(host, "127.0.0.1" | "localhost" | "::1") {
            return Err(ConnError::Invalid(format!("vault/{}: {a} — plain http only on the loopback; use https", c.name)));
        }
    } else if !a.starts_with("https://") {
        return Err(ConnError::Invalid(format!("vault/{}: {a} is no http(s) URL", c.name)));
    }
    if field(c, "ca_file").is_some() {
        return Err(ConnError::Unsupported(format!(
            "vault/{}: ca_file (a private CA) has no reader in this build yet — put the CA into the system trust store",
            c.name
        )));
    }
    Ok(a)
}

fn agent(c: &Connection) -> ureq::Agent {
    let secs = c.field("timeout_secs").and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))).unwrap_or(10);
    ureq::AgentBuilder::new().timeout(Duration::from_secs(secs.max(1))).build()
}

fn with_ns(r: ureq::Request, c: &Connection) -> ureq::Request {
    match field(c, "namespace") {
        Some(ns) => r.set("X-Vault-Namespace", ns),
        None => r,
    }
}

/// What a failed call says — the status and Vault's own `errors`, never a
/// header or a body that could hold a token.
fn http_error(c: &Connection, what: &str, e: ureq::Error) -> ConnError {
    match e {
        ureq::Error::Status(code, resp) => {
            let detail = resp
                .into_json::<serde_json::Value>()
                .ok()
                .and_then(|v| v.get("errors").and_then(|e| e.as_array()).map(|a| a.iter().filter_map(|x| x.as_str()).map(|x| x.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("; ")))
                .filter(|s| !s.is_empty())
                .unwrap_or_default();
            ConnError::Invalid(format!("vault/{}: {what}: http {code}{}", c.name, if detail.is_empty() { String::new() } else { format!(" — {detail}") }))
        }
        ureq::Error::Transport(t) => ConnError::Invalid(format!("vault/{}: {what}: {}", c.name, t.kind())),
    }
}

/// The token AO calls with: `auth: token` — the connection's `token`
/// secret; `auth: approle` — a login with `role_id` and the `secret_id`
/// secret at `auth/<approle_mount>/login`.
pub fn token(c: &Connection) -> Result<Secret, ConnError> {
    match field(c, "auth").unwrap_or("token") {
        "token" => c.secret("token"),
        "approle" => {
            let base = address(c)?;
            let role_id = field(c, "role_id").ok_or_else(|| ConnError::Invalid(format!("vault/{}: auth approle needs `role_id`", c.name)))?;
            let secret_id = c.secret("secret_id")?;
            let mount = field(c, "approle_mount").unwrap_or("approle");
            let url = format!("{base}/v1/auth/{mount}/login");
            let body = serde_json::json!({ "role_id": role_id, "secret_id": secret_id.expose() });
            let resp = with_ns(agent(c).post(&url), c).send_json(body).map_err(|e| http_error(c, "approle login", e))?;
            let v: serde_json::Value = resp.into_json().map_err(|e| ConnError::Invalid(format!("vault/{}: approle login: {e}", c.name)))?;
            v.pointer("/auth/client_token")
                .and_then(|t| t.as_str())
                .map(|t| Secret::new(t.to_string()))
                .ok_or_else(|| ConnError::Invalid(format!("vault/{}: approle login: no client_token in the answer", c.name)))
        }
        other => Err(ConnError::Invalid(format!("vault/{}: auth `{other}` — token | approle", c.name))),
    }
}

/// Read one field of the latest version of a KV v2 secret.
pub fn kv_read(c: &Connection, path: &str, field_name: &str) -> Result<Secret, ConnError> {
    let base = address(c)?;
    let tok = token(c)?;
    let mount = field(c, "kv_mount").unwrap_or("secret").trim_matches('/');
    let url = format!("{base}/v1/{mount}/data/{}", path.trim_matches('/'));
    let what = format!("{mount}/{path}");
    let resp = with_ns(agent(c).get(&url), c).set("X-Vault-Token", tok.expose()).call().map_err(|e| http_error(c, &format!("read {what}"), e))?;
    let mut v: serde_json::Value = resp.into_json().map_err(|e| ConnError::Invalid(format!("vault/{}: read {what}: {e}", c.name)))?;
    let data = v.pointer_mut("/data/data").map(serde_json::Value::take).unwrap_or(serde_json::Value::Null);
    let out = match data.get(field_name) {
        Some(serde_json::Value::String(s)) => Secret::new(s.clone()),
        Some(serde_json::Value::Null) | None => {
            return Err(ConnError::Invalid(format!("vault/{}: {what} has no field `{field_name}`", c.name)));
        }
        Some(other) => Secret::new(other.to_string()),
    };
    drop(data);
    Ok(out)
}

/// The server answers and the token is accepted (`auth/token/lookup-self`
/// for a token, a login for AppRole) — nothing is read.
pub fn check(c: &Connection) -> Result<(), ConnError> {
    let base = address(c)?;
    let tok = token(c)?;
    with_ns(agent(c).get(&format!("{base}/v1/auth/token/lookup-self")), c)
        .set("X-Vault-Token", tok.expose())
        .call()
        .map_err(|e| http_error(c, "token lookup", e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn(addr: &str) -> Connection {
        let mut fields = std::collections::BTreeMap::new();
        fields.insert("address".to_string(), serde_yaml::Value::String(addr.into()));
        Connection {
            ty: "vault".into(),
            name: "t".into(),
            path: "/x".into(),
            scope: crate::ConnScope::Shared,
            variant: None,
            fields,
            secrets: Default::default(),
        }
    }

    #[test]
    fn plain_http_only_on_the_loopback() {
        assert!(address(&conn("http://127.0.0.1:8200")).is_ok());
        assert!(address(&conn("http://localhost:8200/")).is_ok());
        assert!(address(&conn("https://vault.example.com")).is_ok());
        assert!(address(&conn("http://vault.example.com:8200")).is_err());
        assert!(address(&conn("ftp://x")).is_err());
    }
}
