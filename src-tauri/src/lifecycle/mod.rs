//! 消息生命周期：本地密文/明文记录的物理销毁与阅后即焚清扫。

use sea_orm::{ConnectionTrait, DatabaseConnection, Statement};
use std::time::{SystemTime, UNIX_EPOCH};

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}

/// 本地物理删除指定消息（含附件字段），SQLite secure_delete 由连接参数控制，
/// 删除前先清空 body 以缩短敏感数据驻留窗口。
pub async fn purge_messages(db: &DatabaseConnection, ids: &[String]) -> Result<u64, String> {
    if ids.is_empty() {
        return Ok(0);
    }
    // 先清空内容（快速缩小明文/密文残留），再物理删除行
    let quoted: Vec<String> = ids
        .iter()
        .map(|id| format!("'{}'", id.replace('\'', "''")))
        .collect();
    db.execute(Statement::from_string(
        db.get_database_backend(),
        format!(
            "UPDATE im_message SET body = NULL WHERE id IN ({})",
            quoted.join(",")
        ),
    ))
    .await
    .map_err(|e| format!("purge clear body: {e}"))?;
    let res = db
        .execute(Statement::from_string(
            db.get_database_backend(),
            format!("DELETE FROM im_message WHERE id IN ({})", quoted.join(",")),
        ))
        .await
        .map_err(|e| format!("purge delete: {e}"))?;
    Ok(res.rows_affected())
}

/// 本地物理删除整个会话的消息。
pub async fn purge_room(db: &DatabaseConnection, room_id: &str) -> Result<u64, String> {
    let res = db
        .execute(Statement::from_string(
            db.get_database_backend(),
            format!(
                "DELETE FROM im_message WHERE room_id = '{}'",
                room_id.replace('\'', "''")
            ),
        ))
        .await
        .map_err(|e| format!("purge room: {e}"))?;
    Ok(res.rows_affected())
}

/// 清扫本地到期的阅后即焚消息（离线兜底）：burn_at 已过期的消息直接销毁。
pub async fn sweep_burned(db: &DatabaseConnection) -> Result<u64, String> {
    let now = now_ms();
    let res = db
        .execute(Statement::from_string(
            db.get_database_backend(),
            format!("DELETE FROM im_message WHERE burn_at IS NOT NULL AND burn_at <= {now}"),
        ))
        .await
        .map_err(|e| format!("sweep burned: {e}"))?;
    Ok(res.rows_affected())
}

/// 标记本地已读（阅后即焚）：仅首次生效。
pub async fn mark_read_local(
    db: &DatabaseConnection,
    msg_id: &str,
    burn_at_ms: i64,
) -> Result<bool, String> {
    let res = db
        .execute(Statement::from_string(
            db.get_database_backend(),
            format!(
                "UPDATE im_message SET read_at = {now}, burn_at = {burn_at_ms} WHERE id = '{}' AND read_at IS NULL",
                msg_id.replace('\'', "''"),
                now = now_ms()
            ),
        ))
        .await
        .map_err(|e| format!("mark read: {e}"))?;
    Ok(res.rows_affected() > 0)
}
