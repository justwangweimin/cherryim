use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};

use crate::{AppData, lifecycle, pojo::common::ApiResult};

const LIFECYCLE_DELETE_PATH: &str = "im/lifecycle/msg/delete";
const LIFECYCLE_READ_PATH: &str = "im/lifecycle/msg/readBurn";
const LIFECYCLE_POLICY_PATH: &str = "im/lifecycle/policy/snapshot";

/// 内置策略验签公钥（Base64 未压缩 SEC1）。
/// 优先读环境变量 CHERRYIM_POLICY_PUBKEY（部署时注入）；
/// 生产环境必须与服务端 cherryim.policy.sign-key-pem 配对，未配置时策略一律 fail-closed。
pub fn trusted_policy_pubkey() -> Option<String> {
    if let Ok(env_key) = std::env::var("CHERRYIM_POLICY_PUBKEY") {
        let k = env_key.trim().to_string();
        if !k.is_empty() {
            return Some(k);
        }
    }
    option_env!("CHERRYIM_POLICY_PUBKEY_BUILTIN")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PolicySnapshotData {
    policy_json: Option<String>,
    signature: Option<String>,
    version: Option<i64>,
    locked: Option<bool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PolicyVerifyResult {
    pub policy_json: Option<String>,
    pub version: Option<i64>,
    pub locked: Option<bool>,
    pub verified: bool,
    /// 验签失败时回退的最严格默认策略
    pub fail_closed: bool,
}

fn strictest_policy() -> String {
    r#"{"lifecycle":{"modes":[0,1,2,3],"defaultMode":0,"burnTtlOptionsMs":[3000]},"deleteOnExit":{"enabled":true,"gracePeriodMs":5000,"confirmBeforeDelete":true,"bidirectional":true},"e2ee":{"enforced":true,"requireSafetyVerified":false},"notice":{"sensitivePreview":false}}"#.to_string()
}

/// 拉取并验签隐私安全策略；验签失败/无可信公钥时 fail-closed 返回最严格策略。
#[tauri::command]
pub async fn lifecycle_fetch_policy(
    state: State<'_, AppData>,
) -> Result<PolicyVerifyResult, String> {
    let mut rc = state.rc.lock().await;
    let result: ApiResult<PolicySnapshotData> = rc
        .request(
            http::Method::GET,
            LIFECYCLE_POLICY_PATH,
            None::<serde_json::Value>,
            None::<serde_json::Value>,
        )
        .await
        .map_err(|e| format!("fetch policy: {e}"))?;
    if !result.success {
        return Err(format!(
            "policy rejected: {}",
            result.msg.unwrap_or_default()
        ));
    }
    let snap = result.data.unwrap_or_default();
    let verified = match (trusted_policy_pubkey(), snap.version) {
        (Some(pubkey), Some(ver)) => e2ee_core::policy::verify_policy_snapshot(
            ver as u64,
            snap.policy_json.as_deref().unwrap_or(""),
            snap.signature.as_deref().unwrap_or(""),
            &pubkey,
        ),
        _ => false,
    };
    if verified {
        Ok(PolicyVerifyResult {
            policy_json: snap.policy_json,
            version: snap.version,
            locked: snap.locked,
            verified: true,
            fail_closed: false,
        })
    } else {
        Ok(PolicyVerifyResult {
            policy_json: Some(strictest_policy()),
            version: snap.version,
            locked: Some(true),
            verified: false,
            fail_closed: true,
        })
    }
}

/// 删除消息（1 双向 2 仅本端）：服务端 Tombstone + 广播 + 本地物理销毁。
#[tauri::command]
pub async fn lifecycle_delete_message(
    msg_id: String,
    delete_scope: u8,
    app: AppHandle,
    state: State<'_, AppData>,
) -> Result<u64, String> {
    {
        let mut rc = state.rc.lock().await;
        let result: ApiResult<()> = rc
            .request(
                http::Method::POST,
                LIFECYCLE_DELETE_PATH,
                Some(serde_json::json!({ "msgId": msg_id.parse::<i64>().map_err(|_| "INVALID_MSG_ID")?, "deleteScope": delete_scope })),
                None::<serde_json::Value>,
            )
            .await
            .map_err(|e| format!("delete msg: {e}"))?;
        if !result.success {
            return Err(format!(
                "delete msg rejected: {}",
                result.msg.unwrap_or_default()
            ));
        }
    }
    let db = state.db_conn.read().await;
    let n = lifecycle::purge_messages(&db, &[msg_id.clone()]).await?;
    let _ = app.emit(
        "lifecycle://purged",
        serde_json::json!({ "msgIds": [msg_id] }),
    );
    Ok(n)
}

/// 删除整个会话消息：服务端 Tombstone + 广播 + 本地物理销毁。
#[tauri::command]
pub async fn lifecycle_delete_room(
    room_id: String,
    delete_scope: u8,
    app: AppHandle,
    state: State<'_, AppData>,
) -> Result<u64, String> {
    {
        let mut rc = state.rc.lock().await;
        let result: ApiResult<()> = rc
            .request(
                http::Method::POST,
                LIFECYCLE_DELETE_PATH,
                Some(serde_json::json!({ "roomId": room_id.parse::<i64>().map_err(|_| "INVALID_ROOM_ID")?, "deleteScope": delete_scope })),
                None::<serde_json::Value>,
            )
            .await
            .map_err(|e| format!("delete room: {e}"))?;
        if !result.success {
            return Err(format!(
                "delete room rejected: {}",
                result.msg.unwrap_or_default()
            ));
        }
    }
    let db = state.db_conn.read().await;
    let n = lifecycle::purge_room(&db, &room_id).await?;
    let _ = app.emit(
        "lifecycle://purged",
        serde_json::json!({ "roomId": room_id }),
    );
    Ok(n)
}

/// 阅后即焚已读上报（接收端渲染 ≥300ms 后调用），同时写本地 burn_at。
#[tauri::command]
pub async fn lifecycle_report_read(
    msg_id: String,
    burn_ttl_ms: Option<i64>,
    state: State<'_, AppData>,
) -> Result<(), String> {
    {
        let mut rc = state.rc.lock().await;
        let result: ApiResult<()> = rc
            .request(
                http::Method::POST,
                LIFECYCLE_READ_PATH,
                Some(serde_json::json!({ "msgId": msg_id.parse::<i64>().map_err(|_| "INVALID_MSG_ID")?, "burnTtlMs": burn_ttl_ms })),
                None::<serde_json::Value>,
            )
            .await
            .map_err(|e| format!("report read: {e}"))?;
        if !result.success {
            return Err(format!(
                "report read rejected: {}",
                result.msg.unwrap_or_default()
            ));
        }
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default();
    let burn_at = now + burn_ttl_ms.unwrap_or(5000);
    let db = state.db_conn.read().await;
    lifecycle::mark_read_local(&db, &msg_id, burn_at).await?;
    Ok(())
}

/// 本地物理销毁（WS 删除指令到达时由前端调用；离线兜底也走这里）。
#[tauri::command]
pub async fn lifecycle_purge_local(
    msg_ids: Option<Vec<String>>,
    room_id: Option<String>,
    app: AppHandle,
    state: State<'_, AppData>,
) -> Result<u64, String> {
    let db = state.db_conn.read().await;
    let n = match (&msg_ids, &room_id) {
        (Some(ids), _) if !ids.is_empty() => lifecycle::purge_messages(&db, ids).await?,
        (_, Some(rid)) => lifecycle::purge_room(&db, rid).await?,
        _ => return Err("NOTHING_TO_PURGE".to_string()),
    };
    let _ = app.emit(
        "lifecycle://purged",
        serde_json::json!({ "msgIds": msg_ids, "roomId": room_id }),
    );
    Ok(n)
}

/// 本地阅后即焚清扫（启动/进入会话时调用）。
#[tauri::command]
pub async fn lifecycle_sweep_burned(state: State<'_, AppData>) -> Result<u64, String> {
    let db = state.db_conn.read().await;
    lifecycle::sweep_burned(&db).await
}
