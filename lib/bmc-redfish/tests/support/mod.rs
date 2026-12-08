//! THE STAND-IN BMC of this crate's tests: a Redfish mockup directory served
//! on the loopback (a resource's body is `<dir>/<path below
//! /redfish/v1>/index.json`, DMTF's mockup layout), over HTTP or TLS.
//!
//! It keeps a
//! POWER STATE per system that follows the `ComputerSystem.Reset` action —
//! at once, after some reads (`PoweringOff` between), or never (a BMC whose
//! host does not go off) — and a list of every request it got.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// How the stand-in behaves.
#[derive(Clone, Default)]
pub struct Behaviour {
    /// base64 of `user:password`: every resource but the service root asks for it
    pub auth: Option<&'static str>,
    /// reads of a system that answer `PoweringOff` after a ForceOff, before `Off`
    pub off_after_reads: usize,
    /// ForceOff is accepted and the host stays on
    pub stuck_on: bool,
    /// GracefulShutdown is accepted and the host stays on (its OS hangs)
    pub graceful_ignored: bool,
    /// serve TLS with this certificate chain and key (DER)
    pub tls: Option<(Vec<Vec<u8>>, Vec<u8>)>,
}

#[derive(Default)]
struct Power {
    state: Option<String>,
    countdown: usize,
}

/// A running stand-in.
pub struct StandIn {
    pub url: String,
    /// `METHOD /path [body]` of every request, in order
    pub calls: Arc<Mutex<Vec<String>>>,
    power: Arc<Mutex<BTreeMap<String, Power>>>,
}

impl StandIn {
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
    pub fn posts(&self) -> Vec<String> {
        self.calls().into_iter().filter(|c| c.starts_with("POST ")).collect()
    }
    /// Set a system's power state by hand (`Systems/rack1`, `Off`).
    pub fn set_power(&self, system: &str, state: &str) {
        self.power.lock().unwrap().insert(system.to_string(), Power { state: Some(state.to_string()), countdown: 0 });
    }
}

/// Serve the mockup `dir` on 127.0.0.1; with `auth` every resource but the
/// service root asks for basic credentials. Returns the base URL.
pub async fn serve(dir: PathBuf, auth: Option<&'static str>) -> String {
    start(dir, Behaviour { auth, ..Behaviour::default() }).await.url
}

pub async fn start(dir: PathBuf, how: Behaviour) -> StandIn {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let power: Arc<Mutex<BTreeMap<String, Power>>> = Arc::new(Mutex::new(BTreeMap::new()));
    let acceptor = how.tls.as_ref().map(|(chain, key)| {
        let chain = chain.iter().map(|c| rustls::pki_types::CertificateDer::from(c.clone())).collect();
        let key = rustls::pki_types::PrivateKeyDer::try_from(key.clone()).unwrap();
        let cfg = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(chain, key)
            .unwrap();
        tokio_rustls::TlsAcceptor::from(Arc::new(cfg))
    });
    let url = format!("{}://{addr}", if acceptor.is_some() { "https" } else { "http" });
    let (c2, p2) = (calls.clone(), power.clone());
    tokio::spawn(async move {
        loop {
            let Ok((s, _)) = l.accept().await else { return };
            let (dir, how, calls, power, acceptor) = (dir.clone(), how.clone(), c2.clone(), p2.clone(), acceptor.clone());
            tokio::spawn(async move {
                match acceptor {
                    Some(a) => {
                        if let Ok(tls) = a.accept(s).await {
                            answer(tls, dir, how, calls, power).await
                        }
                    }
                    None => answer(s, dir, how, calls, power).await,
                }
            });
        }
    });
    StandIn { url, calls, power }
}

async fn answer<S: AsyncRead + AsyncWrite + Unpin>(mut s: S, dir: PathBuf, how: Behaviour, calls: Arc<Mutex<Vec<String>>>, power: Arc<Mutex<BTreeMap<String, Power>>>) {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        match s.read(&mut chunk).await {
            Ok(0) | Err(_) => return,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let length = head.lines().find_map(|h| h.to_ascii_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok())).unwrap_or(0);
    while buf.len() < head_end + length {
        match s.read(&mut chunk).await {
            Ok(0) | Err(_) => return,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    }
    let body_in = String::from_utf8_lossy(&buf[head_end..]).to_string();
    let line = head.lines().next().unwrap_or("");
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("/").split('?').next().unwrap_or("/").to_string();
    calls.lock().unwrap().push(format!("{method} {path} {body_in}").trim().to_string());
    let rel = path.trim_end_matches('/').trim_start_matches("/redfish/v1").trim_start_matches('/').to_string();
    let authorized = match how.auth {
        None => true,
        Some(want) => rel.is_empty() || head.lines().any(|h| h.to_ascii_lowercase().starts_with("authorization:") && h.contains(want)),
    };
    let (status, body) = if !authorized {
        ("401 Unauthorized", "{}".to_string())
    } else if method == "GET" {
        match std::fs::read_to_string(dir.join(&rel).join("index.json")) {
            Ok(b) => ("200 OK", with_power(&rel, b, &power)),
            Err(_) => ("404 Not Found", "{}".to_string()),
        }
    } else if method == "POST" && rel.ends_with("/Actions/ComputerSystem.Reset") {
        let system = rel.trim_end_matches("/Actions/ComputerSystem.Reset").to_string();
        let kind = serde_json::from_str::<serde_json::Value>(&body_in).ok().and_then(|v| v["ResetType"].as_str().map(str::to_string)).unwrap_or_default();
        let mut p = power.lock().unwrap();
        let e = p.entry(system).or_default();
        match kind.as_str() {
            "ForceOff" if how.stuck_on => ("204 No Content", String::new()),
            "ForceOff" => {
                *e = Power { state: Some("Off".into()), countdown: how.off_after_reads };
                ("204 No Content", String::new())
            }
            "GracefulShutdown" if how.graceful_ignored => ("204 No Content", String::new()),
            "GracefulShutdown" => {
                *e = Power { state: Some("Off".into()), countdown: 0 };
                ("204 No Content", String::new())
            }
            "On" | "ForceRestart" | "GracefulRestart" | "PowerCycle" => {
                *e = Power { state: Some("On".into()), countdown: 0 };
                ("204 No Content", String::new())
            }
            _ => ("400 Bad Request", "{}".to_string()),
        }
    } else {
        ("405 Method Not Allowed", "{}".to_string())
    };
    let resp = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    let _ = s.write_all(resp.as_bytes()).await;
    let _ = s.shutdown().await;
}

/// A system's record with the power state the stand-in keeps for it.
fn with_power(rel: &str, body: String, power: &Mutex<BTreeMap<String, Power>>) -> String {
    let mut p = power.lock().unwrap();
    let Some(e) = p.get_mut(rel) else { return body };
    let Some(state) = e.state.clone() else { return body };
    let Ok(mut v) = serde_json::from_str::<serde_json::Value>(&body) else { return body };
    v["PowerState"] = if e.countdown > 0 {
        e.countdown -= 1;
        "PoweringOff".into()
    } else {
        state.into()
    };
    v.to_string()
}

/// A CA and a server certificate it signed for 127.0.0.1 and localhost:
/// `(the CA's PEM, the server's chain in DER, the server's key in DER)`.
pub fn certificates() -> (String, Vec<Vec<u8>>, Vec<u8>) {
    let ca_key = rcgen::KeyPair::generate().unwrap();
    let mut ca = rcgen::CertificateParams::new(Vec::<String>::new()).unwrap();
    ca.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
    ca.distinguished_name.push(rcgen::DnType::CommonName, "the stand-in site CA");
    let ca_cert = ca.self_signed(&ca_key).unwrap();
    let key = rcgen::KeyPair::generate().unwrap();
    let mut leaf = rcgen::CertificateParams::new(vec!["localhost".to_string(), "127.0.0.1".to_string()]).unwrap();
    leaf.distinguished_name.push(rcgen::DnType::CommonName, "the stand-in BMC");
    let cert = leaf.signed_by(&key, &ca_cert, &ca_key).unwrap();
    (ca_cert.pem(), vec![cert.der().to_vec()], key.serialize_der())
}

pub fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("prvd-redfish-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

pub fn fixtures() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}
