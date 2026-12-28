use e2ee_core::group::{GroupEnvelope, GroupSenderKey};

const ROOM: &str = "990000000000000200";
const SENDER: &str = "100000000000000001";

fn key() -> GroupSenderKey {
    GroupSenderKey::new(ROOM.to_string(), 1, SENDER.to_string()).expect("create sender key")
}

/// 真实协议：密钥新建后立即导出分发，再开始发送消息。
fn init_pair() -> (GroupSenderKey, GroupSenderKey) {
    let sender = key();
    let receiver = GroupSenderKey::from_export(&sender.export()).expect("import exported key");
    (sender, receiver)
}

#[test]
fn group_envelope_roundtrip_and_detection() {
    let (mut sender, _) = init_pair();
    let (env, _) = sender
        .encrypt("hello group")
        .expect("encrypt first group message");
    let json = env.to_json().expect("serialize group envelope");
    assert!(json.contains("\"v\":2"));
    assert!(GroupEnvelope::is_group_envelope(&json));
    assert!(!GroupEnvelope::is_group_envelope("{\"content\":\"plain\"}"));
    let decoded = GroupEnvelope::from_json(&json).expect("parse group envelope");
    assert_eq!(decoded, env);
    assert_eq!(decoded.n, 0);
    assert_eq!(decoded.epoch, 1);
}

#[test]
fn sender_key_encrypt_decrypt_sequence() {
    let (mut sender, mut receiver) = init_pair();

    for i in 0..5 {
        let plain = format!("group message #{i}");
        let (env, _) = sender.encrypt(&plain).expect("encrypt");
        assert_eq!(env.n, i);
        let got = receiver.decrypt(&env, 1).expect("decrypt");
        assert_eq!(got, plain);
    }
}

#[test]
fn epoch_mismatch_rejected_after_member_change() {
    let sender_v1 = key();
    let mut removed_member_v1 =
        GroupSenderKey::from_export(&sender_v1.export()).expect("old member imports epoch 1 key");

    // 成员变更后 epoch 递增，新的 sender key 只分发给当前成员，旧成员没有新 key
    let mut sender_v2 =
        GroupSenderKey::new(ROOM.to_string(), 2, SENDER.to_string()).expect("new epoch sender key");
    let current_member_v2_export = sender_v2.export();
    let (env_v2, _) = sender_v2
        .encrypt("secret after member removal")
        .expect("encrypt epoch 2");

    // 旧成员即便拿到新消息密文，用旧 epoch 密钥（或错误 epoch 参数）也无法解密
    assert!(removed_member_v1.decrypt(&env_v2, 2).is_err());
    assert!(removed_member_v1.decrypt(&env_v2, 1).is_err());

    // 当前成员导入 epoch 2 的分发包后可正常解密
    let mut current_member_v2 =
        GroupSenderKey::from_export(&current_member_v2_export).expect("current member imports");
    assert_eq!(
        current_member_v2.decrypt(&env_v2, 2).expect("decrypt"),
        "secret after member removal"
    );
}

#[test]
fn tampered_ciphertext_or_aad_rejected() {
    let (mut sender, mut receiver) = init_pair();
    let (env, _) = sender.encrypt("do not tamper").expect("encrypt");

    let mut bad_ct = env.clone();
    bad_ct.ct = base64::Engine::encode(
        &base64::engine::general_purpose::STANDARD,
        b"tampered-ciphertext-bytes",
    );
    assert!(receiver.decrypt(&bad_ct, 1).is_err());

    let mut bad_room = env.clone();
    bad_room.room_id = "990000000000000999".to_string();
    assert!(receiver.decrypt(&bad_room, 1).is_err());

    let mut bad_epoch = env.clone();
    bad_epoch.epoch = 2;
    assert!(receiver.decrypt(&bad_epoch, 1).is_err());

    let mut bad_nonce = env.clone();
    bad_nonce.nonce = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [0u8; 12]);
    assert!(receiver.decrypt(&bad_nonce, 1).is_err());

    // 以上失败不应推进接收端链状态，原消息仍可正常解密
    assert_eq!(
        receiver.decrypt(&env, 1).expect("original still decrypts"),
        "do not tamper"
    );
}

#[test]
fn replay_and_out_of_order_rejected() {
    let (mut sender, mut receiver) = init_pair();
    let (env0, _) = sender.encrypt("m0").unwrap();
    let (env1, _) = sender.encrypt("m1").unwrap();

    assert_eq!(receiver.decrypt(&env0, 1).unwrap(), "m0");
    assert_eq!(receiver.decrypt(&env1, 1).unwrap(), "m1");
    assert!(
        receiver.decrypt(&env0, 1).is_err(),
        "replay / older n rejected"
    );
    assert!(receiver.decrypt(&env1, 1).is_err(), "duplicate n rejected");
}

#[test]
fn wrong_sender_key_id_rejected() {
    let (mut sender, mut receiver) = init_pair();
    let (env, _) = sender.encrypt("bound to key id").unwrap();
    let mut other = GroupSenderKey::new(ROOM.to_string(), 1, SENDER.to_string()).unwrap();
    let (_, other_next) = other.encrypt("advance other").unwrap();
    let mut forged = env.clone();
    forged.sender_key_id = other_next.sender_key_id().to_string();
    assert!(receiver.decrypt(&forged, 1).is_err());
}
