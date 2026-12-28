//! P1 隐私保险箱密码学核心。
//!
//! 与本地私钥封存 (`vault.rs`) 分离：隐私密码独立设置，Argon2id 派生独立 KEK，
//! 服务端仅持有 HKDF 单向派生的 auth_verifier，无法反推 KEK 或解密保险箱记录。

use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::Engine;
use hkdf::Hkdf;
use rand_core::RngCore;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

pub const VAULT_RECORD_VERSION: u8 = 1;
pub const VAULT_STATE_VERSION: u8 = 1;
pub const DEFAULT_ARGON2_MEM_KIB: u32 = 65536; // 64 MiB
pub const DEFAULT_ARGON2_TIME_COST: u32 = 3;
pub const DEFAULT_ARGON2_PARALLELISM: u32 = 1;
pub const DEFAULT_MAX_FAILURES: u32 = 5;
pub const DEFAULT_LOCKOUT_MS: u64 = 60_000;
pub const SECOND_STAGE_FAILURES: u32 = 10;
pub const SECOND_STAGE_LOCKOUT_MS: u64 = 24 * 60 * 60 * 1000;

const AAD_DOMAIN: &[u8] = b"CherryIM-privacy-vault-v1";
const AUTH_INFO_PREFIX: &[u8] = b"CherryIM-privacy-auth-v1";

#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("privacy vault locked, remaining_ms={remaining_ms}")]
    Locked { remaining_ms: u64 },
    #[error("wrong privacy password")]
    WrongPassword,
    #[error("privacy vault is not unlocked")]
    NotUnlocked,
    #[error("crypto error: {0}")]
    Crypto(String),
    #[error("invalid vault record: {0}")]
    InvalidRecord(String),
    #[error("vault state mismatch: {0}")]
    StateMismatch(String),
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Argon2Params {
    pub memory_kib: u32,
    pub time_cost: u32,
    pub parallelism: u32,
}

impl Default for Argon2Params {
    fn default() -> Self {
        Self {
            memory_kib: DEFAULT_ARGON2_MEM_KIB,
            time_cost: DEFAULT_ARGON2_TIME_COST,
            parallelism: DEFAULT_ARGON2_PARALLELISM,
        }
    }
}

/// 保险箱单条密文记录（可存 SQLite / privacy_vault.db）。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct VaultRecord {
    pub v: u8,
    pub uid: String,
    pub record_type: String,
    pub record_id: String,
    pub nonce: String, // base64 12B
    pub ct: String,    // base64 ciphertext || GCM tag
}

/// 可持久化状态（绝不包含 KEK 或明文密码）。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct VaultState {
    pub v: u8,
    pub uid: String,
    pub salt: String, // base64 16B
    pub params: Argon2Params,
    pub auth_verifier: String, // hex 32B, HKDF(KEK, uid)
    pub failures: u32,
    pub locked_until_ms: Option<u64>,
}

/// 隐私保险箱实例：KEK 仅在解锁期间驻留内存，lock() 时零化。
#[derive(Clone, Debug)]
pub struct PrivacyVault {
    uid: String,
    salt: [u8; 16],
    params: Argon2Params,
    kek: Option<Zeroizing<[u8; 32]>>,
    auth_verifier: [u8; 32],
    failures: u32,
    locked_until_ms: Option<u64>,
}

fn derive_kek(
    password: &str,
    salt: &[u8; 16],
    params: &Argon2Params,
) -> Result<Zeroizing<[u8; 32]>, VaultError> {
    if params.memory_kib < 8 || params.time_cost == 0 || params.parallelism == 0 {
        return Err(VaultError::Crypto("invalid argon2 params".into()));
    }
    let argon2_params = Params::new(
        params.memory_kib,
        params.time_cost,
        params.parallelism,
        Some(32),
    )
    .map_err(|e| VaultError::Crypto(format!("argon2 params: {e}")))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon2_params);
    let mut out = Zeroizing::new([0u8; 32]);
    argon2
        .hash_password_into(password.as_bytes(), salt, &mut out[..])
        .map_err(|e| VaultError::Crypto(format!("argon2id: {e}")))?;
    Ok(out)
}

fn derive_auth_verifier(kek: &[u8; 32], uid: &str) -> Result<[u8; 32], VaultError> {
    let hk = Hkdf::<Sha256>::new(None, kek);
    let mut info = Vec::with_capacity(AUTH_INFO_PREFIX.len() + uid.len());
    info.extend_from_slice(AUTH_INFO_PREFIX);
    info.extend_from_slice(uid.as_bytes());
    let mut out = [0u8; 32];
    hk.expand(&info, &mut out)
        .map_err(|e| VaultError::Crypto(format!("hkdf auth verifier: {e}")))?;
    Ok(out)
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn hex_decode(s: &str) -> Result<[u8; 32], VaultError> {
    if s.len() != 64 {
        return Err(VaultError::StateMismatch("auth_verifier length".into()));
    }
    let mut out = [0u8; 32];
    for (i, chunk) in s.as_bytes().chunks_exact(2).enumerate() {
        let hi = (chunk[0] as char)
            .to_digit(16)
            .ok_or_else(|| VaultError::StateMismatch("auth_verifier hex".into()))?;
        let lo = (chunk[1] as char)
            .to_digit(16)
            .ok_or_else(|| VaultError::StateMismatch("auth_verifier hex".into()))?;
        out[i] = ((hi << 4) | lo) as u8;
    }
    Ok(out)
}

fn aad_for(uid: &str, record_type: &str, record_id: &str) -> Vec<u8> {
    let mut aad = Vec::new();
    aad.extend_from_slice(AAD_DOMAIN);
    for part in [uid, record_type, record_id] {
        let b = part.as_bytes();
        aad.extend_from_slice(&(b.len() as u32).to_be_bytes());
        aad.extend_from_slice(b);
    }
    aad
}

fn lockout_for_failures(failures: u32) -> Option<u64> {
    if failures < DEFAULT_MAX_FAILURES {
        return None;
    }
    if failures < SECOND_STAGE_FAILURES {
        return Some(DEFAULT_LOCKOUT_MS);
    }
    let extra = (failures - SECOND_STAGE_FAILURES).min(5);
    Some(SECOND_STAGE_LOCKOUT_MS.saturating_mul(1u64 << extra))
}

impl PrivacyVault {
    /// 首次设置隐私密码，生成独立 salt 与 KEK。
    pub fn new(uid: String, password: &str, params: Argon2Params) -> Result<Self, VaultError> {
        if password.len() < 8 {
            return Err(VaultError::Crypto("privacy password too short".into()));
        }
        let mut salt = [0u8; 16];
        rand_core::OsRng.fill_bytes(&mut salt);
        let kek = derive_kek(password, &salt, &params)?;
        let auth_verifier = derive_auth_verifier(&kek, &uid)?;
        Ok(Self {
            uid,
            salt,
            params,
            // 设置密码后不保持解锁态，必须经 unlock() 显式校验一次
            kek: None,
            auth_verifier,
            failures: 0,
            locked_until_ms: None,
        })
    }

    /// 从持久化状态恢复（解锁态不恢复，内存不保留 KEK）。
    pub fn from_state(state: VaultState) -> Result<Self, VaultError> {
        if state.v != VAULT_STATE_VERSION {
            return Err(VaultError::StateMismatch("version".into()));
        }
        let salt_vec = base64::engine::general_purpose::STANDARD
            .decode(&state.salt)
            .map_err(|e| VaultError::StateMismatch(format!("salt base64: {e}")))?;
        let salt: [u8; 16] = salt_vec
            .try_into()
            .map_err(|_| VaultError::StateMismatch("salt must be 16 bytes".into()))?;
        let auth_verifier = hex_decode(&state.auth_verifier)?;
        Ok(Self {
            uid: state.uid,
            salt,
            params: state.params,
            kek: None,
            auth_verifier,
            failures: state.failures,
            locked_until_ms: state.locked_until_ms,
        })
    }

    pub fn export_state(&self) -> VaultState {
        VaultState {
            v: VAULT_STATE_VERSION,
            uid: self.uid.clone(),
            salt: base64::engine::general_purpose::STANDARD.encode(self.salt),
            params: self.params.clone(),
            auth_verifier: hex_encode(&self.auth_verifier),
            failures: self.failures,
            locked_until_ms: self.locked_until_ms,
        }
    }

    /// 服务端可保存的单向校验值；无法推导 KEK。
    pub fn auth_verifier_hex(&self) -> String {
        hex_encode(&self.auth_verifier)
    }

    pub fn uid(&self) -> &str {
        &self.uid
    }

    pub fn is_unlocked(&self) -> bool {
        self.kek.is_some()
    }

    pub fn failure_count(&self) -> u32 {
        self.failures
    }

    pub fn lock_remaining_ms(&self, now_ms: u64) -> u64 {
        match self.locked_until_ms {
            Some(until) if until > now_ms => until - now_ms,
            _ => 0,
        }
    }

    /// 仅校验密码（不改变解锁态与失败计数），用于验证登录密码无法打开保险箱。
    pub fn verify_password(&self, password: &str) -> bool {
        match derive_kek(password, &self.salt, &self.params) {
            Ok(kek) => match derive_auth_verifier(&kek, &self.uid) {
                Ok(v) => bool::from(v.ct_eq(&self.auth_verifier)),
                Err(_) => false,
            },
            Err(_) => false,
        }
    }

    /// 尝试解锁；连续错误触发指数退避锁定，持久化计数防重启绕过。
    pub fn unlock(&mut self, password: &str, now_ms: u64) -> Result<(), VaultError> {
        if let Some(until) = self.locked_until_ms {
            if until > now_ms {
                return Err(VaultError::Locked {
                    remaining_ms: until - now_ms,
                });
            }
            self.locked_until_ms = None;
        }

        let kek = derive_kek(password, &self.salt, &self.params)?;
        let candidate = derive_auth_verifier(&kek, &self.uid)?;
        if bool::from(candidate.ct_eq(&self.auth_verifier)) {
            self.failures = 0;
            self.locked_until_ms = None;
            self.kek = Some(kek);
            return Ok(());
        }

        self.failures = self.failures.saturating_add(1);
        if let Some(duration) = lockout_for_failures(self.failures) {
            self.locked_until_ms = Some(now_ms.saturating_add(duration));
            return Err(VaultError::Locked {
                remaining_ms: duration,
            });
        }
        Err(VaultError::WrongPassword)
    }

    /// 立即重锁并零化内存 KEK。
    pub fn lock(&mut self) {
        self.kek = None;
    }

    /// 仅供测试构造已解锁副本。
    pub fn clone_with_unlocked(&self, password: &str) -> Result<Self, VaultError> {
        let mut copy = self.clone();
        copy.unlock(password, 0)?;
        Ok(copy)
    }

    /// 仅供测试构造「重启后」无 KEK 副本。
    pub fn clone_for_persist(&self) -> Self {
        let mut copy = self.clone();
        copy.kek = None;
        copy
    }

    fn require_kek(&self) -> Result<&[u8; 32], VaultError> {
        match &self.kek {
            Some(k) => Ok(&**k),
            None => Err(VaultError::NotUnlocked),
        }
    }

    pub fn encrypt_record(
        &self,
        record_type: &str,
        record_id: &str,
        plaintext: &str,
    ) -> Result<VaultRecord, VaultError> {
        let kek = self.require_kek()?;
        let cipher = Aes256Gcm::new_from_slice(kek)
            .map_err(|e| VaultError::Crypto(format!("aes init: {e}")))?;
        let mut nonce = [0u8; 12];
        rand_core::OsRng.fill_bytes(&mut nonce);
        let ct = cipher
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: plaintext.as_bytes(),
                    aad: &aad_for(&self.uid, record_type, record_id),
                },
            )
            .map_err(|e| VaultError::Crypto(format!("aes encrypt: {e}")))?;
        Ok(VaultRecord {
            v: VAULT_RECORD_VERSION,
            uid: self.uid.clone(),
            record_type: record_type.to_string(),
            record_id: record_id.to_string(),
            nonce: base64::engine::general_purpose::STANDARD.encode(nonce),
            ct: base64::engine::general_purpose::STANDARD.encode(ct),
        })
    }

    pub fn decrypt_record(&self, rec: &VaultRecord) -> Result<String, VaultError> {
        let kek = self.require_kek()?;
        if rec.v != VAULT_RECORD_VERSION || rec.uid != self.uid {
            return Err(VaultError::InvalidRecord("version or uid mismatch".into()));
        }
        let nonce = base64::engine::general_purpose::STANDARD
            .decode(&rec.nonce)
            .map_err(|e| VaultError::InvalidRecord(format!("nonce base64: {e}")))?;
        let ct = base64::engine::general_purpose::STANDARD
            .decode(&rec.ct)
            .map_err(|e| VaultError::InvalidRecord(format!("ct base64: {e}")))?;
        let cipher = Aes256Gcm::new_from_slice(kek)
            .map_err(|e| VaultError::Crypto(format!("aes init: {e}")))?;
        let plain = cipher
            .decrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: &ct,
                    aad: &aad_for(&rec.uid, &rec.record_type, &rec.record_id),
                },
            )
            .map_err(|e| VaultError::Crypto(format!("aes decrypt: {e}")))?;
        String::from_utf8(plain).map_err(|e| VaultError::InvalidRecord(format!("utf8: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lockout_schedule_matches_policy() {
        assert_eq!(lockout_for_failures(4), None);
        assert_eq!(lockout_for_failures(5), Some(DEFAULT_LOCKOUT_MS));
        assert_eq!(lockout_for_failures(9), Some(DEFAULT_LOCKOUT_MS));
        assert_eq!(lockout_for_failures(10), Some(SECOND_STAGE_LOCKOUT_MS));
        assert_eq!(lockout_for_failures(11), Some(SECOND_STAGE_LOCKOUT_MS * 2));
    }
}
