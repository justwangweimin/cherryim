use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const ENVELOPE_VERSION: u8 = 1;
pub const ENVELOPE_ALG: &str = "X3DH-HKDF-SHA256-AES256GCM";

#[derive(Debug, Error)]
pub enum E2eeError {
    #[error("invalid envelope: {0}")]
    InvalidEnvelope(String),
    #[error("crypto error: {0}")]
    Crypto(String),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

/// 兼容 Jackson 将 Long 序列化为字符串的情况。
fn de_opt_i64_flexible<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Flex {
        Num(i64),
        Str(String),
    }
    match Option::<Flex>::deserialize(deserializer)? {
        Some(Flex::Num(n)) => Ok(Some(n)),
        Some(Flex::Str(s)) => s.parse::<i64>().map(Some).map_err(serde::de::Error::custom),
        None => Ok(None),
    }
}

/// 单聊 E2EE 密文信封。服务端仅可看到该结构，不含任何明文正文。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct E2eeEnvelope {
    pub v: u8,
    pub alg: String,
    pub sender_ik: String,
    pub ek: String,
    #[serde(default, deserialize_with = "de_opt_i64_flexible")]
    pub opk_id: Option<i64>,
    pub dh_pub: Option<String>,
    pub n: u32,
    pub nonce: String,
    pub ct: String,
}

impl E2eeEnvelope {
    pub fn validate(&self) -> Result<(), E2eeError> {
        if self.v != ENVELOPE_VERSION {
            return Err(E2eeError::InvalidEnvelope(format!(
                "unsupported version {}",
                self.v
            )));
        }
        if self.alg != ENVELOPE_ALG {
            return Err(E2eeError::InvalidEnvelope(format!(
                "unsupported algorithm {}",
                self.alg
            )));
        }
        // sender_ik / ek 仅在会话首条消息（X3DH 建链）时填充，后续消息可为空
        if self.nonce.is_empty() || self.ct.is_empty() {
            return Err(E2eeError::InvalidEnvelope("missing required field".into()));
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

    pub fn is_e2ee_envelope(input: &str) -> bool {
        Self::from_json(input).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::E2eeEnvelope;

    fn sample() -> E2eeEnvelope {
        E2eeEnvelope {
            v: 1,
            alg: "X3DH-HKDF-SHA256-AES256GCM".to_string(),
            sender_ik: "sender-ik".to_string(),
            ek: "ephemeral-key".to_string(),
            opk_id: Some(12345),
            dh_pub: None,
            n: 0,
            nonce: "nonce-base64".to_string(),
            ct: "ciphertext-base64".to_string(),
        }
    }

    #[test]
    fn envelope_json_roundtrip() {
        let env = sample();
        let json = env.to_json().expect("serialize envelope");
        assert!(json.contains("\"v\":1"));
        assert!(json.contains("\"senderIk\":\"sender-ik\""));
        let decoded = E2eeEnvelope::from_json(&json).expect("deserialize envelope");
        assert_eq!(decoded.v, 1);
        assert_eq!(decoded.sender_ik, "sender-ik");
        assert_eq!(decoded.opk_id, Some(12345));
        assert_eq!(decoded.nonce, "nonce-base64");
        assert_eq!(decoded.ct, "ciphertext-base64");
    }

    #[test]
    fn string_opk_id_is_accepted() {
        let json = r#"{"v":1,"alg":"X3DH-HKDF-SHA256-AES256GCM","senderIk":"a","ek":"b","opkId":"12345","dhPub":null,"n":0,"nonce":"c","ct":"d"}"#;
        let env = E2eeEnvelope::from_json(json).expect("string opkId accepted");
        assert_eq!(env.opk_id, Some(12345));
    }

    #[test]
    fn invalid_json_is_rejected() {
        assert!(E2eeEnvelope::from_json("not a json at all").is_err());
        assert!(E2eeEnvelope::from_json("{\"v\":99}").is_err());
    }

    #[test]
    fn detects_only_valid_envelopes() {
        let json = sample().to_json().unwrap();
        assert!(E2eeEnvelope::is_e2ee_envelope(&json));
        assert!(!E2eeEnvelope::is_e2ee_envelope("hello world"));
        assert!(!E2eeEnvelope::is_e2ee_envelope("{\"body\":\"hello\"}"));
    }
}
