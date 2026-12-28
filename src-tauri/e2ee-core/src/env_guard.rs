//! P2 环境对抗裁决核心（设计文档 §4.3）。
//!
//! 纯逻辑层：输入环境发现（进程、调试器等），输出裁决（CLEAN/WARN/BLOCKED）。
//! 平台探测（进程枚举、调试器 API）由客户端 `src/security/env_guard.rs` 调用本模块裁决。

use serde::{Deserialize, Serialize};

/// 环境发现类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FindingKind {
    /// 调试器附加（IsDebuggerPresent / CheckRemoteDebuggerPresent / tracer）
    Debugger,
    /// 注入 / Hook 工具（frida、xposed、substrate）
    InjectionTool,
    /// 活跃录音软件（策略 warn/block 名单）
    Recorder,
    /// 屏幕共享 / 远控
    ScreenShare,
    /// 模拟器 / 虚拟机
    Virtualization,
    /// Root / 越狱特征
    RootLike,
}

impl FindingKind {
    /// 该类别是否无条件导致 BLOCKED（与策略无关的恶意向量）。
    fn inherently_blocking(self) -> bool {
        matches!(self, FindingKind::RootLike | FindingKind::InjectionTool)
    }

    /// 未命中名单时的默认处置：BLOCKED 类已排除，其余 WARN。
    fn default_disposition(self) -> &'static str {
        match self {
            FindingKind::Debugger => "debugger",
            FindingKind::Recorder => "recorder",
            FindingKind::ScreenShare => "screen-share",
            FindingKind::Virtualization => "virtualization",
            FindingKind::RootLike | FindingKind::InjectionTool => "env",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvFinding {
    pub kind: FindingKind,
    /// 进程名（如 `obs64.exe`）或检测点描述。
    pub name: String,
}

/// 来自策略快照 `envGuard` 字段的裁决配置。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnvGuardPolicy {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VerdictLevel {
    Clean,
    Warn,
    Blocked,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvVerdict {
    pub level: VerdictLevel,
    /// 导致 BLOCKED 的证据（不含消息正文）。
    pub blocked_by: Vec<String>,
    /// 导致 WARN 的证据。
    pub warns: Vec<String>,
}

/// 进程名单匹配规则（防误报）：
/// - 大小写不敏感；
/// - `pat` 精确命中 stem（去 `.exe`/`.jar` 等后缀后的小写进程名）；
/// - 或 stem 以 `pat` 开头且紧随字符不是字母（`obs` 命中 `obs64`，不命中 `obsidian`）。
pub fn matches_process(pattern: &str, process: &str) -> bool {
    let pat = pattern.trim().to_ascii_lowercase();
    if pat.is_empty() {
        return false;
    }
    let stem = process
        .trim()
        .to_ascii_lowercase()
        .rsplit_once('.')
        .map(|(s, _)| s.to_string())
        .unwrap_or_else(|| process.trim().to_ascii_lowercase());
    if stem == pat {
        return true;
    }
    match stem.strip_prefix(&pat) {
        Some(rest) => rest
            .chars()
            .next()
            .map(|c| !c.is_alphabetic())
            .unwrap_or(true),
        None => false,
    }
}

fn hit_list(list: &[String], process: &str) -> Option<String> {
    list.iter()
        .find(|p| matches_process(p, process))
        .map(|p| format!("{}:{process}", p.to_ascii_lowercase()))
}

/// 环境裁决：BLOCKED 优先于 WARN；命中 block 名单、调试器（策略开启）、
/// Root/注入向量 → BLOCKED；其余发现（含名单外已知类别进程）→ WARN。
pub fn assess(findings: &[EnvFinding], policy: &EnvGuardPolicy) -> EnvVerdict {
    let mut blocked_by = Vec::new();
    let mut warns = Vec::new();

    for f in findings {
        let name = f.name.trim();
        if name.is_empty() {
            continue;
        }
        // 1. 名单命中（任意类别均可被名单覆盖）
        let mut hit_block = false;
        let mut hit_warn = false;
        if let Some(hit) = hit_list(&policy.block_processes, name) {
            if !blocked_by.contains(&hit) {
                blocked_by.push(hit);
            }
            hit_block = true;
        }
        if let Some(hit) = hit_list(&policy.warn_processes, name) {
            if !warns.contains(&hit) {
                warns.push(hit);
            }
            hit_warn = true;
        }
        // 2. 类别级处置
        if f.kind.inherently_blocking() {
            let tag = format!("{}:{name}", f.kind.default_disposition());
            if !blocked_by.contains(&tag) {
                blocked_by.push(tag);
            }
        } else if matches!(f.kind, FindingKind::Debugger) {
            if policy.block_debugger {
                let tag = format!("debugger:{name}");
                if !blocked_by.contains(&tag) {
                    blocked_by.push(tag);
                }
            } else if !hit_warn && !warns.iter().any(|w| w.contains(name)) {
                warns.push(format!("debugger:{name}"));
            }
        } else if !hit_block && !hit_warn && !warns.iter().any(|w| w.contains(name)) {
            // 未被任何名单命中的发现走类别默认处置（WARN）
            warns.push(format!("{}:{name}", f.kind.default_disposition()));
        }
    }

    let level = if blocked_by.is_empty() {
        if warns.is_empty() {
            VerdictLevel::Clean
        } else {
            VerdictLevel::Warn
        }
    } else {
        VerdictLevel::Blocked
    };
    EnvVerdict {
        level,
        blocked_by,
        warns,
    }
}

/// 告警规范化 payload：字段序固定（服务端 HMAC 验签依赖），只携带证据摘要，不含消息正文。
pub fn build_alert_payload(
    event_id: &str,
    uid: &str,
    kind: &str,
    evidence: &str,
    occurred_at_ms: u64,
) -> String {
    format!(
        "{{\"eventId\":\"{}\",\"uid\":\"{}\",\"kind\":\"{}\",\"evidence\":\"{}\",\"occurredAt\":{},\"app\":\"CherryIM\"}}",
        escape_json(event_id),
        escape_json(uid),
        escape_json(kind),
        escape_json(evidence),
        occurred_at_ms
    )
}

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suffix_stripping_covers_exe_and_jar() {
        assert!(matches_process("xposedbridge", "XposedBridge.jar"));
        assert!(matches_process("frida", "frida-server"));
    }

    #[test]
    fn escape_json_handles_quotes() {
        let payload = build_alert_payload("e\"1", "u", "k", "ev\\x", 1);
        assert!(payload.contains("e\\\"1"));
        assert!(payload.contains("ev\\\\x"));
    }
}
