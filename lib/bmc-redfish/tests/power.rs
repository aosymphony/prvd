//! The power library against the stand-in BMC (tests/support): AO's own
//! rack server and blade enclosure on the loopback, with a power
//! state that follows the reset action — over HTTP and over TLS.

use prvd_lib_bmc_redfish::client::{base_url, Client, Credentials, Fingerprint, Trust};
use prvd_lib_bmc_redfish::power::{self, Act, PowerOff, PowerState, ResetType, Which};
use std::sync::{Arc, Mutex};
use std::time::Duration;

mod support;
use support::{fixtures, start, Behaviour, StandIn};

const RACK: &str = "Systems/rack1";
const RESET: &str = "POST /redfish/v1/Systems/rack1/Actions/ComputerSystem.Reset";

fn client(s: &StandIn) -> Client {
    Client::new(base_url(&s.url).unwrap(), None, None, Duration::from_secs(5)).unwrap()
}

fn fast() -> PowerOff {
    PowerOff { graceful: None, confirm: Duration::from_secs(5), poll: Duration::from_millis(10), dry_run: false }
}

/// An audit function that keeps every act.
fn journal() -> (Arc<Mutex<Vec<Act>>>, impl FnMut(&Act) + Send) {
    let acts = Arc::new(Mutex::new(Vec::new()));
    let a = acts.clone();
    (acts, move |act: &Act| a.lock().unwrap().push(act.clone()))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_that_is_on_is_forced_off_and_only_the_answer_off_proves_it() {
    let s = start(fixtures().join("ao-rackmount1"), Behaviour { off_after_reads: 2, ..Behaviour::default() }).await;
    let mut c = client(&s);
    let (acts, mut audit) = journal();
    let proof = power::power_off(&mut c, Which::Only, &fast(), &mut audit).await.unwrap();
    assert!(proof.off());
    assert_eq!(proof.system.power, PowerState::On, "the system as it was read first");
    assert_eq!(proof.system.uuid, "bb000000-0000-4000-8000-000000000001");
    assert_eq!(proof.resets, vec![ResetType::ForceOff]);
    assert_eq!(s.posts(), vec![format!("{RESET} {{\"ResetType\":\"ForceOff\"}}")]);
    // one audit line per act: the first read, the reset, every read until Off
    let lines: Vec<String> = acts.lock().unwrap().iter().map(Act::line).collect();
    assert_eq!(lines.len(), 5, "{lines:#?}");
    assert_eq!(lines[0], format!("GET {}/redfish/v1/Systems/rack1 → PowerState On", s.url));
    assert_eq!(lines[1], format!("POST {}/redfish/v1/Systems/rack1/Actions/ComputerSystem.Reset {{\"ResetType\":\"ForceOff\"}} → accepted", s.url));
    assert!(lines[2].ends_with("→ PowerState PoweringOff") && lines[3].ends_with("→ PowerState PoweringOff"), "{lines:#?}");
    assert!(lines[4].ends_with("→ PowerState Off"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_already_off_is_proven_by_its_read_and_nothing_is_sent() {
    let s = start(fixtures().join("ao-rackmount1"), Behaviour::default()).await;
    s.set_power(RACK, "Off");
    let mut c = client(&s);
    let (acts, mut audit) = journal();
    let proof = power::power_off(&mut c, Which::Only, &fast(), &mut audit).await.unwrap();
    assert!(proof.off() && proof.resets.is_empty());
    assert!(s.posts().is_empty());
    assert_eq!(acts.lock().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dry_run_reads_and_says_what_would_be_sent() {
    let s = start(fixtures().join("ao-rackmount1"), Behaviour::default()).await;
    let mut c = client(&s);
    let (acts, mut audit) = journal();
    let how = PowerOff { dry_run: true, graceful: Some(Duration::from_secs(30)), ..fast() };
    let proof = power::power_off(&mut c, Which::Only, &how, &mut audit).await.unwrap();
    assert!(proof.dry_run && !proof.off(), "a dry run of a host that is on proves nothing");
    assert_eq!(proof.resets, vec![ResetType::GracefulShutdown, ResetType::ForceOff]);
    assert!(s.posts().is_empty(), "nothing is posted: {:?}", s.posts());
    let would: Vec<String> = acts.lock().unwrap().iter().filter(|a| a.dry_run).map(Act::line).collect();
    assert_eq!(would.len(), 2);
    assert!(would[1].starts_with("would POST ") && would[1].ends_with("{\"ResetType\":\"ForceOff\"} → not sent (dry run)"), "{would:#?}");
    // the host is still on
    assert_eq!(power::power_state(&mut c, "/redfish/v1/Systems/rack1", &mut power::no_audit).await.unwrap(), PowerState::On);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_that_stays_on_is_not_proven_off() {
    let s = start(fixtures().join("ao-rackmount1"), Behaviour { stuck_on: true, ..Behaviour::default() }).await;
    let mut c = client(&s);
    let how = PowerOff { confirm: Duration::from_millis(200), ..fast() };
    let e = power::power_off(&mut c, Which::Only, &how, &mut power::no_audit).await.unwrap_err();
    assert!(e.contains("not off") && e.contains("ForceOff") && e.contains("its power state is On"), "{e}");
    // a state between is no proof either
    s.set_power(RACK, "PoweringOff");
    let e = power::power_off(&mut c, Which::Only, &how, &mut power::no_audit).await.unwrap_err();
    assert!(e.contains("its power state is PoweringOff"), "{e}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_graceful_way_first_and_the_forced_one_when_the_host_does_not_follow() {
    let s = start(fixtures().join("ao-rackmount1"), Behaviour::default()).await;
    let how = PowerOff { graceful: Some(Duration::from_millis(300)), ..fast() };
    let proof = power::power_off(&mut client(&s), Which::Only, &how, &mut power::no_audit).await.unwrap();
    assert!(proof.off());
    assert_eq!(proof.resets, vec![ResetType::GracefulShutdown]);

    let s = start(fixtures().join("ao-rackmount1"), Behaviour { graceful_ignored: true, ..Behaviour::default() }).await;
    let proof = power::power_off(&mut client(&s), Which::Only, &how, &mut power::no_audit).await.unwrap();
    assert!(proof.off());
    assert_eq!(proof.resets, vec![ResetType::GracefulShutdown, ResetType::ForceOff]);
    assert_eq!(s.posts().len(), 2);
}

/// A long grace period asks more often than a walk may: the forced
/// switch-off after it is still sent.
#[tokio::test(flavor = "multi_thread")]
async fn asking_until_the_time_is_over_does_not_spend_the_budget() {
    let s = start(fixtures().join("ao-rackmount1"), Behaviour { graceful_ignored: true, ..Behaviour::default() }).await;
    let mut c = client(&s);
    c.max_requests = 20;
    let how = PowerOff { graceful: Some(Duration::from_millis(600)), ..fast() };
    let proof = power::power_off(&mut c, Which::Only, &how, &mut power::no_audit).await.unwrap();
    assert!(proof.off());
    assert!(s.calls().len() > 20, "the test asked too seldom to show it");
}

#[tokio::test(flavor = "multi_thread")]
async fn of_an_enclosures_blades_only_the_named_one_is_switched() {
    let s = start(fixtures().join("ao-enclosure2"), Behaviour::default()).await;
    let mut c = client(&s);
    // the service manages two systems: none is "the" system
    let e = power::power_off(&mut c, Which::Only, &fast(), &mut power::no_audit).await.unwrap_err();
    assert!(e.contains("2 systems") && e.contains("blade1, blade2"), "{e}");
    // another UUID than any it manages: nothing is sent
    let e = power::power_off(&mut c, Which::Uuid("aa000000-0000-4000-8000-00000000ffff"), &fast(), &mut power::no_audit).await.unwrap_err();
    assert!(e.contains("no system with the UUID"), "{e}");
    assert!(s.posts().is_empty());
    // by its UUID, whatever the case
    let proof = power::power_off(&mut c, Which::Uuid("AA000000-0000-4000-8000-000000000001"), &fast(), &mut power::no_audit).await.unwrap();
    assert!(proof.off());
    assert_eq!(proof.system.id, "blade1");
    assert_eq!(s.posts(), vec!["POST /redfish/v1/Systems/blade1/Actions/ComputerSystem.Reset {\"ResetType\":\"ForceOff\"}".to_string()]);
    // by its id; blade2 offers no reset: refused before anything is sent
    let b2 = power::system(&mut c, Which::Id("blade2"), &mut power::no_audit).await.unwrap();
    assert_eq!(b2.power, PowerState::Off);
    let e = power::reset(&mut c, &b2, ResetType::On, false, &mut power::no_audit).await.unwrap_err();
    assert!(e.contains("offers no reset"), "{e}");
    assert_eq!(s.posts().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reset_the_service_does_not_list_is_refused_and_a_listed_one_is_sent() {
    let s = start(fixtures().join("ao-rackmount1"), Behaviour::default()).await;
    let mut c = client(&s);
    let sys = power::system(&mut c, Which::Only, &mut power::no_audit).await.unwrap();
    assert!(sys.reset_allowed.contains(&"ForceOff".to_string()));
    let e = power::reset(&mut c, &sys, ResetType::PowerCycle, false, &mut power::no_audit).await.unwrap_err();
    assert!(e.contains("does not accept the reset PowerCycle"), "{e}");
    assert!(s.posts().is_empty());
    power::reset(&mut c, &sys, ResetType::ForceRestart, false, &mut power::no_audit).await.unwrap();
    assert_eq!(s.posts(), vec![format!("{RESET} {{\"ResetType\":\"ForceRestart\"}}")]);
}

#[tokio::test(flavor = "multi_thread")]
async fn refused_credentials_switch_nothing() {
    // admin:secret
    let s = start(fixtures().join("ao-rackmount1"), Behaviour { auth: Some("YWRtaW46c2VjcmV0"), ..Behaviour::default() }).await;
    let with = |user: &str, pw: &str| Client::new(base_url(&s.url).unwrap(), Some(Credentials::new(user, pw)), None, Duration::from_secs(5)).unwrap();
    let e = power::power_off(&mut with("admin", "wrong"), Which::Only, &fast(), &mut power::no_audit).await.unwrap_err();
    assert!(e.contains("refused the credentials"), "{e}");
    assert!(!e.contains("wrong"), "the password is in no message: {e}");
    assert!(s.posts().is_empty());
    assert!(power::power_off(&mut with("admin", "secret"), Which::Only, &fast(), &mut power::no_audit).await.unwrap().off());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unreachable_bmc_proves_nothing() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    drop(l);
    let mut c = Client::new(base_url(&url).unwrap(), None, None, Duration::from_secs(2)).unwrap();
    let e = power::power_off(&mut c, Which::Only, &fast(), &mut power::no_audit).await.unwrap_err();
    assert!(e.contains("unreachable"), "{e}");
}

// ── the certificate ─────────────────────────────────────────────────────

#[tokio::test(flavor = "multi_thread")]
async fn a_bmcs_own_certificate_is_trusted_by_its_fingerprint_or_its_ca_and_by_nothing_else() {
    let (ca_pem, chain, key) = support::certificates();
    let pin = Fingerprint::of_der(&chain[0]);
    let s = start(fixtures().join("ao-rackmount1"), Behaviour { tls: Some((chain, key)), ..Behaviour::default() }).await;
    assert!(s.url.starts_with("https://127.0.0.1:"));
    let with = |t: &Trust| Client::with_trust(base_url(&s.url).unwrap(), Some(Credentials::new("admin", "secret")), t, Duration::from_secs(5)).unwrap();

    // no trust named: the web PKI roots do not know the certificate — nothing is sent, not even the request
    let e = power::system(&mut with(&Trust::WebPki), Which::Only, &mut power::no_audit).await.unwrap_err();
    assert!(e.contains("its certificate is not trusted"), "{e}");
    assert!(s.calls().is_empty(), "no request reaches a service that is not trusted: {:?}", s.calls());

    // another fingerprint than the pinned one: refused, and the message names both
    let other = Fingerprint([7u8; 32]);
    let e = power::system(&mut with(&Trust::Pinned(other)), Which::Only, &mut power::no_audit).await.unwrap_err();
    assert!(e.contains("its certificate is not trusted") && e.contains(&pin.to_string()) && e.contains(&other.to_string()), "{e}");
    assert!(s.calls().is_empty());

    // what the service presents can be read without trusting it
    let seen = prvd_lib_bmc_redfish::pin::presented(&base_url(&s.url).unwrap(), Duration::from_secs(5)).await.unwrap();
    assert_eq!(seen, pin);
    assert!(s.calls().is_empty(), "reading the fingerprint sends no request");

    // the pinned certificate: trusted, the host is switched off
    let proof = power::power_off(&mut with(&Trust::Pinned(pin)), Which::Only, &fast(), &mut power::no_audit).await.unwrap();
    assert!(proof.off());

    // the CA that signed it, from its file
    let d = support::scratch("tls");
    let ca = d.join("ca.pem");
    std::fs::write(&ca, ca_pem).unwrap();
    let sys = power::system(&mut with(&Trust::CaFile(ca.clone())), Which::Only, &mut power::no_audit).await.unwrap();
    assert_eq!(sys.power, PowerState::Off);
    // a BMC's own certificate (self-signed): its file as the CA file is the certificate pinned
    let own_key = rcgen::KeyPair::generate().unwrap();
    let own = rcgen::CertificateParams::new(vec!["bmc-as-shipped".to_string()]).unwrap().self_signed(&own_key).unwrap();
    let s2 = start(fixtures().join("ao-rackmount1"), Behaviour { tls: Some((vec![own.der().to_vec()], own_key.serialize_der())), ..Behaviour::default() }).await;
    let own_file = d.join("bmc-own.pem");
    std::fs::write(&own_file, own.pem()).unwrap();
    let mut c2 = Client::with_trust(base_url(&s2.url).unwrap(), None, &Trust::CaFile(own_file), Duration::from_secs(5)).unwrap();
    assert_eq!(power::system(&mut c2, Which::Only, &mut power::no_audit).await.unwrap().power, PowerState::On);
    // … and the site's CA does not make it trusted
    let mut c3 = Client::with_trust(base_url(&s2.url).unwrap(), None, &Trust::CaFile(d.join("ca.pem")), Duration::from_secs(5)).unwrap();
    assert!(power::system(&mut c3, Which::Only, &mut power::no_audit).await.unwrap_err().contains("its certificate is not trusted"));
    // a CA file that is not there, or holds no certificate, is said before anything is sent
    std::fs::write(d.join("empty.pem"), "no certificate\n").unwrap();
    let e = Client::with_trust(base_url(&s.url).unwrap(), None, &Trust::CaFile(d.join("empty.pem")), Duration::from_secs(5)).err().unwrap();
    assert!(e.contains("holds no certificate"), "{e}");
    let e = Client::with_trust(base_url(&s.url).unwrap(), None, &Trust::CaFile(d.join("none.pem")), Duration::from_secs(5)).err().unwrap();
    assert!(e.contains("none.pem"), "{e}");
}

// ── without an async runtime ────────────────────────────────────────────

#[test]
fn the_blocking_bmc_switches_a_host_off_from_a_plain_thread() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(start(fixtures().join("ao-rackmount1"), Behaviour { off_after_reads: 1, ..Behaviour::default() }));
    let mut bmc = power::blocking::Bmc::connect(&s.url, None, &Trust::WebPki, Duration::from_secs(5)).unwrap();
    assert_eq!(bmc.endpoint(), s.url);
    let sys = bmc.system(Which::Only, &mut power::no_audit).unwrap();
    assert_eq!(sys.power, PowerState::On);
    let mut lines = Vec::new();
    let proof = bmc.power_off(Which::Uuid(&sys.uuid), &fast(), &mut |a: &Act| lines.push(a.line())).unwrap();
    assert!(proof.off());
    assert_eq!(bmc.power_state(&sys.uri, &mut power::no_audit).unwrap(), PowerState::Off);
    assert!(lines.iter().any(|l| l.contains("ForceOff") && l.ends_with("→ accepted")), "{lines:#?}");
    // plain http is for the loopback only: a BMC elsewhere is spoken to over https
    assert!(power::blocking::Bmc::connect("http://10.1.2.3", None, &Trust::WebPki, Duration::from_secs(1)).err().unwrap().contains("loopback"));
}
