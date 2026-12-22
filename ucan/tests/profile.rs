//! Reference signatures from ucan-wg/spec at 8072f3f23f451eaa1271269fe763aebcf294f4db.
//! fixtures/1.0.0/{delegation,invocation}.json, first valid example of each.

use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::{Signature, VerifyingKey};
use ipld_core::ipld::Ipld;
use ucan::envelope::profile::{verify_with, ProfileError};

const HEADER: &[u8] = &[0x34, 1, 0xed, 1, 0xed, 1, 0x13, 0x71];
const DLG: &str = "ucan/dlg@1.0.0";
const INV: &str = "ucan/inv@1.0.0";
const DELEGATION: &str = "glhAjm4YpBUWgEVmBWSotkY7bjWxj9AJLs9NfQykfoF2LhKZ76lQH0B720Qq0/YxNu+dKuQLEzlfJvmYRnZGgI7dA6JhaEg0Ae0B7QETcW51Y2FuL2RsZ0AxLjAuMKdjYXVkeDhkaWQ6a2V5Ono2TWttSmNlVm9RU0hzNDVjUmVFWG9MdFdtMXdvc0NHOFJMeGZLd2h4b3F6b1RrQ2NjbWRoL2FjY291bnRjZXhwGmiCDLFjaXNzeDhkaWQ6a2V5Ono2TWttVDlqNmZWWnF6WFY4dTJ3VlZTdTQ5Z1lTUllHU1FuZHVXWEY2Zm9BSnJxemNwb2yAY3N1Yng4ZGlkOmtleTp6Nk1rbVQ5ajZmVlpxelhWOHUyd1ZWU3U0OWdZU1JZR1NRbmR1V1hGNmZvQUpycXplbm9uY2VMJ20r9pHkJ/yoNirD";
const INVOCATION: &str = "glhAQBGy4HrVn9/k+4tsJleY1xinlSodVMlDFXr7xOzq2djenLPKuc04CedEyOXMb2IwmC68K/hPuCRdJ4QLAkjlB6JhaEg0Ae0B7QETcW51Y2FuL2ludkAxLjAuMKhjY21kaS9tc2cvc2VuZGNleHD2Y2lhdBpo9XuAY2lzc3g4ZGlkOmtleTp6Nk1rZ0d5a045QVJORmpFem93VnE0bUxQMmtMNE5zeUFhREdYZUpGUTVxRTFiZmdjcHJmgGNzdWJ4OGRpZDprZXk6ejZNa2dHeWtOOUFSTkZqRXpvd1ZxNG1MUDJrTDROc3lBYURHWGVKRlE1cUUxYmZnZGFyZ3OgZW5vbmNlUAECAwQBAgMEAQIDBAECAwQ=";

fn verify(sig: &[u8], body: &[u8], payload: &Ipld) -> Result<(), Box<dyn std::error::Error>> {
    let Ipld::Map(fields) = payload else {
        return Err("missing claims".into());
    };
    let Some(Ipld::String(issuer)) = fields.get("iss") else {
        return Err("missing issuer".into());
    };
    let bytes =
        bs58::decode(issuer.strip_prefix("did:key:z").ok_or("expected DID key")?).into_vec()?;
    let key = bytes
        .strip_prefix(&[0xed, 1])
        .ok_or("expected Ed25519 key")?;
    VerifyingKey::from_bytes(key.try_into()?)?.verify_strict(body, &Signature::from_slice(sig)?)?;
    Ok(())
}

#[test]
fn verifies_wg_envelopes_and_propagates_signature_failure() -> Result<(), Box<dyn std::error::Error>>
{
    for (tag, encoded) in [(DLG, DELEGATION), (INV, INVOCATION)] {
        let mut raw = STANDARD.decode(encoded)?;
        verify_with(&raw, tag, HEADER, verify)?;
        // A two-item list followed by a 64-byte byte string.
        *raw.get_mut(3).ok_or("missing signature")? ^= 1;
        assert!(matches!(
            verify_with(&raw, tag, HEADER, verify),
            Err(ProfileError::Verification(_))
        ));
    }
    Ok(())
}

#[test]
fn rejects_wrong_profile_and_framing_before_dispatch() -> Result<(), base64::DecodeError> {
    let raw = STANDARD.decode(DELEGATION)?;
    let noncanonical = [vec![0x98, 2], raw.iter().skip(1).copied().collect()].concat();
    let mut trailing = raw.clone();
    trailing.push(0);
    for (input, tag, header) in [
        (&raw, INV, HEADER),
        (&raw, DLG, &[1][..]),
        (&raw, "ucan/dlg@0.9.0", HEADER),
        (&noncanonical, DLG, HEADER),
        (&trailing, DLG, HEADER),
    ] {
        let mut called = false;
        let result = verify_with(input, tag, header, |_, _, _| {
            called = true;
            Ok::<(), ()>(())
        });
        assert!(matches!(result, Err(ProfileError::InvalidEnvelope)));
        assert!(!called);
    }
    Ok(())
}
