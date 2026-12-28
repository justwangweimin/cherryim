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

    /// P4 原生录音会话检测：其他应用正在录音（AudioService 活跃配置含外部 uid）。
    pub fn recording_active() -> bool {
        let result = std::panic::catch_unwind(recording_active_inner);
        match result {
            Ok(Ok(v)) => v,
            Ok(Err(err)) => {
                tracing::warn!("[CherryGuard] recording_active failed: {err}");
                false
            }
            Err(_) => {
                tracing::warn!("[CherryGuard] recording_active panicked");
                false
            }
        }
    }

    fn recording_active_inner() -> Result<bool, jni::errors::Error> {
        let ctx = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }?;
        let mut env = vm.attach_current_thread()?;
        let activity = unsafe { JObject::from_raw(ctx.context() as jni::sys::jobject) };

        let result = env.call_method(&activity, "recordingActive", "()Z", &[]);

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

/// P4 iOS 原生防护桥：经 ObjC++（gen/apple/Sources/cherryim/CherryGuardBridge.mm）
/// 暴露的 C ABI 函数。符号在 Xcode 链接期由 ObjC 源提供，
/// cargo check（不链接）在任意主机可验证。
#[cfg(target_os = "ios")]
mod platform {
    unsafe extern "C" {
        /// secureTextEntry 遮蔽开关（等效 Android FLAG_SECURE / Windows WDA_EXCLUDEFROMCAPTURE）。
        fn cherryim_set_secure(enabled: bool);
        /// UIPasteboard 清空。
        fn cherryim_clear_clipboard();
    }

    pub fn set_secure(enabled: bool) {
        unsafe { cherryim_set_secure(enabled) };
        tracing::info!("[CherryGuard] iOS secure mask -> {enabled}");
    }

    pub fn clear_clipboard() {
        unsafe { cherryim_clear_clipboard() };
        tracing::info!("[CherryGuard] iOS clipboard cleared");
    }

    const CTL_KERN: i32 = 1;
    const KERN_PROC: i32 = 14;
    const KERN_PROC_PID: i32 = 1;
    /// P_TRACED：进程被调试器 ptrace 附加（macOS/iOS BSD 内核）。
    const P_TRACED: i32 = 0x0000_0800;

    // extern_proc（64 位 darwin）：7 个指针 + 4 个 i32，p_flag 位于偏移 60。
    #[repr(C)]
    struct ExternProc {
        p_un: usize,
        p_vmspace: usize,
        p_cred: usize,
        p_fd: usize,
        p_stats: usize,
        p_limit: usize,
        p_pgrp: usize,
        p_siglist: i32,
        p_flag: i32,
        p_sigcatch: u32,
        p_sigignore: u32,
    }

    // kinfo_proc = extern_proc + eproc，arm64/x86_64 上总大小 648 字节。
    #[repr(C)]
    struct KInfoProc {
        kp_proc: ExternProc,
        kp_eproc_pad: [u8; 576],
    }

    const _: () = {
        assert!(
            std::mem::size_of::<KInfoProc>() == 648,
            "kinfo_proc layout drift"
        );
    };

    unsafe extern "C" {
        fn sysctl(
            mib: *mut i32,
            miblen: u32,
            oldp: *mut u8,
            oldlenp: *mut usize,
            newp: *mut u8,
            newlen: usize,
        ) -> i32;
        fn getpid() -> i32;
    }

    /// P4 iOS 调试器附加检测（Rust 原生，无需 Swift）：
    /// sysctl(KERN_PROC_PID, getpid) → kp_proc.p_flag & P_TRACED。
    pub fn debugger_connected() -> bool {
        let mut mib = [CTL_KERN, KERN_PROC, KERN_PROC_PID, 0];
        mib[3] = unsafe { getpid() };
        let mut proc = KInfoProc {
            kp_proc: ExternProc {
                p_un: 0,
                p_vmspace: 0,
                p_cred: 0,
                p_fd: 0,
                p_stats: 0,
                p_limit: 0,
                p_pgrp: 0,
                p_siglist: 0,
                p_flag: 0,
                p_sigcatch: 0,
                p_sigignore: 0,
            },
            kp_eproc_pad: [0; 576],
        };
        let mut size = std::mem::size_of::<KInfoProc>();
        // SAFETY: mib 为 4 元素 KERN_PROC_PID 查询；缓冲区大小已显式传入。
        let ok = unsafe {
            sysctl(
                mib.as_mut_ptr(),
                4,
                (&mut proc as *mut KInfoProc).cast::<u8>(),
                &mut size,
                std::ptr::null_mut(),
                0,
            )
        };
        ok == 0 && (proc.kp_proc.p_flag & P_TRACED) != 0
    }

    /// iOS 沙箱无第三方录音检测公开 API（isOtherAudioPlaying 是播放检测，
    /// 会误报音乐 App），诚实降级返回 false；录屏（屏幕录制）检测由
    /// ObjC++ 层 UIScreen.capturedDidChangeNotification 事件链覆盖。
    pub fn recording_active() -> bool {
        false
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod platform {
    pub fn set_secure(_enabled: bool) {}
    pub fn debugger_connected() -> bool {
        false
    }
    pub fn clear_clipboard() {}
    pub fn recording_active() -> bool {
        false
    }
}

pub use platform::{clear_clipboard, debugger_connected, recording_active, set_secure};
