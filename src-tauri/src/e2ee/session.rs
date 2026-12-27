use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use e2ee_core::{
    envelope::E2eeEnvelope,
    identity::{PreKeyBundle, decode_32, generate_one_time_prekeys, pub_x25519},
    ratchet::{RatchetState, safety_code},
    vault::{open, random_bytes32, seal},
    x3dh::{x3dh_initiator, x3dh_responder},
};
use sea_orm::{ConnectionTrait, DatabaseConnection, Statement};
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::{
    e2ee::keystore::{self, StoredIdentity},
    im_request_client::ImRequestClient,
    pojo::common::ApiResult,
};

const PREKEY_BATCH_PATH: &str = "im/e2ee/prekey/batch";
const PREKEY_BUNDLE_PATH: &str = "im/e2ee/prekey/bundle";
const PREKEY_CONSUME_PATH: &str = "im/e2ee/prekey/consume";
const OPK_BATCH_SIZE: usize = 20;
const OPK_MIN_REMAINING: usize = 10;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OpkItem {
    id: i64,
    pub_key: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PreKeyUploadReq {
    identity_key: String,
    signing_key: String,
    signed_prekey_id: i64,
    signed_prekey_pub: String,
    signed_prekey_sig: String,
    opks: Vec<OpkItem>,
}

/// 服务端 Jackson 将 Long 序列化为 JSON 字符串，需同时兼容数字与字符串。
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

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct PreKeyBundleResp {
    identity_key: String,
    signing_key: String,
    #[serde(deserialize_with = "de_i64_flexible")]
    signed_prekey_id: i64,
    signed_prekey_pub: String,
    signed_prekey_sig: String,
    #[serde(deserialize_with = "de_i64_flexible")]
    one_time_prekey_id: i64,
    one_time_prekey_pub: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_accepts_string_and_numeric_ids() {
        let s = r#"{"identityKey":"a","signingKey":"b","signedPrekeyId":"123","signedPrekeyPub":"c","signedPrekeySig":"d","oneTimePrekeyId":"456","oneTimePrekeyPub":"e"}"#;
        let r: PreKeyBundleResp = serde_json::from_str(s).unwrap();
        assert_eq!(r.signed_prekey_id, 123);
        assert_eq!(r.one_time_prekey_id, 456);

        let n = r#"{"identityKey":"a","signingKey":"b","signedPrekeyId":123,"signedPrekeyPub":"c","signedPrekeySig":"d","oneTimePrekeyId":456,"oneTimePrekeyPub":"e"}"#;
        let r2: PreKeyBundleResp = serde_json::from_str(n).unwrap();
        assert_eq!(r2.signed_prekey_id, 123);
        assert_eq!(r2.one_time_prekey_id, 456);
    }
}

impl From<PreKeyBundleResp> for PreKeyBundle {
    fn from(r: PreKeyBundleResp) -> Self {
        Self {
            identity_key: r.identity_key,
            signing_key: r.signing_key,
            signed_prekey_id: r.signed_prekey_id,
            signed_prekey_pub: r.signed_prekey_pub,
            signed_prekey_sig: r.signed_prekey_sig,
            one_time_prekey_id: r.one_time_prekey_id,
            one_time_prekey_pub: r.one_time_prekey_pub,
        }
    }
}

/// 管理本端身份、一次性预密钥与单聊 Ratchet 会话；服务端只接触公钥与密文信封。
pub struct E2eeSessionManager<'a> {
    db: &'a DatabaseConnection,
    client: &'a mut ImRequestClient,
    master: [u8; 32],
    stored: StoredIdentity,
    uid: String,
}

impl<'a> E2eeSessionManager<'a> {
    pub async fn new(
        db: &'a DatabaseConnection,
        client: &'a mut ImRequestClient,
        uid: String,
    ) -> Result<Self, String> {
        let master = keystore::get_or_create_master_key()?;
        let stored = keystore::load_or_create_identity(db, &uid).await?;
        Ok(Self {
            db,
            client,
            master,
            stored,
            uid,
        })
    }

    fn seal_str(&self, plain: &str) -> Result<String, String> {
        Ok(
            B64.encode(
                seal(&self.master, plain.as_bytes()).map_err(|e| format!("e2ee seal: {e}"))?,
            ),
        )
    }

    fn open_str(&self, enc: &str) -> Result<String, String> {
        let raw = B64.decode(enc).map_err(|e| format!("e2ee decode: {e}"))?;
        let plain = open(&self.master, &raw).map_err(|e| format!("e2ee open: {e}"))?;
        String::from_utf8(plain).map_err(|e| format!("e2ee utf8: {e}"))
    }

    /// 确保本端至少保留 OPK_MIN_REMAINING 个一次性预密钥并已上传公钥。
    async fn ensure_opks(&mut self) -> Result<(), String> {
        let count_sql = "SELECT COUNT(*) AS cnt FROM im_e2ee_opk WHERE uid = ?";
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                count_sql,
                [self.uid.clone().into()],
            ))
            .await
            .map_err(|e| format!("count opk: {e}"))?
            .ok_or_else(|| "count opk returned no row".to_string())?;
        let count: i64 = row.try_get("", "cnt").map_err(|e| e.to_string())?;
        if count >= OPK_MIN_REMAINING as i64 {
            return Ok(());
        }

        let start_id = chrono::Utc::now().timestamp_micros();
        let keys = generate_one_time_prekeys(start_id, OPK_BATCH_SIZE);
        let mut items = Vec::with_capacity(keys.len());
        for k in &keys {
            let enc = self.seal_str(&B64.encode(k.priv_key))?;
            self.db
                .execute(Statement::from_sql_and_values(
                    self.db.get_database_backend(),
                    "INSERT OR REPLACE INTO im_e2ee_opk (uid, opk_id, priv_enc, created_at) VALUES (?, ?, ?, ?)",
                    [
                        self.uid.clone().into(),
                        k.id.into(),
                        enc.into(),
                        chrono::Utc::now().timestamp_millis().into(),
                    ],
                ))
                .await
                .map_err(|e| format!("save opk: {e}"))?;
            items.push(OpkItem {
                id: k.id,
                pub_key: B64.encode(k.pub_key),
            });
        }
        let req = PreKeyUploadReq {
            identity_key: B64.encode(self.stored.identity.x25519_pub),
            signing_key: B64.encode(self.stored.identity.ed25519_pub),
            signed_prekey_id: self.stored.spk.id,
            signed_prekey_pub: B64.encode(self.stored.spk.pub_key),
            signed_prekey_sig: B64.encode(self.stored.spk.signature),
            opks: items,
        };
        let result: ApiResult<serde_json::Value> = self
            .client
            .request(
                http::Method::POST,
                PREKEY_BATCH_PATH,
                Some(req),
                None::<serde_json::Value>,
            )
            .await
            .map_err(|e| format!("upload prekey: {e}"))?;
        if !result.success {
            return Err(format!(
                "upload prekey rejected: {}",
                result.msg.unwrap_or_default()
            ));
        }
        Ok(())
    }

    async fn fetch_bundle(&mut self, peer_uid: &str) -> Result<PreKeyBundleResp, String> {
        let result: ApiResult<PreKeyBundleResp> = self
            .client
            .request(
                http::Method::GET,
                PREKEY_BUNDLE_PATH,
                None::<serde_json::Value>,
                Some(serde_json::json!({ "uid": peer_uid })),
            )
            .await
            .map_err(|e| format!("fetch prekey bundle: {e}"))?;
        if !result.success {
            return Err(format!(
                "fetch prekey bundle rejected: {}",
                result.msg.unwrap_or_default()
            ));
        }
        result
            .data
            .ok_or_else(|| "E2EE_PEER_NOT_INITIALIZED".to_string())
    }

    async fn consume_opk(&mut self, opk_id: i64) -> Result<(), String> {
        let result: ApiResult<serde_json::Value> = self
            .client
            .request(
                http::Method::POST,
                PREKEY_CONSUME_PATH,
                Some(serde_json::json!({ "opkId": opk_id })),
                None::<serde_json::Value>,
            )
            .await
            .map_err(|e| format!("consume opk: {e}"))?;
        if !result.success {
            warn!("[e2ee] consume opk {} failed: {:?}", opk_id, result.msg);
        }
        Ok(())
    }

    async fn load_session(&self, peer_uid: &str) -> Result<Option<RatchetState>, String> {
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT state_enc FROM im_e2ee_session WHERE uid = ? AND peer_uid = ?",
                [self.uid.clone().into(), peer_uid.to_string().into()],
            ))
            .await
            .map_err(|e| format!("load session: {e}"))?;
        match row {
            None => Ok(None),
            Some(r) => {
                let enc: String = r.try_get("", "state_enc").map_err(|e| e.to_string())?;
                let json = self.open_str(&enc)?;
                RatchetState::from_json(&json)
                    .map(Some)
                    .map_err(|e| format!("parse session: {e}"))
            }
        }
    }

    async fn load_peer_ik(&self, peer_uid: &str) -> Result<String, String> {
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT peer_ik FROM im_e2ee_session WHERE uid = ? AND peer_uid = ?",
                [self.uid.clone().into(), peer_uid.to_string().into()],
            ))
            .await
            .map_err(|e| format!("load peer_ik: {e}"))?;
        match row {
            Some(r) => r.try_get("", "peer_ik").map_err(|e| e.to_string()),
            None => Ok(String::new()),
        }
    }

    async fn save_session(
        &self,
        peer_uid: &str,
        state: &RatchetState,
        peer_ik: &str,
    ) -> Result<(), String> {
        let enc = self.seal_str(&state.to_json().map_err(|e| e.to_string())?)?;
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "INSERT OR REPLACE INTO im_e2ee_session (uid, peer_uid, state_enc, peer_ik, updated_at) VALUES (?, ?, ?, ?, ?)",
                [
                    self.uid.clone().into(),
                    peer_uid.to_string().into(),
                    enc.into(),
                    peer_ik.to_string().into(),
                    chrono::Utc::now().timestamp_millis().into(),
                ],
            ))
            .await
            .map_err(|e| format!("save session: {e}"))?;
        Ok(())
    }

    async fn establish_outbound(
        &mut self,
        peer_uid: &str,
    ) -> Result<(RatchetState, String, i64, String), String> {
        let bundle_resp = self.fetch_bundle(peer_uid).await?;
        let peer_ik = bundle_resp.identity_key.clone();
        let bundle: PreKeyBundle = bundle_resp.into();
        let ek_priv = random_bytes32();
        let ek_pub = pub_x25519(&ek_priv);
        let root = x3dh_initiator(&self.stored.identity.x25519_priv, &ek_priv, &bundle)
            .map_err(|e| format!("x3dh initiator: {e}"))?;
        let peer_spk_pub =
            decode_32(&bundle.signed_prekey_pub).map_err(|e| format!("decode peer spk: {e}"))?;
        let state = RatchetState::new(root, random_bytes32(), peer_spk_pub, true);
        Ok((
            state,
            B64.encode(ek_pub),
            bundle.one_time_prekey_id,
            peer_ik,
        ))
    }

    async fn establish_inbound(
        &mut self,
        sender_uid: &str,
        env: &E2eeEnvelope,
    ) -> Result<RatchetState, String> {
        let ek_str = (!env.ek.is_empty())
            .then(|| env.ek.clone())
            .ok_or_else(|| "E2EE_MISSING_EPHEMERAL_KEY".to_string())?;
        let opk_id = env
            .opk_id
            .ok_or_else(|| "E2EE_MISSING_OPK_ID".to_string())?;
        let sender_ik = decode_32(&env.sender_ik).map_err(|e| format!("sender ik: {e}"))?;
        let ek_pub = decode_32(&ek_str).map_err(|e| format!("ephemeral key: {e}"))?;

        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT priv_enc FROM im_e2ee_opk WHERE uid = ? AND opk_id = ?",
                [self.uid.clone().into(), opk_id.into()],
            ))
            .await
            .map_err(|e| format!("load opk: {e}"))?
            .ok_or_else(|| "E2EE_UNKNOWN_OPK".to_string())?;
        let opk_enc: String = row.try_get("", "priv_enc").map_err(|e| e.to_string())?;
        let opk_priv =
            decode_32(&self.open_str(&opk_enc)?).map_err(|e| format!("decode opk priv: {e}"))?;

        let root = x3dh_responder(
            &self.stored.identity.x25519_priv,
            &self.stored.spk.priv_key,
            &opk_priv,
            &sender_ik,
            &ek_pub,
        )
        .map_err(|e| format!("x3dh responder: {e}"))?;
        let sender_dh_pub = env
            .dh_pub
            .as_ref()
            .ok_or_else(|| "E2EE_MISSING_DH_PUB".to_string())?;
        let sender_dh = decode_32(sender_dh_pub).map_err(|e| format!("sender dh: {e}"))?;
        let state = RatchetState::new(root, self.stored.spk.priv_key, sender_dh, false);
        self.save_session(sender_uid, &state, &env.sender_ik)
            .await?;
        let _ = self.consume_opk(opk_id).await;
        Ok(state)
    }

    /// 发送前加密单聊消息，返回可安全传输给服务端的密文信封。
    pub async fn encrypt_for_peer(
        &mut self,
        peer_uid: &str,
        plaintext: &str,
    ) -> Result<E2eeEnvelope, String> {
        self.ensure_opks().await?;
        let existing = self.load_session(peer_uid).await?;
        let (mut state, handshake, peer_ik) = match existing {
            Some(s) => {
                let ik = self.load_peer_ik(peer_uid).await?;
                (s, None, ik)
            }
            None => {
                let (s, ek, opk_id, ik) = self.establish_outbound(peer_uid).await?;
                (s, Some((ek, opk_id)), ik)
            }
        };
        let mut env = state
            .encrypt_to_envelope(plaintext)
            .map_err(|e| format!("e2ee encrypt: {e}"))?;
        env.sender_ik = B64.encode(self.stored.identity.x25519_pub);
        if let Some((ek, opk_id)) = handshake {
            env.ek = ek;
            env.opk_id = Some(opk_id);
        }
        self.save_session(peer_uid, &state, &peer_ik).await?;
        Ok(env)
    }

    /// 收到消息后解密单聊密文信封，返回展示用明文；解密失败不修改会话状态。
    pub async fn decrypt_from_peer(
        &mut self,
        sender_uid: &str,
        env: &E2eeEnvelope,
    ) -> Result<String, String> {
        let existing = self.load_session(sender_uid).await?;
        let (mut state, peer_ik) = match existing {
            Some(s) => {
                let mut ik = self.load_peer_ik(sender_uid).await?;
                if ik.is_empty() {
                    ik = env.sender_ik.clone();
                }
                (s, ik)
            }
            None => (
                self.establish_inbound(sender_uid, env).await?,
                env.sender_ik.clone(),
            ),
        };
        let plain = state
            .decrypt_from_envelope(env)
            .map_err(|e| format!("e2ee decrypt: {e}"))?;
        self.save_session(sender_uid, &state, &peer_ik).await?;
        Ok(plain)
    }
}

/// 依据双方 X25519 身份公钥计算 6 位安全码；尚未建链时返回 None。
pub async fn safety_code_for_peer(
    db: &DatabaseConnection,
    uid: &str,
    peer_uid: &str,
) -> Result<Option<String>, String> {
    let row = db
        .query_one(Statement::from_sql_and_values(
            db.get_database_backend(),
            "SELECT peer_ik FROM im_e2ee_session WHERE uid = ? AND peer_uid = ?",
            [uid.to_string().into(), peer_uid.to_string().into()],
        ))
        .await
        .map_err(|e| format!("query peer_ik: {e}"))?;
    let peer_ik_b64: String = match row {
        Some(r) => r.try_get("", "peer_ik").map_err(|e| e.to_string())?,
        None => return Ok(None),
    };
    if peer_ik_b64.is_empty() {
        return Ok(None);
    }
    let peer_ik = decode_32(&peer_ik_b64).map_err(|e| format!("decode peer_ik: {e}"))?;
    let self_ik = keystore::load_self_identity_pub(db, uid).await?;
    Ok(Some(safety_code(&self_ik, &peer_ik)))
}

/// 读取本端对该会话的安全码核验状态。
pub async fn safety_verified(
    db: &DatabaseConnection,
    uid: &str,
    peer_uid: &str,
    code: &str,
) -> Result<bool, String> {
    let row = db
        .query_one(Statement::from_sql_and_values(
            db.get_database_backend(),
            "SELECT code, verified FROM im_e2ee_verified WHERE uid = ? AND peer_uid = ?",
            [uid.to_string().into(), peer_uid.to_string().into()],
        ))
        .await
        .map_err(|e| format!("query verified: {e}"))?;
    match row {
        Some(r) => {
            let saved_code: String = r.try_get("", "code").map_err(|e| e.to_string())?;
            let verified: bool = r.try_get("", "verified").map_err(|e| e.to_string())?;
            Ok(verified && saved_code == code)
        }
        None => Ok(false),
    }
}

/// 保存/取消本端对该会话安全码的核验状态；code 变化时强制取消核验。
pub async fn set_safety_verified(
    db: &DatabaseConnection,
    uid: &str,
    peer_uid: &str,
    code: &str,
    verified: bool,
) -> Result<(), String> {
    db.execute(Statement::from_sql_and_values(
        db.get_database_backend(),
        "INSERT OR REPLACE INTO im_e2ee_verified (uid, peer_uid, code, verified, updated_at) \
         VALUES (?, ?, ?, ?, ?)",
        [
            uid.to_string().into(),
            peer_uid.to_string().into(),
            code.to_string().into(),
            verified.into(),
            chrono::Utc::now().timestamp_millis().into(),
        ],
    ))
    .await
    .map_err(|e| format!("save verified: {e}"))?;
    Ok(())
}
