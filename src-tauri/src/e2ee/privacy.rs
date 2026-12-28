//! 隐私保险箱应用管理器：独立 Argon2id KEK + 本地密文记录 + 失败退避持久化。

use e2ee_core::privacy_vault::{Argon2Params, PrivacyVault, VaultRecord, VaultState};
use sea_orm::{ConnectionTrait, DatabaseConnection, Statement};
use serde::Serialize;
use tokio::sync::Mutex;

const LOAD_STATE_SQL: &str = "SELECT state_json, auth_verifier, failures, locked_until_ms \
    FROM im_privacy_vault_state WHERE uid = ?";
const SAVE_STATE_SQL: &str = "INSERT INTO im_privacy_vault_state \
    (uid, state_json, auth_verifier, failures, locked_until_ms, updated_at) \
    VALUES (?, ?, ?, ?, ?, ?) \
    ON CONFLICT(uid) DO UPDATE SET \
    state_json=excluded.state_json, auth_verifier=excluded.auth_verifier, \
    failures=excluded.failures, locked_until_ms=excluded.locked_until_ms, \
    updated_at=excluded.updated_at";
const UPSERT_RECORD_SQL: &str = "INSERT INTO im_privacy_vault_record \
    (uid, record_type, record_id, payload_json, updated_at) VALUES (?, ?, ?, ?, ?) \
    ON CONFLICT(uid, record_type, record_id) DO UPDATE SET \
    payload_json=excluded.payload_json, updated_at=excluded.updated_at";
const LOAD_RECORD_SQL: &str = "SELECT payload_json FROM im_privacy_vault_record \
    WHERE uid = ? AND record_type = ? AND record_id = ?";
const MARK_SESSION_SQL: &str = "INSERT INTO im_privacy_session (uid, room_id, alias_enc, created_at) \
    VALUES (?, ?, ?, ?) ON CONFLICT(uid, room_id) DO NOTHING";
const UNMARK_SESSION_SQL: &str = "DELETE FROM im_privacy_session WHERE uid = ? AND room_id = ?";
const LIST_SESSION_SQL: &str = "SELECT room_id FROM im_privacy_session WHERE uid = ?";
const IS_PRIVATE_SQL: &str =
    "SELECT 1 AS present FROM im_privacy_session WHERE uid = ? AND room_id = ?";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultStatusVO {
    pub configured: bool,
    pub unlocked: bool,
    pub failures: u32,
    pub lock_remaining_ms: u64,
    pub auth_verifier: Option<String>,
}

fn now_ms() -> u64 {
    chrono::Utc::now().timestamp_millis() as u64
}

pub async fn load_state(db: &DatabaseConnection, uid: &str) -> Result<Option<VaultState>, String> {
    let row = db
        .query_one(Statement::from_sql_and_values(
            db.get_database_backend(),
            LOAD_STATE_SQL,
            [uid.into()],
        ))
        .await
        .map_err(|e| format!("load privacy vault state: {e}"))?;
    match row {
        Some(r) => {
            let json = r
                .try_get::<String>("", "state_json")
                .map_err(|e| e.to_string())?;
            let state: VaultState =
                serde_json::from_str(&json).map_err(|e| format!("parse vault state: {e}"))?;
            Ok(Some(state))
        }
        None => Ok(None),
    }
}

async fn save_state(db: &DatabaseConnection, state: &VaultState) -> Result<(), String> {
    let json = serde_json::to_string(state).map_err(|e| e.to_string())?;
    db.execute(Statement::from_sql_and_values(
        db.get_database_backend(),
        SAVE_STATE_SQL,
        [
            state.uid.clone().into(),
            json.into(),
            state.auth_verifier.clone().into(),
            state.failures.into(),
            state.locked_until_ms.map(|v| v as i64).into(),
            now_ms().into(),
        ],
    ))
    .await
    .map_err(|e| format!("save privacy vault state: {e}"))?;
    Ok(())
}

/// 首次设置隐私密码；成功后仍保持锁定，必须显式 unlock 才派生并驻留 KEK。
pub async fn setup(
    db: &DatabaseConnection,
    vault_slot: &Mutex<Option<PrivacyVault>>,
    uid: &str,
    password: &str,
) -> Result<String, String> {
    if load_state(db, uid).await?.is_some() {
        return Err("VAULT_ALREADY_SETUP".to_string());
    }
    let vault = PrivacyVault::new(uid.to_string(), password, Argon2Params::default())
        .map_err(|e| e.to_string())?;
    let verifier = vault.auth_verifier_hex();
    save_state(db, &vault.export_state()).await?;
    *vault_slot.lock().await = None;
    Ok(verifier)
}

/// 校验隐私密码并解锁；失败计数与锁定截止时刻持久化，重启无法绕过。
pub async fn unlock(
    db: &DatabaseConnection,
    vault_slot: &Mutex<Option<PrivacyVault>>,
    uid: &str,
    password: &str,
) -> Result<VaultStatusVO, String> {
    let mut state = load_state(db, uid)
        .await?
        .ok_or_else(|| "VAULT_NOT_SETUP".to_string())?;
    let mut vault = PrivacyVault::from_state(state.clone()).map_err(|e| e.to_string())?;
    let now = now_ms();
    let result = vault.unlock(password, now);
    state = vault.export_state();
    save_state(db, &state).await?;

    match result {
        Ok(()) => {
            *vault_slot.lock().await = Some(vault);
            Ok(status_from(&state, true))
        }
        Err(e) => {
            *vault_slot.lock().await = None;
            // 将 VaultError 映射为可判定的前端错误码
            let code = match e {
                e2ee_core::privacy_vault::VaultError::Locked { .. } => "VAULT_LOCKED",
                e2ee_core::privacy_vault::VaultError::WrongPassword => "VAULT_WRONG_PASSWORD",
                _ => "VAULT_UNLOCK_FAILED",
            };
            Err(format!(
                "{code}:{}",
                status_from(&state, false).lock_remaining_ms
            ))
        }
    }
}

pub async fn lock(vault_slot: &Mutex<Option<PrivacyVault>>) -> Result<VaultStatusVO, String> {
    *vault_slot.lock().await = None;
    Ok(VaultStatusVO {
        configured: true,
        unlocked: false,
        failures: 0,
        lock_remaining_ms: 0,
        auth_verifier: None,
    })
}

fn status_from(state: &VaultState, unlocked: bool) -> VaultStatusVO {
    VaultStatusVO {
        configured: true,
        unlocked,
        failures: state.failures,
        lock_remaining_ms: {
            let now = now_ms();
            state.locked_until_ms.unwrap_or(0).saturating_sub(now)
        },
        auth_verifier: Some(state.auth_verifier.clone()),
    }
}

pub async fn status(
    db: &DatabaseConnection,
    vault_slot: &Mutex<Option<PrivacyVault>>,
    uid: &str,
) -> Result<VaultStatusVO, String> {
    match load_state(db, uid).await? {
        Some(state) => {
            let unlocked = vault_slot.lock().await.is_some();
            Ok(status_from(&state, unlocked))
        }
        None => Ok(VaultStatusVO {
            configured: false,
            unlocked: false,
            failures: 0,
            lock_remaining_ms: 0,
            auth_verifier: None,
        }),
    }
}

fn require_unlocked<'a>(
    guard: &'a Option<PrivacyVault>,
    uid: &str,
) -> Result<&'a PrivacyVault, String> {
    match guard {
        Some(v) if v.uid() == uid => Ok(v),
        _ => Err("VAULT_LOCKED".to_string()),
    }
}

pub async fn seal_record(
    db: &DatabaseConnection,
    vault_slot: &Mutex<Option<PrivacyVault>>,
    uid: &str,
    record_type: &str,
    record_id: &str,
    plaintext: &str,
) -> Result<String, String> {
    let guard = vault_slot.lock().await;
    let vault = require_unlocked(&guard, uid)?;
    let rec = vault
        .encrypt_record(record_type, record_id, plaintext)
        .map_err(|e| e.to_string())?;
    let json = serde_json::to_string(&rec).map_err(|e| e.to_string())?;
    db.execute(Statement::from_sql_and_values(
        db.get_database_backend(),
        UPSERT_RECORD_SQL,
        [
            uid.into(),
            record_type.into(),
            record_id.into(),
            json.clone().into(),
            now_ms().into(),
        ],
    ))
    .await
    .map_err(|e| format!("save vault record: {e}"))?;
    Ok(json)
}

pub async fn open_record(
    db: &DatabaseConnection,
    vault_slot: &Mutex<Option<PrivacyVault>>,
    uid: &str,
    record_type: &str,
    record_id: &str,
) -> Result<String, String> {
    let guard = vault_slot.lock().await;
    let vault = require_unlocked(&guard, uid)?;
    let row = db
        .query_one(Statement::from_sql_and_values(
            db.get_database_backend(),
            LOAD_RECORD_SQL,
            [uid.into(), record_type.into(), record_id.into()],
        ))
        .await
        .map_err(|e| format!("load vault record: {e}"))?
        .ok_or_else(|| "VAULT_RECORD_NOT_FOUND".to_string())?;
    let json = row
        .try_get::<String>("", "payload_json")
        .map_err(|e| e.to_string())?;
    let rec: VaultRecord =
        serde_json::from_str(&json).map_err(|e| format!("parse vault record: {e}"))?;
    vault.decrypt_record(&rec).map_err(|e| e.to_string())
}

pub async fn mark_session(
    db: &DatabaseConnection,
    uid: &str,
    room_id: &str,
    is_private: bool,
) -> Result<(), String> {
    let sql = if is_private {
        MARK_SESSION_SQL
    } else {
        UNMARK_SESSION_SQL
    };
    let params: Vec<sea_orm::Value> = if is_private {
        vec![
            uid.into(),
            room_id.into(),
            sea_orm::Value::String(None),
            now_ms().into(),
        ]
    } else {
        vec![uid.into(), room_id.into()]
    };
    db.execute(Statement::from_sql_and_values(
        db.get_database_backend(),
        sql,
        params,
    ))
    .await
    .map_err(|e| format!("mark privacy session: {e}"))?;
    Ok(())
}

pub async fn list_private_rooms(db: &DatabaseConnection, uid: &str) -> Result<Vec<String>, String> {
    let rows = db
        .query_all(Statement::from_sql_and_values(
            db.get_database_backend(),
            LIST_SESSION_SQL,
            [uid.into()],
        ))
        .await
        .map_err(|e| format!("list privacy sessions: {e}"))?;
    rows.iter()
        .map(|r| {
            r.try_get::<String>("", "room_id")
                .map_err(|e| e.to_string())
        })
        .collect()
}

pub async fn is_private_room(
    db: &DatabaseConnection,
    uid: &str,
    room_id: &str,
) -> Result<bool, String> {
    let row = db
        .query_one(Statement::from_sql_and_values(
            db.get_database_backend(),
            IS_PRIVATE_SQL,
            [uid.into(), room_id.into()],
        ))
        .await
        .map_err(|e| format!("check privacy session: {e}"))?;
    Ok(row.is_some())
}
