//! THE SETTINGS OF EXTERNAL PROVIDERS (provider-concept §2.4, §2.6; prvd's
//! settings catalogue `specs/configs/settings.yaml`), read where a host
//! calls an external contribution's program:
//!
//! * `prvd.external.cancel-grace-secs` (`AO_PRVD_EXTERNAL_CANCEL_GRACE_SECS`,
//!   default 30): after SIGTERM a provider has this long to abort its remote
//!   work and exit 130; then the host sends SIGKILL ([`cancel_grace`], the
//!   `grace` of [`crate::call`]).
//! * `prvd.external.allow` (`AO_PRVD_EXTERNAL_ALLOW`, default `all`): which
//!   external providers may run at this installation ([`Allow`]):
//!   `all` — every one; `enterprise` — only when the installation's edition
//!   (`AO_EDITION`) is enterprise; `certified-only` — only a provider whose
//!   part carries a certification with the status `certified`.
//!
//! Both are environment settings (store `ao-env`: a line of
//! `$AO_HOME/config/ao.env`, which the `aoex` dispatcher hands every
//! command), so every host reads the same value.

use std::time::Duration;

pub const CANCEL_GRACE_ENV: &str = "AO_PRVD_EXTERNAL_CANCEL_GRACE_SECS";
pub const CANCEL_GRACE_DEFAULT_SECS: u64 = 30;
pub const ALLOW_ENV: &str = "AO_PRVD_EXTERNAL_ALLOW";
pub const EDITION_ENV: &str = "AO_EDITION";

/// The grace of a cancelled or timed-out call from a setting's text: whole
/// seconds, 1 to 3600; empty = the default (30).
pub fn cancel_grace_of(value: Option<&str>) -> Result<Duration, String> {
    let Some(v) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(Duration::from_secs(CANCEL_GRACE_DEFAULT_SECS));
    };
    match v.parse::<u64>() {
        Ok(n) if (1..=3600).contains(&n) => Ok(Duration::from_secs(n)),
        _ => Err(format!("prvd.external.cancel-grace-secs ({CANCEL_GRACE_ENV}) is `{v}` — whole seconds, 1 to 3600")),
    }
}

/// [`cancel_grace_of`] the process's environment.
pub fn cancel_grace() -> Result<Duration, String> {
    cancel_grace_of(std::env::var(CANCEL_GRACE_ENV).ok().as_deref())
}

/// Which external providers may run (`prvd.external.allow`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Allow {
    All,
    Enterprise,
    CertifiedOnly,
}

impl Allow {
    pub fn as_str(self) -> &'static str {
        match self {
            Allow::All => "all",
            Allow::Enterprise => "enterprise",
            Allow::CertifiedOnly => "certified-only",
        }
    }

    /// From the setting's text; empty = `all`.
    pub fn parse(value: Option<&str>) -> Result<Allow, String> {
        match value.map(str::trim).filter(|v| !v.is_empty()) {
            None | Some("all") => Ok(Allow::All),
            Some("enterprise") => Ok(Allow::Enterprise),
            Some("certified-only") => Ok(Allow::CertifiedOnly),
            Some(v) => Err(format!("prvd.external.allow ({ALLOW_ENV}) is `{v}` — one of all · enterprise · certified-only")),
        }
    }

    /// The process's environment.
    pub fn from_env() -> Result<Allow, String> {
        Allow::parse(std::env::var(ALLOW_ENV).ok().as_deref())
    }

    /// MAY THIS EXTERNAL PROVIDER'S PROGRAM RUN? `edition`: the
    /// installation's (`AO_EDITION`); `certified`: its part carries a
    /// certification with the status `certified`. The refusal names the
    /// setting.
    pub fn admits(self, provider: &str, edition: Option<&str>, certified: bool) -> Result<(), String> {
        match self {
            Allow::All => Ok(()),
            Allow::Enterprise if edition.is_some_and(|e| e.trim().eq_ignore_ascii_case("enterprise")) => Ok(()),
            Allow::Enterprise => Err(format!(
                "the external provider {provider} may not run: prvd.external.allow is `enterprise` and this installation's edition is {}",
                edition.map(str::trim).filter(|e| !e.is_empty()).unwrap_or("not set")
            )),
            Allow::CertifiedOnly if certified => Ok(()),
            Allow::CertifiedOnly => Err(format!("the external provider {provider} may not run: prvd.external.allow is `certified-only` and its part carries no certification with the status `certified`")),
        }
    }
}

/// [`Allow::admits`] with the setting and the edition of the process's
/// environment.
pub fn admit_external(provider: &str, certified: bool) -> Result<(), String> {
    Allow::from_env()?.admits(provider, std::env::var(EDITION_ENV).ok().as_deref(), certified)
}

#[cfg(test)]
mod tests {
    use super::*;

    // tests: probe, list items
    #[test]
    fn the_cancel_grace_is_thirty_seconds_unless_set() {
        assert_eq!(cancel_grace_of(None).unwrap(), Duration::from_secs(30));
        assert_eq!(cancel_grace_of(Some("")).unwrap(), Duration::from_secs(30));
        assert_eq!(cancel_grace_of(Some(" 5 ")).unwrap(), Duration::from_secs(5));
        for bad in ["0", "3601", "-1", "soon", "1.5"] {
            assert!(cancel_grace_of(Some(bad)).unwrap_err().contains("prvd.external.cancel-grace-secs"), "{bad}");
        }
    }

    // tests: probe, list items
    #[test]
    fn allow_gates_which_external_providers_run() {
        assert_eq!(Allow::parse(None).unwrap(), Allow::All);
        assert_eq!(Allow::parse(Some("")).unwrap(), Allow::All);
        assert_eq!(Allow::parse(Some("certified-only")).unwrap(), Allow::CertifiedOnly);
        assert!(Allow::parse(Some("none")).unwrap_err().contains("all · enterprise · certified-only"));
        assert!(Allow::All.admits("acme", None, false).is_ok());
        assert!(Allow::Enterprise.admits("acme", Some("Enterprise"), false).is_ok());
        let e = Allow::Enterprise.admits("acme", Some("community"), true).unwrap_err();
        assert!(e.contains("edition is community") && e.contains("acme"), "{e}");
        assert!(Allow::Enterprise.admits("acme", None, true).unwrap_err().contains("not set"));
        assert!(Allow::CertifiedOnly.admits("acme", Some("enterprise"), true).is_ok());
        assert!(Allow::CertifiedOnly.admits("acme", Some("enterprise"), false).unwrap_err().contains("certified-only"));
        for a in [Allow::All, Allow::Enterprise, Allow::CertifiedOnly] {
            assert_eq!(Allow::parse(Some(a.as_str())).unwrap(), a);
        }
    }
}
