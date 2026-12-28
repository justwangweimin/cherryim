//! 窗口级防截屏：Windows 使用 SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)，
//! Android（P3）经 JNI 使用 FLAG_SECURE，iOS（P4）经 ObjC++ 桥使用
//! secureTextEntry 遮蔽（iOS 无窗口级防截屏 API，这是业界标准等效方案）。
//! 其余平台与设计文档 §6 一致，只能检测 + 焚毁 + 水印，不能系统级阻止。

use tauri::{AppHandle, Manager};

#[cfg(target_os = "windows")]
mod win32 {
    const WDA_NONE: u32 = 0x0000_0000;
    const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;

    use std::ffi::c_void;

    unsafe extern "system" {
        fn SetWindowDisplayAffinity(hwnd: *mut c_void, affinity: u32) -> i32;
    }

    pub fn set_exclude_from_capture(hwnd: *mut c_void, enabled: bool) -> Result<(), String> {
        let affinity = if enabled {
            WDA_EXCLUDEFROMCAPTURE
        } else {
            WDA_NONE
        };
        // SAFETY: hwnd 来自当前进程的 Tauri 主窗口，生命周期由窗口管理；单次 Win32 API 调用。
        let ok = unsafe { SetWindowDisplayAffinity(hwnd, affinity) };
        if ok == 0 {
            Err("SetWindowDisplayAffinity failed".to_string())
        } else {
            Ok(())
        }
    }
}

/// 对主窗口启用/关闭窗口级防截屏。Windows 用 WDA_EXCLUDEFROMCAPTURE，Android 用 FLAG_SECURE。
/// 其余平台返回 false（由检测与水印兜底）。
pub fn set_guard(app: &AppHandle, enabled: bool) -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        let window = app
            .get_webview_window("home")
            .or_else(|| app.webview_windows().values().next().cloned())
            .ok_or_else(|| "no main window for screenshot guard".to_string())?;
        let hwnd = window.hwnd().map_err(|e| format!("hwnd: {e}"))?;
        win32::set_exclude_from_capture(hwnd.0, enabled)?;
        Ok(true)
    }
    #[cfg(target_os = "android")]
    {
        // P3：经 JNI 调 MainActivity.setSecure —— FLAG_SECURE 系统级防截屏。
        let _ = app;
        crate::mobiles::security::set_secure(enabled);
        Ok(true)
    }
    #[cfg(target_os = "ios")]
    {
        // P4：经 ObjC++ C ABI 桥调 CherryGuardBridge —— secureTextEntry 遮蔽。
        let _ = app;
        crate::mobiles::security::set_secure(enabled);
        Ok(true)
    }
    #[cfg(not(any(target_os = "windows", target_os = "android", target_os = "ios")))]
    {
        let _ = (app, enabled);
        Ok(false)
    }
}
