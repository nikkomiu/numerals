//! HTTPS transport over ureq with rustls and the `ring` crypto provider (no system TLS or C
//! toolchain needed).

use crate::api::{ApiError, HttpResponse, Transport};
use std::sync::Arc;
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

pub struct UreqTransport {
    agent: ureq::Agent,
}

impl Default for UreqTransport {
    fn default() -> Self {
        UreqTransport::new()
    }
}

/// An HTTPS agent with Numerals' TLS setup. `timeout` covers a whole request; `None` for long
/// downloads (each read still times out after 30 seconds).
pub fn agent(timeout: Option<Duration>) -> ureq::Agent {
    // `ring` avoids the C toolchain that aws-lc-rs needs on every CI platform. It lacks
    // post-quantum key exchange, which rustls flags as deprecated; classic ECDHE is fine here.
    #[allow(deprecated)]
    let crypto = Arc::new(rustls::crypto::ring::default_provider());
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(timeout)
        .timeout_per_read(Some(Duration::from_secs(30)))
        .user_agent(concat!("Numerals/", env!("CARGO_PKG_VERSION")))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::Rustls)
                .root_certs(RootCerts::WebPki)
                .unversioned_rustls_crypto_provider(crypto)
                .build(),
        )
        .build()
        .new_agent()
}

impl UreqTransport {
    pub fn new() -> Self {
        UreqTransport {
            agent: agent(Some(Duration::from_secs(20))),
        }
    }

    fn finish(
        res: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    ) -> Result<HttpResponse, ApiError> {
        let mut res = res.map_err(|e| ApiError::Network(e.to_string()))?;
        let status = res.status().as_u16();
        let retry_after = res
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse().ok());
        let body = res
            .body_mut()
            .with_config()
            .limit(4 * 1024 * 1024)
            .read_to_string()
            .map_err(|e| ApiError::Network(e.to_string()))?;
        Ok(HttpResponse {
            status,
            body,
            retry_after,
        })
    }
}

impl Transport for UreqTransport {
    fn get(&mut self, url: &str, bearer: &str) -> Result<HttpResponse, ApiError> {
        Self::finish(
            self.agent
                .get(url)
                .header("Accept", "application/json")
                .header("Authorization", &format!("Bearer {bearer}"))
                .call(),
        )
    }

    fn post_json(&mut self, url: &str, body: &str) -> Result<HttpResponse, ApiError> {
        Self::finish(
            self.agent
                .post(url)
                .header("Accept", "application/json")
                .header("Content-Type", "application/json")
                .send(body),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Talks to the real API without credentials; a 401 proves TLS and routing work.
    /// Run with `cargo test -p numerals-hooktheory -- --ignored`.
    #[test]
    #[ignore = "needs network"]
    fn live_tls_handshake() {
        let mut t = UreqTransport::new();
        let r = t
            .get(&format!("{}trends/nodes", crate::api::BASE_URL), "invalid")
            .unwrap();
        assert!(r.status == 401 || r.status == 403, "status {}", r.status);
    }
}
