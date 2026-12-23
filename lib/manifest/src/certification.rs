//! THE CERTIFICATION RECORD of a manifest part (provider-concept §2.3,
//! §2.9): who certifies the provider, for which scenario and catalogue,
//! which provider version the certificate names, how far it is, until when
//! it holds.
//!
//! A record belongs to the part's AUTHORS: it is written in
//! `specs/providers/<provider>.yaml` beside the certified code and released
//! with it (the provider tag `prvd-<provider>-<version>`). An installation
//! reads it; it never edits it — a certificate is a statement about a
//! released artefact, not a setting of an estate.
//!
//! Three things live here:
//! - the MODEL ([`Certification`]) with the product named on the
//!   certificate as a PRODUCT LINE (`product_line`) and, where the certifier
//!   records one, the name the interface software logs on with
//!   (`extproduct`);
//! - the CHECKS: [`malformed`] — the rules of the record itself, the same
//!   on every day — and [`dated`] — what a date makes of it: a `certified`
//!   record past its `valid_until` IS expired, one close to it is expiring;
//! - the VIEWS: [`records`] — one row per record of the catalogue with its
//!   effective status and the days left.
//!
//! The writer of a record is not here: `aoex prvd test provider` prints the
//! entry a passed conformance run gives (`status: in-test`); `certified` is
//! the certifier's word.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{is_semver, Catalogue, Finding};

/// The certificate statuses.
pub const CERT_STATUSES: &[&str] = &["planned", "in-test", "certified", "expired"];

/// The keys of one record.
pub const CERT_KEYS: &[&str] = &["by", "scenario", "catalogue", "version", "status", "valid_until", "certificate", "product_line", "extproduct"];

/// The days before `valid_until` from which a record is reported as
/// expiring, when nothing sets them (setting `prvd.certification.expiring-days`).
pub const EXPIRING_DAYS: i64 = 90;

/// One certification record of a part.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Certification {
    /// who certifies (`SAP ICC`)
    pub by: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scenario: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catalogue: Option<String>,
    /// the provider version the certificate names
    pub version: String,
    pub status: String,
    /// the last day the certificate holds, `YYYY-MM-DD`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid_until: Option<String>,
    /// the certificate: its number, or where it is published
    #[serde(skip_serializing_if = "Option::is_none")]
    pub certificate: Option<String>,
    /// the product the certificate names, as a PRODUCT LINE (`AO Workflow
    /// and Workload Automation`) — never a release of it
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product_line: Option<String>,
    /// the name the interface software identifies itself with to the
    /// certified system, where the certifier records one (SAP: the XMI
    /// logon's EXTPRODUCT)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extproduct: Option<String>,
}

/// A calendar day (proleptic Gregorian), `YYYY-MM-DD`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl Day {
    /// `YYYY-MM-DD`, a day that exists.
    pub fn parse(s: &str) -> Result<Day, String> {
        let b = s.as_bytes();
        let shape = b.len() == 10 && b[4] == b'-' && b[7] == b'-' && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
        if !shape {
            return Err(format!("`{s}` is not a date (YYYY-MM-DD)"));
        }
        let n = |r: std::ops::Range<usize>| s[r].parse::<u32>().unwrap_or(0);
        let d = Day { year: n(0..4) as i32, month: n(5..7), day: n(8..10) };
        if d.month == 0 || d.month > 12 || d.day == 0 || d.day > days_in(d.year, d.month) {
            return Err(format!("`{s}` is not a day of the calendar"));
        }
        Ok(d)
    }

    /// Days since 1970-01-01.
    pub fn number(self) -> i64 {
        let y = i64::from(self.year) - i64::from(self.month <= 2);
        let era = y.div_euclid(400);
        let yoe = y.rem_euclid(400);
        let m = i64::from(self.month);
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(self.day) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// The day of a day number.
    pub fn of_number(n: i64) -> Day {
        let z = n + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
        let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
        Day { year, month, day }
    }

    /// Today (UTC), by the system's clock.
    pub fn today() -> Day {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        Day::of_number(secs.div_euclid(86_400))
    }
}

impl std::fmt::Display for Day {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

fn days_in(year: i32, month: u32) -> u32 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        _ => 31,
    }
}

/// The `MAJOR.MINOR.PATCH` of a semantic version (its pre-release and build
/// left out): what two provider versions are compared by here.
fn core(v: &str) -> Option<(u64, u64, u64)> {
    let c = v.split(['-', '+']).next()?;
    let mut n = c.split('.').map(|x| x.parse::<u64>().ok());
    Some((n.next()??, n.next()??, n.next()??))
}

/// Whether a text carries a release number (`1.1.72`, `v1.0.75`): what a
/// product line never does.
fn names_a_release(s: &str) -> bool {
    s.split(|c: char| !(c.is_ascii_digit() || c == '.')).any(|w| {
        let p: Vec<&str> = w.trim_matches('.').split('.').collect();
        p.len() >= 3 && p.iter().all(|x| !x.is_empty())
    })
}

impl Certification {
    /// What names the record in a message: `SAP ICC (BC-XBP 7.2)`.
    pub fn label(&self) -> String {
        match self.catalogue.as_deref().or(self.scenario.as_deref()) {
            Some(w) => format!("{} ({w})", self.by),
            None => self.by.clone(),
        }
    }

    /// `valid_until` as a day; `None` when it is not given or no date.
    pub fn until(&self) -> Option<Day> {
        self.valid_until.as_deref().and_then(|s| Day::parse(s).ok())
    }

    /// The days the certificate still holds, counted from `today` (0 = its
    /// last day, negative = past); only a record with a `valid_until`.
    pub fn days_left(&self, today: Day) -> Option<i64> {
        self.until().map(|u| u.number() - today.number())
    }

    /// The status the record HAS on `today`: its own, but a `certified`
    /// record past its `valid_until` is `expired`.
    pub fn effective(&self, today: Day) -> &str {
        if self.status == "certified" && self.days_left(today).is_some_and(|d| d < 0) {
            "expired"
        } else {
            &self.status
        }
    }

    /// Whether the record is `certified` and its `valid_until` lies within
    /// `days` from `today` (and not past).
    pub fn expiring(&self, today: Day, days: i64) -> bool {
        self.status == "certified" && self.days_left(today).is_some_and(|d| (0..=days).contains(&d))
    }
}

/// THE RULES OF THE RECORDS THEMSELVES — the same on every day, so a part's
/// validation ([`crate::Part::validate`]) carries them as errors. Beyond
/// what the part's own loop checks (`by`, a semantic `version`, a status of
/// the vocabulary):
/// - `valid_until`, when given, is a date `YYYY-MM-DD`;
/// - `certified` names its `certificate` and its `valid_until` (an
///   `expired` record its `valid_until`);
/// - the version a certificate in test, granted or expired names exists:
///   it is not later than the part's own (`planned` may name a coming one);
/// - `product_line` names a product line, never a release; `extproduct`
///   and `certificate`, when given, are not empty;
/// - one record per certifier, scenario and catalogue.
pub fn malformed(records: &[Certification], part_version: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for c in records {
        let who = format!("certification by {}", c.label());
        if let Some(v) = &c.valid_until {
            if let Err(e) = Day::parse(v) {
                out.push(format!("{who}: valid_until {e}"));
            }
        }
        match c.status.as_str() {
            "certified" => {
                if c.certificate.as_deref().is_none_or(|x| x.trim().is_empty()) {
                    out.push(format!("{who}: status certified names its `certificate` (its number, or where it is published)"));
                }
                if c.valid_until.is_none() {
                    out.push(format!("{who}: status certified names `valid_until` (the last day the certificate holds)"));
                }
            }
            "expired" if c.valid_until.is_none() => out.push(format!("{who}: status expired names `valid_until` (the day it ended)")),
            _ => {}
        }
        if c.certificate.as_deref().is_some_and(|x| x.trim().is_empty()) && c.status != "certified" {
            out.push(format!("{who}: `certificate` is empty — leave it out until there is one"));
        }
        if c.status != "planned" && CERT_STATUSES.contains(&c.status.as_str()) && is_semver(&c.version) && is_semver(part_version) && core(&c.version) > core(part_version) {
            out.push(format!("{who}: the certificate names version {} — later than the part's own {part_version}; only a planned record names a coming version", c.version));
        }
        match c.product_line.as_deref() {
            Some(p) if p.trim().is_empty() => out.push(format!("{who}: `product_line` is empty")),
            Some(p) if names_a_release(p) => out.push(format!("{who}: product_line `{p}` names a release — the certificate names the product as a product line; the version it covers is `version`")),
            _ => {}
        }
        if c.extproduct.as_deref().is_some_and(|x| x.trim().is_empty() || x != x.trim()) {
            out.push(format!("{who}: `extproduct` is empty or padded"));
        }
        if !seen.insert((c.by.as_str(), c.scenario.as_deref(), c.catalogue.as_deref())) {
            out.push(format!("{who}: recorded twice — one record per certifier, scenario and catalogue"));
        }
    }
    out
}

/// The unknown keys of the records of a part's raw YAML (`certification:`).
pub fn unknown_keys(raw: Option<&serde_yaml::Value>, at: &str) -> Vec<Finding> {
    let mut f = Vec::new();
    let Some(raw) = raw else { return f };
    let Some(list) = raw.as_sequence() else {
        return vec![Finding::error(at, "certification: a list of records (`- {by: …, version: …, status: …}`)")];
    };
    for (i, r) in list.iter().enumerate() {
        let Some(m) = r.as_mapping() else {
            f.push(Finding::error(at, format!("certification[{i}]: a mapping (`{{by: …, version: …, status: …}}`)")));
            continue;
        };
        for k in m.keys().filter_map(|k| k.as_str()) {
            if !CERT_KEYS.contains(&k) {
                f.push(Finding::error(at, format!("certification[{i}]: unknown key `{k}` (known: {})", CERT_KEYS.join(", "))));
            }
        }
    }
    f
}

/// What a date makes of one record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Dated {
    /// `certified` and past `valid_until`, or recorded as `expired`
    Expired,
    /// `certified`, `valid_until` within the days asked
    Expiring,
    /// `certified` for another version than the part's own
    OtherVersion,
}

/// THE RULES A DATE ADDS to one record of a part at `part_version`.
pub fn dated(c: &Certification, part_version: &str, today: Day, expiring_days: i64) -> Vec<(Dated, String)> {
    let mut out = Vec::new();
    let who = format!("certification by {}", c.label());
    match (c.status.as_str(), c.days_left(today), c.valid_until.as_deref()) {
        ("certified", Some(d), Some(u)) if d < 0 => out.push((Dated::Expired, format!("{who}: the certificate expired on {u} ({} day(s) ago) — the record still says certified", -d))),
        ("certified", Some(d), Some(u)) if d <= expiring_days => out.push((Dated::Expiring, format!("{who}: the certificate expires on {u} (in {d} day(s))"))),
        ("expired", _, u) => out.push((Dated::Expired, format!("{who}: the certificate is expired{}", u.map(|u| format!(" (since {u})")).unwrap_or_default()))),
        _ => {}
    }
    if c.status == "certified" && is_semver(&c.version) && is_semver(part_version) && core(&c.version) != core(part_version) {
        out.push((Dated::OtherVersion, format!("{who}: the certificate names version {}, the part is at {part_version} — this version is not the certified one", c.version)));
    }
    out
}

/// One record of the catalogue, as the views show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Record {
    pub provider: String,
    /// the family whose part carries the record
    pub family: String,
    /// the part's file
    pub file: String,
    /// the part's own version
    pub part_version: String,
    #[serde(flatten)]
    pub record: Certification,
    /// the status on the day asked: `certified` past `valid_until` is `expired`
    pub effective_status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub days_left: Option<i64>,
}

/// What [`records`] keeps.
#[derive(Debug, Clone, Default)]
pub struct Filter<'a> {
    pub provider: Option<&'a str>,
    pub family: Option<&'a str>,
    /// the EFFECTIVE status
    pub status: Option<&'a str>,
    /// only `certified` records whose `valid_until` lies within these days
    pub expiring_within: Option<i64>,
}

/// Every certification record of the catalogue on `today`, ordered by
/// provider, family, certifier.
pub fn records(cat: &Catalogue, today: Day, filter: &Filter<'_>) -> Vec<Record> {
    let mut out: Vec<Record> = Vec::new();
    for l in &cat.parts {
        if filter.provider.is_some_and(|p| p != l.part.provider) || filter.family.is_some_and(|f| f != l.family) {
            continue;
        }
        for c in &l.part.certification {
            let effective = c.effective(today).to_string();
            if filter.status.is_some_and(|s| s != effective) || filter.expiring_within.is_some_and(|d| !c.expiring(today, d)) {
                continue;
            }
            out.push(Record {
                provider: l.part.provider.clone(),
                family: l.family.clone(),
                file: l.path.display().to_string(),
                part_version: l.part.version.clone(),
                record: c.clone(),
                effective_status: effective,
                days_left: c.days_left(today),
            });
        }
    }
    out.sort_by(|a, b| (&a.provider, &a.family, &a.record.by).cmp(&(&b.provider, &b.family, &b.record.by)));
    out
}

/// The dated findings of every record of the catalogue (the malformed ones
/// are the parts' own errors already): an expiring record and a certificate
/// for another version warn; an expired one warns, or fails when
/// `expired_fails`.
pub fn findings(cat: &Catalogue, today: Day, expiring_days: i64, expired_fails: bool) -> Vec<Finding> {
    let mut out = Vec::new();
    for l in &cat.parts {
        let at = l.path.display().to_string();
        for c in &l.part.certification {
            for (kind, message) in dated(c, &l.part.version, today, expiring_days) {
                out.push(if kind == Dated::Expired && expired_fails { Finding::error(&at, message) } else { Finding::warning(&at, message) });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Level, Located, Part, Source};

    fn day(s: &str) -> Day {
        Day::parse(s).unwrap()
    }

    fn cert(status: &str, until: Option<&str>) -> Certification {
        Certification {
            by: "SAP ICC".into(),
            catalogue: Some("BC-XBP 7.2".into()),
            version: "1.0.0".into(),
            status: status.into(),
            valid_until: until.map(String::from),
            certificate: (status == "certified" || status == "expired").then(|| "ICC-4711".into()),
            ..Default::default()
        }
    }

    #[test]
    fn a_day_parses_counts_and_prints() {
        assert_eq!(day("1970-01-01").number(), 0);
        assert_eq!(day("2000-03-01").number(), 11_017);
        assert_eq!(day("2027-01-01").number() - day("2026-12-23").number(), 9);
        for n in [-1_000_000, -1, 0, 59, 60, 11_016, 11_017, 20_000, 3_000_000] {
            assert_eq!(Day::of_number(n).number(), n);
        }
        assert_eq!(Day::of_number(day("2028-02-29").number() + 1).to_string(), "2028-03-01");
        for bad in ["2026-02-29", "2026-13-01", "2026-00-10", "2026-1-1", "26-01-01", "2026/01/01", "2026-04-31", "", "next year"] {
            assert!(Day::parse(bad).is_err(), "{bad}");
        }
        assert!(Day::parse("2028-02-29").is_ok());
        assert!(Day::today() > day("2026-01-01"));
    }

    #[test]
    fn a_certified_record_past_its_date_is_expired() {
        let c = cert("certified", Some("2027-06-30"));
        assert_eq!(c.effective(day("2027-06-30")), "certified");
        assert_eq!(c.days_left(day("2027-06-30")), Some(0));
        assert_eq!(c.effective(day("2027-07-01")), "expired");
        assert!(c.expiring(day("2027-04-01"), 90));
        assert!(!c.expiring(day("2027-03-01"), 90));
        assert!(!c.expiring(day("2027-07-01"), 90), "past is expired, not expiring");
        // a planned record has no date to pass
        let p = cert("planned", None);
        assert_eq!(p.effective(day("2099-01-01")), "planned");
        assert_eq!(p.days_left(day("2099-01-01")), None);
        // an in-test record with a date stays what it says
        assert_eq!(cert("in-test", Some("2020-01-01")).effective(day("2027-01-01")), "in-test");
    }

    #[test]
    fn the_rules_of_a_record() {
        assert!(malformed(&[cert("planned", None)], "1.0.0").is_empty());
        assert!(malformed(&[cert("certified", Some("2027-06-30"))], "1.0.0").is_empty());
        let has = |r: &[Certification], v: &str, want: &str| {
            let m = malformed(r, v);
            assert!(m.iter().any(|x| x.contains(want)), "wanted `{want}` in {m:?}");
        };
        has(&[cert("certified", None)], "1.0.0", "names `valid_until`");
        let mut c = cert("certified", Some("2027-06-30"));
        c.certificate = None;
        has(&[c.clone()], "1.0.0", "names its `certificate`");
        c.certificate = Some("  ".into());
        has(&[c], "1.0.0", "names its `certificate`");
        has(&[cert("expired", None)], "1.0.0", "status expired names `valid_until`");
        has(&[cert("in-test", Some("30.06.2027"))], "1.0.0", "is not a date (YYYY-MM-DD)");
        has(&[cert("in-test", Some("2027-02-30"))], "1.0.0", "is not a day of the calendar");
        // the version rule: what is in test or granted exists
        let mut later = cert("in-test", None);
        later.version = "1.1.0".into();
        has(&[later.clone()], "1.0.0", "later than the part's own 1.0.0");
        later.status = "planned".into();
        assert!(malformed(&[later], "1.0.0").is_empty(), "a planned record may name a coming version");
        // an older certified version is no defect of the record (a dated finding names it)
        assert!(malformed(&[cert("certified", Some("2027-06-30"))], "1.2.0").is_empty());
        // the product line is a line, never a release
        let mut line = cert("planned", None);
        line.product_line = Some("AO Workflow and Workload Automation".into());
        line.extproduct = Some("ao-sapi".into());
        assert!(malformed(&[line.clone()], "1.0.0").is_empty());
        for bad in ["AO v1.1.72", "ao-sapi 1.0.0", "cohort 1.0.75.1"] {
            line.product_line = Some(bad.into());
            has(&[line.clone()], "1.0.0", "names a release");
        }
        line.product_line = Some("AO 2".into());
        assert!(malformed(&[line.clone()], "1.0.0").is_empty(), "a generation number is no release");
        line.product_line = Some(" ".into());
        has(&[line.clone()], "1.0.0", "`product_line` is empty");
        line.product_line = None;
        line.extproduct = Some("ao-sapi ".into());
        has(&[line], "1.0.0", "`extproduct` is empty or padded");
        // one record per certifier, scenario and catalogue
        has(&[cert("planned", None), cert("in-test", None)], "1.0.0", "recorded twice");
        let mut other = cert("planned", None);
        other.catalogue = Some("BC-XBP 6.10".into());
        assert!(malformed(&[cert("planned", None), other], "1.0.0").is_empty());
    }

    #[test]
    fn a_part_carries_the_rules_and_the_unknown_keys() {
        let text = "provider: x\ntitle: X\nvendor: V\nwhat: w\nclass: erp\nversion: 1.0.0\nstate: partial\nlicence: MIT\ncertification:\n  - {by: C, version: 1.0.0, status: certified, valid_til: 2027-01-01}\ncontributes:\n  - {point: wfen.runner, name: x, load: builtin, crate: c}\n";
        let (part, f) = Part::load(text, "t", None);
        assert!(part.is_some());
        let m: Vec<&str> = f.iter().filter(|x| x.level == Level::Error).map(|x| x.message.as_str()).collect();
        assert!(m.iter().any(|x| x.contains("certification[0]: unknown key `valid_til`")), "{m:?}");
        assert!(m.iter().any(|x| x.contains("names `valid_until`")), "{m:?}");
        assert!(m.iter().any(|x| x.contains("names its `certificate`")), "{m:?}");
        // the new fields are read and written
        let text = "provider: x\ntitle: X\nvendor: V\nwhat: w\nclass: erp\nversion: 1.0.0\nstate: partial\nlicence: MIT\ncertification:\n  - {by: C, version: 1.0.0, status: certified, valid_until: 2027-01-01, certificate: N-1, product_line: AO Automation, extproduct: ao-x}\ncontributes:\n  - {point: wfen.runner, name: x, load: builtin, crate: c}\n";
        let (part, f) = Part::load(text, "t", None);
        let part = part.unwrap();
        assert!(!f.iter().any(|x| x.message.contains("certification")), "{f:?}");
        assert_eq!(part.certification[0].product_line.as_deref(), Some("AO Automation"));
        assert_eq!(part.certification[0].extproduct.as_deref(), Some("ao-x"));
        let back = serde_yaml::to_string(&part.certification).unwrap();
        assert!(back.contains("product_line: AO Automation") && back.contains("extproduct: ao-x"), "{back}");
        assert!(!unknown_keys(Some(&serde_yaml::from_str("{by: C}").unwrap()), "t").is_empty(), "a mapping is no list of records");
    }

    #[test]
    fn what_a_date_makes_of_a_record() {
        let c = cert("certified", Some("2027-06-30"));
        assert!(dated(&c, "1.0.0", day("2027-01-01"), 90).is_empty());
        let d = dated(&c, "1.0.0", day("2027-06-01"), 90);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].0, Dated::Expiring);
        assert!(d[0].1.contains("expires on 2027-06-30 (in 29 day(s))"), "{}", d[0].1);
        assert!(dated(&c, "1.0.0", day("2027-06-01"), 0).is_empty(), "0 days: only the last day itself");
        assert_eq!(dated(&c, "1.0.0", day("2027-06-30"), 0)[0].0, Dated::Expiring);
        let d = dated(&c, "1.0.0", day("2027-07-10"), 90);
        assert_eq!(d[0].0, Dated::Expired);
        assert!(d[0].1.contains("expired on 2027-06-30 (10 day(s) ago)"), "{}", d[0].1);
        let d = dated(&cert("expired", Some("2026-01-31")), "1.0.0", day("2027-01-01"), 90);
        assert!(d[0].0 == Dated::Expired && d[0].1.contains("since 2026-01-31"));
        let d = dated(&c, "1.1.0", day("2027-01-01"), 90);
        assert!(d.len() == 1 && d[0].0 == Dated::OtherVersion && d[0].1.contains("names version 1.0.0, the part is at 1.1.0"));
        assert!(dated(&cert("planned", None), "1.1.0", day("2099-01-01"), 90).is_empty());
        assert!(dated(&cert("in-test", None), "1.1.0", day("2099-01-01"), 90).is_empty());
    }

    fn located(provider: &str, family: &str, version: &str, certs: Vec<Certification>) -> Located {
        Located {
            family: family.into(),
            path: format!("/x/{family}/specs/providers/{provider}.yaml").into(),
            source: Source::Family,
            part: Part { provider: provider.into(), version: version.into(), certification: certs, ..Default::default() },
        }
    }

    #[test]
    fn the_views_and_the_findings_of_a_catalogue() {
        let mut other = cert("in-test", None);
        other.by = "Vendor Lab".into();
        let cat = Catalogue {
            parts: vec![
                located("veeam", "prot", "2.0.0", vec![cert("certified", Some("2027-03-31"))]),
                located("sap", "sapi", "1.0.0", vec![cert("planned", None), other]),
                located("slurm", "wfen", "1.0.0", vec![]),
                located("old", "snap", "1.0.0", vec![cert("certified", Some("2026-12-31"))]),
            ],
            ..Default::default()
        };
        let today = day("2027-01-15");
        let all = records(&cat, today, &Filter::default());
        assert_eq!(all.iter().map(|r| (r.provider.as_str(), r.record.by.as_str(), r.effective_status.as_str())).collect::<Vec<_>>(), [
            ("old", "SAP ICC", "expired"),
            ("sap", "SAP ICC", "planned"),
            ("sap", "Vendor Lab", "in-test"),
            ("veeam", "SAP ICC", "certified"),
        ]);
        assert_eq!(all[0].days_left, Some(-15));
        assert_eq!(all[3].days_left, Some(75));
        let only = |f: Filter<'_>| records(&cat, today, &f).into_iter().map(|r| r.provider).collect::<Vec<_>>();
        assert_eq!(only(Filter { provider: Some("sap"), ..Default::default() }), ["sap", "sap"]);
        assert_eq!(only(Filter { status: Some("expired"), ..Default::default() }), ["old"]);
        assert_eq!(only(Filter { status: Some("certified"), ..Default::default() }), ["veeam"]);
        assert_eq!(only(Filter { expiring_within: Some(90), ..Default::default() }), ["veeam"]);
        assert!(only(Filter { expiring_within: Some(30), ..Default::default() }).is_empty());
        assert_eq!(only(Filter { family: Some("sapi"), status: Some("planned"), ..Default::default() }), ["sap"]);
        // the record's own fields lie flat beside the view's
        let j = serde_json::to_value(&all[3]).unwrap();
        assert_eq!(j["by"], "SAP ICC");
        assert_eq!(j["status"], "certified");
        assert_eq!(j["effective_status"], "certified");
        assert_eq!(j["days_left"], 75);
        assert_eq!(j["part_version"], "2.0.0");
        // the findings: expiring and another version warn, expired warns — or fails when asked
        let f = findings(&cat, today, 90, false);
        assert!(f.iter().all(|x| x.level == Level::Warning));
        let texts: Vec<&str> = f.iter().map(|x| x.message.as_str()).collect();
        assert!(texts.iter().any(|m| m.contains("expired on 2026-12-31")), "{texts:?}");
        assert!(texts.iter().any(|m| m.contains("expires on 2027-03-31 (in 75 day(s))")), "{texts:?}");
        assert!(texts.iter().any(|m| m.contains("names version 1.0.0, the part is at 2.0.0")), "{texts:?}");
        assert_eq!(f.len(), 3);
        let f = findings(&cat, today, 30, true);
        assert_eq!(f.iter().filter(|x| x.level == Level::Error).count(), 1);
        assert!(f.iter().find(|x| x.level == Level::Error).unwrap().at.ends_with("snap/specs/providers/old.yaml"));
        assert_eq!(f.len(), 2, "nothing expires within 30 days");
    }
}
