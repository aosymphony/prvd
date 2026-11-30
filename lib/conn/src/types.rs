//! A connection type — `ao-prvd/specs/connections/<type>.yaml` — and the
//! reading of one instance against it.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{is_secret_like, ref_suffix, ConnError, ConnScope, Connection, SecretRef};

/// The shape of how to reach one outside system.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnType {
    #[serde(rename = "type")]
    pub ty: String,
    pub title: String,
    /// the plain fields (dotted names for nested ones: `xmi.company`)
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, FieldDef>,
    /// the secret fields: each referenced as `<f>_file` · `<f>_env` · `<f>_ref`
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub secrets: Vec<String>,
    /// keys refused inline beyond the secrets (`rfc.passwd`)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub forbidden_inline: Vec<String>,
    /// variants in declaration order (`rfc`, `cloud`) — each with its own
    /// fields and secrets beside the type's
    #[serde(skip_serializing_if = "serde_yaml::Mapping::is_empty")]
    pub variants: serde_yaml::Mapping,
    /// what `connections check` runs: {point, operation}
    #[serde(skip_serializing_if = "Option::is_none")]
    pub check: Option<serde_yaml::Value>,
    /// directories read after the connection directories (`$AO_HOME/config/sap`)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub legacy_dirs: Vec<String>,
    /// the code shape this generalises (file:line)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FieldDef {
    /// string (default) · int · bool · url · map · list
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<serde_yaml::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Variant {
    pub fields: BTreeMap<String, FieldDef>,
    pub secrets: Vec<String>,
    pub forbidden_inline: Vec<String>,
}

const KINDS: &[&str] = &["string", "int", "bool", "url", "map", "list"];

impl ConnType {
    pub fn parse(text: &str, at: &str) -> Result<ConnType, ConnError> {
        let t: ConnType = serde_yaml::from_str(text).map_err(|e| ConnError::Invalid(format!("{at}: not a connection type: {e}")))?;
        let problems = t.validate();
        if let Some(p) = problems.first() {
            return Err(ConnError::Invalid(format!("{at}: {p}")));
        }
        Ok(t)
    }

    /// Every connection type file in `dir` (`<type>.yaml`), by id.
    pub fn load_dir(dir: &Path) -> Result<BTreeMap<String, ConnType>, ConnError> {
        let mut m = BTreeMap::new();
        let mut files: Vec<_> = std::fs::read_dir(dir)
            .map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "yaml")).collect())
            .unwrap_or_default();
        files.sort();
        for f in files {
            let at = f.display().to_string();
            let text = std::fs::read_to_string(&f).map_err(|e| ConnError::Invalid(format!("{at}: {e}")))?;
            let t = ConnType::parse(&text, &at)?;
            if f.file_stem().and_then(|s| s.to_str()) != Some(t.ty.as_str()) {
                return Err(ConnError::Invalid(format!("{at}: declares type `{}` — a type is specs/connections/<type>.yaml", t.ty)));
            }
            m.insert(t.ty.clone(), t);
        }
        Ok(m)
    }

    /// The type's own rules.
    pub fn validate(&self) -> Vec<String> {
        let mut v = Vec::new();
        if !crate::valid_name(&self.ty) || self.ty.contains(['.', '_']) || self.ty.chars().any(|c| c.is_ascii_uppercase()) {
            v.push(format!("type `{}` is not a lowercase kebab id", self.ty));
        }
        if self.title.trim().is_empty() {
            v.push("title is required".into());
        }
        let check_fields = |v: &mut Vec<String>, fields: &BTreeMap<String, FieldDef>, secrets: &[String], at: &str| {
            for (k, f) in fields {
                if let Some(kind) = &f.kind {
                    if !KINDS.contains(&kind.as_str()) {
                        v.push(format!("{at}field `{k}`: kind `{kind}` is not one of {}", KINDS.join(" · ")));
                    }
                }
                // a field whose value is one of a fixed list, or a switch, carries no secret
                // (`token_auth: basic | post` names how the secret is presented)
                let enumerated = !f.values.is_empty() || matches!(f.kind.as_deref(), Some("bool" | "int"));
                if is_secret_like(k) && !enumerated {
                    v.push(format!("{at}field `{k}` looks like a secret — list it under `secrets:`"));
                }
            }
            for s in secrets {
                if fields.contains_key(s) {
                    v.push(format!("{at}`{s}` is both a field and a secret"));
                }
                if ref_suffix(s).is_some() {
                    v.push(format!("{at}secret `{s}` carries a reference suffix — name the field (`password`), the forms follow"));
                }
            }
        };
        check_fields(&mut v, &self.fields, &self.secrets, "");
        for (name, var) in self.variants() {
            match var {
                Ok(var) => check_fields(&mut v, &var.fields, &var.secrets, &format!("variant {name}: ")),
                Err(e) => v.push(format!("variant {name}: {e}")),
            }
        }
        v
    }

    /// The variants in declaration order.
    pub fn variants(&self) -> Vec<(String, Result<Variant, String>)> {
        self.variants
            .iter()
            .map(|(k, v)| {
                let name = k.as_str().unwrap_or("?").to_string();
                (name, serde_yaml::from_value::<Variant>(v.clone()).map_err(|e| e.to_string()))
            })
            .collect()
    }

    fn variant(&self, name: &str) -> Option<Variant> {
        self.variants().into_iter().find(|(n, _)| n == name).and_then(|(_, v)| v.ok())
    }

    /// Read one instance against the type: inline secrets refused by name,
    /// each secret reference kept, the variant picked (explicit `variant:`,
    /// else the one whose fields the instance uses most, else the first).
    pub fn instance(&self, name: &str, path: &Path, scope: ConnScope, text: &str) -> Result<Connection, ConnError> {
        let at = path.display().to_string();
        let raw: serde_yaml::Value = serde_yaml::from_str(text).map_err(|e| ConnError::Invalid(format!("{at}: not YAML: {e}")))?;
        if !raw.is_mapping() {
            return Err(ConnError::Invalid(format!("{at}: a connection is a mapping")));
        }
        let mut leaves = BTreeMap::new();
        flatten("", &raw, &mut leaves);
        let explicit = leaves.remove("variant").and_then(|v| v.as_str().map(str::to_string));
        let variant = match (&explicit, self.variants.is_empty()) {
            (Some(v), _) => {
                if self.variant(v).is_none() {
                    return Err(ConnError::Invalid(format!(
                        "{at}: variant `{v}` is not one of the type's ({})",
                        self.variants().into_iter().map(|(n, _)| n).collect::<Vec<_>>().join(", ")
                    )));
                }
                Some(v.clone())
            }
            (None, true) => None,
            (None, false) => {
                let score = |var: &Variant| {
                    leaves
                        .keys()
                        .filter(|k| {
                            let base = ref_suffix(k).map(|(b, _)| b).unwrap_or(k);
                            var.fields.contains_key(*k)
                                || var.secrets.iter().any(|s| s == base)
                                || var.fields.keys().any(|f| k.starts_with(&format!("{f}.")))
                        })
                        .count()
                };
                let vs: Vec<(String, Variant)> = self.variants().into_iter().filter_map(|(n, v)| v.ok().map(|v| (n, v))).collect();
                let best = vs.iter().map(|(_, v)| score(v)).max().unwrap_or(0);
                vs.iter().find(|(_, v)| score(v) == best).map(|(n, _)| n.clone())
            }
        };
        let var = variant.as_deref().and_then(|v| self.variant(v)).unwrap_or_default();
        let secrets: Vec<&String> = self.secrets.iter().chain(var.secrets.iter()).collect();
        let forbidden: Vec<&String> = self.forbidden_inline.iter().chain(var.forbidden_inline.iter()).collect();
        let dir = path.parent().unwrap_or(Path::new("."));

        let mut fields = BTreeMap::new();
        let mut refs: BTreeMap<String, SecretRef> = BTreeMap::new();
        for (k, v) in leaves {
            // a reference only when it names a secret (`password_file`); a
            // plain field may end in _file too (`known_hosts_file`)
            let as_ref = ref_suffix(&k).filter(|(base, _)| secrets.iter().any(|s| s == base) || forbidden.iter().any(|f| f == base) || is_secret_like(base));
            if let Some((base, suffix)) = as_ref {
                let s = v.as_str().ok_or_else(|| ConnError::Invalid(format!("{at}: `{k}` is a reference — a string")))?;
                let r = SecretRef::from_form(suffix, s, dir)?;
                if refs.insert(base.to_string(), r).is_some() {
                    return Err(ConnError::Invalid(format!("{at}: the secret `{base}` is referenced twice — one of {base}_file · {base}_env · {base}_ref")));
                }
                continue;
            }
            if secrets.iter().any(|s| **s == k) || forbidden.iter().any(|f| **f == k) || is_secret_like(&k) {
                return Err(ConnError::Inline { at, field: k });
            }
            let def = self.fields.get(&k).or_else(|| var.fields.get(&k));
            if let Some(def) = def {
                if !def.values.is_empty() {
                    let s = scalar(&v);
                    if !def.values.iter().any(|x| Some(x.as_str()) == s.as_deref()) {
                        return Err(ConnError::Invalid(format!("{at}: `{k}` is `{}` — one of {}", s.unwrap_or_default(), def.values.join(", "))));
                    }
                }
                let ok = match def.kind.as_deref() {
                    Some("int") => v.as_i64().is_some(),
                    Some("bool") => v.as_bool().is_some(),
                    _ => true,
                };
                if !ok {
                    return Err(ConnError::Invalid(format!("{at}: `{k}` is a{} {}", if def.kind.as_deref() == Some("int") { "n" } else { "" }, def.kind.as_deref().unwrap_or(""))));
                }
            }
            fields.insert(k, v);
        }
        Ok(Connection { ty: self.ty.clone(), name: name.to_string(), path: path.to_path_buf(), scope, variant, fields, secrets: refs })
    }
}

fn scalar(v: &serde_yaml::Value) -> Option<String> {
    match v {
        serde_yaml::Value::String(s) => Some(s.clone()),
        serde_yaml::Value::Number(n) => Some(n.to_string()),
        serde_yaml::Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// Nested mappings become dotted leaves (`rfc: {ashost: x}` → `rfc.ashost`);
/// sequences and scalars are leaves.
fn flatten(prefix: &str, v: &serde_yaml::Value, out: &mut BTreeMap<String, serde_yaml::Value>) {
    match v.as_mapping() {
        Some(m) => {
            for (k, v) in m {
                let k = match k {
                    serde_yaml::Value::String(s) => s.clone(),
                    other => scalar(other).unwrap_or_default(),
                };
                let key = if prefix.is_empty() { k } else { format!("{prefix}.{k}") };
                flatten(&key, v, out);
            }
        }
        None => {
            out.insert(prefix.to_string(), v.clone());
        }
    }
}
