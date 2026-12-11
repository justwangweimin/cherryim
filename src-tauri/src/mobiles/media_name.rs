//! Android 端文件名还原。
//!
//! Android PhotoPicker / 系统选择器返回给 WebView 的 `File.name` 常常只是
//! MediaStore 的 `_id`（例如 `32.png`），真实文件名被丢掉。这里在文件进入
//! 上传流程之前，用 `_id` 回查媒体库，把原始文件名找回来。
//!
//! 非 Android 平台直接返回 `None`，调用方保持原文件名。

/// 从形如 `32.png` / `32` 的文件名中解析出 MediaStore `_id`。
///
/// 只有当整串都是数字（可带一个扩展名）时才会被认定为 media id，
/// 避免把 `2026-report.pdf` 这类正常文件名误判。
fn parse_media_id(file_name: &str) -> Option<&str> {
    let (stem, ext) = match file_name.rfind('.') {
        Some(idx) if idx > 0 => (&file_name[..idx], Some(&file_name[idx + 1..])),
        _ => (file_name, None),
    };
    if stem.is_empty() || !stem.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if let Some(ext) = ext {
        if ext.is_empty() || !ext.chars().all(|c| c.is_ascii_alphanumeric()) {
            return None;
        }
    }
    Some(stem)
}

#[cfg(target_os = "android")]
mod platform {
    use jni::{
        JavaVM,
        objects::{JObject, JString, JValue},
    };

    /// 调用 MainActivity.queryMediaDisplayName(mediaId) 回查真实文件名。
    pub fn query_display_name(media_id: i64) -> Option<String> {
        let ctx = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
        let mut env = vm.attach_current_thread().ok()?;
        let activity = unsafe { JObject::from_raw(ctx.context() as jni::sys::jobject) };

        let result = env.call_method(
            &activity,
            "queryMediaDisplayName",
            "(J)Ljava/lang/String;",
            &[JValue::Long(media_id)],
        );

        let _ = activity.into_raw();

        match result {
            Ok(value) => {
                let obj = value.l().ok()?;
                let jstr = JString::from(obj);
                let java_str = env.get_string(&jstr).ok()?;
                let text = String::from(java_str);
                if text.is_empty() { None } else { Some(text) }
            }
            Err(err) => {
                if env.exception_check().unwrap_or(false) {
                    let _ = env.exception_describe();
                    let _ = env.exception_clear();
                }
                tracing::warn!("[MediaName] queryMediaDisplayName failed: {}", err);
                None
            }
        }
    }
}

#[cfg(not(target_os = "android"))]
mod platform {
    pub fn query_display_name(_media_id: i64) -> Option<String> {
        None
    }
}

/// Tauri command: 传入选择器给出的文件名，若它是 MediaStore `_id` 形式，
/// 返回媒体库中的真实文件名；否则原样返回。
#[tauri::command]
pub fn resolve_media_display_name(file_name: String) -> String {
    let trimmed = file_name.trim();
    if trimmed.is_empty() {
        return file_name;
    }
    let Some(media_id) = parse_media_id(trimmed) else {
        return file_name;
    };
    let Ok(media_id) = media_id.parse::<i64>() else {
        return file_name;
    };
    match platform::query_display_name(media_id) {
        Some(real) if !real.is_empty() => {
            tracing::info!("[MediaName] resolved media id {media_id} -> {real}");
            real
        }
        _ => {
            tracing::info!("[MediaName] no media name found for id {media_id}, keep {trimmed}");
            file_name
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse_media_id;

    #[test]
    fn parses_numeric_stems() {
        assert_eq!(parse_media_id("32.png"), Some("32"));
        assert_eq!(parse_media_id("1024"), Some("1024"));
    }

    #[test]
    fn rejects_real_names() {
        assert_eq!(parse_media_id("test-upload-image.png"), None);
        assert_eq!(parse_media_id("2026-report.pdf"), None);
        assert_eq!(parse_media_id(".png"), None);
        assert_eq!(parse_media_id("abc.png"), None);
    }
}
