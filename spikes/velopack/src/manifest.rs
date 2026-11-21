//! Signed Astra update manifest: the only thing the client trusts.
//! Velopack's own feed is filtered down to the artifacts listed here.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Manifest {
    pub version: semver::Version,
    pub channel: String,
    pub artifacts: Vec<Artifact>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Artifact {
    pub kind: String, // "full" | "delta"
    pub file: String,
    pub sha256: String,
    pub size: u64,
}

/// Verifies signature, then refuses anything that is not strictly newer (downgrade/replay protection).
pub fn verify(
    pubkey: &minisign_verify::PublicKey,
    manifest_bytes: &[u8],
    signature: &str,
    current: &semver::Version,
) -> Result<Manifest, String> {
    let sig = minisign_verify::Signature::decode(signature).map_err(|e| format!("bad signature format: {e}"))?;
    pubkey
        .verify(manifest_bytes, &sig, false)
        .map_err(|e| format!("signature invalid: {e}"))?;
    let m: Manifest = serde_json::from_slice(manifest_bytes).map_err(|e| format!("bad manifest json: {e}"))?;
    if m.version <= *current {
        return Err(format!("manifest version {} is not newer than installed {}", m.version, current));
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keypair() -> (minisign::KeyPair, minisign_verify::PublicKey) {
        let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        let pk = minisign_verify::PublicKey::decode(&kp.pk.to_box().unwrap().to_string()).unwrap();
        (kp, pk)
    }

    fn signed(kp: &minisign::KeyPair, version: &str) -> (Vec<u8>, String) {
        let m = Manifest {
            version: version.parse().unwrap(),
            channel: "win".into(),
            artifacts: vec![Artifact { kind: "full".into(), file: "a.nupkg".into(), sha256: "00".into(), size: 1 }],
        };
        let bytes = serde_json::to_vec(&m).unwrap();
        let sig = minisign::sign(Some(&kp.pk), &kp.sk, &bytes[..], None, None).unwrap().to_string();
        (bytes, sig)
    }

    #[test]
    fn accepts_newer_signed_manifest() {
        let (kp, pk) = keypair();
        let (b, s) = signed(&kp, "0.0.2");
        assert_eq!(verify(&pk, &b, &s, &"0.0.1".parse().unwrap()).unwrap().version.to_string(), "0.0.2");
    }

    #[test]
    fn rejects_tampered_bytes() {
        let (kp, pk) = keypair();
        let (mut b, s) = signed(&kp, "0.0.2");
        let last = b.len() - 2;
        b[last] ^= 1;
        assert!(verify(&pk, &b, &s, &"0.0.1".parse().unwrap()).unwrap_err().contains("signature invalid"));
    }

    #[test]
    fn rejects_foreign_key() {
        let (kp, _) = keypair();
        let (_, other_pk) = keypair();
        let (b, s) = signed(&kp, "0.0.2");
        assert!(verify(&other_pk, &b, &s, &"0.0.1".parse().unwrap()).is_err());
    }

    #[test]
    fn rejects_downgrade_and_same_version() {
        let (kp, pk) = keypair();
        for v in ["0.0.1", "0.0.0"] {
            let (b, s) = signed(&kp, v);
            assert!(verify(&pk, &b, &s, &"0.0.1".parse().unwrap()).unwrap_err().contains("not newer"));
        }
    }
}
