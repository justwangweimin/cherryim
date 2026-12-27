use hkdf::Hkdf;
use sha2::Sha256;
use x25519_dalek::{PublicKey, StaticSecret};

use crate::{
    envelope::E2eeError,
    identity::{PreKeyBundle, decode_32},
};

const X3DH_SALT: &[u8] = b"CherryIM-X3DH-v1-salt";
const X3DH_INFO: &[u8] = b"CherryIM-X3DH-v1-root-key";

fn dh(priv_bytes: &[u8; 32], pub_bytes: &[u8; 32]) -> [u8; 32] {
    StaticSecret::from(*priv_bytes)
        .diffie_hellman(&PublicKey::from(*pub_bytes))
        .to_bytes()
}

fn derive_root(dh1: &[u8; 32], dh2: &[u8; 32], dh3: &[u8; 32], dh4: &[u8; 32]) -> [u8; 32] {
    let mut ikm = Vec::with_capacity(128);
    ikm.extend_from_slice(dh1);
    ikm.extend_from_slice(dh2);
    ikm.extend_from_slice(dh3);
    ikm.extend_from_slice(dh4);
    let hk = Hkdf::<Sha256>::new(Some(X3DH_SALT), &ikm);
    let mut root = [0u8; 32];
    hk.expand(X3DH_INFO, &mut root)
        .expect("32 bytes is valid for HKDF-SHA256");
    root
}

/// 发起方 A：使用自己的身份/临时私钥与 B 的预密钥包派生 root key。
pub fn x3dh_initiator(
    ik_a_priv: &[u8; 32],
    ek_a_priv: &[u8; 32],
    bundle_b: &PreKeyBundle,
) -> Result<[u8; 32], E2eeError> {
    if !bundle_b.verify_signature() {
        return Err(E2eeError::Crypto("invalid signed prekey signature".into()));
    }
    let ik_b = decode_32(&bundle_b.identity_key)?;
    let spk_b = decode_32(&bundle_b.signed_prekey_pub)?;
    let opk_b = decode_32(&bundle_b.one_time_prekey_pub)?;
    let dh1 = dh(ik_a_priv, &spk_b);
    let dh2 = dh(ek_a_priv, &ik_b);
    let dh3 = dh(ek_a_priv, &spk_b);
    let dh4 = dh(ek_a_priv, &opk_b);
    Ok(derive_root(&dh1, &dh2, &dh3, &dh4))
}

/// 响应方 B：使用自己的身份/SignedPreKey/OneTimePreKey 私钥与 A 的公钥派生 root key。
pub fn x3dh_responder(
    ik_b_priv: &[u8; 32],
    spk_b_priv: &[u8; 32],
    opk_b_priv: &[u8; 32],
    ik_a_pub: &[u8; 32],
    ek_a_pub: &[u8; 32],
) -> Result<[u8; 32], E2eeError> {
    let dh1 = dh(spk_b_priv, ik_a_pub);
    let dh2 = dh(ik_b_priv, ek_a_pub);
    let dh3 = dh(spk_b_priv, ek_a_pub);
    let dh4 = dh(opk_b_priv, ek_a_pub);
    Ok(derive_root(&dh1, &dh2, &dh3, &dh4))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::{IdentityKeys, PreKeyBundle, SignedPreKey, generate_one_time_prekeys};

    struct Party {
        id: IdentityKeys,
        spk: SignedPreKey,
        opk: crate::identity::OneTimePreKey,
    }

    fn make_party(seed: u8) -> Party {
        let id = IdentityKeys::generate();
        let mut spk = SignedPreKey::generate(&id, seed as i64);
        // 仅用于让两个 party 的密钥材料不同，身份/签名仍合法
        spk.id = seed as i64;
        let opk = generate_one_time_prekeys(seed as i64 * 1000, 1)
            .pop()
            .unwrap();
        Party { id, spk, opk }
    }

    fn ephemeral() -> [u8; 32] {
        let mut b = [0u8; 32];
        rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut b);
        b
    }

    #[test]
    fn x3dh_agrees_on_root_key() {
        let a = make_party(1);
        let b = make_party(2);
        let ek_a = ephemeral();
        let ek_a_pub =
            x25519_dalek::PublicKey::from(&x25519_dalek::StaticSecret::from(ek_a)).to_bytes();
        let bundle_b = PreKeyBundle::from_keys(&b.id, &b.spk, &b.opk);

        let k1 = x3dh_initiator(&a.id.x25519_priv, &ek_a, &bundle_b).unwrap();
        let k2 = x3dh_responder(
            &b.id.x25519_priv,
            &b.spk.priv_key,
            &b.opk.priv_key,
            &a.id.x25519_pub,
            &ek_a_pub,
        )
        .unwrap();
        assert_eq!(k1, k2);
    }

    #[test]
    fn different_opk_yields_different_key() {
        let a = make_party(1);
        let b = make_party(2);
        let ek_a = ephemeral();
        let ek_a_pub =
            x25519_dalek::PublicKey::from(&x25519_dalek::StaticSecret::from(ek_a)).to_bytes();
        let mut bundle_b = PreKeyBundle::from_keys(&b.id, &b.spk, &b.opk);
        let other_opk = generate_one_time_prekeys(99999, 1).pop().unwrap();
        bundle_b.one_time_prekey_pub = base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            other_opk.pub_key,
        );

        let k1 = x3dh_initiator(&a.id.x25519_priv, &ek_a, &bundle_b).unwrap();
        let k2 = x3dh_responder(
            &b.id.x25519_priv,
            &b.spk.priv_key,
            &b.opk.priv_key,
            &a.id.x25519_pub,
            &ek_a_pub,
        )
        .unwrap();
        assert_ne!(k1, k2);
    }

    #[test]
    fn invalid_signature_bundle_is_rejected() {
        let a = make_party(1);
        let b = make_party(2);
        let mut bundle_b = PreKeyBundle::from_keys(&b.id, &b.spk, &b.opk);
        let mut sig = crate::identity::decode_64(&bundle_b.signed_prekey_sig).unwrap();
        sig[3] ^= 0x80;
        bundle_b.signed_prekey_sig =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, sig);
        assert!(x3dh_initiator(&a.id.x25519_priv, &ephemeral(), &bundle_b).is_err());
    }
}
