use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use rand_core::RngCore;

use crate::envelope::E2eeError;

/// 生成 32 字节密码学安全随机数（供主密钥等使用）。
pub fn random_bytes32() -> [u8; 32] {
    let mut b = [0u8; 32];
    rand_core::OsRng.fill_bytes(&mut b);
    b
}

/// 用主密钥加密本地私钥等敏感数据，输出 nonce(12B) || ciphertext+tag。
pub fn seal(master_key: &[u8; 32], plaintext: &[u8]) -> Result<Vec<u8>, E2eeError> {
    let mut nonce = [0u8; 12];
    rand_core::OsRng.fill_bytes(&mut nonce);
    let cipher = Aes256Gcm::new_from_slice(master_key)
        .map_err(|e| E2eeError::Crypto(format!("aes init: {e}")))?;
    let ct = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: plaintext,
                aad: b"CherryIM-local-vault-v1",
            },
        )
        .map_err(|e| E2eeError::Crypto(format!("aes encrypt: {e}")))?;
    let mut out = Vec::with_capacity(12 + ct.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

pub fn open(master_key: &[u8; 32], sealed: &[u8]) -> Result<Vec<u8>, E2eeError> {
    if sealed.len() < 12 + 16 {
        return Err(E2eeError::Crypto("sealed blob too short".into()));
    }
    let cipher = Aes256Gcm::new_from_slice(master_key)
        .map_err(|e| E2eeError::Crypto(format!("aes init: {e}")))?;
    cipher
        .decrypt(
            Nonce::from_slice(&sealed[..12]),
            Payload {
                msg: &sealed[12..],
                aad: b"CherryIM-local-vault-v1",
            },
        )
        .map_err(|e| E2eeError::Crypto(format!("aes decrypt: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_bytes32_is_nonzero_and_distinct() {
        let a = random_bytes32();
        let b = random_bytes32();
        assert_ne!(a, [0u8; 32]);
        assert_ne!(a, b);
    }

    #[test]
    fn seal_then_open_roundtrip() {
        let key = [42u8; 32];
        let plain = b"x25519-private-key-bytes";
        let sealed = seal(&key, plain).unwrap();
        assert_ne!(sealed, plain);
        assert_eq!(open(&key, &sealed).unwrap(), plain);
    }

    #[test]
    fn wrong_key_fails() {
        let sealed = seal(&[1u8; 32], b"secret").unwrap();
        assert!(open(&[2u8; 32], &sealed).is_err());
    }

    #[test]
    fn tampered_or_truncated_fails() {
        let key = [7u8; 32];
        let mut sealed = seal(&key, b"secret").unwrap();
        let last = sealed.len() - 1;
        sealed[last] ^= 0x01;
        assert!(open(&key, &sealed).is_err());
        assert!(open(&key, &sealed[..8]).is_err());
    }
}
