//! THE VERSION GATE (`requires.families`): a part that needs a family at a
//! release (`wfen: ">=1.1.70"`) is checked against the release that family
//! is at — in a checkout the family's cohort tag (`git describe`), in an
//! installation the estate's release (one estate runs one cohort). A family
//! the fleet or the installation does not hold, a constraint that does not
//! parse, a release outside the constraint: each is an error of `aoex prvd
//! check` and of `aoex prvd check versions`.
//!
//! The constraint: clauses joined by `,`, every one must hold — `>=1.1.70`,
//! `>1.1`, `<=2`, `<2.0`, `=1.1.72` (or the bare `1.1.72`), `^1.1` (the same
//! major, at least that), `~1.1.70` (the same major and minor, at least that).
//! A release past its tag (`1.1.72-3-g1a2b3c4`) and a changed checkout
//! (`-dirty`) count as the tag they start from.

use std::cmp::Ordering;
use std::fmt;

/// A release: `1.1.72` (missing parts are 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Release(pub u64, pub u64, pub u64);

impl Release {
    /// `1.1.72`, `v1.1.72`, `1.1`, `1.1.72-3-g1a2b3c4-dirty` → the tag's numbers.
    pub fn parse(s: &str) -> Result<Self, String> {
        let t = s.trim();
        let t = t.strip_prefix('v').unwrap_or(t);
        let core = t.split(['-', '+']).next().unwrap_or("");
        let parts: Vec<&str> = core.split('.').collect();
        if parts.is_empty() || parts.len() > 3 || parts.iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit())) {
            return Err(format!("`{s}` is no release (1.1.72)"));
        }
        let n = |i: usize| parts.get(i).map(|p| p.parse::<u64>().map_err(|_| format!("`{s}`: a number too large"))).unwrap_or(Ok(0));
        Ok(Release(n(0)?, n(1)?, n(2)?))
    }
}

impl fmt::Display for Release {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Ge,
    Gt,
    Le,
    Lt,
    Eq,
    Caret,
    Tilde,
}

/// A constraint: clauses that must all hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Constraint {
    text: String,
    clauses: Vec<(Op, Release)>,
}

impl Constraint {
    /// `>=1.1.70`, `>=1.1,<2`, `^1.1`, `~1.1.70`, `=1.1.72`, `1.1.72`.
    pub fn parse(s: &str) -> Result<Self, String> {
        let mut clauses = Vec::new();
        for c in s.split(',').map(str::trim) {
            if c.is_empty() {
                return Err(format!("`{s}`: an empty clause"));
            }
            let (op, rest) = [(">=", Op::Ge), ("<=", Op::Le), (">", Op::Gt), ("<", Op::Lt), ("=", Op::Eq), ("^", Op::Caret), ("~", Op::Tilde)]
                .iter()
                .find_map(|(p, o)| c.strip_prefix(p).map(|r| (*o, r)))
                .unwrap_or((Op::Eq, c));
            let r = Release::parse(rest).map_err(|e| format!("`{s}`: {e}"))?;
            clauses.push((op, r));
        }
        Ok(Constraint { text: s.trim().to_string(), clauses })
    }

    /// Does `r` hold every clause?
    pub fn matches(&self, r: Release) -> bool {
        self.clauses.iter().all(|(op, v)| match op {
            Op::Ge => r >= *v,
            Op::Gt => r > *v,
            Op::Le => r <= *v,
            Op::Lt => r < *v,
            Op::Eq => r == *v,
            Op::Caret => r.0 == v.0 && r.cmp(v) != Ordering::Less,
            Op::Tilde => r.0 == v.0 && r.1 == v.1 && r >= *v,
        })
    }
}

impl fmt::Display for Constraint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// One requirement read: which part needs which family at what, and what it has.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Requirement {
    pub provider: String,
    /// the part's file
    pub part: String,
    pub family: String,
    pub requires: String,
    /// the family's release (None: not in the fleet or installation, or not known)
    pub has: Option<String>,
    /// `ok`, `outside`, `missing`, `unknown`, `bad-constraint`
    pub state: String,
    pub message: String,
}

/// Judges one requirement. `release`: the family's release, None when the
/// family is absent (`present` false) or its release is not known.
pub fn judge(family: &str, constraint: &str, present: bool, release: Option<&str>) -> (String, String) {
    let c = match Constraint::parse(constraint) {
        Ok(c) => c,
        Err(e) => return ("bad-constraint".into(), format!("requires.families.{family}: {e}")),
    };
    if !present {
        return ("missing".into(), format!("requires family {family} ({c}), which is not here"));
    }
    let Some(have) = release else { return ("unknown".into(), format!("requires family {family} ({c}); its release is not known")) };
    match Release::parse(have) {
        Ok(r) if c.matches(r) => ("ok".into(), format!("family {family} at {have} meets {c}")),
        Ok(_) => ("outside".into(), format!("requires family {family} {c}, but it is at {have}")),
        Err(_) => ("unknown".into(), format!("requires family {family} ({c}); its release `{have}` does not read")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn releases_and_constraints() {
        assert_eq!(Release::parse("v1.1.72").unwrap(), Release(1, 1, 72));
        assert_eq!(Release::parse("1.1.72-3-g1a2b3c4-dirty").unwrap(), Release(1, 1, 72));
        assert_eq!(Release::parse("2").unwrap(), Release(2, 0, 0));
        assert!(Release::parse("1.x").is_err() && Release::parse("").is_err() && Release::parse("1.2.3.4").is_err());
        let at = |c: &str, r: &str| Constraint::parse(c).unwrap().matches(Release::parse(r).unwrap());
        assert!(at(">=1.0.71", "1.1.72") && !at(">=1.1.73", "1.1.72"));
        assert!(at(">=1.1,<2", "1.9.0") && !at(">=1.1,<2", "2.0.0"));
        assert!(at("^1.1", "1.4.0") && !at("^1.1", "2.0.0") && !at("^1.1", "1.0.9"));
        assert!(at("~1.1.70", "1.1.99") && !at("~1.1.70", "1.2.0"));
        assert!(at("1.1.72", "v1.1.72") && at("=1.1.72", "1.1.72-dirty") && !at("=1.1.72", "1.1.71"));
        assert!(at(">1.1", "1.1.1") && at("<=1.1.72", "1.1.72") && !at("<1.1.72", "1.1.72"));
        for bad in ["", ">=", ">=1.1,", "=>1.1", "latest"] {
            assert!(Constraint::parse(bad).is_err(), "{bad}");
        }
    }

    // tests: check versions
    #[test]
    fn a_requirement_is_judged_in_five_ways() {
        assert_eq!(judge("wfen", ">=1.1.70", true, Some("1.1.72")).0, "ok");
        assert_eq!(judge("wfen", ">=1.1.73", true, Some("1.1.72")).0, "outside");
        assert_eq!(judge("wfen", ">=1.1.70", false, None).0, "missing");
        assert_eq!(judge("wfen", ">=1.1.70", true, None).0, "unknown");
        assert_eq!(judge("wfen", "newest", true, Some("1.1.72")).0, "bad-constraint");
        assert_eq!(judge("wfen", ">=1.1.73", true, Some("1.1.72")).1, "requires family wfen >=1.1.73, but it is at 1.1.72");
    }
}
