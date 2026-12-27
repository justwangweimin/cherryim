use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use hkdf::Hkdf;
use rand_core::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use x25519_dalek::{PublicKey, StaticSecret};

use crate::{
    envelope::{E2eeEnvelope, E2eeError, ENVELOPE_ALG, ENVELOPE_VERSION},
    identity::decode_32,
};

const RATCHET_INFO: &[u8] = b"CherryIM-DH-Ratchet-v1";
const MSG_INFO: &[u8] = b"CherryIM-msg-key-v1";
const CHAIN_INFO: &[u8] = b"CherryIM-chain-key-v1";

fn dh(priv_bytes: &[u8; 32], pub_bytes: &[u8; 32]) -> [u8; 32] {
    StaticSecret::from(*priv_bytes)
        .diffie_hellman(&PublicKey::from(*pub_bytes))
        .to_bytes()
}

fn pub_of(priv_bytes: &[u8; 32]) -> [u8; 32] {
    PublicKey::from(&StaticSecret::from(*priv_bytes)).to_bytes()
}

fn random_32() -> [u8; 32] {
    let mut b = [0u8; 32];
    rand_core::OsRng.fill_bytes(&mut b);
    b
}

fn expand(salt: &[u8; 32], ikm: &[u8], info: &[u8], out: &mut [u8]) {
    Hkdf::<Sha256>::new(Some(salt), ikm)
        .expand(info, out)
        .expect("requested length within HKDF-SHA256 limit");
}

fn derive_chains(root: &[u8; 32], shared: &[u8; 32]) -> ([u8; 32], [u8; 32], [u8; 32]) {
    let mut okm = [0u8; 96];
    expand(root, shared, RATCHET_INFO, &mut okm);
    let mut new_root = [0u8; 32];
    let mut chain_a = [0u8; 32];
    let mut chain_b = [0u8; 32];
    new_root.copy_from_slice(&okm[0..32]);
    chain_a.copy_from_slice(&okm[32..64]);
    chain_b.copy_from_slice(&okm[64..96]);
    (new_root, chain_a, chain_b)
}

fn message_key(chain: &[u8; 32], n: u32) -> [u8; 32] {
    let mut key = [0u8; 32];
    expand(chain, &n.to_be_bytes(), MSG_INFO, &mut key);
    key
}

fn next_chain(chain: &[u8; 32]) -> [u8; 32] {
    let mut next = [0u8; 32];
    expand(chain, b"next", CHAIN_INFO, &mut next);
    next
}

/// 双方身份公钥指纹（6 位数字），用于线下核验防中间人攻击。
pub fn safety_code(ik_a: &[u8; 32], ik_b: &[u8; 32]) -> String {
    let mut pair = [*ik_a, *ik_b];
    pair.sort_unstable();
    let mut hasher = Sha256::new();
    hasher.update(b"CherryIM-safety-code-v1");
    hasher.update(pair[0]);
    hasher.update(pair[1]);
    let digest = hasher.finalize();
    let mut num = 0u64;
    for &b in digest.iter().take(8) {
        num = (num << 8) | b as u64;
    }
    format!("{:06}", num % 1_000_000)
}

/// 单聊 Double Ratchet 状态：每消息链密钥单向步进（前向保密），
/// 通过信封携带的新 DH 公钥触发 DH ratchet（后向保密/重密钥）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RatchetState {
    root_key: [u8; 32],
    send_chain: [u8; 32],
    recv_chain: [u8; 32],
    send_n: u32,
    recv_n: u32,
    dh_send_priv: [u8; 32],
    dh_send_pub: [u8; 32],
    dh_recv_pub: [u8; 32],
    is_initiator: bool,
}

impl RatchetState {
    pub fn new(
        root: [u8; 32],
        own_dh_priv: [u8; 32],
        peer_dh_pub: [u8; 32],
        is_initiator: bool,
    ) -> Self {
        let shared = dh(&own_dh_priv, &peer_dh_pub);
        let (root_key, chain_a, chain_b) = derive_chains(&root, &shared);
        let (send_chain, recv_chain) = if is_initiator {
            (chain_a, chain_b)
        } else {
            (chain_b, chain_a)
        };
        Self {
            root_key,
            send_chain,
            recv_chain,
            send_n: 0,
            recv_n: 0,
            dh_send_priv: own_dh_priv,
            dh_send_pub: pub_of(&own_dh_priv),
            dh_recv_pub: peer_dh_pub,
            is_initiator,
        }
    }

    pub fn to_json(&self) -> Result<String, E2eeError> {
        Ok(serde_json::to_string(self)?)
    }

    pub fn from_json(input: &str) -> Result<Self, E2eeError> {
        Ok(serde_json::from_str(input)?)
    }

    /// 主动轮换本端 DH ratchet 密钥；新公钥随下一条消息信封发出。
    pub fn rotate_dh(&mut self) {
        self.dh_send_priv = random_32();
        self.dh_send_pub = pub_of(&self.dh_send_priv);
        self.rekey_with_peer();
    }

    fn rekey_with_peer(&mut self) {
        let shared = dh(&self.dh_send_priv, &self.dh_recv_pub);
        let (root, chain_a, chain_b) = derive_chains(&self.root_key, &shared);
        self.root_key = root;
        (self.send_chain, self.recv_chain) = if self.is_initiator {
            (chain_a, chain_b)
        } else {
            (chain_b, chain_a)
        };
        self.send_n = 0;
        self.recv_n = 0;
    }

    pub fn encrypt_to_envelope(&mut self, plaintext: &str) -> Result<E2eeEnvelope, E2eeError> {
        let key = message_key(&self.send_chain, self.send_n);
        let mut nonce = [0u8; 12];
        rand_core::OsRng.fill_bytes(&mut nonce);
        let cipher = Aes256Gcm::new_from_slice(&key)
            .map_err(|e| E2eeError::Crypto(format!("aes init: {e}")))?;
        let ct = cipher
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: plaintext.as_bytes(),
                    aad: b"CherryIM-v1",
                },
            )
            .map_err(|e| E2eeError::Crypto(format!("aes encrypt: {e}")))?;
        let n = self.send_n;
        self.send_n = self
            .send_n
            .checked_add(1)
            .ok_or_else(|| E2eeError::Crypto("send chain counter overflow".into()))?;
        self.send_chain = next_chain(&self.send_chain);
        Ok(E2eeEnvelope {
            v: ENVELOPE_VERSION,
            alg: ENVELOPE_ALG.to_string(),
            sender_ik: String::new(),
            ek: String::new(),
            opk_id: None,
            dh_pub: Some(B64.encode(self.dh_send_pub)),
            n,
            nonce: B64.encode(nonce),
            ct: B64.encode(ct),
        })
    }

    pub fn decrypt_from_envelope(&mut self, env: &E2eeEnvelope) -> Result<String, E2eeError> {
        env.validate()?;
        if let Some(dh_pub_str) = &env.dh_pub {
            let peer_pub = decode_32(dh_pub_str)?;
            if peer_pub != self.dh_recv_pub {
                self.dh_recv_pub = peer_pub;
                self.rekey_with_peer();
            }
        }
        if env.n != self.recv_n {
            return Err(E2eeError::Crypto(format!(
                "unexpected message number {}, expected {}",
                env.n, self.recv_n
            )));
        }
        let key = message_key(&self.recv_chain, env.n);
        let nonce_bytes = B64
            .decode(&env.nonce)
            .map_err(|e| E2eeError::InvalidEnvelope(format!("bad nonce base64: {e}")))?;
        let nonce_slice: &[u8; 12] = nonce_bytes
            .as_slice()
            .try_into()
            .map_err(|_| E2eeError::InvalidEnvelope("nonce must be 12 bytes".into()))?;
        let ct = B64
            .decode(&env.ct)
            .map_err(|e| E2eeError::InvalidEnvelope(format!("bad ct base64: {e}")))?;
        let cipher = Aes256Gcm::new_from_slice(&key)
            .map_err(|e| E2eeError::Crypto(format!("aes init: {e}")))?;
        let plain = cipher
            .decrypt(
                Nonce::from_slice(nonce_slice),
                Payload {
                    msg: &ct,
                    aad: b"CherryIM-v1",
                },
            )
            .map_err(|e| E2eeError::Crypto(format!("aes decrypt: {e}")))?;
        self.recv_n = self
            .recv_n
            .checked_add(1)
            .ok_or_else(|| E2eeError::Crypto("recv chain counter overflow".into()))?;
        self.recv_chain = next_chain(&self.recv_chain);
        String::from_utf8(plain).map_err(|e| E2eeError::Crypto(format!("utf8: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::STANDARD as B64;

    fn keypair() -> ([u8; 32], [u8; 32]) {
        let mut b = [0u8; 32];
        rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut b);
        let priv_key = x25519_dalek::StaticSecret::from(b);
        let pub_key = x25519_dalek::PublicKey::from(&priv_key).to_bytes();
        (b, pub_key)
    }

    fn pair(root: [u8; 32]) -> (RatchetState, RatchetState) {
        let (a_priv, a_pub) = keypair();
        let (b_priv, b_pub) = keypair();
        let a = RatchetState::new(root, a_priv, b_pub, true);
        let b = RatchetState::new(root, b_priv, a_pub, false);
        (a, b)
    }

    #[test]
    fn two_parties_exchange_messages_in_both_directions() {
        let root = [7u8; 32];
        let (mut a, mut b) = pair(root);
        for i in 0..3 {
            let msg = format!("A-to-B message #{i}");
            let env = a.encrypt_to_envelope(&msg).unwrap();
            assert_eq!(b.decrypt_from_envelope(&env).unwrap(), msg);
        }
        for i in 0..3 {
            let msg = format!("B-to-A message #{i}");
            let env = b.encrypt_to_envelope(&msg).unwrap();
            assert_eq!(a.decrypt_from_envelope(&env).unwrap(), msg);
        }
    }

    #[test]
    fn tampered_ciphertext_fails_to_decrypt() {
        let (mut a, mut b) = pair([3u8; 32]);
        let mut env = a.encrypt_to_envelope("secret text").unwrap();
        let mut ct = B64.decode(&env.ct).unwrap();
        let last = ct.len() - 1;
        ct[last] ^= 0x01;
        env.ct = B64.encode(ct);
        assert!(b.decrypt_from_envelope(&env).is_err());
    }

    #[test]
    fn replay_same_nonce_or_n_fails() {
        let (mut a, mut b) = pair([9u8; 32]);
        let env = a.encrypt_to_envelope("once only").unwrap();
        assert_eq!(b.decrypt_from_envelope(&env).unwrap(), "once only");
        assert!(b.decrypt_from_envelope(&env).is_err());
    }

    #[test]
    fn ratchet_state_json_roundtrip_preserves_decryption() {
        let (mut a, mut b) = pair([5u8; 32]);
        let first = a.encrypt_to_envelope("before restore").unwrap();
        assert_eq!(b.decrypt_from_envelope(&first).unwrap(), "before restore");
        let json = a.to_json().unwrap();
        let mut restored = RatchetState::from_json(&json).unwrap();
        let second = restored.encrypt_to_envelope("after restore").unwrap();
        assert_eq!(b.decrypt_from_envelope(&second).unwrap(), "after restore");
    }

    #[test]
    fn safety_code_is_symmetric_and_detects_key_change() {
        let ik_a = [1u8; 32];
        let ik_b = [2u8; 32];
        assert_eq!(safety_code(&ik_a, &ik_b), safety_code(&ik_b, &ik_a));
        assert_ne!(safety_code(&ik_a, &ik_b), safety_code(&ik_a, &[3u8; 32]));
        assert_eq!(safety_code(&ik_a, &ik_b).len(), 6);
    }

    #[test]
    fn dh_ratchet_rekeys_both_sides() {
        let (mut a, mut b) = pair([11u8; 32]);
        let first = a.encrypt_to_envelope("before ratchet").unwrap();
        assert_eq!(b.decrypt_from_envelope(&first).unwrap(), "before ratchet");

        a.rotate_dh();
        let after = a.encrypt_to_envelope("after ratchet").unwrap();
        assert_eq!(b.decrypt_from_envelope(&after).unwrap(), "after ratchet");
        let reply = b.encrypt_to_envelope("reply after ratchet").unwrap();
        assert_eq!(
            a.decrypt_from_envelope(&reply).unwrap(),
            "reply after ratchet"
        );
    }
}
