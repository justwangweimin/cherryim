//! P3 Android 原生防护桥：FLAG_SECURE 防截屏开关、调试器检测。
//!
//! 复用 splash.rs / media_name.rs 的 JNI 模式：
//! `ndk_context::android_context()` → JavaVM → attach_current_thread →
//! 直接调用 MainActivity 实例方法（`setSecure` / `debuggerConnected`）。
//!
//! 所有入口均 catch_unwind 包裹：panic 无法跨 JNI 边界 unwind，会直接 SIGABRT。

#[cfg(target_os = "android")]
mod platform {
    use jni::{
        JavaVM,
        objects::{JObject, JValue},
    };

    /// FLAG_SECURE 开关（策略驱动）。失败只记日志，不 panic。
    pub fn set_secure(enabled: bool) {
        let result = std::panic::catch_unwind(|| set_secure_inner(enabled));
        match result {
            Ok(Ok(())) => tracing::info!("[CherryGuard] FLAG_SECURE -> {enabled}"),
            Ok(Err(err)) => tracing::error!("[CherryGuard] set_secure({enabled}) failed: {err}"),
            Err(_) => tracing::error!("[CherryGuard] set_secure panicked"),
        }
    }

    fn set_secure_inner(enabled: bool) -> Result<(), jni::errors::Error> {
        let ctx = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }?;
        let mut env = vm.attach_current_thread()?;
        let activity = unsafe { JObject::from_raw(ctx.context() as jni::sys::jobject) };

        let result = env.call_method(
            &activity,
            "setSecure",
            "(Z)V",
            &[JValue::Bool(enabled as u8)],
        );

        let _ = activity.into_raw();

        result.map(|_| ()).map_err(|err| {
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_describe();
                let _ = env.exception_clear();
            }
            err
        })
    }

    /// 清空系统剪贴板（P2 剪贴板隔离的 Android 落地）。
    pub fn clear_clipboard() {
        let result = std::panic::catch_unwind(clear_clipboard_inner);
        match result {
            Ok(Ok(())) => tracing::info!("[CherryGuard] clipboard cleared"),
            Ok(Err(err)) => tracing::error!("[CherryGuard] clear_clipboard failed: {err}"),
            Err(_) => tracing::error!("[CherryGuard] clear_clipboard panicked"),
        }
    }

    fn clear_clipboard_inner() -> Result<(), jni::errors::Error> {
        let ctx = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }?;
        let mut env = vm.attach_current_thread()?;
        let activity = unsafe { JObject::from_raw(ctx.context() as jni::sys::jobject) };

        let result = env.call_method(&activity, "clearClipboard", "()V", &[]);

        let _ = activity.into_raw();

        result.map(|_| ()).map_err(|err| {
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_describe();
                let _ = env.exception_clear();
            }
            err
        })
    }

    /// 调试器附加检测。任何异常一律返回 false（fail-open 只影响 finding 计数，
    /// 与 PC 端 IsDebuggerPresent 异常语义一致：查不到就当作没有）。
    pub fn debugger_connected() -> bool {
        let result = std::panic::catch_unwind(debugger_connected_inner);
        match result {
            Ok(Ok(v)) => v,
            Ok(Err(err)) => {
                tracing::warn!("[CherryGuard] debugger_connected failed: {err}");
                false
            }
            Err(_) => {
                tracing::warn!("[CherryGuard] debugger_connected panicked");
                false
            }
        }
    }

    fn debugger_connected_inner() -> Result<bool, jni::errors::Error> {
        let ctx = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }?;
        let mut env = vm.attach_current_thread()?;
        let activity = unsafe { JObject::from_raw(ctx.context() as jni::sys::jobject) };

        let result = env.call_method(&activity, "debuggerConnected", "()Z", &[]);

        let _ = activity.into_raw();

        result.and_then(|v| v.z()).map_err(|err| {
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_describe();
                let _ = env.exception_clear();
            }
            err
        })
    }
}

#[cfg(not(target_os = "android"))]
mod platform {
    pub fn set_secure(_enabled: bool) {}
    pub fn debugger_connected() -> bool {
        false
    }
    pub fn clear_clipboard() {}
}

pub use platform::{clear_clipboard, debugger_connected, set_secure};
