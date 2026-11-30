//! THE DIFFERENTIAL TEST of the secret-name move (class `secret-names`):
//! the protocol's own word list (module `legacy`, verbatim) against the
//! fleet's one rule (fndn_prim::secret::is_secret_name) over the corpus
//! `fixtures/secret-names.tsv`; they may differ only by the expected
//! divergences of op/fndn `fixtures/expected-divergences.tsv` (copy
//! `op/prvd lib/protocol secret_like`).

#[allow(dead_code)]
mod legacy {
    pub(super) fn secret_like(k: &str) -> bool {
    let k = k.to_ascii_lowercase().replace('-', "_");
    if ["_file", "_env", "_ref"].iter().any(|s| k.ends_with(s)) {
        return false;
    }
    ["password", "passwd", "secret", "token", "api_key", "apikey", "private_key", "passphrase"]
        .iter()
        .any(|w| k == *w || k.ends_with(&format!("_{w}")))
}
}

#[test]
fn secret_like_old_vs_new() {
    let inputs = fndn_prim::fixtures::names_with(&["host", "user", "point", "operation", "db-password", "pwd", "x509cert", "mysapsso2"]);
    // every difference is a name the protocol's eight words missed and the
    // one rule calls a secret (none the other way: the move only refuses more)
    let wider: Vec<(&str, &str)> = inputs
        .iter()
        .filter(|i| !legacy::secret_like(i) && crate::secret_like(i))
        .map(|i| (i.as_str(), "the protocol's eight words"))
        .collect();
    fndn_prim::fixtures::assert_divergences("secret-names", "op/prvd lib/protocol secret_like", &inputs, legacy::secret_like, crate::secret_like, &wider);
}
