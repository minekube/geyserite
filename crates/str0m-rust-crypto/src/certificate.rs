//! Self-signed certificates for DTLS, as `dimpl::certificate` makes them, but with ring instead of aws-lc-rs

use rcgen::{CertificateParams, DistinguishedName, DnType, Error, IsCa, KeyPair, PKCS_ECDSA_P256_SHA256};
use str0m_proto::crypto::dtls::DtlsCert;

pub(super) fn generate_self_signed_certificate() -> Result<DtlsCert, Error> {
    let key_pair = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256)?;

    let mut params = CertificateParams::new(Vec::<String>::new())?;
    let mut distinguished_name = DistinguishedName::new();
    distinguished_name.push(DnType::OrganizationName, "DTLS".to_string());
    distinguished_name.push(DnType::CommonName, "DTLS Peer".to_string());
    params.distinguished_name = distinguished_name;
    params.is_ca = IsCa::NoCa;

    let not_before = time::OffsetDateTime::now_utc();
    params.not_before = not_before;
    params.not_after = not_before + time::Duration::days(365);

    // Serial number: must be unique for Firefox compatibility, not only across all certificates
    // of this process, but also across all certificates of other processes/machines!
    // See: https://github.com/versatica/mediasoup/issues/127#issuecomment-474460153
    // and https://github.com/algesten/str0m/issues/517
    params.serial_number = Some(rand::random::<[u8; 16]>().to_vec().into());

    let certificate = params.self_signed(&key_pair)?;
    Ok(DtlsCert { certificate: certificate.der().to_vec(), private_key: key_pair.serialize_der() })
}
