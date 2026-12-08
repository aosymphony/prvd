//! The forms a fingerprint is read in, and the trust a credentials file names.

#[test]
fn a_fingerprint_is_read_in_the_forms_people_paste() {
    use crate::client::{Fingerprint, Trust};
    let hex = "ab".repeat(32);
    let f = Fingerprint::parse(&format!("sha256:{hex}")).unwrap();
    assert_eq!(f, Fingerprint([0xab; 32]));
    assert_eq!(f.to_string(), format!("sha256:{hex}"));
    assert_eq!(Fingerprint::parse(&hex.to_uppercase()).unwrap(), f);
    let colons = vec!["AB"; 32].join(":");
    assert_eq!(Fingerprint::parse(&colons).unwrap(), f);
    // what `openssl x509 -noout -fingerprint -sha256` prints
    assert_eq!(Fingerprint::parse(&format!("sha256 Fingerprint={colons}\n")).unwrap(), f);
    assert!(Fingerprint::parse("sha256:abcd").unwrap_err().contains("no SHA-256 fingerprint"));
    assert!(Fingerprint::parse(&"zz".repeat(32)).is_err());
    assert_eq!(Fingerprint::of_der(b"").to_string(), "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");

    assert_eq!(Trust::from_settings("", "").unwrap(), Trust::WebPki);
    assert_eq!(Trust::from_settings("/etc/ao/site-ca.pem", " ").unwrap(), Trust::CaFile("/etc/ao/site-ca.pem".into()));
    assert_eq!(Trust::from_settings("", &hex).unwrap(), Trust::Pinned(f));
    assert!(Trust::from_settings("/etc/ao/site-ca.pem", &hex).unwrap_err().contains("give one"));
    assert!(Trust::from_settings("", "true").is_err(), "no word switches the check off");
}
