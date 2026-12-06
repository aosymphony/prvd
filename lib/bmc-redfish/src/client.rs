//! The Redfish transport: HTTPS requests to the service's resources, with
//! HTTP basic authentication, the certificate trusted by the web PKI roots,
//! by one CA file alone, or by its own SHA-256 fingerprint ([`Trust`]).
//!
//! - `http://` is accepted for a loopback address only (a mockup on this
//!   host); a BMC is spoken to over HTTPS.
//! - The certificate is ALWAYS checked: there is no mode that accepts any
//!   certificate. A BMC whose certificate the site's CA signed is trusted
//!   by that CA's file; one with a certificate of its own (self-signed) by
//!   that certificate in the CA file or by its pinned fingerprint.
//! - Discovery (disc's Redfish walk) sends nothing but GET: it changes
//!   nothing on the BMC. The only POST of the crate is a reset action of
//!   [`crate::power`].
//! - A client sends at most `max_requests` requests; a service that links
//!   more resources than that is cut, and the cut is a warning of the run.

use serde_json::Value;
use std::time::Duration;

/// The credentials of the service: none (a service that answers
/// anonymously), or a user and a password.
#[derive(Clone, Default)]
pub struct Credentials {
    pub user: String,
    pub password: String,
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Credentials {{ user: {:?}, password: <redacted> }}", self.user)
    }
}

impl Credentials {
    pub fn new(user: impl Into<String>, password: impl Into<String>) -> Self {
        Self { user: user.into(), password: password.into() }
    }
}

/// The SHA-256 fingerprint of a certificate (of its DER form): what
/// `openssl x509 -noout -fingerprint -sha256` prints.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Fingerprint(pub [u8; 32]);

impl Fingerprint {
    /// `sha256:<64 hex digits>`, the digits alone, or the colon-separated
    /// form openssl prints (`AB:CD:…`, with or without `sha256:` or
    /// `SHA256 Fingerprint=` before it).
    pub fn parse(text: &str) -> Result<Self, String> {
        let t = text.trim();
        let t = t.rsplit_once('=').map(|(_, v)| v).unwrap_or(t).trim();
        let t = t.strip_prefix("sha256:").or_else(|| t.strip_prefix("SHA256:")).unwrap_or(t);
        let hex: String = t.chars().filter(|c| *c != ':').collect();
        if hex.len() != 64 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("`{}` is no SHA-256 fingerprint (sha256: and 64 hex digits)", if text.len() > 100 { "…" } else { text.trim() }));
        }
        let mut out = [0u8; 32];
        for (i, b) in out.iter_mut().enumerate() {
            *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).map_err(|e| e.to_string())?;
        }
        Ok(Self(out))
    }

    /// The fingerprint of a certificate in DER form.
    pub fn of_der(der: &[u8]) -> Self {
        use sha2::Digest as _;
        Self(sha2::Sha256::digest(der).into())
    }
}

impl std::fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("sha256:")?;
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

impl std::fmt::Debug for Fingerprint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self}")
    }
}

/// What makes the service's certificate trusted. There is no "any
/// certificate": a BMC whose certificate no CA signed is trusted by that
/// certificate itself — its file as the CA file, or its fingerprint.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Trust {
    /// the web PKI roots
    #[default]
    WebPki,
    /// this CA file alone (PEM): the CA that signed the service's
    /// certificate (the site's CA), or the service's own certificate — one
    /// nobody signed but itself is trusted when it is in the file as it is
    CaFile(std::path::PathBuf),
    /// the certificate with this fingerprint alone, whatever its name, its
    /// issuer and its dates say (a pinned certificate is replaced by
    /// pinning the new one)
    Pinned(Fingerprint),
}

impl Trust {
    /// From the two settings a configuration may carry, each empty = not
    /// set: a CA file and a fingerprint. Both at once are refused (which
    /// one is meant?).
    pub fn from_settings(ca_file: &str, fingerprint: &str) -> Result<Self, String> {
        match (ca_file.trim(), fingerprint.trim()) {
            ("", "") => Ok(Trust::WebPki),
            (ca, "") => Ok(Trust::CaFile(ca.into())),
            ("", fp) => Ok(Trust::Pinned(Fingerprint::parse(fp)?)),
            _ => Err("a CA file and a fingerprint are both named: give one".into()),
        }
    }

    /// In words, for a report.
    pub fn shown(&self) -> String {
        match self {
            Trust::WebPki => "the web PKI roots".into(),
            Trust::CaFile(p) => format!("the CA file {}", p.display()),
            Trust::Pinned(f) => format!("the pinned certificate {f}"),
        }
    }
}

/// Resolve a credentials reference: empty = none; `env:NAME` = the
/// variable NAME holds `user:password`; `file:/path` = the file holds
/// `user:password` and only its owner may read it (mode 0600 or
/// stricter). An inline value is refused: a secret is never written on a
/// command line.
pub fn resolve_credentials(reference: &str) -> Result<Option<Credentials>, String> {
    let r = reference.trim();
    if r.is_empty() {
        return Ok(None);
    }
    // the fleet's one reference grammar and secret file rule (fndn_prim::secret)
    let parsed = fndn_prim::secret::SecretRef::parse(r).map_err(|_| {
        format!(
            "credentials: `{}` is no reference — give env:NAME or file:/path (holding user:password); a secret is never written on the command line",
            if r.len() > 12 { "…" } else { r }
        )
    })?;
    let secret = parsed
        .resolve("disc", "the BMC's Redfish credentials")
        .map_err(|e| format!("credentials {}: {e}", parsed.shown()))?;
    let raw = secret
        .text()
        .ok_or_else(|| format!("credentials {}: the value is not text", parsed.shown()))?
        .to_string();
    let line = raw.lines().next().unwrap_or("").trim().to_string();
    let (user, password) = line
        .split_once(':')
        .ok_or_else(|| format!("credentials {r}: the value is not user:password"))?;
    Ok(Some(Credentials { user: user.to_string(), password: password.to_string() }))
}

/// The base URL of a service: `https://host[:port]` (a bare `host[:port]`
/// means HTTPS); `http://` only for a loopback host. The path is dropped
/// (the service root is always `/redfish/v1`).
pub fn base_url(endpoint: &str) -> Result<url::Url, String> {
    let e = endpoint.trim();
    if e.is_empty() {
        return Err("the endpoint is empty: give the BMC's address (https://host[:port])".into());
    }
    let with_scheme = if e.contains("://") { e.to_string() } else { format!("https://{e}") };
    let mut u = url::Url::parse(&with_scheme).map_err(|err| format!("endpoint {e}: {err}"))?;
    match u.scheme() {
        "https" => {}
        "http" => {
            let loopback = match u.host() {
                Some(url::Host::Ipv4(a)) => a.is_loopback(),
                Some(url::Host::Ipv6(a)) => a.is_loopback(),
                Some(url::Host::Domain(d)) => d == "localhost",
                None => false,
            };
            if !loopback {
                return Err(format!(
                    "endpoint {e}: plain http is accepted for a loopback address only (a mockup on this host); a BMC is read over https"
                ));
            }
        }
        s => return Err(format!("endpoint {e}: the scheme {s} is not http(s)")),
    }
    if !u.username().is_empty() || u.password().is_some() {
        return Err(format!("endpoint {e}: no user in the URL — pass --credentials"));
    }
    u.set_path("");
    u.set_query(None);
    u.set_fragment(None);
    Ok(u)
}

/// One Redfish service.
pub struct Client {
    base: url::Url,
    http: reqwest::Client,
    creds: Option<Credentials>,
    pub max_requests: usize,
    pub requests: usize,
}

impl Client {
    /// A client for the service at `base` (see [`base_url`]); `ca_file`
    /// = trust that CA alone (a BMC's own or the site's CA), else the web
    /// PKI roots.
    pub fn new(base: url::Url, creds: Option<Credentials>, ca_file: Option<&std::path::Path>, timeout: Duration) -> Result<Self, String> {
        let trust = match ca_file {
            Some(p) => Trust::CaFile(p.to_path_buf()),
            None => Trust::WebPki,
        };
        Self::with_trust(base, creds, &trust, timeout)
    }

    /// A client for the service at `base` whose certificate `trust` names.
    pub fn with_trust(base: url::Url, creds: Option<Credentials>, trust: &Trust, timeout: Duration) -> Result<Self, String> {
        // rustls, said by name: with the workspace's other TLS backend
        // linked too, reqwest would take that one (the host's OpenSSL)
        let mut b = reqwest::Client::builder()
            .use_rustls_tls()
            .timeout(timeout)
            .connect_timeout(timeout.min(Duration::from_secs(10)))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("aoex-redfish");
        match trust {
            Trust::WebPki => {}
            Trust::CaFile(p) => b = b.use_preconfigured_tls(crate::pin::config(crate::pin::Pinned::ca_file(p)?)?),
            Trust::Pinned(f) => b = b.use_preconfigured_tls(crate::pin::config(crate::pin::Pinned::new(*f))?),
        }
        let http = b.build().map_err(|e| format!("redfish client: {e}"))?;
        Ok(Self { base, http, creds, max_requests: 500, requests: 0 })
    }

    /// The service's base URL as text (`https://host:port`).
    pub fn endpoint(&self) -> String {
        self.base.as_str().trim_end_matches('/').to_string()
    }

    /// `host[:port]` of the service (the run's source).
    pub fn host_port(&self) -> String {
        let h = self.base.host_str().unwrap_or("").to_string();
        match self.base.port() {
            Some(p) => format!("{h}:{p}"),
            None => h,
        }
    }

    /// GET one resource by its `@odata.id` (a fragment is dropped; an
    /// absolute URI must name this service).
    pub async fn get(&mut self, odata_id: &str) -> Result<Value, String> {
        self.send(reqwest::Method::GET, odata_id, None).await
    }

    /// POST `body` to an action's target (an `@odata.id` of this service).
    /// An answer without a body (204, or an empty 200) is `Null`.
    pub async fn post(&mut self, odata_id: &str, body: &Value) -> Result<Value, String> {
        self.send(reqwest::Method::POST, odata_id, Some(body)).await
    }

    async fn send(&mut self, method: reqwest::Method, odata_id: &str, body: Option<&Value>) -> Result<Value, String> {
        if self.requests >= self.max_requests {
            return Err(format!("request budget of {} spent", self.max_requests));
        }
        let path = odata_id.split('#').next().unwrap_or("");
        let url = self.base.join(path).map_err(|e| format!("{odata_id}: {e}"))?;
        if url.origin() != self.base.origin() {
            return Err(format!("{odata_id}: names another service; not followed"));
        }
        self.requests += 1;
        let mut rq = self.http.request(method, url.clone()).header("Accept", "application/json").header("OData-Version", "4.0");
        if let Some(b) = body {
            let text = serde_json::to_string(b).map_err(|e| format!("{url}: {e}"))?;
            rq = rq.header("Content-Type", "application/json").body(text);
        }
        if let Some(c) = &self.creds {
            rq = rq.basic_auth(&c.user, Some(&c.password));
        }
        let rs = rq.send().await.map_err(|e| {
            if e.is_timeout() {
                format!("{url}: no answer in time")
            } else if let Some(why) = certificate_refusal(&e) {
                format!("{}: its certificate is not trusted ({why})", self.endpoint())
            } else if e.is_connect() {
                format!("{}: unreachable ({})", self.endpoint(), causes(&e))
            } else {
                format!("{url}: {e}")
            }
        })?;
        let status = rs.status();
        if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
            return Err(format!("{url}: the service refused the credentials (HTTP {})", status.as_u16()));
        }
        if !status.is_success() {
            return Err(format!("{url}: HTTP {}", status.as_u16()));
        }
        let bytes = rs.bytes().await.map_err(|e| format!("{url}: {e}"))?;
        if bytes.iter().all(u8::is_ascii_whitespace) {
            return Ok(Value::Null);
        }
        serde_json::from_slice(&bytes).map_err(|e| format!("{url}: not JSON ({e})"))
    }
}

/// An error with what caused it (reqwest names only the outermost).
fn causes(e: &(dyn std::error::Error + 'static)) -> String {
    let mut out = e.to_string();
    let mut at = e.source();
    while let Some(s) = at {
        let t = s.to_string();
        if !out.contains(&t) {
            out.push_str(": ");
            out.push_str(&t);
        }
        at = s.source();
    }
    out
}

/// Why the service's certificate was refused, when that ended the request.
fn certificate_refusal(e: &(dyn std::error::Error + 'static)) -> Option<String> {
    if let Some(r) = e.downcast_ref::<rustls::Error>() {
        return match r {
            rustls::Error::InvalidCertificate(_) => Some(r.to_string()),
            // the pin's own words (pin.rs), without the library's "unexpected error"
            rustls::Error::General(why) => Some(why.clone()),
            _ => None,
        };
    }
    // the TLS layer hands its error up inside an io::Error, whose source()
    // skips it
    if let Some(inner) = e.downcast_ref::<std::io::Error>().and_then(|io| io.get_ref()) {
        if let Some(why) = certificate_refusal(inner) {
            return Some(why);
        }
    }
    e.source().and_then(certificate_refusal)
}
