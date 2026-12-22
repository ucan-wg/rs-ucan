//! Opt-in signature verification for UCAN 1.0.0 envelopes.

use crate::command::Command;
use ipld_core::ipld::Ipld;

/// Distinguish malformed input from a profile-specific verification error.
#[derive(Debug, thiserror::Error)]
pub enum ProfileError<E> {
    /// The encoding, shape, tag or header did not match the selected profile.
    #[error("invalid UCAN envelope or unexpected profile")]
    InvalidEnvelope,
    /// The supplied verifier rejected the signature or payload.
    #[error("profile verification failed: {0}")]
    Verification(E),
}

/// Verify a canonical delegation or invocation with an external signature profile.
///
/// Select the expected tag and complete varsig header from trusted configuration.
/// The callback receives the signature, exact signed DAG-CBOR body (including
/// the header and tag) and its decoded payload. It must check profile-specific
/// fields and bind the issuer to the verifying key. Limit input size before
/// decoding. Success alone does not validate authority, proofs or time bounds.
///
/// # Errors
/// Returns an error for a malformed envelope, a profile mismatch or a rejected
/// signature. There is no fallback to a different verifier.
pub fn verify_with<T, E>(
    raw: &[u8],
    tag: &str,
    header: &[u8],
    verify: impl FnOnce(&[u8], &[u8], &Ipld) -> Result<T, E>,
) -> Result<T, ProfileError<E>> {
    use ProfileError::InvalidEnvelope;
    if header.is_empty() || !matches!(tag, "ucan/dlg@1.0.0" | "ucan/inv@1.0.0") {
        return Err(InvalidEnvelope);
    }
    let token: Ipld = serde_ipld_dagcbor::from_slice(raw).map_err(|_| InvalidEnvelope)?;
    if serde_ipld_dagcbor::to_vec(&token).map_err(|_| InvalidEnvelope)? != raw {
        return Err(InvalidEnvelope);
    }
    let Ipld::List(items) = &token else {
        return Err(InvalidEnvelope);
    };
    let [Ipld::Bytes(signature), body @ Ipld::Map(fields)] = items.as_slice() else {
        return Err(InvalidEnvelope);
    };
    if signature.is_empty()
        || fields.len() != 2
        || !matches!(fields.get("h"), Some(Ipld::Bytes(h)) if h == header)
    {
        return Err(InvalidEnvelope);
    }
    let Some(payload @ Ipld::Map(claims)) = fields.get(tag) else {
        return Err(InvalidEnvelope);
    };
    if !matches!(claims.get("iss"), Some(Ipld::String(s)) if !s.is_empty())
        || !matches!(claims.get("cmd"), Some(Ipld::String(s)) if Command::parse(s).is_ok())
    {
        return Err(InvalidEnvelope);
    }
    let signed = serde_ipld_dagcbor::to_vec(body).map_err(|_| InvalidEnvelope)?;
    verify(signature, &signed, payload).map_err(ProfileError::Verification)
}
