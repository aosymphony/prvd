//! THE CERTIFICATION RECORDS as `aoex prvd` shows and checks them
//! (provider-concept §2.3, §2.9): `list certifications` — every record of
//! the parts with the status it has TODAY (a `certified` record past its
//! `valid_until` is expired) and the days left; the certification block of
//! `show`; the dated findings of `check` — a certificate about to expire, an
//! expired one, one for another version than the part's.
//!
//! The records are the part authors': written in the manifest part beside
//! the certified code and released with it. There is no command that
//! changes one at an installation — a certificate is a statement about a
//! released artefact, and an estate that edited it would show a certificate
//! nobody granted.

use super::*;
use prvd_manifest::certification::{self as cert, Day, Filter, Record};

/// The rows of `list certifications` and of `show`: the record, flat, with
/// its file relative to what was read.
fn row(r: &Record, base: &Path) -> Value {
    let mut v = serde_json::to_value(r).unwrap_or(Value::Null);
    v["file"] = json!(rel(Path::new(&r.file), base));
    v
}

/// What a person reads in the `valid until` column: the date and how far it is.
fn until_text(r: &Record) -> String {
    match (&r.record.valid_until, r.days_left) {
        (Some(u), Some(d)) if d < 0 => format!("{u} ({} day(s) ago)", -d),
        (Some(u), Some(d)) => format!("{u} (in {d} day(s))"),
        (Some(u), None) => u.clone(),
        (None, _) => String::new(),
    }
}

/// `aoex prvd list certifications [--provider P] [--status S] [--expiring-within DAYS]`.
pub(crate) fn list(cli: &Cli, provider: Option<&str>, status: Option<&str>, expiring_within: Option<i64>, json: bool) -> Result<(), Fail> {
    if let Some(s) = status {
        if !prvd_manifest::CERT_STATUSES.contains(&s) {
            return Err(usage(format!("--status {s}: not a certification status — one of {}", prvd_manifest::CERT_STATUSES.join(" · "))));
        }
    }
    if expiring_within.is_some_and(|d| d < 0) {
        return Err(usage("--expiring-within: a number of days from today, 0 or more"));
    }
    let (cat, base) = load(cli)?;
    if let Some(p) = provider {
        if !cat.providers().contains_key(p) {
            return Err(not_found(format!("no provider `{p}`")));
        }
    }
    let today = Day::today();
    let records = cert::records(&cat, today, &Filter { provider, family: cli.family.as_deref(), status, expiring_within });
    let rows: Vec<Value> = records
        .iter()
        .map(|r| {
            let mut v = row(r, &base);
            v["valid until"] = json!(until_text(r));
            v["certifier"] = json!(r.record.by);
            v["for"] = json!(r.record.catalogue.as_deref().or(r.record.scenario.as_deref()).unwrap_or(""));
            v["product line"] = json!(r.record.product_line);
            v["status today"] = json!(r.effective_status);
            v
        })
        .collect();
    if json {
        let clean: Vec<Value> = records.iter().map(|r| row(r, &base)).collect();
        return emit(&json!({ "today": today.to_string(), "certifications": clean }));
    }
    if rows.is_empty() {
        println!("no certification record{}", if provider.is_some() || status.is_some() || expiring_within.is_some() || cli.family.is_some() { " matches" } else { " is in a provider part" });
        return Ok(());
    }
    print!("{}", table(&["provider", "family", "certifier", "for", "version", "status today", "valid until", "product line"], &rows));
    println!("{} certification record(s) on {today}", rows.len());
    Ok(())
}

/// The certification block of `show`: the records of one provider's parts
/// (JSON), each with its effective status.
pub(crate) fn of_provider(cat: &Catalogue, base: &Path, provider: &str, family: Option<&str>) -> Vec<Value> {
    cert::records(cat, Day::today(), &Filter { provider: Some(provider), family, ..Default::default() }).iter().map(|r| row(r, base)).collect()
}

/// The certification block of `show`, as text.
pub(crate) fn print_block(certs: &[Value]) {
    for c in certs {
        let s = |k: &str| c[k].as_str().unwrap_or("");
        let status = if s("effective_status") != s("status") { format!("{} — the record says {}", s("effective_status"), s("status")) } else { s("status").to_string() };
        println!("  certification: {} — {} {} ({status})", s("by"), c["catalogue"].as_str().or(c["scenario"].as_str()).unwrap_or(""), s("version"));
        let mut more = Vec::new();
        if !s("product_line").is_empty() {
            more.push(format!("product line {}", s("product_line")));
        }
        if !s("extproduct").is_empty() {
            more.push(format!("extproduct {}", s("extproduct")));
        }
        if !s("valid_until").is_empty() {
            let d = c["days_left"].as_i64().unwrap_or(0);
            more.push(format!("valid until {} ({})", s("valid_until"), if d < 0 { format!("{} day(s) ago", -d) } else { format!("in {d} day(s)") }));
        }
        if !s("certificate").is_empty() {
            more.push(format!("certificate {}", s("certificate")));
        }
        if !more.is_empty() {
            println!("    {}", more.join(" · "));
        }
    }
}

/// The dated findings of `check`: an expiring record (within `days`) and a
/// certificate for another version warn; an expired one warns — and is an
/// error with `--strict`.
pub(crate) fn findings(cat: &Catalogue, days: i64, strict: bool) -> Vec<prvd_manifest::Finding> {
    cert::findings(cat, Day::today(), days.max(0), strict)
}

#[cfg(test)]
mod tests {
    use super::*;

    // tests: list certifications
    #[test]
    fn the_valid_until_column_says_how_far_the_date_is() {
        let r = |until: Option<&str>, left: Option<i64>| Record {
            provider: "p".into(),
            family: "f".into(),
            file: "/x/f/specs/providers/p.yaml".into(),
            part_version: "1.0.0".into(),
            record: prvd_manifest::Certification { by: "C".into(), version: "1.0.0".into(), status: "certified".into(), valid_until: until.map(String::from), ..Default::default() },
            effective_status: "certified".into(),
            days_left: left,
        };
        assert_eq!(until_text(&r(Some("2027-06-30"), Some(29))), "2027-06-30 (in 29 day(s))");
        assert_eq!(until_text(&r(Some("2027-06-30"), Some(-3))), "2027-06-30 (3 day(s) ago)");
        assert_eq!(until_text(&r(None, None)), "");
        let v = row(&r(Some("2027-06-30"), Some(29)), Path::new("/x"));
        assert_eq!(v["file"], "f/specs/providers/p.yaml");
        assert_eq!(v["by"], "C");
        assert_eq!(v["days_left"], 29);
    }
}
