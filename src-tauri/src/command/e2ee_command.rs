use serde::Serialize;
use tauri::State;

use crate::{AppData, e2ee::group::E2eeGroupManager, e2ee::session};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetyCodeInfo {
    pub code: Option<String>,
    pub verified: bool,
}

/// 查询当前单聊会话的 6 位安全码及核验状态；尚未建立 E2EE 会话时 code 为 None。
#[tauri::command]
pub async fn e2ee_safety_code(
    peer_uid: String,
    state: State<'_, AppData>,
) -> Result<SafetyCodeInfo, String> {
    let uid = state.user_info.lock().await.uid.clone();
    let db = state.db_conn.read().await;
    let code = session::safety_code_for_peer(&db, &uid, &peer_uid).await?;
    let verified = match &code {
        Some(c) => session::safety_verified(&db, &uid, &peer_uid, c).await?,
        None => false,
    };
    Ok(SafetyCodeInfo { code, verified })
}

/// 标记/取消安全码核验；仅当传入的 code 与当前身份对一致时允许写入。
#[tauri::command]
pub async fn e2ee_set_safety_verified(
    peer_uid: String,
    code: String,
    verified: bool,
    state: State<'_, AppData>,
) -> Result<(), String> {
    let uid = state.user_info.lock().await.uid.clone();
    let db = state.db_conn.read().await;
    let actual = session::safety_code_for_peer(&db, &uid, &peer_uid)
        .await?
        .ok_or_else(|| "E2EE_SESSION_NOT_ESTABLISHED".to_string())?;
    if actual != code {
        return Err("E2EE_SAFETY_CODE_MISMATCH".to_string());
    }
    session::set_safety_verified(&db, &uid, &peer_uid, &actual, verified).await
}

/// 群成员变更后主动拉取并导入当前 epoch 的群聊 Sender Key 分发包。
#[tauri::command]
pub async fn e2ee_group_refresh(
    room_id: String,
    epoch: i64,
    state: State<'_, AppData>,
) -> Result<usize, String> {
    let uid = state.user_info.lock().await.uid.clone();
    let db = state.db_conn.read().await;
    let mut rc = state.rc.lock().await;
    let mut mgr = E2eeGroupManager::new(&db, &mut rc, uid).await?;
    mgr.pull_and_import(&room_id, epoch).await
}
