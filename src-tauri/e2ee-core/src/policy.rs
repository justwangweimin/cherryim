//! 策略快照验签（ECDSA P-256 / SHA256withECDSA / ASN.1 DER 签名）。
//!
//! 客户端内置公钥（与服务端 `cherryim.policy.sign-key-pem` 配对的公钥，
//! 或开发环境从服务端下发并通过带外核对的公钥）。验签失败一律 fail-closed。

use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use p256::EncodedPoint;
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{DerSignature, VerifyingKey};
use sha2::{Digest, Sha256};

/// 验证策略快照签名：`version:policyJson` 与服务端签名口径一致。
pub fn verify_policy_snapshot(
    version: u64,
    policy_json: &str,
    signature_b64: &str,
    pubkey_b64: &str,
) -> bool {
    let Ok(sig_bytes) = B64.decode(signature_b64) else {
        return false;
    };
    let Ok(pk_bytes) = B64.decode(pubkey_b64) else {
        return false;
    };
    // 支持未压缩 SEC1(65B)、压缩 SEC1(33B) 与 32B 原始 x 坐标三种公钥编码
    let point = match pk_bytes.len() {
        32 => {
            let mut untagged = Vec::with_capacity(65);
            untagged.push(0x04u8);
            untagged.extend_from_slice(&pk_bytes);
            EncodedPoint::from_bytes(&untagged).expect("65-byte untagged point always valid")
        }
        _ => match EncodedPoint::from_bytes(&pk_bytes) {
            Ok(p) => p,
            Err(_) => return false,
        },
    };
    let Ok(vk) = VerifyingKey::from_encoded_point(&point) else {
        return false;
    };
    let Ok(sig) = DerSignature::from_bytes(&sig_bytes) else {
        return false;
    };
    let mut data = Vec::with_capacity(24 + policy_json.len());
    data.extend_from_slice(version.to_string().as_bytes());
    data.push(b':');
    data.extend_from_slice(policy_json.as_bytes());
    vk.verify(&data, &sig).is_ok()
}

/// 验签公钥指纹（SHA-256 前 8 字节 hex），用于带外核对公钥。
pub fn policy_pubkey_fingerprint(pubkey_b64: &str) -> String {
    let hex = B64
        .decode(pubkey_b64)
        .map(|b| {
            let d = Sha256::digest(&b);
            d[..8]
                .iter()
                .map(|x| format!("{x:02x}"))
                .collect::<String>()
        })
        .unwrap_or_default();
    hex
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::SecretKey;
    use p256::ecdsa::SigningKey;
    use p256::ecdsa::signature::Signer;
    use p256::elliptic_curve::sec1::ToEncodedPoint;

    fn sign(version: u64, json: &str, secret: &SecretKey) -> String {
        let sk = SigningKey::from(secret);
        let mut data = Vec::new();
        data.extend_from_slice(version.to_string().as_bytes());
        data.push(b':');
        data.extend_from_slice(json.as_bytes());
        let sig: p256::ecdsa::Signature = sk.sign(&data);
        B64.encode(sig.to_der().as_bytes())
    }

    #[test]
    fn valid_signature_passes() {
        let secret = SecretKey::from_slice(&[7u8; 32]).unwrap();
        let pub_b64 = B64.encode(secret.public_key().to_encoded_point(false).as_bytes());
        let json = "{\"lifecycle\":{\"defaultMode\":0}}";
        let sig = sign(3, json, &secret);
        assert!(verify_policy_snapshot(3, json, &sig, &pub_b64));
    }

    #[test]
    fn tampered_policy_fails() {
        let secret = SecretKey::from_slice(&[7u8; 32]).unwrap();
        let pub_b64 = B64.encode(secret.public_key().to_encoded_point(false).as_bytes());
        let json = "{\"lifecycle\":{\"defaultMode\":0}}";
        let sig = sign(3, json, &secret);
        let tampered = "{\"lifecycle\":{\"defaultMode\":2}}";
        assert!(!verify_policy_snapshot(3, tampered, &sig, &pub_b64));
    }

    #[test]
    fn version_mismatch_fails() {
        let secret = SecretKey::from_slice(&[7u8; 32]).unwrap();
        let pub_b64 = B64.encode(secret.public_key().to_encoded_point(false).as_bytes());
        let json = "{\"a\":1}";
        let sig = sign(4, json, &secret);
        assert!(!verify_policy_snapshot(5, json, &sig, &pub_b64));
    }

    #[test]
    fn garbage_input_fails_gracefully() {
        assert!(!verify_policy_snapshot(1, "{}", "!!!not-base64!!!", "junk"));
    }

    #[test]
    fn compressed_pubkey_supported() {
        let secret = SecretKey::from_slice(&[9u8; 32]).unwrap();
        let pub_b64 = B64.encode(secret.public_key().to_encoded_point(true).as_bytes());
        let json = "{\"ok\":true}";
        let sig = sign(1, json, &secret);
        assert!(verify_policy_snapshot(1, json, &sig, &pub_b64));
    }
}
