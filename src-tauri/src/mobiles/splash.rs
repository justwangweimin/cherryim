#[cfg(target_os = "ios")]
mod platform {
    unsafe extern "C" {
        fn cherryim_show_splashscreen();
        fn cherryim_hide_splashscreen();
    }

    pub fn show() {
        unsafe { cherryim_show_splashscreen() };
    }

    pub fn hide() {
        unsafe { cherryim_hide_splashscreen() };
    }
}

#[cfg(target_os = "android")]
mod platform {
    use jni::{JavaVM, objects::JObject};

    fn invoke(method: &str) -> Result<(), jni::errors::Error> {
        let ctx = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }?;
        let mut env = vm.attach_current_thread()?;
        let activity = unsafe { JObject::from_raw(ctx.context() as jni::sys::jobject) };

        // 直接调用Activity实例的方法，不使用静态方法
        let result = env.call_method(&activity, method, "()V", &[]);

        let _ = activity.into_raw();

        result.map(|_| ()).map_err(|err| {
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_describe();
                let _ = env.exception_clear();
            }
            err
        })
    }

    // 这些函数经 Tauri command 从 JNI 回调（Java_com_*_Rust_ipc）调用。
    // panic 无法跨 FFI unwind，会直接 SIGABRT，因此在此捕获并记录。
    pub fn show() {
        let result = std::panic::catch_unwind(|| invoke("show"));
        match result {
            Ok(Err(err)) => tracing::error!("[Splashscreen] failed to show on Android: {}", err),
            Err(_) => tracing::error!("[Splashscreen] panicked while showing on Android"),
            _ => {}
        }
    }

    pub fn hide() {
        let result = std::panic::catch_unwind(|| invoke("hide"));
        match result {
            Ok(Err(err)) => tracing::error!("[Splashscreen] failed to hide on Android: {}", err),
            Err(_) => tracing::error!("[Splashscreen] panicked while hiding on Android"),
            _ => {}
        }
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod platform {
    pub fn show() {}
    pub fn hide() {}
}

pub fn show() {
    platform::show();
}

pub fn hide() {
    platform::hide();
}

/// Tauri command: 隐藏启动画面（由前端调用）
#[tauri::command]
pub fn hide_splash_screen() -> Result<(), String> {
    tracing::info!("hide_splash_screen called from frontend");
    hide();
    Ok(())
}
