//! The host side: `specs/extension-points.yaml` — the points a family
//! HOSTS, each with its versioned contract (provider-concept §2.3).

use serde::{Deserialize, Serialize};

use crate::{is_kebab, Finding};

/// `<family>.<point>` with an optional `@<contract>` (`wfen.runner@1`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PointRef {
    pub family: String,
    pub point: String,
    pub contract: Option<u32>,
}

impl PointRef {
    pub fn parse(s: &str) -> Result<PointRef, String> {
        let (id, contract) = match s.split_once('@') {
            Some((id, n)) => {
                let n: u32 = n.parse().map_err(|_| format!("point `{s}`: the contract after @ is a number (wfen.runner@1)"))?;
                if n == 0 {
                    return Err(format!("point `{s}`: a contract version starts at 1"));
                }
                (id, Some(n))
            }
            None => (s, None),
        };
        let Some((family, point)) = id.split_once('.') else {
            return Err(format!("point `{s}` is not <family>.<point> (wfen.runner, snap.snapshot)"));
        };
        if !is_kebab(family) || !is_kebab(point) {
            return Err(format!("point `{s}`: family and point are lowercase kebab, one dot between them"));
        }
        Ok(PointRef { family: family.into(), point: point.into(), contract })
    }

    /// `<family>.<point>` without the contract.
    pub fn id(&self) -> String {
        format!("{}.{}", self.family, self.point)
    }
}

impl std::fmt::Display for PointRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.contract {
            Some(n) => write!(f, "{}.{}@{n}", self.family, self.point),
            None => write!(f, "{}.{}", self.family, self.point),
        }
    }
}

/// A family's `specs/extension-points.yaml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HostFile {
    pub family: String,
    pub points: Vec<PointDef>,
}

/// One hosted extension point.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PointDef {
    /// `<family>.<point>`
    pub id: String,
    /// the contract version (an integer — never a `v2` name in code)
    pub contract: u32,
    pub what: String,
    /// the builtin form: the Rust contract
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rust: Option<String>,
    /// the external form: the protocol operations it accepts
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protocol: Option<serde_yaml::Value>,
    /// how the family selects a contribution (`card field runner:`)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selection: Option<String>,
    /// the host has an External<Point> adapter (external contributions run)
    pub external: bool,
}

impl HostFile {
    pub fn parse(text: &str, at: &str) -> Result<HostFile, Finding> {
        serde_yaml::from_str(text).map_err(|e| Finding::error(at, format!("not an extension-points file: {e}")))
    }

    /// The rules of a host file; `family` is the family it was found in.
    pub fn validate(&self, at: &str, family: Option<&str>) -> Vec<Finding> {
        let mut f = Vec::new();
        if !is_kebab(&self.family) {
            f.push(Finding::error(at, format!("family `{}` is not a family id", self.family)));
        }
        if let Some(fam) = family {
            if fam != self.family {
                f.push(Finding::error(at, format!("found in family {fam} but declares family {}", self.family)));
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        for p in &self.points {
            match PointRef::parse(&p.id) {
                Ok(r) if r.contract.is_some() => f.push(Finding::error(at, format!("point `{}`: the id carries no @ — the contract is `contract:`", p.id))),
                Ok(r) if r.family != self.family => f.push(Finding::error(at, format!("point `{}` is not hosted by {} — a family hosts only <family>.<point>", p.id, self.family))),
                Ok(_) => {}
                Err(e) => f.push(Finding::error(at, e)),
            }
            if p.contract == 0 {
                f.push(Finding::error(at, format!("point `{}`: contract is required (1, 2 …)", p.id)));
            }
            if p.what.trim().is_empty() {
                f.push(Finding::error(at, format!("point `{}`: `what` is required", p.id)));
            }
            if !seen.insert(p.id.clone()) {
                f.push(Finding::error(at, format!("point `{}` declared twice", p.id)));
            }
        }
        f
    }
}
