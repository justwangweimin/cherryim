use e2ee_core::privacy_vault::{
    Argon2Params, DEFAULT_ARGON2_MEM_KIB, DEFAULT_MAX_FAILURES, PrivacyVault,
    SECOND_STAGE_FAILURES, SECOND_STAGE_LOCKOUT_MS, VaultError, VaultState,
};

/// 测试用轻量参数，加速失败计数与重锁路径；真实参数在 default_params_test 中验证。
fn fast_params() -> Argon2Params {
    Argon2Params {
        memory_kib: 64,
        time_cost: 2,
        parallelism: 1,
    }
}

const PRIVACY_PASSWORD: &str = "PrivacyVaultPass2026!";
const LOGIN_PASSWORD: &str = "LoginPassword2026!";

#[test]
fn default_params_use_argon2id_64mib_t3_p1() {
    let params = Argon2Params::default();
    assert_eq!(params.memory_kib, DEFAULT_ARGON2_MEM_KIB);
    assert_eq!(params.memory_kib, 65536);
    assert_eq!(params.time_cost, 3);
    assert_eq!(params.parallelism, 1);
}

#[test]
fn vault_record_roundtrip_and_aad_binding() {
    let uid = "990000000000000011";
    let mut vault = PrivacyVault::new(uid.to_string(), PRIVACY_PASSWORD, fast_params()).unwrap();
    vault.unlock(PRIVACY_PASSWORD, 1000).unwrap();
    assert!(vault.is_unlocked());

    let plaintext = "这是一条高敏隐私消息 secret-payload-42";
    let rec = vault
        .encrypt_record("message", "msg-9001", plaintext)
        .unwrap();
    assert!(!rec.ct.contains(plaintext));
    assert_eq!(vault.decrypt_record(&rec).unwrap(), plaintext);

    // 记录类型与记录 ID 绑定在 AAD 中，替换字段必须解密失败
    let mut wrong_type = rec.clone();
    wrong_type.record_type = "attachment".to_string();
    assert!(vault.decrypt_record(&wrong_type).is_err());

    let mut wrong_id = rec.clone();
    wrong_id.record_id = "msg-9002".to_string();
    assert!(vault.decrypt_record(&wrong_id).is_err());

    // 篡改密文必须失败
    let mut tampered = rec.clone();
    tampered.ct = base64::Engine::encode(
        &base64::engine::general_purpose::STANDARD,
        b"tampered-ciphertext-with-tag",
    );
    assert!(vault.decrypt_record(&tampered).is_err());

    // 不同 uid 的保险箱无法解密同一条记录
    let other = PrivacyVault::new(
        "990000000000000099".to_string(),
        PRIVACY_PASSWORD,
        fast_params(),
    )
    .unwrap();
    let other_unlocked = other.clone_with_unlocked(PRIVACY_PASSWORD).unwrap();
    assert!(other_unlocked.decrypt_record(&rec).is_err());
}

#[test]
fn login_password_cannot_open_vault() {
    let vault = PrivacyVault::new(
        "990000000000000011".to_string(),
        PRIVACY_PASSWORD,
        fast_params(),
    )
    .unwrap();
    assert!(!vault.verify_password(LOGIN_PASSWORD));
    assert!(vault.verify_password(PRIVACY_PASSWORD));

    let mut v = vault.clone_for_persist();
    assert!(matches!(
        v.unlock(LOGIN_PASSWORD, 1000),
        Err(VaultError::WrongPassword)
    ));
    assert_eq!(v.failure_count(), 1);
    assert!(!v.is_unlocked());
}

#[test]
fn five_failures_trigger_60s_lockout_even_for_correct_password() {
    let mut vault = PrivacyVault::new(
        "990000000000000011".to_string(),
        PRIVACY_PASSWORD,
        fast_params(),
    )
    .unwrap();
    let now = 1_700_000_000_000u64;
    for i in 1..=DEFAULT_MAX_FAILURES {
        let err = vault.unlock("wrong-password", now).unwrap_err();
        if i < DEFAULT_MAX_FAILURES {
            assert!(matches!(err, VaultError::WrongPassword));
        } else {
            match err {
                VaultError::Locked { remaining_ms } => {
                    assert!(
                        (59_000..=60_000).contains(&remaining_ms),
                        "remaining={remaining_ms}"
                    );
                }
                other => panic!("expected Locked, got {other:?}"),
            }
        }
    }
    assert_eq!(vault.failure_count(), DEFAULT_MAX_FAILURES);

    // 锁定窗口内正确密码也必须被拒绝
    assert!(matches!(
        vault.unlock(PRIVACY_PASSWORD, now + 1_000),
        Err(VaultError::Locked { .. })
    ));
    assert!(!vault.is_unlocked());

    // 60s 后正确密码解锁并清零失败计数
    vault.unlock(PRIVACY_PASSWORD, now + 60_001).unwrap();
    assert!(vault.is_unlocked());
    assert_eq!(vault.failure_count(), 0);
}

#[test]
fn ten_failures_trigger_24h_lockout() {
    let mut vault = PrivacyVault::new(
        "990000000000000011".to_string(),
        PRIVACY_PASSWORD,
        fast_params(),
    )
    .unwrap();
    let mut now = 1_700_000_000_000u64;
    for i in 1..=SECOND_STAGE_FAILURES {
        let err = vault.unlock("wrong-password", now).unwrap_err();
        match err {
            VaultError::WrongPassword => assert!(i < DEFAULT_MAX_FAILURES),
            VaultError::Locked { remaining_ms } => {
                assert!(i >= DEFAULT_MAX_FAILURES);
                if i == SECOND_STAGE_FAILURES {
                    assert!(
                        remaining_ms > SECOND_STAGE_LOCKOUT_MS - 5_000
                            && remaining_ms <= SECOND_STAGE_LOCKOUT_MS,
                        "remaining={remaining_ms}"
                    );
                } else {
                    assert!(
                        (59_000..=60_000).contains(&remaining_ms),
                        "remaining={remaining_ms}"
                    );
                }
                // 模拟等待本轮锁定结束后再次尝试（最终 24h 锁定不推进）
                if i < SECOND_STAGE_FAILURES {
                    now += remaining_ms + 1;
                }
            }
            other => panic!("unexpected error {other:?}"),
        }
    }
    assert_eq!(vault.failure_count(), SECOND_STAGE_FAILURES);
    assert!(matches!(
        vault.unlock(PRIVACY_PASSWORD, now + 3_600_000),
        Err(VaultError::Locked { .. })
    ));
}

#[test]
fn persisted_state_survives_restart_and_cannot_decrypt_without_password() {
    let uid = "990000000000000011";
    let mut vault = PrivacyVault::new(uid.to_string(), PRIVACY_PASSWORD, fast_params()).unwrap();
    vault.unlock(PRIVACY_PASSWORD, 1000).unwrap();
    let rec = vault
        .encrypt_record("message", "msg-1", "top-secret")
        .unwrap();
    let state: VaultState = vault.export_state();

    let json = serde_json::to_string(&state).unwrap();
    assert!(!json.contains("top-secret"));
    assert!(!json.contains(PRIVACY_PASSWORD));

    let restored: VaultState = serde_json::from_str(&json).unwrap();
    let mut restored_vault = PrivacyVault::from_state(restored).unwrap();
    assert!(!restored_vault.is_unlocked());
    assert!(matches!(
        restored_vault.decrypt_record(&rec),
        Err(VaultError::NotUnlocked)
    ));

    restored_vault.unlock(PRIVACY_PASSWORD, 2000).unwrap();
    assert_eq!(restored_vault.decrypt_record(&rec).unwrap(), "top-secret");
    assert_eq!(
        restored_vault.auth_verifier_hex(),
        vault.auth_verifier_hex()
    );
}

#[test]
fn lock_zeroizes_kek_and_requires_unlock_again() {
    let mut vault = PrivacyVault::new(
        "990000000000000011".to_string(),
        PRIVACY_PASSWORD,
        fast_params(),
    )
    .unwrap();
    vault.unlock(PRIVACY_PASSWORD, 1000).unwrap();
    let rec = vault.encrypt_record("message", "msg-1", "secret").unwrap();
    vault.lock();
    assert!(!vault.is_unlocked());
    assert!(matches!(
        vault.encrypt_record("message", "msg-2", "secret"),
        Err(VaultError::NotUnlocked)
    ));
    assert!(matches!(
        vault.decrypt_record(&rec),
        Err(VaultError::NotUnlocked)
    ));

    vault.unlock(PRIVACY_PASSWORD, 2000).unwrap();
    assert_eq!(vault.decrypt_record(&rec).unwrap(), "secret");
}

#[test]
fn default_argon2id_64mib_derivation_works_end_to_end() {
    let mut vault = PrivacyVault::new(
        "990000000000000011".to_string(),
        PRIVACY_PASSWORD,
        Argon2Params::default(),
    )
    .unwrap();
    vault.unlock(PRIVACY_PASSWORD, 1000).unwrap();
    let rec = vault
        .encrypt_record("session", "room-1", "高敏会话密钥")
        .unwrap();
    assert_eq!(vault.decrypt_record(&rec).unwrap(), "高敏会话密钥");
    assert!(matches!(
        vault.unlock(LOGIN_PASSWORD, 2000),
        Err(VaultError::WrongPassword)
    ));
}
