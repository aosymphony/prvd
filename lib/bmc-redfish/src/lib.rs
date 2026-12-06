//! # prvd-lib-bmc-redfish — a BMC's Redfish service: the client and a server's power
//!
//! The shared client of the provider class `hardware-facility` for a
//! server's baseboard management controller (DMTF DSP0266), linked by the
//! families that speak to one:
//!
//! - [`client`]: the transport — HTTPS with basic authentication, the
//!   credentials a secret reference (`env:NAME`, `file:/path`), a budget of
//!   requests. disc's Redfish discovery reads with it (GET alone).
//! - [`power`]: a system's power state read, a reset action (`ForceOff`,
//!   `GracefulShutdown`, a restart), a power-off proven by the BMC's own
//!   answer; a dry run that reads and sends no reset; every request told to
//!   the caller's audit. What a family's fence calls (vvft's VM and
//!   container failover). A library alone: no command of prvd switches a
//!   server.
//! - [`pin`]: the certificate check of the TLS handshake.
//!
//! The BMC's certificate is always checked ([`client::Trust`]): the web PKI
//! roots, one CA file (a CA, or the BMC's own self-signed certificate), or
//! the certificate's pinned SHA-256 fingerprint. No mode accepts any
//! certificate.
//!
//! Tested against AO's own hand-made mockups (`tests/fixtures`: a rack
//! server, a blade enclosure) served on the loopback with a power state
//! that follows the reset action, over HTTP and over TLS. No test speaks to
//! a real BMC.

#![forbid(unsafe_code)]

pub mod client;
pub mod pin;
pub mod power;

#[cfg(test)]
mod tests;
