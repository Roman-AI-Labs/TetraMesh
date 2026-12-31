//! TLS 1.3 configuration and connection management (Section 10.6).
//!
//! All transport channels (USB and Wi-Fi) use **TLS 1.3 with mutual
//! authentication** via `rustls`. Peers present self-signed certificates that
//! were pinned out-of-band at pairing ([`crate::identity`]); there is no CA
//! infrastructure (Section 36.3). ALPN negotiates the `tmp/1.0` protocol.
//!
//! Because pinned peers are self-signed end-entity certificates (not a CA
//! hierarchy), chain building against a `RootCertStore` is the wrong check. We
//! use custom rustls verifiers that implement the architecture's actual rule
//! (Section 36.4 step 4): the peer's end-entity certificate must match one of
//! the pinned SHA-256 fingerprints exactly. Handshake signature verification
//! still uses rustls' default TLS 1.3 signature check against the presented
//! certificate's public key.

use std::sync::Arc;

use rustls::client::danger::{
    HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier,
};
use rustls::crypto::{
    verify_tls12_signature, verify_tls13_signature, WebPkiSupportedAlgorithms,
};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{
    ClientConfig, DigitallySignedStruct, DistinguishedName, ServerConfig, SignatureScheme,
};

use crate::identity::{certificate_fingerprint, CertFingerprint, TrustStore};

/// TLS configuration for a node (Sections 10.6, 36.3 `TlsConfig`).
pub struct TlsConfig {
    pub server_config: ServerConfig,
    pub client_config: ClientConfig,
    pub certificate_chain: Vec<CertificateDer<'static>>,
    pub private_key: PrivateKeyDer<'static>,
    pub trusted_peers: Vec<CertificateDer<'static>>,
    pub require_mutual_auth: bool,
    pub alpn_protocols: Vec<Vec<u8>>,
}

impl Clone for TlsConfig {
    fn clone(&self) -> Self {
        Self {
            server_config: self.server_config.clone(),
            client_config: self.client_config.clone(),
            certificate_chain: self.certificate_chain.clone(),
            private_key: self.private_key.clone_key(),
            trusted_peers: self.trusted_peers.clone(),
            require_mutual_auth: self.require_mutual_auth,
            alpn_protocols: self.alpn_protocols.clone(),
        }
    }
}

/// TLS connection
pub struct TlsConnection {
    pub stream: tokio_rustls::TlsStream<tokio::net::TcpStream>,
    pub peer_certificate: Option<CertificateDer<'static>>,
}

/// ALPN protocol identifier negotiated for TMP (Section 10.6).
pub const ALPN_TMP: &[u8] = b"tmp/1.0";

#[allow(deprecated)]
fn ring_crypto_provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// Exact-pin server certificate verifier (client side).
#[derive(Debug)]
struct PinnedServerVerifier {
    fingerprints: Vec<CertFingerprint>,
    supported: WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for PinnedServerVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let fp = certificate_fingerprint(end_entity);
        if self.fingerprints.iter().any(|p| p == &fp) {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::UnknownIssuer,
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(message, cert, dss, &self.supported)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(message, cert, dss, &self.supported)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.supported.supported_schemes()
    }
}

/// Exact-pin client certificate verifier (server side). Requires a client
/// certificate and accepts only pinned peer certificates.
#[derive(Debug)]
struct PinnedClientVerifier {
    fingerprints: Vec<CertFingerprint>,
    empty_subjects: Vec<DistinguishedName>,
    supported: WebPkiSupportedAlgorithms,
}

impl ClientCertVerifier for PinnedClientVerifier {
    fn offer_client_auth(&self) -> bool {
        true
    }

    fn client_auth_mandatory(&self) -> bool {
        true
    }

    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &self.empty_subjects
    }

    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> Result<ClientCertVerified, rustls::Error> {
        let fp = certificate_fingerprint(end_entity);
        if self.fingerprints.iter().any(|p| p == &fp) {
            Ok(ClientCertVerified::assertion())
        } else {
            Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::UnknownIssuer,
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(message, cert, dss, &self.supported)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(message, cert, dss, &self.supported)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.supported.supported_schemes()
    }
}

impl TlsConfig {
    /// Build a TLS configuration from this device's identity and the pinned
    /// peer trust store (Section 10.6).
    ///
    /// `certificate_chain` / `private_key` are the local device's certificate
    /// and key ([`crate::identity::DeviceIdentity`]). The `trust_store` holds
    /// the peer certificates pinned at pairing; its fingerprints are the only
    /// certificates accepted on either side of the mutual handshake.
    pub fn new(
        certificate_chain: Vec<CertificateDer<'static>>,
        private_key: PrivateKeyDer<'static>,
        trust_store: &TrustStore,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let trusted_peers: Vec<CertificateDer<'static>> =
            trust_store.certificates().to_vec();
        let fingerprints: Vec<CertFingerprint> = trusted_peers
            .iter()
            .map(certificate_fingerprint)
            .collect();
        let provider = ring_crypto_provider();
        let supported = provider.signature_verification_algorithms;

        let client_verifier = Arc::new(PinnedClientVerifier {
            fingerprints: fingerprints.clone(),
            empty_subjects: Vec::new(),
            supported,
        });
        // Restrict both sides to TLS 1.3 only (Sections 10.6, 36.7).
        let mut server_config = ServerConfig::builder_with_provider(provider.clone())
            .with_protocol_versions(&[&rustls::version::TLS13])?
            .with_client_cert_verifier(client_verifier)
            .with_single_cert(certificate_chain.clone(), private_key.clone_key())?;
        server_config.alpn_protocols = vec![ALPN_TMP.to_vec()];

        let server_verifier = Arc::new(PinnedServerVerifier {
            fingerprints,
            supported,
        });
        let mut client_config = ClientConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13])?
            .dangerous()
            .with_custom_certificate_verifier(server_verifier)
            .with_client_auth_cert(certificate_chain.clone(), private_key.clone_key())?;
        client_config.alpn_protocols = vec![ALPN_TMP.to_vec()];

        Ok(Self {
            server_config,
            client_config,
            certificate_chain,
            private_key,
            trusted_peers,
            require_mutual_auth: true,
            alpn_protocols: vec![ALPN_TMP.to_vec()],
        })
    }

    /// Verify a peer certificate against the pinned peers (Section 36.4 step 4).
    ///
    /// This is an *exact* fingerprint comparison, not CA chain validation: the
    /// peer's end-entity certificate must be one of the pinned certificates.
    pub fn verify_peer_certificate(&self, peer_cert: &CertificateDer<'_>) -> bool {
        let fp = certificate_fingerprint(peer_cert);
        self.trusted_peers
            .iter()
            .any(|cert| certificate_fingerprint(cert) == fp)
    }

    /// The fingerprint of a peer certificate (for logging / UI, Section 36.4).
    pub fn peer_fingerprint(peer_cert: &CertificateDer<'_>) -> CertFingerprint {
        certificate_fingerprint(peer_cert)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::DeviceIdentity;

    #[test]
    fn builds_mutual_auth_config() {
        let local = DeviceIdentity::generate("local").unwrap();
        let peer = DeviceIdentity::generate("peer").unwrap();
        let mut store = TrustStore::new();
        store.pin(peer.certificate.clone());

        let cfg = TlsConfig::new(
            vec![local.certificate.clone()],
            local.private_key.clone_key(),
            &store,
        )
        .expect("build tls config");
        assert!(cfg.require_mutual_auth);
        assert_eq!(cfg.alpn_protocols, vec![ALPN_TMP.to_vec()]);
        assert!(cfg.verify_peer_certificate(&peer.certificate));
    }

    #[test]
    fn rejects_unpinned_peer_certificate() {
        let local = DeviceIdentity::generate("local").unwrap();
        let peer = DeviceIdentity::generate("peer").unwrap();
        let attacker = DeviceIdentity::generate("attacker").unwrap();
        let mut store = TrustStore::new();
        store.pin(peer.certificate.clone());

        let cfg = TlsConfig::new(
            vec![local.certificate.clone()],
            local.private_key.clone_key(),
            &store,
        )
        .unwrap();
        assert!(cfg.verify_peer_certificate(&peer.certificate));
        assert!(!cfg.verify_peer_certificate(&attacker.certificate));
    }
}
