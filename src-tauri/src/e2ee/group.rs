//! 群聊 Sender Keys 本地管理：epoch 权威校验、发送链生成与分发、接收链导入与解密。
//! 服务端仅见密文信封与单聊加密后的 sender key 分发包，零明文零密钥。

use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use e2ee_core::{
    envelope::E2eeEnvelope,
    group::{GroupEnvelope, GroupKeyExport, GroupSenderKey},
    vault::{open, seal},
};
use sea_orm::{ConnectionTrait, DatabaseConnection, Statement};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tracing::warn;

use crate::{
    e2ee::{keystore, session::E2eeSessionManager},
    im_request_client::ImRequestClient,
    pojo::common::ApiResult,
};

const GROUP_SNAPSHOT_PATH: &str = "im/e2ee/group/snapshot";
const GROUP_DISTRIBUTE_PATH: &str = "im/e2ee/group/senderkey/distribute";
const GROUP_PULL_PATH: &str = "im/e2ee/group/senderkey/pull";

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

fn value_to_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GroupSnapshotResp {
    #[serde(default)]
    room_id: Value,
    #[serde(deserialize_with = "de_i64_flexible")]
    epoch: i64,
    #[serde(default)]
    member_uids: Vec<Value>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DistributeReq {
    room_id: String,
    epoch: i64,
    sender_key_id: String,
    items: Vec<DistributeItem>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DistributeItem {
    target_uid: String,
    envelope: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DistPullItem {
    #[serde(default)]
    room_id: Value,
    #[serde(deserialize_with = "de_i64_flexible")]
    epoch: i64,
    #[serde(default)]
    sender_uid: Value,
    sender_key_id: String,
    envelope: String,
}

pub struct E2eeGroupManager<'a> {
    db: &'a DatabaseConnection,
    client: &'a mut ImRequestClient,
    master: [u8; 32],
    uid: String,
}

impl<'a> E2eeGroupManager<'a> {
    pub async fn new(
        db: &'a DatabaseConnection,
        client: &'a mut ImRequestClient,
        uid: String,
    ) -> Result<Self, String> {
        let master = keystore::get_or_create_master_key()?;
        Ok(Self {
            db,
            client,
            master,
            uid,
        })
    }

    fn seal_str(&self, plain: &str) -> Result<String, String> {
        Ok(B64
            .encode(seal(&self.master, plain.as_bytes()).map_err(|e| format!("group seal: {e}"))?))
    }

    fn open_str(&self, enc: &str) -> Result<String, String> {
        let raw = B64.decode(enc).map_err(|e| format!("group decode: {e}"))?;
        let plain = open(&self.master, &raw).map_err(|e| format!("group open: {e}"))?;
        String::from_utf8(plain).map_err(|e| format!("group utf8: {e}"))
    }

    async fn peer_encrypt(
        &mut self,
        peer_uid: &str,
        plaintext: &str,
    ) -> Result<E2eeEnvelope, String> {
        let mut mgr = E2eeSessionManager::new(self.db, self.client, self.uid.clone()).await?;
        mgr.encrypt_for_peer(peer_uid, plaintext).await
    }

    async fn peer_decrypt(
        &mut self,
        sender_uid: &str,
        env: &E2eeEnvelope,
    ) -> Result<String, String> {
        let mut mgr = E2eeSessionManager::new(self.db, self.client, self.uid.clone()).await?;
        mgr.decrypt_from_peer(sender_uid, env).await
    }

    async fn fetch_snapshot(&mut self, room_id: &str) -> Result<GroupSnapshotResp, String> {
        let result: ApiResult<GroupSnapshotResp> = self
            .client
            .request(
                http::Method::GET,
                GROUP_SNAPSHOT_PATH,
                None::<Value>,
                Some(serde_json::json!({ "roomId": room_id })),
            )
            .await
            .map_err(|e| format!("group snapshot: {e}"))?;
        if !result.success {
            return Err(format!(
                "E2EE_GROUP_SNAPSHOT_REJECTED: {}",
                result.msg.unwrap_or_default()
            ));
        }
        let data = result
            .data
            .ok_or_else(|| "E2EE_GROUP_SNAPSHOT_EMPTY".to_string())?;
        if !data.room_id.is_null() && value_to_string(&data.room_id) != room_id {
            return Err("E2EE_GROUP_ROOM_ID_MISMATCH".to_string());
        }
        Ok(data)
    }

    async fn load_group_key(
        &self,
        room_id: &str,
        epoch: i64,
        sender_uid: &str,
    ) -> Result<Option<GroupSenderKey>, String> {
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT key_enc FROM im_e2ee_group_key WHERE uid = ? AND room_id = ? AND epoch = ? AND sender_uid = ?",
                [
                    self.uid.clone().into(),
                    room_id.to_string().into(),
                    epoch.into(),
                    sender_uid.to_string().into(),
                ],
            ))
            .await
            .map_err(|e| format!("load group key: {e}"))?;
        match row {
            Some(r) => {
                let enc: String = r.try_get("", "key_enc").map_err(|e| e.to_string())?;
                let json = self.open_str(&enc)?;
                GroupSenderKey::from_json(&json)
                    .map(Some)
                    .map_err(|e| format!("parse group key: {e}"))
            }
            None => Ok(None),
        }
    }

    async fn save_group_key(
        &self,
        room_id: &str,
        epoch: i64,
        sender_uid: &str,
        key: &GroupSenderKey,
    ) -> Result<(), String> {
        let enc = self.seal_str(&key.to_json().map_err(|e| e.to_string())?)?;
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "INSERT OR REPLACE INTO im_e2ee_group_key (uid, room_id, epoch, sender_uid, key_id, key_enc, updated_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
                [
                    self.uid.clone().into(),
                    room_id.to_string().into(),
                    epoch.into(),
                    sender_uid.to_string().into(),
                    key.sender_key_id().to_string().into(),
                    enc.into(),
                    chrono::Utc::now().timestamp_millis().into(),
                ],
            ))
            .await
            .map_err(|e| format!("save group key: {e}"))?;
        Ok(())
    }

    async fn save_group_epoch(&self, room_id: &str, epoch: i64) -> Result<(), String> {
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "INSERT OR REPLACE INTO im_e2ee_group_epoch (uid, room_id, epoch, updated_at) VALUES (?, ?, ?, ?)",
                [
                    self.uid.clone().into(),
                    room_id.to_string().into(),
                    epoch.into(),
                    chrono::Utc::now().timestamp_millis().into(),
                ],
            ))
            .await
            .map_err(|e| format!("save group epoch: {e}"))?;
        Ok(())
    }

    /// 确保本发送者在当前 epoch 有发送链，并向服务端权威成员列表逐人单聊加密分发。
    /// 任一成员预密钥缺失则整体失败，绝不降级明文。
    async fn ensure_group_sender_key(
        &mut self,
        room_id: &str,
        epoch: i64,
        member_uids: &[String],
    ) -> Result<GroupSenderKey, String> {
        if let Some(existing) = self.load_group_key(room_id, epoch, &self.uid).await? {
            self.save_group_epoch(room_id, epoch).await?;
            return Ok(existing);
        }
        let mut key = GroupSenderKey::new(room_id.to_string(), epoch, self.uid.clone())
            .map_err(|e| e.to_string())?;
        let export_json = serde_json::to_string(&key.export())
            .map_err(|e| format!("serialize group key export: {e}"))?;
        let mut items = Vec::new();
        for peer in member_uids {
            if peer == &self.uid || peer.is_empty() {
                continue;
            }
            let env = self.peer_encrypt(peer, &export_json).await?;
            items.push(DistributeItem {
                target_uid: peer.clone(),
                envelope: env.to_json().map_err(|e| e.to_string())?,
            });
        }
        let req = DistributeReq {
            room_id: room_id.to_string(),
            epoch,
            sender_key_id: key.sender_key_id().to_string(),
            items,
        };
        let result: ApiResult<Value> = self
            .client
            .request(
                http::Method::POST,
                GROUP_DISTRIBUTE_PATH,
                Some(req),
                None::<Value>,
            )
            .await
            .map_err(|e| format!("distribute group key: {e}"))?;
        if !result.success {
            return Err(format!(
                "E2EE_GROUP_DISTRIBUTE_REJECTED: {}",
                result.msg.unwrap_or_default()
            ));
        }
        // 保存 n=0 的初始链状态，与分发给成员的 chain key 完全一致
        self.save_group_key(room_id, epoch, &self.uid, &key).await?;
        self.save_group_epoch(room_id, epoch).await?;
        Ok(key)
    }

    /// 加密群聊消息，返回 v=2 群聊密文信封。
    pub async fn encrypt_for_group(
        &mut self,
        room_id: &str,
        plaintext: &str,
    ) -> Result<GroupEnvelope, String> {
        let snapshot = self.fetch_snapshot(room_id).await?;
        let members: Vec<String> = snapshot.member_uids.iter().map(value_to_string).collect();
        let mut key = self
            .ensure_group_sender_key(room_id, snapshot.epoch, &members)
            .await?;
        let (env, next_key) = key
            .encrypt(plaintext)
            .map_err(|e| format!("group encrypt: {e}"))?;
        self.save_group_key(room_id, snapshot.epoch, &self.uid, &next_key)
            .await?;
        Ok(env)
    }

    /// 拉取并发放给本成员的当前 epoch Sender Key 分发包，用单聊会话解密导入。
    pub async fn pull_and_import(&mut self, room_id: &str, epoch: i64) -> Result<usize, String> {
        let result: ApiResult<Vec<DistPullItem>> = self
            .client
            .request(
                http::Method::GET,
                GROUP_PULL_PATH,
                None::<Value>,
                Some(serde_json::json!({ "roomId": room_id, "epoch": epoch })),
            )
            .await
            .map_err(|e| format!("pull group key: {e}"))?;
        if !result.success {
            return Err(format!(
                "E2EE_GROUP_PULL_REJECTED: {}",
                result.msg.unwrap_or_default()
            ));
        }
        let items = result.data.unwrap_or_default();
        let mut imported = 0usize;
        for item in items {
            let sender_uid = value_to_string(&item.sender_uid);
            if sender_uid.is_empty()
                || (!item.room_id.is_null() && value_to_string(&item.room_id) != room_id)
                || item.epoch != epoch
            {
                warn!("[e2ee-group] distribution metadata mismatch skipped");
                continue;
            }
            let single_env = E2eeEnvelope::from_json(&item.envelope)
                .map_err(|e| format!("bad single envelope in group dist: {e}"))?;
            let plain = self.peer_decrypt(&sender_uid, &single_env).await?;
            let export: GroupKeyExport =
                serde_json::from_str(&plain).map_err(|e| format!("bad group key export: {e}"))?;
            if export.room_id != room_id
                || export.epoch != item.epoch
                || export.sender_uid != sender_uid
                || export.sender_key_id != item.sender_key_id
            {
                warn!(
                    "[e2ee-group] distribution binding mismatch from {}",
                    sender_uid
                );
                continue;
            }
            let key = GroupSenderKey::from_export(&export).map_err(|e| e.to_string())?;
            self.save_group_key(room_id, item.epoch, &sender_uid, &key)
                .await?;
            imported += 1;
        }
        self.save_group_epoch(room_id, epoch).await?;
        Ok(imported)
    }

    /// 解密群聊密文信封：校验权威 epoch 与成员身份，严格序号防重放。
    pub async fn decrypt_from_group(&mut self, env: &GroupEnvelope) -> Result<String, String> {
        let snapshot = self.fetch_snapshot(&env.room_id).await?;
        let members: Vec<String> = snapshot.member_uids.iter().map(value_to_string).collect();
        if !members.contains(&self.uid) {
            return Err("E2EE_GROUP_FORBIDDEN".to_string());
        }
        if env.epoch != snapshot.epoch {
            return Err(format!(
                "E2EE_GROUP_EPOCH_REJECTED: env {} authoritative {}",
                env.epoch, snapshot.epoch
            ));
        }
        let mut key = match self
            .load_group_key(&env.room_id, env.epoch, &env.sender_uid)
            .await?
        {
            Some(k) if k.sender_key_id() == env.sender_key_id => k,
            _ => {
                self.pull_and_import(&env.room_id, env.epoch).await?;
                self.load_group_key(&env.room_id, env.epoch, &env.sender_uid)
                    .await?
                    .ok_or_else(|| "E2EE_GROUP_KEY_NOT_FOUND".to_string())?
            }
        };
        if key.sender_key_id() != env.sender_key_id {
            return Err("E2EE_GROUP_KEY_ID_MISMATCH".to_string());
        }
        let plain = key
            .decrypt(env, snapshot.epoch)
            .map_err(|e| format!("group decrypt: {e}"))?;
        self.save_group_key(&env.room_id, env.epoch, &env.sender_uid, &key)
            .await?;
        self.save_group_epoch(&env.room_id, env.epoch).await?;
        Ok(plain)
    }
}
