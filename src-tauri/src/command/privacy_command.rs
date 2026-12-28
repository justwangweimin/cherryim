//! P1 隐私保险箱与安全事件命令层。

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};

use crate::AppData;
use crate::e2ee::privacy::{self, VaultStatusVO};
use crate::pojo::common::ApiResult;
use crate::security::{SECURITY_CAPTURE_EVENT, SECURITY_VIOLATION_EVENT, screen_guard};

const SECURITY_EVENT_REPORT_PATH: &str = "im/security/event/report";

fn random_event_id() -> String {
    use base64::Engine;
    let mut b = [0u8; 16];
    rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut b);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityEventReportReq {
    pub event_type: String,
    pub severity: String,
    #[serde(default)]
    pub room_id: Option<String>,
    #[serde(default)]
    pub device_id: Option<String>,
    #[serde(default)]
    pub client_ts: Option<i64>,
    #[serde(default)]
    pub detail_json: Option<String>,
    #[serde(default)]
    pub signature: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SecurityEventUpload {
    event_id: String,
    event_type: String,
    severity: String,
    room_id: Option<i64>,
    device_id: Option<String>,
    client_ts: Option<i64>,
    detail_json: Option<String>,
    signature: Option<String>,
}

#[tauri::command]
pub async fn privacy_vault_status(
    uid: String,
    state: State<'_, AppData>,
) -> Result<VaultStatusVO, String> {
    let db = state.db_conn.read().await.clone();
    privacy::status(&db, &state.privacy_vault, &uid).await
}

#[tauri::command]
pub async fn privacy_vault_setup(
    uid: String,
    password: String,
    confirm: String,
    state: State<'_, AppData>,
) -> Result<String, String> {
    if password != confirm {
        return Err("VAULT_PASSWORD_MISMATCH".to_string());
    }
    let db = state.db_conn.read().await.clone();
    privacy::setup(&db, &state.privacy_vault, &uid, &password).await
}

#[tauri::command]
pub async fn privacy_vault_unlock(
    uid: String,
    password: String,
    state: State<'_, AppData>,
) -> Result<VaultStatusVO, String> {
    let db = state.db_conn.read().await.clone();
    privacy::unlock(&db, &state.privacy_vault, &uid, &password).await
}

#[tauri::command]
pub async fn privacy_vault_lock(state: State<'_, AppData>) -> Result<VaultStatusVO, String> {
    privacy::lock(&state.privacy_vault).await
}

#[tauri::command]
pub async fn privacy_vault_seal_record(
    uid: String,
    record_type: String,
    record_id: String,
    plaintext: String,
    state: State<'_, AppData>,
) -> Result<String, String> {
    let db = state.db_conn.read().await.clone();
    privacy::seal_record(
        &db,
        &state.privacy_vault,
        &uid,
        &record_type,
        &record_id,
        &plaintext,
    )
    .await
}

#[tauri::command]
pub async fn privacy_vault_open_record(
    uid: String,
    record_type: String,
    record_id: String,
    state: State<'_, AppData>,
) -> Result<String, String> {
    let db = state.db_conn.read().await.clone();
    privacy::open_record(&db, &state.privacy_vault, &uid, &record_type, &record_id).await
}

#[tauri::command]
pub async fn privacy_mark_session(
    uid: String,
    room_id: String,
    is_private: bool,
    state: State<'_, AppData>,
) -> Result<(), String> {
    let db = state.db_conn.read().await.clone();
    privacy::mark_session(&db, &uid, &room_id, is_private).await
}

/// 未解锁时返回空列表，保证普通界面完全不泄露隐私会话存在性。
#[tauri::command]
pub async fn privacy_list_rooms(
    uid: String,
    state: State<'_, AppData>,
) -> Result<Vec<String>, String> {
    if state.privacy_vault.lock().await.is_none() {
        return Ok(vec![]);
    }
    let db = state.db_conn.read().await.clone();
    privacy::list_private_rooms(&db, &uid).await
}

#[tauri::command]
pub async fn privacy_emit_touch_gesture(source: String, app: AppHandle) -> Result<(), String> {
    crate::security::gesture::emit_touch_gesture(&app, &source)
}

#[tauri::command]
pub fn privacy_set_screenshot_guard(enabled: bool, app: AppHandle) -> Result<bool, String> {
    screen_guard::set_guard(&app, enabled)
}

/// 违规处置链：截屏/录屏事件 → 焚毁（由前端联动）→ 签名事件上报审计。
#[tauri::command]
pub async fn privacy_report_security_event(
    req: SecurityEventReportReq,
    state: State<'_, AppData>,
    app: AppHandle,
) -> Result<String, String> {
    let event_id = random_event_id();
    let upload = SecurityEventUpload {
        event_id: event_id.clone(),
        event_type: req.event_type.clone(),
        severity: req.severity.clone(),
        room_id: req.room_id.and_then(|s| s.parse::<i64>().ok()),
        device_id: req.device_id,
        client_ts: req.client_ts,
        detail_json: req.detail_json,
        signature: req.signature,
    };
    let mut rc = state.rc.lock().await;
    let result: ApiResult<serde_json::Value> = rc
        .request(
            http::Method::POST,
            SECURITY_EVENT_REPORT_PATH,
            None::<serde_json::Value>,
            Some(upload),
        )
        .await
        .map_err(|e| format!("report security event: {e}"))?;
    if !result.success {
        return Err(format!(
            "security event rejected: {}",
            result.msg.unwrap_or_default()
        ));
    }
    let _ = app.emit(
        SECURITY_VIOLATION_EVENT,
        serde_json::json!({ "eventId": event_id, "eventType": req.event_type }),
    );
    if req.event_type.contains("SCREENSHOT") || req.event_type.contains("RECORDING") {
        let _ = app.emit(
            SECURITY_CAPTURE_EVENT,
            serde_json::json!({ "eventId": event_id, "eventType": req.event_type }),
        );
    }
    Ok(event_id)
}
