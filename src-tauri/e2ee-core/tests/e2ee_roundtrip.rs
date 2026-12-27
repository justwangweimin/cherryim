use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use e2ee_core::{
    envelope::E2eeEnvelope,
    identity::{
        IdentityKeys, OneTimePreKey, PreKeyBundle, SignedPreKey, generate_one_time_prekeys,
        pub_x25519,
    },
    ratchet::RatchetState,
    x3dh::{x3dh_initiator, x3dh_responder},
};
use rand_core::{OsRng, RngCore};

fn random_32() -> [u8; 32] {
    let mut b = [0u8; 32];
    OsRng.fill_bytes(&mut b);
    b
}

#[test]
fn full_single_chat_handshake_and_exchange() {
    // 设备 A、B 各自生成身份密钥与 SignedPreKey
    let id_a = IdentityKeys::generate();
    let id_b = IdentityKeys::generate();
    let spk_b = SignedPreKey::generate(&id_b, 101);
    let opk_b: OneTimePreKey = generate_one_time_prekeys(9001, 1).pop().unwrap();
    let bundle_b = PreKeyBundle::from_keys(&id_b, &spk_b, &opk_b);

    // A 发起 X3DH，生成临时密钥 ek_a 与 ratchet DH 私钥
    let ek_a_priv = random_32();
    let ek_a_pub = pub_x25519(&ek_a_priv);
    let root_a = x3dh_initiator(&id_a.x25519_priv, &ek_a_priv, &bundle_b).unwrap();
    let a_dh_priv = random_32();
    let mut state_a = RatchetState::new(root_a, a_dh_priv, spk_b.pub_key, true);

    // B 用本地私钥响应 X3DH，并用 A 首条信封中的 DH 公钥初始化接收链
    let root_b = x3dh_responder(
        &id_b.x25519_priv,
        &spk_b.priv_key,
        &opk_b.priv_key,
        &id_a.x25519_pub,
        &ek_a_pub,
    )
    .unwrap();
    assert_eq!(root_a, root_b);

    let mut first_env: Option<E2eeEnvelope> = None;
    let mut state_b: Option<RatchetState> = None;

    // A -> B 连续发 3 条，服务端可见的 envelope JSON 不含任何明文
    for i in 0..3 {
        let plaintext = format!("SECRET-A-TO-B-P0-{i}");
        let mut env = state_a.encrypt_to_envelope(&plaintext).unwrap();
        env.sender_ik = B64.encode(id_a.x25519_pub);
        env.ek = B64.encode(ek_a_pub);
        env.opk_id = Some(opk_b.id);
        let wire = env.to_json().unwrap();
        assert!(!wire.contains(&plaintext));
        if first_env.is_none() {
            first_env = Some(env.clone());
            let sender_dh = e2ee_core::identity::decode_32(env.dh_pub.as_ref().unwrap()).unwrap();
            state_b = Some(state_b_init(root_b, spk_b.priv_key, sender_dh));
        }
        assert_eq!(
            decrypt_with(&mut state_b.as_mut().unwrap(), &env),
            plaintext
        );
    }

    // B -> A 回复 2 条
    for i in 0..2 {
        let plaintext = format!("SECRET-B-TO-A-P0-{i}");
        let mut env = state_b
            .as_mut()
            .unwrap()
            .encrypt_to_envelope(&plaintext)
            .unwrap();
        env.sender_ik = B64.encode(id_b.x25519_pub);
        assert_eq!(state_a.decrypt_from_envelope(&env).unwrap(), plaintext);
    }

    // A 执行 DH ratchet 后继续发送
    state_a.rotate_dh();
    let after = "SECRET-AFTER-DH-RATCHET";
    let mut env = state_a.encrypt_to_envelope(after).unwrap();
    env.sender_ik = B64.encode(id_a.x25519_pub);
    assert_eq!(decrypt_with(&mut state_b.as_mut().unwrap(), &env), after);
}

fn state_b_init(root: [u8; 32], spk_priv: [u8; 32], sender_dh: [u8; 32]) -> RatchetState {
    RatchetState::new(root, spk_priv, sender_dh, false)
}

fn decrypt_with(state: &mut RatchetState, env: &E2eeEnvelope) -> String {
    state.decrypt_from_envelope(env).unwrap()
}
