//! THE DIFFERENTIAL TEST of the secret-name move (class `secret-names`):
//! prvd-conn's own word list (module `legacy`, verbatim) against the fleet's
//! one rule (fndn_prim::secret::is_secret_name) over the corpus
//! `fixtures/secret-names.tsv` and prvd's connection fields; they may differ
//! only by the expected divergences of op/fndn
//! `fixtures/expected-divergences.tsv` (copy `op/prvd lib/conn is_secret_like`).

#[allow(dead_code)]
mod legacy {
    fn ref_suffix(k: &str) -> Option<(&str, &'static str)> {
        for s in ["_file", "_env", "_ref"] {
            if let Some(b) = k.strip_suffix(s) {
                if !b.is_empty() {
                    return Some((b, s));
                }
            }
        }
        None
    }
    const SECRET_WORDS: &[&str] = &[
        "password", "passwd", "pwd", "secret", "token", "api_key", "apikey", "secret_key", "private_key",
        "passphrase", "client_secret", "hmac_secret", "x509cert", "mysapsso2",
    ];
    pub(super) fn is_secret_like(key: &str) -> bool {
        let k = key.rsplit('.').next().unwrap_or(key).to_ascii_lowercase().replace('-', "_");
        if ref_suffix(&k).is_some() {
            return false;
        }
        SECRET_WORDS.iter().any(|w| k == *w || k.ends_with(&format!("_{w}")))
    }
}

#[test]
fn is_secret_like_old_vs_new() {
    let inputs = fndn_prim::fixtures::names_with(&[
        "rfc.passwd", "rfc.ashost", "db.password_file", "hmac_secret", "x509cert", "mysapsso2", "client_secret", "user", "url", "conn.password_path",
    ]);
    fndn_prim::fixtures::assert_divergences(
        "secret-names",
        "op/prvd lib/conn is_secret_like",
        &inputs,
        legacy::is_secret_like,
        crate::is_secret_like,
        &[
            ("PGPASSWORD", "PGPASSWORD"),
            ("clientsecret", "clientsecret"),
            ("authtoken", "authtoken"),
            ("access_key", "access_key word"),
            ("AWS_SECRET_ACCESS_KEY", "AWS_SECRET_ACCESS_KEY"),
            ("dbpasswd", "dbpasswd"),
            ("ssh_keypassphrase", "ssh_keypassphrase"),
            ("_password_", "_password_"),
            ("clientSecret", "clientSecret"),
            ("accessToken", "accessToken"),
            ("DB_PASSWORD_PROD", "DB_PASSWORD_PROD"),
        ],
    );
}
