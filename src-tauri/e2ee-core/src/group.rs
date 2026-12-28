//! 群聊 Sender Keys：每个发送者独立持有并分发一条发送链，
//! 群成员变更时服务端推进 epoch，旧成员因拿不到新 epoch 的 chain key 而无法解密新消息。

use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use ed25519_dalek::{SigningKey, VerifyingKey};
use hkdf::Hkdf;
use rand_core::RngCore;
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::envelope::E2eeError;

pub const GROUP_ENVELOPE_VERSION: u8 = 2;
pub const GROUP_ENVELOPE_ALG: &str = "SENDERKEY-HKDF-SHA256-AES256GCM";

const GROUP_MSG_INFO: &[u8] = b"CherryIM-group-msg-key-v2";
const GROUP_CHAIN_INFO: &[u8] = b"CherryIM-group-chain-key-v2";
const GROUP_AAD_PREFIX: &[u8] = b"CherryIM-group-v2";

fn de_i64_flexible<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Flex {
        Num(i64),
        Str(String),
    }
    match Flex::deserialize(deserializer)? {
        Flex::Num(n) => Ok(n),
        Flex::Str(s) => s.parse::<i64>().map_err(serde::de::Error::custom),
    }
}

fn random_bytes(len: usize) -> Vec<u8> {
    let mut b = vec![0u8; len];
    rand_core::OsRng.fill_bytes(&mut b);
    b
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

fn message_key(chain: &[u8; 32], n: u32, sender_uid: &str) -> [u8; 32] {
    let mut ikm = Vec::with_capacity(4 + sender_uid.len());
    ikm.extend_from_slice(&n.to_be_bytes());
    ikm.extend_from_slice(sender_uid.as_bytes());
    let mut key = [0u8; 32];
    expand(chain, &ikm, GROUP_MSG_INFO, &mut key);
    key
}

fn next_chain(chain: &[u8; 32]) -> [u8; 32] {
    let mut next = [0u8; 32];
    expand(chain, b"next", GROUP_CHAIN_INFO, &mut next);
    next
}

fn aad(env: &GroupEnvelope) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(GROUP_AAD_PREFIX);
    for part in [
        env.room_id.as_bytes(),
        env.sender_uid.as_bytes(),
        env.epoch.to_string().as_bytes(),
        env.sender_key_id.as_bytes(),
        env.n.to_string().as_bytes(),
    ] {
        out.extend_from_slice(&(part.len() as u32).to_be_bytes());
        out.extend_from_slice(part);
    }
    out
}

/// 群聊密文信封。服务端仅可见房间、发送者、epoch 与密文，无任何明文与密钥。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupEnvelope {
    pub v: u8,
    pub alg: String,
    pub room_id: String,
    pub sender_uid: String,
    #[serde(deserialize_with = "de_i64_flexible")]
    pub epoch: i64,
    pub sender_key_id: String,
    pub sig_pub: String,
    pub n: u32,
    pub nonce: String,
    pub ct: String,
}

impl GroupEnvelope {
    pub fn validate(&self) -> Result<(), E2eeError> {
        if self.v != GROUP_ENVELOPE_VERSION {
            return Err(E2eeError::InvalidEnvelope(format!(
                "unsupported group envelope version {}",
                self.v
            )));
        }
        if self.alg != GROUP_ENVELOPE_ALG {
            return Err(E2eeError::InvalidEnvelope(format!(
                "unsupported group algorithm {}",
                self.alg
            )));
        }
        if self.epoch < 1
            || self.room_id.is_empty()
            || self.sender_uid.is_empty()
            || self.sender_key_id.is_empty()
            || self.nonce.is_empty()
            || self.ct.is_empty()
        {
            return Err(E2eeError::InvalidEnvelope(
                "missing required group envelope field".into(),
            ));
        }
        Ok(())
    }

    pub fn to_json(&self) -> Result<String, E2eeError> {
        self.validate()?;
        Ok(serde_json::to_string(self)?)
    }

    pub fn from_json(input: &str) -> Result<Self, E2eeError> {
        let env: Self = serde_json::from_str(input)?;
        env.validate()?;
        Ok(env)
    }

    pub fn is_group_envelope(input: &str) -> bool {
        Self::from_json(input).is_ok()
    }
}

/// 经单聊 E2EE 加密后分发给单个群成员的 Sender Key 明文载荷。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupKeyExport {
    pub room_id: String,
    pub epoch: i64,
    pub sender_uid: String,
    pub sender_key_id: String,
    pub chain_key: String,
    pub sig_pub: String,
    pub n: u32,
}

/// 发送者持有的群聊发送链状态（本地加密持久化）；接收者导入 export 后持有同一结构。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupSenderKey {
    room_id: String,
    epoch: i64,
    sender_uid: String,
    sender_key_id: String,
    chain_key: [u8; 32],
    sig_priv: [u8; 32],
    n: u32,
}

impl GroupSenderKey {
    pub fn new(room_id: String, epoch: i64, sender_uid: String) -> Result<Self, E2eeError> {
        if epoch < 1 || room_id.is_empty() || sender_uid.is_empty() {
            return Err(E2eeError::InvalidEnvelope(
                "invalid group sender key parameters".into(),
            ));
        }
        Ok(Self {
            room_id,
            epoch,
            sender_uid,
            sender_key_id: B64.encode(random_bytes(16)),
            chain_key: random_32(),
            sig_priv: random_32(),
            n: 0,
        })
    }

    pub fn export(&self) -> GroupKeyExport {
        let signing = SigningKey::from_bytes(&self.sig_priv);
        GroupKeyExport {
            room_id: self.room_id.clone(),
            epoch: self.epoch,
            sender_uid: self.sender_uid.clone(),
            sender_key_id: self.sender_key_id.clone(),
            chain_key: B64.encode(self.chain_key),
            sig_pub: B64.encode(VerifyingKey::from(&signing).to_bytes()),
            n: self.n,
        }
    }

    pub fn from_export(export: &GroupKeyExport) -> Result<Self, E2eeError> {
        let chain_bytes = B64
            .decode(&export.chain_key)
            .map_err(|e| E2eeError::InvalidEnvelope(format!("bad chain key: {e}")))?;
        let chain_key: [u8; 32] = chain_bytes
            .try_into()
            .map_err(|_| E2eeError::InvalidEnvelope("chain key must be 32 bytes".into()))?;
        // sig_pub 仅用于来源校验与后续扩展；导入后重新以随机签名密钥占位（不用于消息加密）
        let _ = B64
            .decode(&export.sig_pub)
            .map_err(|e| E2eeError::InvalidEnvelope(format!("bad sig pub: {e}")))?;
        Ok(Self {
            room_id: export.room_id.clone(),
            epoch: export.epoch,
            sender_uid: export.sender_uid.clone(),
            sender_key_id: export.sender_key_id.clone(),
            chain_key,
            sig_priv: random_32(),
            n: export.n,
        })
    }

    pub fn to_json(&self) -> Result<String, E2eeError> {
        Ok(serde_json::to_string(self)?)
    }

    pub fn from_json(input: &str) -> Result<Self, E2eeError> {
        Ok(serde_json::from_str(input)?)
    }

    pub fn epoch(&self) -> i64 {
        self.epoch
    }

    pub fn sender_key_id(&self) -> &str {
        &self.sender_key_id
    }

    pub fn sig_pub(&self) -> String {
        let signing = SigningKey::from_bytes(&self.sig_priv);
        B64.encode(VerifyingKey::from(&signing).to_bytes())
    }

    /// 使用当前链密钥加密一条群消息，并返回步进后的状态供调用方持久化。
    /// epoch 绑定由密钥自身保证；调用方发送前应校验 `key.epoch() == 服务端权威 epoch`。
    pub fn encrypt(
        &mut self,
        plaintext: &str,
    ) -> Result<(GroupEnvelope, GroupSenderKey), E2eeError> {
        let nonce_bytes = random_bytes(12);
        let mut env = GroupEnvelope {
            v: GROUP_ENVELOPE_VERSION,
            alg: GROUP_ENVELOPE_ALG.to_string(),
            room_id: self.room_id.clone(),
            sender_uid: self.sender_uid.clone(),
            epoch: self.epoch,
            sender_key_id: self.sender_key_id.clone(),
            sig_pub: self.sig_pub(),
            n: self.n,
            nonce: B64.encode(&nonce_bytes),
            ct: String::new(),
        };
        let key = message_key(&self.chain_key, env.n, &self.sender_uid);
        let cipher = Aes256Gcm::new_from_slice(&key)
            .map_err(|e| E2eeError::Crypto(format!("aes init: {e}")))?;
        let ct = cipher
            .encrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload {
                    msg: plaintext.as_bytes(),
                    aad: &aad(&env),
                },
            )
            .map_err(|e| E2eeError::Crypto(format!("aes encrypt: {e}")))?;
        env.ct = B64.encode(ct);
        env.validate()?;
        self.n += 1;
        self.chain_key = next_chain(&self.chain_key);
        Ok((env, self.clone()))
    }

    /// 严格按序号解密群消息；任何校验失败均不推进本地链状态。
    pub fn decrypt(
        &mut self,
        env: &GroupEnvelope,
        expected_epoch: i64,
    ) -> Result<String, E2eeError> {
        env.validate()?;
        if env.epoch != expected_epoch || env.epoch != self.epoch {
            return Err(E2eeError::InvalidEnvelope(format!(
                "epoch rejected: env {} local {} expected {}",
                env.epoch, self.epoch, expected_epoch
            )));
        }
        if env.room_id != self.room_id
            || env.sender_uid != self.sender_uid
            || env.sender_key_id != self.sender_key_id
        {
            return Err(E2eeError::InvalidEnvelope(
                "group envelope binding mismatch".into(),
            ));
        }
        if env.n != self.n {
            return Err(E2eeError::InvalidEnvelope(format!(
                "group sequence rejected: got {} expected {}",
                env.n, self.n
            )));
        }
        let nonce_bytes = B64
            .decode(&env.nonce)
            .map_err(|e| E2eeError::InvalidEnvelope(format!("bad nonce: {e}")))?;
        let ct = B64
            .decode(&env.ct)
            .map_err(|e| E2eeError::InvalidEnvelope(format!("bad ct: {e}")))?;
        let key = message_key(&self.chain_key, env.n, &self.sender_uid);
        let cipher = Aes256Gcm::new_from_slice(&key)
            .map_err(|e| E2eeError::Crypto(format!("aes init: {e}")))?;
        let plain = cipher
            .decrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload {
                    msg: &ct,
                    aad: &aad(env),
                },
            )
            .map_err(|e| E2eeError::Crypto(format!("aes decrypt: {e}")))?;
        let text = String::from_utf8(plain)
            .map_err(|e| E2eeError::InvalidEnvelope(format!("utf8: {e}")))?;
        self.n += 1;
        self.chain_key = next_chain(&self.chain_key);
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_json_roundtrip() {
        let k = GroupSenderKey::new("r".into(), 1, "u".into()).unwrap();
        let json = k.to_json().unwrap();
        let k2 = GroupSenderKey::from_json(&json).unwrap();
        assert_eq!(k.export(), k2.export());
    }
}
