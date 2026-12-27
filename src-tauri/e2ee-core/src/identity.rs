use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use x25519_dalek::{PublicKey, StaticSecret};

use crate::envelope::E2eeError;

const SPK_DOMAIN: &[u8] = b"CherryIM-SPK-v1";

/// 设备身份密钥：X25519 用于 DH，Ed25519 用于签署 Signed PreKey。
#[derive(Clone, Debug)]
pub struct IdentityKeys {
    pub x25519_priv: [u8; 32],
    pub x25519_pub: [u8; 32],
    pub ed25519_priv: [u8; 32],
    pub ed25519_pub: [u8; 32],
}

impl IdentityKeys {
    pub fn generate() -> Self {
        let x = StaticSecret::random_from_rng(OsRng);
        let x_pub = PublicKey::from(&x);
        let mut ed_bytes = [0u8; 32];
        rand_core::RngCore::fill_bytes(&mut OsRng, &mut ed_bytes);
        let ed = SigningKey::from_bytes(&ed_bytes);
        let ed_pub = ed.verifying_key();
        Self {
            x25519_priv: x.to_bytes(),
            x25519_pub: x_pub.to_bytes(),
            ed25519_priv: ed.to_bytes(),
            ed25519_pub: ed_pub.to_bytes(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct SignedPreKey {
    pub id: i64,
    pub priv_key: [u8; 32],
    pub pub_key: [u8; 32],
    pub signature: [u8; 64],
}

pub fn pub_x25519(priv_bytes: &[u8; 32]) -> [u8; 32] {
    PublicKey::from(&StaticSecret::from(*priv_bytes)).to_bytes()
}

pub fn pub_ed25519(priv_bytes: &[u8; 32]) -> [u8; 32] {
    SigningKey::from_bytes(priv_bytes)
        .verifying_key()
        .to_bytes()
}

fn sign_spk(ed25519_priv: &[u8; 32], pub_key: &[u8; 32]) -> [u8; 64] {
    let signing = SigningKey::from_bytes(ed25519_priv);
    let mut msg = SPK_DOMAIN.to_vec();
    msg.extend_from_slice(pub_key);
    signing.sign(&msg).to_bytes()
}

impl SignedPreKey {
    pub fn generate(identity: &IdentityKeys, id: i64) -> Self {
        let x = StaticSecret::random_from_rng(OsRng);
        let pub_key = PublicKey::from(&x).to_bytes();
        Self {
            id,
            priv_key: x.to_bytes(),
            pub_key,
            signature: sign_spk(&identity.ed25519_priv, &pub_key),
        }
    }

    /// 从加密落盘的私钥恢复 SignedPreKey，并重算签名（确定性）。
    pub fn from_priv(identity: &IdentityKeys, id: i64, priv_key: [u8; 32]) -> Self {
        let pub_key = pub_x25519(&priv_key);
        Self {
            id,
            priv_key,
            pub_key,
            signature: sign_spk(&identity.ed25519_priv, &pub_key),
        }
    }
}

pub fn verify_signed_prekey(
    ed25519_pub: &[u8; 32],
    spk_pub: &[u8; 32],
    signature: &[u8; 64],
) -> bool {
    let Ok(vk) = VerifyingKey::from_bytes(ed25519_pub) else {
        return false;
    };
    let mut msg = SPK_DOMAIN.to_vec();
    msg.extend_from_slice(spk_pub);
    vk.verify(&msg, &Signature::from_bytes(signature)).is_ok()
}

#[derive(Clone, Debug)]
pub struct OneTimePreKey {
    pub id: i64,
    pub priv_key: [u8; 32],
    pub pub_key: [u8; 32],
}

pub fn generate_one_time_prekeys(start_id: i64, count: usize) -> Vec<OneTimePreKey> {
    (0..count)
        .map(|i| {
            let x = StaticSecret::random_from_rng(OsRng);
            let pub_key = PublicKey::from(&x).to_bytes();
            OneTimePreKey {
                id: start_id + i as i64,
                priv_key: x.to_bytes(),
                pub_key,
            }
        })
        .collect()
}

/// 只包含公钥，可安全上传到服务端中转。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreKeyBundle {
    pub identity_key: String,
    pub signing_key: String,
    pub signed_prekey_id: i64,
    pub signed_prekey_pub: String,
    pub signed_prekey_sig: String,
    pub one_time_prekey_id: i64,
    pub one_time_prekey_pub: String,
}

impl PreKeyBundle {
    pub fn from_keys(id: &IdentityKeys, spk: &SignedPreKey, opk: &OneTimePreKey) -> Self {
        Self {
            identity_key: B64.encode(id.x25519_pub),
            signing_key: B64.encode(id.ed25519_pub),
            signed_prekey_id: spk.id,
            signed_prekey_pub: B64.encode(spk.pub_key),
            signed_prekey_sig: B64.encode(spk.signature),
            one_time_prekey_id: opk.id,
            one_time_prekey_pub: B64.encode(opk.pub_key),
        }
    }

    pub fn verify_signature(&self) -> bool {
        let Ok(ed_pub) = decode_32(&self.signing_key) else {
            return false;
        };
        let Ok(spk_pub) = decode_32(&self.signed_prekey_pub) else {
            return false;
        };
        let Ok(sig) = decode_64(&self.signed_prekey_sig) else {
            return false;
        };
        verify_signed_prekey(&ed_pub, &spk_pub, &sig)
    }

    pub fn to_json(&self) -> Result<String, E2eeError> {
        Ok(serde_json::to_string(self)?)
    }

    pub fn from_json(input: &str) -> Result<Self, E2eeError> {
        Ok(serde_json::from_str(input)?)
    }
}

pub fn decode_32(s: &str) -> Result<[u8; 32], E2eeError> {
    let bytes = B64
        .decode(s)
        .map_err(|e| E2eeError::InvalidEnvelope(format!("bad base64: {e}")))?;
    let arr: [u8; 32] = bytes
        .try_into()
        .map_err(|_| E2eeError::InvalidEnvelope("expected 32 bytes".into()))?;
    Ok(arr)
}

pub fn decode_64(s: &str) -> Result<[u8; 64], E2eeError> {
    let bytes = B64
        .decode(s)
        .map_err(|e| E2eeError::InvalidEnvelope(format!("bad base64: {e}")))?;
    let arr: [u8; 64] = bytes
        .try_into()
        .map_err(|_| E2eeError::InvalidEnvelope("expected 64 bytes".into()))?;
    Ok(arr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_prekey_signature_verifies() {
        let id = IdentityKeys::generate();
        let spk = SignedPreKey::generate(&id, 1);
        assert!(verify_signed_prekey(
            &id.ed25519_pub,
            &spk.pub_key,
            &spk.signature
        ));
    }

    #[test]
    fn tampered_signature_is_rejected() {
        let id = IdentityKeys::generate();
        let spk = SignedPreKey::generate(&id, 1);
        let mut bad_sig = spk.signature;
        bad_sig[0] ^= 0x01;
        assert!(!verify_signed_prekey(
            &id.ed25519_pub,
            &spk.pub_key,
            &bad_sig
        ));
    }

    #[test]
    fn one_time_prekeys_have_unique_ids_and_keys() {
        let keys = generate_one_time_prekeys(100, 5);
        assert_eq!(keys.len(), 5);
        assert_eq!(keys[0].id, 100);
        assert_eq!(keys[4].id, 104);
        let ids: std::collections::HashSet<i64> = keys.iter().map(|k| k.id).collect();
        let pubs: std::collections::HashSet<[u8; 32]> = keys.iter().map(|k| k.pub_key).collect();
        assert_eq!(ids.len(), 5);
        assert_eq!(pubs.len(), 5);
    }

    #[test]
    fn identity_generation_is_random() {
        let a = IdentityKeys::generate();
        let b = IdentityKeys::generate();
        assert_ne!(a.x25519_priv, b.x25519_priv);
        assert_ne!(a.ed25519_priv, b.ed25519_priv);
    }

    #[test]
    fn public_key_helpers_and_from_priv_restore_identity() {
        let id = IdentityKeys::generate();
        assert_eq!(pub_x25519(&id.x25519_priv), id.x25519_pub);
        assert_eq!(pub_ed25519(&id.ed25519_priv), id.ed25519_pub);
        let spk = SignedPreKey::generate(&id, 55);
        let restored = SignedPreKey::from_priv(&id, spk.id, spk.priv_key);
        assert_eq!(restored.pub_key, spk.pub_key);
        assert_eq!(restored.signature, spk.signature);
    }

    #[test]
    fn prekey_bundle_roundtrip() {
        let id = IdentityKeys::generate();
        let spk = SignedPreKey::generate(&id, 7);
        let opk = generate_one_time_prekeys(500, 1).pop().unwrap();
        let bundle = PreKeyBundle::from_keys(&id, &spk, &opk);
        let json = bundle.to_json().unwrap();
        let decoded = PreKeyBundle::from_json(&json).unwrap();
        assert_eq!(decoded, bundle);
        assert!(decoded.verify_signature());
    }
}
