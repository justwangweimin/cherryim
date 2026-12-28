//! 原生手势入口：桌面全局热键，移动端屏内手势由前端桥接。

use tauri::{AppHandle, Emitter};

use crate::security::PRIVACY_GESTURE_EVENT;

pub const DEFAULT_PRIVACY_SHORTCUT: &str = "Ctrl+Alt+Shift+P";

#[cfg(desktop)]
pub fn register_desktop_gesture(app: &AppHandle) -> Result<(), String> {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

    let shortcut: Shortcut = DEFAULT_PRIVACY_SHORTCUT
        .parse()
        .map_err(|e| format!("parse privacy shortcut: {e}"))?;
    let handle = app.clone();
    app.global_shortcut()
        .on_shortcut(shortcut, move |_app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                if let Err(e) = handle.emit(
                    PRIVACY_GESTURE_EVENT,
                    serde_json::json!({
                        "source": "globalHotkey",
                        "shortcut": DEFAULT_PRIVACY_SHORTCUT,
                    }),
                ) {
                    tracing::warn!("emit privacy gesture failed: {e}");
                }
            }
        })
        .map_err(|e| format!("register privacy shortcut: {e}"))?;
    Ok(())
}

#[cfg(not(desktop))]
pub fn register_desktop_gesture(_app: &AppHandle) -> Result<(), String> {
    Ok(())
}

/// 移动端屏内手势（如三指上滑 / Back Tap）触发后由前端调用，统一发原生事件。
pub fn emit_touch_gesture(app: &AppHandle, source: &str) -> Result<(), String> {
    app.emit(
        PRIVACY_GESTURE_EVENT,
        serde_json::json!({ "source": source }),
    )
    .map_err(|e| format!("emit touch gesture: {e}"))
}
