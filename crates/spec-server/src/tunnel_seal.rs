use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use hmac::{Hmac, Mac};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

/// 서버 전용 키로 봉인되는 캡차-프리 에이전트 터널 열쇠 페이로드.
/// 브라우저 쿠키나 CAPTCHA 없이 `/mcp` 및 `/api/jobs/*` 에 접근하되,
/// 사용자 본인의 권한(Supabase JWT 또는 로컬 계정 ID)만 담고 service_role은 절대 쓰지 않습니다.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentTunnelClaims {
    pub uid: String,
    pub email: String,
    pub sb_access: Option<String>,
    pub sb_refresh: Option<String>,
    pub exp: i64,
    pub label: String,
    #[serde(default)]
    pub gen: u32,
}

pub fn check_supabase_key_safety(publishable_key: &str) -> Result<(), String> {
    let k = publishable_key.trim();
    if k.is_empty() {
        return Ok(());
    }
    if k.starts_with("sb_secret_") {
        return Err("SUPABASE_PUBLISHABLE_KEY 자리에 secret 키가 들어 있습니다. publishable(anon) 키만 허용됩니다.".into());
    }
    // JWT 형식인 경우 payload 의 role 검사
    let parts: Vec<&str> = k.split('.').collect();
    if parts.len() == 3 {
        if let Ok(bytes) = URL_SAFE_NO_PAD.decode(parts[1]) {
            if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                if val.get("role").and_then(|r| r.as_str()) == Some("service_role") {
                    return Err("service_role 키는 보안 정책상 사용할 수 없습니다. publishable(anon) 키를 넣어 주세요.".into());
                }
            }
        }
    }
    Ok(())
}

fn xor_stream(data: &[u8], secret: &[u8], nonce: &[u8; 16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut counter = 0u64;
    let mut offset = 0usize;
    while offset < data.len() {
        let mut hasher = Sha256::new();
        hasher.update(secret);
        hasher.update(nonce);
        hasher.update(counter.to_le_bytes());
        let block = hasher.finalize();
        for &k in block.iter() {
            if offset >= data.len() {
                break;
            }
            out.push(data[offset] ^ k);
            offset += 1;
        }
        counter += 1;
    }
    out
}

pub fn seal_tunnel_token(claims: &AgentTunnelClaims, secret: &[u8]) -> Result<String, String> {
    let plain = serde_json::to_vec(claims).map_err(|e| e.to_string())?;
    let mut nonce = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut nonce);
    let cipher = xor_stream(&plain, secret, &nonce);

    let mut payload = Vec::with_capacity(16 + cipher.len());
    payload.extend_from_slice(&nonce);
    payload.extend_from_slice(&cipher);

    let mut mac = HmacSha256::new_from_slice(secret).map_err(|e| e.to_string())?;
    mac.update(&payload);
    let sig = mac.finalize().into_bytes();

    Ok(format!(
        "agw_{}.{}",
        URL_SAFE_NO_PAD.encode(&payload),
        URL_SAFE_NO_PAD.encode(sig)
    ))
}

pub fn open_tunnel_token(token: &str, secret: &[u8], now_unix: i64) -> Result<AgentTunnelClaims, String> {
    let raw = token
        .trim()
        .strip_prefix("agw_")
        .ok_or_else(|| "유효한 agw_ 터널 열쇠 형식이 아닙니다.".to_string())?;
    let (p_b64, s_b64) = raw
        .split_once('.')
        .ok_or_else(|| "열쇠 서명 구분자가 없습니다.".to_string())?;
    let payload = URL_SAFE_NO_PAD
        .decode(p_b64)
        .map_err(|_| "열쇠 본문 디코딩 실패".to_string())?;
    let sig = URL_SAFE_NO_PAD
        .decode(s_b64)
        .map_err(|_| "열쇠 서명 디코딩 실패".to_string())?;
    if payload.len() <= 16 {
        return Err("열쇠 길이가 올바르지 않습니다.".into());
    }

    let mut mac = HmacSha256::new_from_slice(secret).map_err(|e| e.to_string())?;
    mac.update(&payload);
    mac.verify_slice(&sig)
        .map_err(|_| "터널 열쇠 서명이 일치하지 않거나 만료된 서버 키입니다.".to_string())?;

    let mut nonce = [0u8; 16];
    nonce.copy_from_slice(&payload[..16]);
    let plain = xor_stream(&payload[16..], secret, &nonce);
    let claims: AgentTunnelClaims =
        serde_json::from_slice(&plain).map_err(|_| "열쇠 클레임 파싱 실패".to_string())?;

    if claims.exp < now_unix {
        return Err("터널 열쇠 유효기간이 만료되었습니다. 웹 화면에서 새로 발급해 주세요.".into());
    }
    Ok(claims)
}

fn derive_domain_subkey(master: &[u8], domain_tag: &[u8]) -> Result<[u8; 32], String> {
    let mut mac = HmacSha256::new_from_slice(master).map_err(|e| e.to_string())?;
    mac.update(domain_tag);
    let bytes = mac.finalize().into_bytes();
    let mut out = [0u8; 32];
    out.copy_from_slice(&bytes);
    Ok(out)
}

/// 서버에 등록되는 AI 두뇌 API 키를 디스크에 평문으로 남기지 않도록
/// 서버 마스터 서명 키에서 파생된 암호화·무결성 서브키와 16바이트 난수로 봉인합니다.
pub fn seal_vault_secret(plaintext: &str, master_secret: &[u8]) -> Result<String, String> {
    let enc_key = derive_domain_subkey(master_secret, b"forginator-brain-vault-enc-v1")?;
    let mac_key = derive_domain_subkey(master_secret, b"forginator-brain-vault-mac-v1")?;

    let mut nonce = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut nonce);
    let cipher = xor_stream(plaintext.as_bytes(), &enc_key, &nonce);

    let mut payload = Vec::with_capacity(16 + cipher.len());
    payload.extend_from_slice(&nonce);
    payload.extend_from_slice(&cipher);

    let mut mac = HmacSha256::new_from_slice(&mac_key).map_err(|e| e.to_string())?;
    mac.update(&payload);
    let sig = mac.finalize().into_bytes();

    Ok(format!(
        "bvk_{}.{}",
        URL_SAFE_NO_PAD.encode(&payload),
        URL_SAFE_NO_PAD.encode(sig)
    ))
}

pub fn open_vault_secret(sealed: &str, master_secret: &[u8]) -> Result<String, String> {
    let raw = sealed
        .trim()
        .strip_prefix("bvk_")
        .ok_or_else(|| "암호화 키 봉인 형식이 올바르지 않습니다.".to_string())?;
    let (p_b64, s_b64) = raw
        .split_once('.')
        .ok_or_else(|| "암호화 키 서명 구분자가 없습니다.".to_string())?;
    let payload = URL_SAFE_NO_PAD
        .decode(p_b64)
        .map_err(|_| "암호화 키 본문 디코딩 실패".to_string())?;
    let sig = URL_SAFE_NO_PAD
        .decode(s_b64)
        .map_err(|_| "암호화 키 서명 디코딩 실패".to_string())?;
    if payload.len() <= 16 {
        return Err("암호화 키 길이가 올바르지 않습니다.".into());
    }

    let enc_key = derive_domain_subkey(master_secret, b"forginator-brain-vault-enc-v1")?;
    let mac_key = derive_domain_subkey(master_secret, b"forginator-brain-vault-mac-v1")?;

    let mut mac = HmacSha256::new_from_slice(&mac_key).map_err(|e| e.to_string())?;
    mac.update(&payload);
    mac.verify_slice(&sig)
        .map_err(|_| "암호화 저장소 서명이 일치하지 않습니다.".to_string())?;

    let mut nonce = [0u8; 16];
    nonce.copy_from_slice(&payload[..16]);
    let plain = xor_stream(&payload[16..], &enc_key, &nonce);
    String::from_utf8(plain).map_err(|_| "암호화 키 UTF-8 복원 실패".to_string())
}

/// 메모리 덤프 공격에 대비해 사용이 끝난 평문 API 키 바이트를 컴파일러가 최적화로 생략하지 못하도록
/// volatile 쓰기로 즉시 0x00 덮어쓰기(Zeroize)한 뒤 해제하는 단발성 메모리 보호 래퍼입니다.
pub struct ZeroizingKey {
    buf: Vec<u8>,
}

impl ZeroizingKey {
    pub fn new(s: String) -> Self {
        Self {
            buf: s.into_bytes(),
        }
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.buf).unwrap_or("")
    }
}

impl Drop for ZeroizingKey {
    fn drop(&mut self) {
        for b in self.buf.iter_mut() {
            unsafe {
                std::ptr::write_volatile(b, 0u8);
            }
        }
        std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
    }
}

/// 오너에게도 마스킹된 키 조각조차 노출하지 않기 위해 `mask_key_hint`는 외부 응답에 사용하지 않습니다.
#[allow(dead_code)]
pub fn mask_key_hint(raw: &str) -> String {
    let trimmed = raw.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() >= 12 {
        let head: String = chars[..4].iter().collect();
        let tail: String = chars[chars.len() - 4..].iter().collect();
        format!("{}••••{}", head, tail)
    } else if chars.len() >= 6 {
        let head: String = chars[..2].iter().collect();
        let tail: String = chars[chars.len() - 2..].iter().collect();
        format!("{}••••{}", head, tail)
    } else {
        "••••••••".into()
    }
}
