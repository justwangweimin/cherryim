//! P2 环境对抗与剪贴板隔离命令层。

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::AppData;
use crate::security::env_guard::{self, EnvGuardPolicyReq};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvVerdictVO {
    pub level: String,
    pub blocked_by: Vec<String>,
    pub warns: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrelightVO {
    pub room_id: String,
    pub level: String,
    pub blocked_by: Vec<String>,
    pub warns: Vec<String>,
    /// 保险箱是否已解锁（P1）
    pub vault_unlocked: bool,
    /// 防截屏窗口守护是否可用（Windows）
    pub screenshot_guard_supported: bool,
    /// 复制内容自动清空秒数（策略 clipboard.clearAfterSeconds）
    pub clipboard_clear_seconds: u64,
    pub checked_at: u64,
}

#[tauri::command]
pub fn security_env_scan(policy: EnvGuardPolicyReq) -> Result<EnvVerdictVO, String> {
    let verdict = env_guard::scan(&policy);
    Ok(to_vo(&verdict))
}

/// 会话前预检：进入高敏会话前的环境检测报告。
#[tauri::command]
pub async fn security_prelight(
    room_id: String,
    clipboard_clear_seconds: Option<u64>,
    policy: EnvGuardPolicyReq,
    state: State<'_, AppData>,
) -> Result<PrelightVO, String> {
    let verdict = env_guard::scan(&policy);
    let vault_unlocked = state.privacy_vault.lock().await.is_some();
    Ok(PrelightVO {
        room_id,
        level: format!("{:?}", verdict.level).to_uppercase(),
        blocked_by: verdict.blocked_by,
        warns: verdict.warns,
        vault_unlocked,
        screenshot_guard_supported: cfg!(target_os = "windows"),
        clipboard_clear_seconds: clipboard_clear_seconds.unwrap_or(30),
        checked_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0),
    })
}

/// 高敏会话复制内容 N 秒后自动清空。
#[tauri::command]
pub fn security_clipboard_arm_clear(seconds: u64) -> Result<(), String> {
    env_guard::arm_clipboard_clear(seconds);
    Ok(())
}

/// 立即清空剪贴板（退出高敏会话时调用）。
#[tauri::command]
pub fn security_clipboard_clear_now() -> Result<(), String> {
    env_guard::clear_clipboard()
}

/// 启动录音软件轮询（3s 间隔，命中变化发 `security-recorder` 事件）。
#[tauri::command]
pub fn security_recorder_watch_start(
    policy: EnvGuardPolicyReq,
    app: AppHandle,
) -> Result<(), String> {
    env_guard::start_recorder_watch(policy, app);
    Ok(())
}

#[tauri::command]
pub fn security_recorder_watch_stop() -> Result<(), String> {
    env_guard::stop_recorder_watch();
    Ok(())
}

fn to_vo(verdict: &e2ee_core::env_guard::EnvVerdict) -> EnvVerdictVO {
    use e2ee_core::env_guard::VerdictLevel;
    EnvVerdictVO {
        level: match verdict.level {
            VerdictLevel::Clean => "CLEAN".to_string(),
            VerdictLevel::Warn => "WARN".to_string(),
            VerdictLevel::Blocked => "BLOCKED".to_string(),
        },
        blocked_by: verdict.blocked_by.clone(),
        warns: verdict.warns.clone(),
    }
}
