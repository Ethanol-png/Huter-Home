//! Encrypted connections to a router with a self-made certificate.
//!
//! A home router can't have a certificate from a public authority, so there is
//! nothing to check it against the first time. Hüter remembers the certificate
//! from the first contact (best done over a cable, on a router that was just
//! set up) and from then on accepts that one only.

use std::fmt;
use std::sync::{Arc, OnceLock};

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{CertificateError, ClientConfig, DigitallySignedStruct, Error, SignatureScheme};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// SHA-256 of the router's certificate, shown and stored as 64 hex digits.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fingerprint([u8; 32]);

impl Fingerprint {
    pub(crate) fn into_bytes(self) -> [u8; 32] {
        self.0
    }

    fn of(certificate: &CertificateDer<'_>) -> Self {
        Self(Sha256::digest(certificate).into())
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

impl fmt::Debug for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Fingerprint({self})")
    }
}

impl std::str::FromStr for Fingerprint {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut out = [0; 32];
        let digits = text.as_bytes();
        if digits.len() != 64 || !digits.iter().all(u8::is_ascii_hexdigit) {
            return Err("a fingerprint is 64 hex digits");
        }
        for (byte, pair) in out.iter_mut().zip(digits.chunks_exact(2)) {
            let pair = std::str::from_utf8(pair).map_err(|_| "a fingerprint is 64 hex digits")?;
            *byte = u8::from_str_radix(pair, 16).map_err(|_| "a fingerprint is 64 hex digits")?;
        }
        Ok(Self(out))
    }
}

impl Serialize for Fingerprint {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Fingerprint {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
    }
}

/// Accepts one certificate: the known one, or the first one it sees.
///
/// Name and expiry are not checked on purpose. The router's name is an address
/// that every other home uses too, and its clock starts in the past after a
/// power cut. The fingerprint says more than either.
#[derive(Debug)]
pub(crate) struct Pin {
    known: OnceLock<Fingerprint>,
    provider: Arc<CryptoProvider>,
}

impl Pin {
    pub(crate) fn new(known: Option<Fingerprint>) -> Arc<Self> {
        let cell = OnceLock::new();
        if let Some(f) = known {
            let _ = cell.set(f);
        }
        Arc::new(Self {
            known: cell,
            provider: Arc::new(rustls::crypto::aws_lc_rs::default_provider()),
        })
    }

    pub(crate) fn fingerprint(&self) -> Option<Fingerprint> {
        self.known.get().copied()
    }

    pub(crate) fn client_config(self: &Arc<Self>) -> Result<ClientConfig, Error> {
        Ok(ClientConfig::builder_with_provider(self.provider.clone())
            .with_safe_default_protocol_versions()?
            .dangerous()
            .with_custom_certificate_verifier(self.clone())
            .with_no_client_auth())
    }
}

impl ServerCertVerifier for Pin {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        let seen = Fingerprint::of(end_entity);
        if *self.known.get_or_init(|| seen) == seen {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(Error::InvalidCertificate(CertificateError::ApplicationVerificationFailure))
        }
    }

    // The certificate is public, so anybody could show it. These two make the
    // router prove that it has the key that belongs to it.
    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls12_signature(message, cert, dss, &self.provider.signature_verification_algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(message, cert, dss, &self.provider.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(pin: &Pin, certificate: &'static [u8]) -> bool {
        pin.verify_server_cert(
            &CertificateDer::from(certificate),
            &[],
            &ServerName::try_from("192.168.1.1").unwrap(),
            &[],
            UnixTime::now(),
        )
        .is_ok()
    }

    #[test]
    fn a_new_router_is_remembered_and_a_swapped_one_refused() {
        let pin = Pin::new(None);
        assert_eq!(pin.fingerprint(), None);
        assert!(check(&pin, b"router"));
        assert!(check(&pin, b"router"));
        assert!(!check(&pin, b"somebody else"));

        let later = Pin::new(pin.fingerprint());
        assert!(!check(&later, b"somebody else"));
        assert!(check(&later, b"router"));
    }

    #[test]
    fn fingerprints_survive_being_stored() {
        let f = Fingerprint::of(&CertificateDer::from(&b"router"[..]));
        assert_eq!(f.to_string().parse(), Ok(f));
        assert_eq!(
            serde_json::from_str::<Fingerprint>(&serde_json::to_string(&f).unwrap()).unwrap(),
            f
        );
        for bad in ["", "zz", &"g".repeat(64), &"é".repeat(32)] {
            assert!(bad.parse::<Fingerprint>().is_err());
        }
    }
}
