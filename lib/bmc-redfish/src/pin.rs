//! A certificate trusted by its fingerprint, and the fingerprint a service
//! presents.
//!
//! A BMC's certificate is often its own: no CA signed it, its name is the
//! factory's, its dates may be past. Accepting any certificate would hand
//! the BMC's password, and the power switch behind it, to whoever answers
//! at its address. So such a certificate is PINNED: the TLS handshake
//! passes only when the certificate the service presents has exactly the
//! SHA-256 fingerprint the configuration names — and the service proves in
//! the handshake that it holds that certificate's key (the signature check
//! stays the TLS library's).

use std::sync::{Arc, Mutex};

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};

use crate::client::Fingerprint;

/// The verifier of a pinned certificate. With no pin and no CA it accepts
/// NO certificate and only keeps the fingerprint presented ([`presented`]).
#[derive(Debug)]
pub struct Pinned {
    /// the certificates trusted as they are
    pins: Vec<Fingerprint>,
    /// the check of a certificate that is none of the pinned ones: its
    /// chain to a CA of the CA file, its name, its dates
    chain: Option<Arc<dyn ServerCertVerifier>>,
    seen: Mutex<Option<Fingerprint>>,
    provider: Arc<CryptoProvider>,
}

impl Pinned {
    pub fn new(pin: Fingerprint) -> Arc<Self> {
        Arc::new(Self { pins: vec![pin], chain: None, seen: Mutex::new(None), provider: provider() })
    }

    /// The trust of a CA FILE: a certificate a CA of the file signed (its
    /// name and its dates checked), or a certificate that IS in the file —
    /// a BMC's own, self-signed one, which no chain check accepts as its
    /// own issuer.
    pub fn ca_file(path: &std::path::Path) -> Result<Arc<Self>, String> {
        use rustls::pki_types::pem::PemObject as _;
        let at = |e: &dyn std::fmt::Display| format!("--ca-file {}: {e}", path.display());
        let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(path).map_err(|e| at(&e))?.collect::<Result<_, _>>().map_err(|e| at(&e))?;
        if certs.is_empty() {
            return Err(at(&"it holds no certificate (PEM)"));
        }
        let mut roots = rustls::RootCertStore::empty();
        let (added, _) = roots.add_parsable_certificates(certs.iter().cloned());
        let chain: Option<Arc<dyn ServerCertVerifier>> = if added == 0 {
            None
        } else {
            Some(rustls::client::WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider()).build().map_err(|e| at(&e))?)
        };
        Ok(Arc::new(Self { pins: certs.iter().map(|c| Fingerprint::of_der(c.as_ref())).collect(), chain, seen: Mutex::new(None), provider: provider() }))
    }

    fn reader() -> Arc<Self> {
        Arc::new(Self { pins: Vec::new(), chain: None, seen: Mutex::new(None), provider: provider() })
    }
}

fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(&self, end_entity: &CertificateDer<'_>, intermediates: &[CertificateDer<'_>], server_name: &ServerName<'_>, ocsp_response: &[u8], now: UnixTime) -> Result<ServerCertVerified, rustls::Error> {
        let got = Fingerprint::of_der(end_entity.as_ref());
        if let Ok(mut s) = self.seen.lock() {
            *s = Some(got);
        }
        if self.pins.contains(&got) {
            return Ok(ServerCertVerified::assertion());
        }
        match (&self.chain, self.pins.first()) {
            (Some(chain), _) => chain.verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now),
            (None, Some(want)) => Err(rustls::Error::General(format!("it presents the certificate {got}, the pinned one is {want}"))),
            (None, None) => Err(rustls::Error::General("its fingerprint was read; nothing is trusted by reading it".into())),
        }
    }

    fn verify_tls12_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.provider.signature_verification_algorithms)
    }

    fn verify_tls13_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.provider.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

/// The TLS configuration of a client that trusts `verifier` alone.
pub fn config(verifier: Arc<Pinned>) -> Result<rustls::ClientConfig, String> {
    Ok(rustls::ClientConfig::builder_with_provider(verifier.provider.clone())
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("redfish client: {e}"))?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth())
}

/// The fingerprint of the certificate the service at `base` presents. A
/// read for a person to compare with what the BMC's own console shows
/// before pinning it: the handshake is ended once the certificate is seen,
/// no request and no credentials are sent, nothing is trusted.
pub async fn presented(base: &url::Url, timeout: std::time::Duration) -> Result<Fingerprint, String> {
    if base.scheme() != "https" {
        return Err(format!("{base}: no https, no certificate"));
    }
    let v = Pinned::reader();
    let http = reqwest::Client::builder()
        .timeout(timeout)
        .connect_timeout(timeout.min(std::time::Duration::from_secs(10)))
        .redirect(reqwest::redirect::Policy::none())
        .use_preconfigured_tls(config(v.clone())?)
        .build()
        .map_err(|e| format!("redfish client: {e}"))?;
    let r = http.get(base.clone()).send().await;
    let seen = v.seen.lock().ok().and_then(|s| *s);
    match (seen, r) {
        (Some(f), _) => Ok(f),
        (None, Err(e)) if e.is_timeout() => Err(format!("{base}: no answer in time")),
        (None, Err(e)) => Err(format!("{base}: no certificate was presented ({e})")),
        (None, Ok(_)) => Err(format!("{base}: no certificate was presented")),
    }
}
