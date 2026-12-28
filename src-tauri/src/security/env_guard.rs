//! P2 环境对抗：Windows 进程枚举、调试器检测、录音软件轮询。
//! 裁决逻辑复用 e2ee-core::env_guard（纯逻辑层）。

use e2ee_core::env_guard::{EnvFinding, EnvGuardPolicy, EnvVerdict, FindingKind, assess};
use tauri::{AppHandle, Emitter};

pub const RECORDER_EVENT: &str = "security-recorder";
pub const RECORDER_INTERVAL_MS: u64 = 3000;

#[cfg(target_os = "windows")]
mod platform {
    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;

    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }

    unsafe extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> isize;
        fn Process32FirstW(handle: isize, entry: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(handle: isize, entry: *mut ProcessEntry32W) -> i32;
        fn CloseHandle(handle: isize) -> i32;
        fn IsDebuggerPresent() -> i32;
        fn CheckRemoteDebuggerPresent(handle: isize, debugger_present: *mut i32) -> i32;
    }

    /// 枚举全部进程的可执行文件名。
    pub fn list_process_names() -> Vec<String> {
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snapshot == -1 {
            return vec![];
        }
        let mut names = Vec::new();
        let mut entry = ProcessEntry32W {
            dw_size: std::mem::size_of::<ProcessEntry32W>() as u32,
            cnt_usage: 0,
            th32_process_id: 0,
            th32_default_heap_id: 0,
            th32_module_id: 0,
            cnt_threads: 0,
            th32_parent_process_id: 0,
            pc_pri_class_base: 0,
            dw_flags: 0,
            sz_exe_file: [0; 260],
        };
        // SAFETY: entry 已按 size_of 初始化 dwSize，句柄来自本次快照，枚举后关闭。
        unsafe {
            if Process32FirstW(snapshot, &mut entry) != 0 {
                loop {
                    let len = entry
                        .sz_exe_file
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.sz_exe_file.len());
                    names.push(String::from_utf16_lossy(&entry.sz_exe_file[..len]));
                    if Process32NextW(snapshot, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snapshot);
        }
        names
    }

    /// 本地 + 远程调试器附加检测。
    pub fn debugger_detected() -> bool {
        // SAFETY: 单次 Win32 API 查询；-1 为 GetCurrentProcess 伪句柄。
        let local = unsafe { IsDebuggerPresent() } != 0;
        let mut remote = 0;
        let remote_ok = unsafe { CheckRemoteDebuggerPresent(-1isize, &mut remote) } != 0;
        local || (remote_ok && remote != 0)
    }

    /// 桌面端录音防护走进程名单轮询（warn_processes），无原生会话检测。
    pub fn recording_detected() -> bool {
        false
    }
}

#[cfg(target_os = "android")]
mod platform {
    /// Android 10+ 无第三方进程枚举权限，block/warn 进程名单在移动端
    /// 不产生 findings（管理端策略照发，客户端无感）。不伪造能力。
    pub fn list_process_names() -> Vec<String> {
        vec![]
    }

    /// P4 录音检测升级：Android 10+ 无第三方进程枚举权限，但 AudioService
    /// 的活跃录音配置可以经 JNI 查询（其他应用正在录音 → Recorder finding）。
    pub fn recording_detected() -> bool {
        crate::mobiles::security::recording_active()
    }

    /// 调试器附加检测：经 JNI 调 android.os.Debug.isDebuggerConnected/waitingForDebugger。
    pub fn debugger_detected() -> bool {
        crate::mobiles::security::debugger_connected()
    }
}

#[cfg(target_os = "ios")]
mod platform {
    /// iOS 沙箱无进程枚举能力，名单恒空。
    pub fn list_process_names() -> Vec<String> {
        vec![]
    }

    /// P4 iOS：调试器检测走 Rust 原生 sysctl（mobiles::security），
    /// 录音检测为沙箱诚实降级（录屏由 ObjC++ 层 UIScreen 事件链覆盖）。
    pub fn recording_detected() -> bool {
        crate::mobiles::security::recording_active()
    }

    pub fn debugger_detected() -> bool {
        crate::mobiles::security::debugger_connected()
    }
}

#[cfg(not(any(target_os = "windows", target_os = "android", target_os = "ios")))]
mod platform {
    pub fn list_process_names() -> Vec<String> {
        vec![]
    }

    pub fn recording_detected() -> bool {
        false
    }

    pub fn debugger_detected() -> bool {
        false
    }
}

/// 前端下发的策略（来自策略快照 envGuard 字段）。
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvGuardPolicyReq {
    #[serde(default = "default_true")]
    pub block_debugger: bool,
    #[serde(default)]
    pub block_processes: Vec<String>,
    #[serde(default)]
    pub warn_processes: Vec<String>,
}

fn default_true() -> bool {
    true
}

impl EnvGuardPolicyReq {
    pub fn to_core_policy(&self) -> EnvGuardPolicy {
        EnvGuardPolicy {
            block_debugger: self.block_debugger,
            block_processes: self.block_processes.clone(),
            warn_processes: self.warn_processes.clone(),
        }
    }
}

/// 环境扫描裁决：进程 + 调试器 + 原生录音会话 → findings → assess。
pub fn scan(policy: &EnvGuardPolicyReq) -> EnvVerdict {
    let mut findings = Vec::new();
    if platform::debugger_detected() {
        findings.push(EnvFinding {
            kind: FindingKind::Debugger,
            name: "IsDebuggerPresent/CheckRemoteDebuggerPresent".to_string(),
        });
    }
    // P4：移动端原生录音会话检测（Android AudioService / iOS 沙箱降级）。
    // 未命中名单时由 assess 类别默认处置降级为 WARN。
    if platform::recording_detected() {
        findings.push(EnvFinding {
            kind: FindingKind::Recorder,
            name: "audio-recording-session".to_string(),
        });
    }
    let core_policy = policy.to_core_policy();
    for name in platform::list_process_names() {
        // 名单命中才生成 finding；未命中进程不参与裁决（防误报）
        let in_block = policy
            .block_processes
            .iter()
            .any(|p| e2ee_core::env_guard::matches_process(p, &name));
        let in_warn = policy
            .warn_processes
            .iter()
            .any(|p| e2ee_core::env_guard::matches_process(p, &name));
        if in_block {
            findings.push(EnvFinding {
                kind: FindingKind::InjectionTool,
                name,
            });
        } else if in_warn {
            findings.push(EnvFinding {
                kind: FindingKind::Recorder,
                name,
            });
        }
    }
    assess(&findings, &core_policy)
}

/// 原生录音会话 finding 的固定标记（Android 检测到外部录音会话时使用）。
pub const RECORDING_SESSION_NAME: &str = "audio-recording-session";

/// 仅扫描 warn 名单（录音轮询用），返回命中的进程名。
/// P4：移动端额外叠加原生录音会话标记（检测到外部录音会话时推送告警）。
pub fn scan_warn_hits(policy: &EnvGuardPolicyReq) -> Vec<String> {
    let mut hits: Vec<String> = platform::list_process_names()
        .into_iter()
        .filter(|name| {
            policy
                .warn_processes
                .iter()
                .any(|p| e2ee_core::env_guard::matches_process(p, name))
        })
        .collect();
    if platform::recording_detected() && !hits.iter().any(|h| h == RECORDING_SESSION_NAME) {
        hits.push(RECORDING_SESSION_NAME.to_string());
    }
    hits
}

/// 剪贴板清空代次：每次 arm 递增，过期任务检查代次后自动放弃。
static CLIPBOARD_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// 复制内容 `seconds` 秒后自动清空剪贴板；重复调用以最后一次为准。
pub fn arm_clipboard_clear(seconds: u64) {
    let generation = CLIPBOARD_GENERATION.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(seconds.max(1))).await;
        if CLIPBOARD_GENERATION.load(std::sync::atomic::Ordering::SeqCst) == generation {
            let _ = clear_clipboard();
        }
    });
}

/// 立即清空剪贴板（退出高敏会话时调用）。
/// 桌面端用 arboard；移动端经原生桥（arboard 无移动实现）。
pub fn clear_clipboard() -> Result<(), String> {
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        crate::mobiles::security::clear_clipboard();
        Ok(())
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let mut cb = arboard::Clipboard::new().map_err(|e| format!("clipboard: {e}"))?;
        match cb.clear() {
            Ok(()) => Ok(()),
            // 部分平台 clear 不支持，回退为空文本覆盖
            Err(_) => cb.set_text("").map_err(|e| format!("clipboard clear: {e}")),
        }
    }
}

/// 录音软件轮询：代次计数 + 任务句柄分离，启动新轮询使旧代次自动退出。
static RECORDER_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static RECORDER_TASK: std::sync::Mutex<Option<tauri::async_runtime::JoinHandle<()>>> =
    std::sync::Mutex::new(None);

/// 启动 3s 间隔的 warn 名单轮询，命中变化时发 `security-recorder` 事件。
pub fn start_recorder_watch(policy: EnvGuardPolicyReq, app: AppHandle) {
    let generation = RECORDER_GENERATION.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    if let Ok(mut slot) = RECORDER_TASK.lock() {
        if let Some(handle) = slot.take() {
            handle.abort();
        }
    }
    let handle = tauri::async_runtime::spawn(async move {
        let mut last_hits: Vec<String> = Vec::new();
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(RECORDER_INTERVAL_MS)).await;
            if RECORDER_GENERATION.load(std::sync::atomic::Ordering::SeqCst) != generation {
                return;
            }
            let hits = scan_warn_hits(&policy);
            if hits != last_hits {
                last_hits = hits.clone();
                let _ = app.emit(RECORDER_EVENT, serde_json::json!({ "processes": hits }));
            }
        }
    });
    if let Ok(mut slot) = RECORDER_TASK.lock() {
        *slot = Some(handle);
    }
}

/// 停止录音轮询。
pub fn stop_recorder_watch() {
    RECORDER_GENERATION.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    if let Ok(mut slot) = RECORDER_TASK.lock() {
        if let Some(handle) = slot.take() {
            handle.abort();
        }
    }
}
