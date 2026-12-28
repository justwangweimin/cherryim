//! P2 环境对抗裁决核心 RED 测试（设计文档 §4.3 / 验收硬指标：Root/注入被拦截）。
//!
//! 裁决规则：
//! - 命中 block 名单 / 调试器（策略开启）/ RootLike / InjectionTool → BLOCKED；
//! - 命中 warn 名单 / ScreenShare / Recorder / Virtualization → WARN；
//! - 无命中 → CLEAN；BLOCKED 优先级高于 WARN。

use e2ee_core::env_guard::{
    EnvFinding, EnvGuardPolicy, FindingKind, VerdictLevel, assess, build_alert_payload,
    matches_process,
};

fn block_policy() -> EnvGuardPolicy {
    EnvGuardPolicy {
        block_debugger: true,
        block_processes: vec!["frida".to_string(), "xposedbridge".to_string()],
        warn_processes: vec!["obs".to_string(), "wireshark".to_string()],
    }
}

#[test]
fn debugger_detected_blocks_when_policy_enabled() {
    let findings = vec![EnvFinding {
        kind: FindingKind::Debugger,
        name: "CheckRemoteDebuggerPresent".to_string(),
    }];
    let verdict = assess(&findings, &block_policy());
    assert_eq!(verdict.level, VerdictLevel::Blocked);
    assert!(verdict.blocked_by.iter().any(|s| s.contains("debugger")));
}

#[test]
fn debugger_detected_only_warns_when_policy_disabled() {
    let mut policy = block_policy();
    policy.block_debugger = false;
    let findings = vec![EnvFinding {
        kind: FindingKind::Debugger,
        name: "IsDebuggerPresent".to_string(),
    }];
    let verdict = assess(&findings, &policy);
    assert_eq!(verdict.level, VerdictLevel::Warn);
    assert!(verdict.blocked_by.is_empty());
    assert!(!verdict.warns.is_empty());
}

#[test]
fn root_like_and_injection_always_block() {
    for kind in [FindingKind::RootLike, FindingKind::InjectionTool] {
        let findings = vec![EnvFinding {
            kind,
            name: "test".to_string(),
        }];
        let verdict = assess(&findings, &block_policy());
        assert_eq!(verdict.level, VerdictLevel::Blocked, "kind={kind:?}");
    }
}

#[test]
fn block_process_list_hit_blocks() {
    let findings = vec![EnvFinding {
        kind: FindingKind::InjectionTool,
        name: "frida-server.exe".to_string(),
    }];
    let verdict = assess(&findings, &block_policy());
    assert_eq!(verdict.level, VerdictLevel::Blocked);
    assert!(verdict.blocked_by.iter().any(|s| s.contains("frida")));
}

#[test]
fn warn_process_list_hit_warns_not_blocks() {
    let findings = vec![EnvFinding {
        kind: FindingKind::Recorder,
        name: "obs64.exe".to_string(),
    }];
    let verdict = assess(&findings, &block_policy());
    assert_eq!(verdict.level, VerdictLevel::Warn);
    assert!(verdict.blocked_by.is_empty());
    assert!(verdict.warns.iter().any(|s| s.contains("obs")));
}

#[test]
fn blocked_takes_precedence_over_warn() {
    let findings = vec![
        EnvFinding {
            kind: FindingKind::Recorder,
            name: "obs64.exe".to_string(),
        },
        EnvFinding {
            kind: FindingKind::InjectionTool,
            name: "xposedbridge.jar".to_string(),
        },
    ];
    let verdict = assess(&findings, &block_policy());
    assert_eq!(verdict.level, VerdictLevel::Blocked);
    assert!(verdict.warns.iter().any(|s| s.contains("obs")));
}

#[test]
fn no_findings_is_clean() {
    let verdict = assess(&[], &block_policy());
    assert_eq!(verdict.level, VerdictLevel::Clean);
    assert!(verdict.blocked_by.is_empty() && verdict.warns.is_empty());
}

#[test]
fn process_matching_is_case_insensitive_and_digit_tolerant() {
    // 大小写不敏感
    assert!(matches_process("OBS", "obs64.exe"));
    // stem 数字后缀容忍：obs → obs64
    assert!(matches_process("obs", "obs64.exe"));
    // 精确匹配
    assert!(matches_process("wireshark", "wireshark.exe"));
    // 前缀后接字母不算命中（防误报：obs 不应命中 obsidian）
    assert!(!matches_process("obs", "obsidian.exe"));
    // 完全无关进程不命中
    assert!(!matches_process("frida", "notepad.exe"));
}

#[test]
fn recorder_and_screen_share_warn_by_default() {
    let findings = vec![
        EnvFinding {
            kind: FindingKind::Recorder,
            name: "audacity.exe".to_string(),
        },
        EnvFinding {
            kind: FindingKind::ScreenShare,
            name: "teamviewer.exe".to_string(),
        },
    ];
    let verdict = assess(&findings, &block_policy());
    assert_eq!(verdict.level, VerdictLevel::Warn);
    assert_eq!(verdict.warns.len(), 2);
}

#[test]
fn alert_payload_is_canonical_and_carries_no_message_content() {
    let payload = build_alert_payload(
        "evt-20261228-0001",
        "990000000000000011",
        "DEBUGGER_DETECTED",
        "CheckRemoteDebuggerPresent",
        1_766_900_000_000,
    );
    // 字段序固定（服务端 HMAC 验签依赖规范化顺序）
    let expected_prefix = r#"{"eventId":"evt-20261228-0001","uid":"990000000000000011""#;
    assert!(payload.starts_with(expected_prefix), "payload={payload}");
    // 只允许证据摘要，不携带任何消息正文
    assert!(!payload.contains("\"content\""));
    assert!(payload.contains("\"kind\":\"DEBUGGER_DETECTED\""));
    assert!(payload.contains("\"evidence\":\"CheckRemoteDebuggerPresent\""));
    assert!(payload.contains("\"occurredAt\":1766900000000"));
}
