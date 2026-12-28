use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use e2ee_core::{
    identity::{IdentityKeys, SignedPreKey},
    vault::{open, random_bytes32, seal},
};
#[cfg(not(target_os = "android"))]
use keyring::Entry;
use sea_orm::{ConnectionTrait, DatabaseConnection, Statement};

const SERVICE: &str = "cherryim-e2ee";
const MASTER_KEY_ACCOUNT: &str = "master-key-v1";
const IDENTITY_SQL: &str = "SELECT x25519_priv_enc, ed25519_priv_enc, spk_priv_enc, spk_id \
    FROM im_e2ee_identity WHERE uid = ?";
const UPSERT_SQL: &str = "INSERT INTO im_e2ee_identity \
    (uid, x25519_priv_enc, ed25519_priv_enc, spk_priv_enc, spk_id, created_at, updated_at) \
    VALUES (?, ?, ?, ?, ?, ?, ?) \
    ON CONFLICT(uid) DO UPDATE SET \
    x25519_priv_enc=excluded.x25519_priv_enc, \
    ed25519_priv_enc=excluded.ed25519_priv_enc, \
    spk_priv_enc=excluded.spk_priv_enc, \
    spk_id=excluded.spk_id, \
    updated_at=excluded.updated_at";

/// 主密钥仅存操作系统凭据库（Windows Credential Manager / macOS Keychain / Linux Secret Service）。
/// 若凭据库不可用则直接失败，绝不降级为明文或硬编码密钥。
/// Android（P3）无 OS 凭据库（keyring 桌面专属），降级为应用沙箱 filesDir 文件：
/// 沙箱内文件仅本应用 UID 可读写，与 keyring 的信任边界差异已在验收报告标注。
#[cfg(target_os = "android")]
pub fn get_or_create_master_key() -> Result<[u8; 32], String> {
    let path = android_master_key_path()?;
    if path.exists() {
        let b64 = std::fs::read_to_string(&path).map_err(|e| format!("master key read: {e}"))?;
        let bytes = B64
            .decode(b64.trim())
            .map_err(|e| format!("master key decode: {e}"))?;
        bytes
            .try_into()
            .map_err(|_| "master key must be 32 bytes".to_string())
    } else {
        let key = random_bytes32();
        std::fs::write(&path, B64.encode(key)).map_err(|e| format!("master key save: {e}"))?;
        Ok(key)
    }
}

/// 经 JNI 取 MainActivity.getFilesDir().getAbsolutePath() —— 应用沙箱目录。
#[cfg(target_os = "android")]
fn android_master_key_path() -> Result<std::path::PathBuf, String> {
    use jni::{
        JavaVM,
        objects::{JObject, JString},
    };

    fn inner() -> Result<String, String> {
        let ctx = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.map_err(|e| format!("jvm: {e}"))?;
        let mut env = vm
            .attach_current_thread()
            .map_err(|e| format!("attach: {e}"))?;
        let activity = unsafe { JObject::from_raw(ctx.context() as jni::sys::jobject) };

        let result = (|| -> Result<String, String> {
            let files_dir = env
                .call_method(&activity, "getFilesDir", "()Ljava/io/File;", &[])
                .map_err(|e| format!("getFilesDir: {e}"))?
                .l()
                .map_err(|e| format!("getFilesDir value: {e}"))?;
            if files_dir.is_null() {
                return Err("getFilesDir returned null".to_string());
            }
            let abs = env
                .call_method(&files_dir, "getAbsolutePath", "()Ljava/lang/String;", &[])
                .map_err(|e| format!("getAbsolutePath: {e}"))?
                .l()
                .map_err(|e| format!("getAbsolutePath value: {e}"))?;
            let jstr = JString::from(abs);
            let java_str = env
                .get_string(&jstr)
                .map_err(|e| format!("get_string: {e}"))?;
            Ok(String::from(java_str))
        })();

        let _ = activity.into_raw();

        result.map_err(|err| {
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_describe();
                let _ = env.exception_clear();
            }
            err
        })
    }

    match std::panic::catch_unwind(inner) {
        Ok(Ok(p)) => Ok(std::path::PathBuf::from(p).join("e2ee_master.key")),
        Ok(Err(e)) => Err(format!("files_dir jni: {e}")),
        Err(_) => Err("files_dir jni panicked".to_string()),
    }
}

#[cfg(not(target_os = "android"))]
pub fn get_or_create_master_key() -> Result<[u8; 32], String> {
    let entry =
        Entry::new(SERVICE, MASTER_KEY_ACCOUNT).map_err(|e| format!("keyring entry: {e}"))?;
    match entry.get_password() {
        Ok(existing) => {
            let bytes = B64
                .decode(existing)
                .map_err(|e| format!("master key decode: {e}"))?;
            bytes
                .try_into()
                .map_err(|_| "master key must be 32 bytes".to_string())
        }
        Err(keyring::Error::NoEntry) => {
            let key = random_bytes32();
            entry
                .set_password(&B64.encode(key))
                .map_err(|e| format!("keyring save: {e}"))?;
            Ok(key)
        }
        Err(e) => Err(format!("keyring read: {e}")),
    }
}

pub struct StoredIdentity {
    pub identity: IdentityKeys,
    pub spk: SignedPreKey,
}

fn decode_key32(master: &[u8; 32], enc: &str) -> Result<[u8; 32], String> {
    let raw = B64
        .decode(enc)
        .map_err(|e| format!("identity decode: {e}"))?;
    let plain = open(master, &raw).map_err(|e| format!("identity decrypt: {e}"))?;
    plain
        .try_into()
        .map_err(|_| "identity key must be 32 bytes".to_string())
}

fn decode_key64(master: &[u8; 32], enc: &str) -> Result<[u8; 64], String> {
    let raw = B64
        .decode(enc)
        .map_err(|e| format!("signature decode: {e}"))?;
    let plain = open(master, &raw).map_err(|e| format!("signature decrypt: {e}"))?;
    plain
        .try_into()
        .map_err(|_| "signature must be 64 bytes".to_string())
}

/// 读取本端已持久化的 X25519 身份公钥（用于安全码计算，不生成新身份）。
pub async fn load_self_identity_pub(
    db: &DatabaseConnection,
    uid: &str,
) -> Result<[u8; 32], String> {
    let master = get_or_create_master_key()?;
    let row = db
        .query_one(Statement::from_sql_and_values(
            db.get_database_backend(),
            IDENTITY_SQL,
            [uid.into()],
        ))
        .await
        .map_err(|e| format!("query identity: {e}"))?
        .ok_or_else(|| "E2EE_SELF_NOT_INITIALIZED".to_string())?;
    let x_priv = decode_key32(
        &master,
        &row.try_get::<String>("", "x25519_priv_enc")
            .map_err(|e| e.to_string())?,
    )?;
    Ok(e2ee_core::identity::pub_x25519(&x_priv))
}

/// 加载当前用户的 E2EE 身份；首次调用生成并加密落库。
pub async fn load_or_create_identity(
    db: &DatabaseConnection,
    uid: &str,
) -> Result<StoredIdentity, String> {
    let master = get_or_create_master_key()?;
    let row_opt = db
        .query_one(Statement::from_sql_and_values(
            db.get_database_backend(),
            IDENTITY_SQL,
            [uid.into()],
        ))
        .await
        .map_err(|e| format!("query identity: {e}"))?;

    if let Some(row) = row_opt {
        let x_priv = decode_key32(
            &master,
            &row.try_get::<String>("", "x25519_priv_enc")
                .map_err(|e| e.to_string())?,
        )?;
        let ed_priv = decode_key32(
            &master,
            &row.try_get::<String>("", "ed25519_priv_enc")
                .map_err(|e| e.to_string())?,
        )?;
        let spk_priv = decode_key32(
            &master,
            &row.try_get::<String>("", "spk_priv_enc")
                .map_err(|e| e.to_string())?,
        )?;
        let spk_id: i64 = row.try_get("", "spk_id").map_err(|e| e.to_string())?;
        let identity = IdentityKeys {
            x25519_priv: x_priv,
            x25519_pub: e2ee_core::identity::pub_x25519(&x_priv),
            ed25519_priv: ed_priv,
            ed25519_pub: e2ee_core::identity::pub_ed25519(&ed_priv),
        };
        let spk = SignedPreKey::from_priv(&identity, spk_id, spk_priv);
        return Ok(StoredIdentity { identity, spk });
    }

    let identity = IdentityKeys::generate();
    let spk = SignedPreKey::generate(&identity, chrono::Utc::now().timestamp_millis());
    let x_enc =
        B64.encode(seal(&master, &identity.x25519_priv).map_err(|e| format!("seal x25519: {e}"))?);
    let ed_enc = B64
        .encode(seal(&master, &identity.ed25519_priv).map_err(|e| format!("seal ed25519: {e}"))?);
    let spk_enc = B64.encode(seal(&master, &spk.priv_key).map_err(|e| format!("seal spk: {e}"))?);
    let now = chrono::Utc::now().timestamp_millis();
    db.execute(Statement::from_sql_and_values(
        db.get_database_backend(),
        UPSERT_SQL,
        [
            uid.into(),
            x_enc.into(),
            ed_enc.into(),
            spk_enc.into(),
            spk.id.into(),
            now.into(),
            now.into(),
        ],
    ))
    .await
    .map_err(|e| format!("save identity: {e}"))?;
    Ok(StoredIdentity { identity, spk })
}
