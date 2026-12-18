use crate::tunnel_seal::{open_vault_secret, seal_vault_secret, ZeroizingKey};
use axum::http::HeaderMap;
use chrono::Utc;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;

const DEFAULT_SESSION_TTL_SECS: i64 = 1800; // 30분 비활성 시 백엔드 세션 자동 대기 전환 및 RAM 소거
const MAX_INCIDENT_LOGS: usize = 300;
const COORDINATED_WINDOW_SECS: i64 = 300; // 5분 내 다중 IP 집중 공격 감지 창
const COORDINATED_DISTINCT_IP_THRESHOLD: usize = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ChecksumFile<T> {
    sha256: String,
    payload: T,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct RemoteVaultRow {
    provider: String,
    sealed_bvk: String,
    enabled: bool,
    env_blocked: bool,
    updated_at: String,
}

impl RemoteVaultRow {
    fn zeroize_in_place(&mut self) {
        let mut bytes = std::mem::take(&mut self.sealed_bvk).into_bytes();
        for b in bytes.iter_mut() {
            unsafe {
                std::ptr::write_volatile(b, 0u8);
            }
        }
        std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
    }
}

#[derive(Default)]
struct EphemeralBridgeSession {
    active: bool,
    active_until_unix: i64,
    cached_rows: HashMap<String, RemoteVaultRow>,
}

impl EphemeralBridgeSession {
    fn purge_now(&mut self) {
        for (_, row) in self.cached_rows.iter_mut() {
            row.zeroize_in_place();
        }
        self.cached_rows.clear();
        self.active = false;
        self.active_until_unix = 0;
    }
}

/// 단 1회의 AI 검토 요청 동안만 스택 메모리에 복호화된 키를 올리고,
/// 스코프를 벗어나는 즉시 0x00으로 덮어쓰는 JIT(Just-In-Time) 열쇠 묶음입니다.
#[derive(Default)]
pub struct JitBrainKeys {
    pub gemini_key: Option<ZeroizingKey>,
    pub gemini_env_blocked: bool,
    pub claude_key: Option<ZeroizingKey>,
    pub claude_env_blocked: bool,
}

/// 오너에게도 마스킹 문자열이나 AWS/Supabase 계정 경로를 절대 노출하지 않고,
/// 오직 `등록` / `미등록` / `확인불가` 3가지 상태만 반환합니다.
#[derive(Debug, Clone, Serialize)]
pub struct CoarseProviderStatus {
    pub provider: &'static str,
    pub status: &'static str, // "등록" | "미등록" | "확인불가"
    pub can_disconnect: bool,
    pub can_reconnect: bool,
    pub can_delete: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct BackendSessionPublicInfo {
    pub state: &'static str, // "active" | "standby" | "lockdown"
    pub state_label: &'static str,
    pub remaining_secs: i64,
    pub ttl_secs: i64,
    pub storage_policy: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct OwnerBrainVaultStatus {
    pub gemini: CoarseProviderStatus,
    pub claude: CoarseProviderStatus,
    pub backend_session: BackendSessionPublicInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityIncident {
    pub id: String,
    pub timestamp: String,
    pub unix_ts: i64,
    pub client_ip: String,
    pub country: Option<String>,
    pub method: String,
    pub path: String,
    pub user_agent: String,
    pub actor_email: Option<String>,
    pub category: String,
    pub tier: u8,
    pub ip_blocked: bool,
    pub action_taken: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct PersistedSecurityState {
    lockdown_engaged: bool,
    lockdown_reason: Option<String>,
    banned_ips: HashMap<String, i64>, // ip -> ban_until_unix
    incidents: Vec<SecurityIncident>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OwnerSecurityStatus {
    pub lockdown_engaged: bool,
    pub lockdown_reason: Option<String>,
    pub banned_ip_count: usize,
    pub banned_ips: Vec<String>,
    pub backend_session: BackendSessionPublicInfo,
    pub incidents: Vec<SecurityIncident>,
}

#[derive(Clone)]
pub struct SecurityVaultController {
    http: Client,
    master_secret: Vec<u8>,
    supabase_vault_url: Option<String>,
    supabase_vault_key: Option<String>,
    session_ttl_secs: i64,
    incidents_path: PathBuf,
    /// Supabase 원격 금고 미연결 환경(로컬 미리보기·단독 실행)에서도 백엔드 디스크(`DATA_DIR`)에
    /// 단 1바이트도 남기지 않도록 암호문(`bvk_`)만 격리 보관하는 메모리 전용 원격 금고 대역입니다.
    isolated_ram_enclave: Arc<RwLock<HashMap<String, RemoteVaultRow>>>,
    bridge_session: Arc<RwLock<EphemeralBridgeSession>>,
    sec_state: Arc<RwLock<PersistedSecurityState>>,
}

impl SecurityVaultController {
    pub async fn new(
        http: Client,
        master_secret: Vec<u8>,
        data_dir: &Path,
        supabase_url_fallback: Option<String>,
    ) -> Self {
        // 기존 버전에 남아 있을 수 있는 로컬 디스크 키 파일(`brain_vault.json`)은 발견 즉시 0x00 덮어쓰기 후 영구 파기합니다.
        shred_legacy_local_key_file(&data_dir.join("brain_vault.json")).await;

        let supabase_vault_url = std::env::var("SUPABASE_VAULT_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or(supabase_url_fallback)
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty());

        let supabase_vault_key = std::env::var("SUPABASE_VAULT_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let session_ttl_secs = std::env::var("BRAIN_SESSION_TTL_SECS")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|&v| (5..=86400).contains(&v))
            .unwrap_or(DEFAULT_SESSION_TTL_SECS);

        Self::new_with_config(
            http,
            master_secret,
            data_dir,
            supabase_vault_url,
            supabase_vault_key,
            session_ttl_secs,
        )
        .await
    }

    pub async fn new_with_config(
        http: Client,
        master_secret: Vec<u8>,
        data_dir: &Path,
        supabase_vault_url: Option<String>,
        supabase_vault_key: Option<String>,
        session_ttl_secs: i64,
    ) -> Self {
        shred_legacy_local_key_file(&data_dir.join("brain_vault.json")).await;
        let incidents_path = data_dir.join("security_incidents.json");
        let loaded_sec = read_verified(&incidents_path).await.unwrap_or_default();

        let ctrl = Self {
            http,
            master_secret,
            supabase_vault_url: supabase_vault_url.filter(|s| !s.trim().is_empty()),
            supabase_vault_key: supabase_vault_key.filter(|s| !s.trim().is_empty()),
            session_ttl_secs,
            incidents_path,
            isolated_ram_enclave: Arc::new(RwLock::new(HashMap::new())),
            bridge_session: Arc::new(RwLock::new(EphemeralBridgeSession::default())),
            sec_state: Arc::new(RwLock::new(loaded_sec)),
        };
        ctrl.spawn_inactivity_reaper();
        ctrl
    }

    fn is_remote_supabase_vault(&self) -> bool {
        self.supabase_vault_url.is_some() && self.supabase_vault_key.is_some()
    }

    fn spawn_inactivity_reaper(&self) {
        let bridge = self.bridge_session.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_secs(15));
            loop {
                ticker.tick().await;
                let now = Utc::now().timestamp();
                let should_purge = {
                    let guard = bridge.read().await;
                    guard.active && now >= guard.active_until_unix
                };
                if should_purge {
                    let mut guard = bridge.write().await;
                    if guard.active && now >= guard.active_until_unix {
                        guard.purge_now();
                    }
                }
            }
        });
    }

    pub async fn reap_expired_session_now(&self) {
        let now = Utc::now().timestamp();
        let mut guard = self.bridge_session.write().await;
        if guard.active && now >= guard.active_until_unix {
            guard.purge_now();
        }
    }

    /// 백엔드 RAM에 올라와 있는 암호문 세션 캐시를 0ms 즉시 0x00으로 덮어쓰고 `비활성(Standby)` 상태로 내립니다.
    pub async fn purge_backend_ram(&self) {
        let mut guard = self.bridge_session.write().await;
        guard.purge_now();
    }

    pub async fn is_ip_banned(&self, ip: &str) -> bool {
        if is_loopback_ip(ip) {
            return false;
        }
        let now = Utc::now().timestamp();
        let guard = self.sec_state.read().await;
        guard
            .banned_ips
            .get(ip)
            .is_some_and(|&until| until > now)
    }

    pub async fn is_locked_down(&self) -> bool {
        self.sec_state.read().await.lockdown_engaged
    }

    // ── Remote Supabase PostgREST / Isolated Enclave Operations ───
    async fn remote_upsert_row(&self, row: &RemoteVaultRow) -> Result<(), String> {
        if let (Some(url), Some(vkey)) = (&self.supabase_vault_url, &self.supabase_vault_key) {
            let endpoint = format!(
                "{}/rest/v1/forginator_key_vault?on_conflict=provider",
                url
            );
            let resp = self
                .http
                .post(&endpoint)
                .header("apikey", vkey)
                .header("Authorization", format!("Bearer {}", vkey))
                .header("Prefer", "resolution=merge-duplicates,return=minimal")
                .json(&json!({
                    "provider": row.provider,
                    "sealed_bvk": row.sealed_bvk,
                    "enabled": row.enabled,
                    "env_blocked": row.env_blocked,
                    "updated_at": row.updated_at,
                }))
                .send()
                .await
                .map_err(|_| "원격 격리 금고에 연결하지 못했습니다.".to_string())?;
            if !resp.status().is_success() {
                return Err("원격 격리 금고 저장 요청이 거부되었습니다.".into());
            }
            return Ok(());
        }

        let mut enc = self.isolated_ram_enclave.write().await;
        enc.insert(row.provider.clone(), row.clone());
        Ok(())
    }

    async fn remote_fetch_row(&self, provider: &str) -> Result<Option<RemoteVaultRow>, String> {
        if let (Some(url), Some(vkey)) = (&self.supabase_vault_url, &self.supabase_vault_key) {
            let endpoint = format!(
                "{}/rest/v1/forginator_key_vault?provider=eq.{}&select=provider,sealed_bvk,enabled,env_blocked,updated_at",
                url, provider
            );
            let resp = tokio::time::timeout(
                std::time::Duration::from_secs(4),
                self.http
                    .get(&endpoint)
                    .header("apikey", vkey)
                    .header("Authorization", format!("Bearer {}", vkey))
                    .send(),
            )
            .await
            .map_err(|_| "원격 격리 금고 응답 시간 초과".to_string())?
            .map_err(|_| "원격 격리 금고 통신 실패".to_string())?;

            if !resp.status().is_success() {
                return Err("원격 격리 금고 상태 확인 불가".into());
            }
            let mut rows: Vec<RemoteVaultRow> = resp
                .json()
                .await
                .map_err(|_| "원격 격리 금고 응답 해석 실패".to_string())?;
            return Ok(rows.pop());
        }

        let enc = self.isolated_ram_enclave.read().await;
        Ok(enc.get(provider).cloned())
    }

    // ── Owner-Only Key Lifecycle (Zero Local Disk Persistence) ────
    pub async fn owner_save_api_key(
        &self,
        provider: &str,
        raw_key: &str,
    ) -> Result<OwnerBrainVaultStatus, String> {
        if self.is_locked_down().await {
            return Err("현재 침입 감지로 인해 금고가 폐쇄 잠금 상태입니다. 먼저 침입 로그를 확인하고 잠금을 해제해 주세요.".into());
        }
        let norm_prov = normalize_provider(provider)?;
        let clean = raw_key.trim();
        if clean.len() < 10 || clean.len() > 256 {
            return Err("유효한 API 키를 입력해 주세요 (10~256자).".into());
        }
        if clean.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err("API 키에 공백이나 제어 문자가 포함될 수 없습니다.".into());
        }

        let sealed = seal_vault_secret(clean, &self.master_secret)?;
        let row = RemoteVaultRow {
            provider: norm_prov.to_string(),
            sealed_bvk: sealed,
            enabled: true,
            env_blocked: false,
            updated_at: Utc::now().to_rfc3339(),
        };
        self.remote_upsert_row(&row).await?;
        // 저장 직후 백엔드 RAM에는 아무것도 남기지 않고 원격 금고에만 대기시킵니다.
        self.purge_backend_ram().await;
        Ok(self.owner_vault_status().await)
    }

    pub async fn owner_set_key_enabled(
        &self,
        provider: &str,
        enabled: bool,
    ) -> Result<OwnerBrainVaultStatus, String> {
        if self.is_locked_down().await {
            return Err("금고가 폐쇄 잠금 상태입니다. 로그 확인 후 잠금을 해제해 주세요.".into());
        }
        let norm_prov = normalize_provider(provider)?;
        let env_name = provider_env_var(norm_prov);
        let has_env = std::env::var(env_name)
            .ok()
            .is_some_and(|s| !s.trim().is_empty());

        let current = self.remote_fetch_row(norm_prov).await?;
        let has_sealed = current
            .as_ref()
            .is_some_and(|r| !r.sealed_bvk.trim().is_empty());

        if enabled && !has_sealed && !has_env {
            return Err("등록된 API 키가 없습니다. 새 API 키를 입력해 저장해 주세요.".into());
        }

        let next_row = RemoteVaultRow {
            provider: norm_prov.to_string(),
            sealed_bvk: current.map(|r| r.sealed_bvk).unwrap_or_default(),
            enabled,
            env_blocked: !enabled,
            updated_at: Utc::now().to_rfc3339(),
        };
        self.remote_upsert_row(&next_row).await?;
        self.purge_backend_ram().await;
        Ok(self.owner_vault_status().await)
    }

    pub async fn owner_delete_api_key(
        &self,
        provider: &str,
    ) -> Result<OwnerBrainVaultStatus, String> {
        let norm_prov = normalize_provider(provider)?;
        let tombstone = RemoteVaultRow {
            provider: norm_prov.to_string(),
            sealed_bvk: String::new(),
            enabled: false,
            env_blocked: true,
            updated_at: Utc::now().to_rfc3339(),
        };
        self.remote_upsert_row(&tombstone).await?;
        self.purge_backend_ram().await;
        Ok(self.owner_vault_status().await)
    }

    /// 침입 정황 포착 시 오너가 1클릭으로 기존 Gemini·Claude API 키를 원격 금고와 백엔드 메모리에서 즉시 영구 파기합니다.
    pub async fn owner_emergency_shred_all_keys(&self) -> Result<(), String> {
        self.purge_backend_ram().await;
        let mut remote_err = None;
        for prov in ["gemini", "claude"] {
            let tombstone = RemoteVaultRow {
                provider: prov.to_string(),
                sealed_bvk: String::new(),
                enabled: false,
                env_blocked: true,
                updated_at: Utc::now().to_rfc3339(),
            };
            if let Err(e) = self.remote_upsert_row(&tombstone).await {
                remote_err = Some(e);
            }
        }
        {
            let mut enc = self.isolated_ram_enclave.write().await;
            for (_, r) in enc.iter_mut() {
                r.zeroize_in_place();
            }
            enc.clear();
        }
        if let Some(e) = remote_err {
            return Err(e);
        }
        Ok(())
    }

    async fn build_backend_session_info(&self) -> BackendSessionPublicInfo {
        self.reap_expired_session_now().await;
        let locked = self.is_locked_down().await;
        let storage_policy = if self.is_remote_supabase_vault() {
            "Supabase 원격 암호화 금고 격리 · 백엔드 디스크 0바이트"
        } else {
            "격리 메모리 금고 · 백엔드 디스크 0바이트 (Supabase 연동 준비)"
        };

        if locked {
            return BackendSessionPublicInfo {
                state: "lockdown",
                state_label: "폐쇄 잠금됨 (침입 감지로 금고 조회 전면 중단)",
                remaining_secs: 0,
                ttl_secs: self.session_ttl_secs,
                storage_policy,
            };
        }

        let now = Utc::now().timestamp();
        let guard = self.bridge_session.read().await;
        if guard.active && guard.active_until_unix > now {
            BackendSessionPublicInfo {
                state: "active",
                state_label: "활성 (1회 호출 직후 평문 0초 소거 · 30분 무활동 시 세션 대기 전환)",
                remaining_secs: guard.active_until_unix - now,
                ttl_secs: self.session_ttl_secs,
                storage_policy,
            }
        } else {
            BackendSessionPublicInfo {
                state: "standby",
                state_label: "비활성 대기 (백엔드 메모리 비워짐 · 검토 실행 시 자동 활성 전환)",
                remaining_secs: 0,
                ttl_secs: self.session_ttl_secs,
                storage_policy,
            }
        }
    }

    async fn coarse_status_for(&self, provider: &'static str) -> CoarseProviderStatus {
        if self.is_locked_down().await {
            return CoarseProviderStatus {
                provider,
                status: "확인불가",
                can_disconnect: false,
                can_reconnect: false,
                can_delete: true,
            };
        }

        let env_has_key = std::env::var(provider_env_var(provider))
            .ok()
            .is_some_and(|s| !s.trim().is_empty());

        match self.remote_fetch_row(provider).await {
            Err(_) => CoarseProviderStatus {
                provider,
                status: "확인불가",
                can_disconnect: false,
                can_reconnect: false,
                can_delete: false,
            },
            Ok(Some(row)) => {
                let has_sealed = !row.sealed_bvk.trim().is_empty();
                let active_registered = (has_sealed && row.enabled) || (!has_sealed && !row.env_blocked && env_has_key);
                if active_registered {
                    CoarseProviderStatus {
                        provider,
                        status: "등록",
                        can_disconnect: true,
                        can_reconnect: false,
                        can_delete: true,
                    }
                } else {
                    CoarseProviderStatus {
                        provider,
                        status: "미등록",
                        can_disconnect: false,
                        can_reconnect: has_sealed || env_has_key,
                        can_delete: has_sealed,
                    }
                }
            }
            Ok(None) => {
                if env_has_key {
                    CoarseProviderStatus {
                        provider,
                        status: "등록",
                        can_disconnect: true,
                        can_reconnect: false,
                        can_delete: true,
                    }
                } else {
                    CoarseProviderStatus {
                        provider,
                        status: "미등록",
                        can_disconnect: false,
                        can_reconnect: false,
                        can_delete: false,
                    }
                }
            }
        }
    }

    pub async fn owner_vault_status(&self) -> OwnerBrainVaultStatus {
        let (gemini, claude, backend_session) = tokio::join!(
            self.coarse_status_for("gemini"),
            self.coarse_status_for("claude"),
            self.build_backend_session_info()
        );
        OwnerBrainVaultStatus {
            gemini,
            claude,
            backend_session,
        }
    }

    /// AI 두뇌 검토 실행 순간에만 호출되어 백엔드 세션을 `비활성 -> 활성(30분 타이머)`으로 깨우고,
    /// 원격 금고 암호문을 단발성 `ZeroizingKey`로만 풀어 반환합니다. 호출 함수가 끝나면 평문은 0ms 즉시 소거됩니다.
    pub async fn checkout_jit_keys_for_review(&self) -> JitBrainKeys {
        self.reap_expired_session_now().await;
        if self.is_locked_down().await {
            return JitBrainKeys {
                gemini_key: None,
                gemini_env_blocked: true,
                claude_key: None,
                claude_env_blocked: true,
            };
        }

        let now = Utc::now().timestamp();
        let need_remote_pull = {
            let guard = self.bridge_session.read().await;
            !guard.active || now >= guard.active_until_unix
        };

        if need_remote_pull {
            let gem_row = self.remote_fetch_row("gemini").await.ok().flatten();
            let cld_row = self.remote_fetch_row("claude").await.ok().flatten();
            let mut guard = self.bridge_session.write().await;
            guard.purge_now();
            if let Some(r) = gem_row {
                guard.cached_rows.insert("gemini".into(), r);
            }
            if let Some(r) = cld_row {
                guard.cached_rows.insert("claude".into(), r);
            }
            guard.active = true;
            guard.active_until_unix = now + self.session_ttl_secs;
        } else {
            let mut guard = self.bridge_session.write().await;
            guard.active_until_unix = now + self.session_ttl_secs;
        }

        let guard = self.bridge_session.read().await;
        let decrypt_slot = |prov: &str| -> (Option<ZeroizingKey>, bool) {
            if let Some(row) = guard.cached_rows.get(prov) {
                if row.enabled && !row.sealed_bvk.trim().is_empty() {
                    if let Ok(plain) = open_vault_secret(&row.sealed_bvk, &self.master_secret) {
                        if !plain.trim().is_empty() {
                            return (Some(ZeroizingKey::new(plain)), false);
                        }
                    }
                }
                if row.env_blocked || !row.sealed_bvk.trim().is_empty() {
                    return (None, true);
                }
            }
            let env_val = std::env::var(provider_env_var(prov))
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .map(ZeroizingKey::new);
            (env_val, false)
        };

        let (gemini_key, gemini_env_blocked) = decrypt_slot("gemini");
        let (claude_key, claude_env_blocked) = decrypt_slot("claude");
        JitBrainKeys {
            gemini_key,
            gemini_env_blocked,
            claude_key,
            claude_env_blocked,
        }
    }

    /// 카탈로그 조회 시에는 평문 API 키를 깨우지 않고 등록 여부만 안전하게 확인합니다.
    pub async fn peek_configured_flags(&self) -> (bool, bool) {
        if self.is_locked_down().await {
            return (false, false);
        }
        let g = self.coarse_status_for("gemini").await.status == "등록";
        let c = self.coarse_status_for("claude").await.status == "등록";
        (g, c)
    }

    // ── 2-Tier Differentiated Intrusion Shield & Forensic IP Log ──
    pub async fn record_tier1_probe(
        &self,
        headers: &HeaderMap,
        method: &str,
        raw_path: &str,
        category: &str,
    ) {
        // 1단계: 백엔드 메모리 세션 0ms 즉시 소거 + 공격자 IP 차단(루프백 제외) + 침입 추적 로그 기록
        self.purge_backend_ram().await;
        let (ip, country, ua) = extract_forensic_meta(headers);
        let now = Utc::now();
        let now_unix = now.timestamp();
        let ban_applied = !is_loopback_ip(&ip);

        let mut guard = self.sec_state.write().await;
        if ban_applied {
            guard.banned_ips.insert(ip.clone(), now_unix + 24 * 3600);
        }

        // 최근 5분 내 서로 다른 외부 공격자 IP 수를 계산해 집중 탈취 공격이면 2단계 전체 금고 폐쇄(Lockdown)로 자동 격상
        let mut distinct_recent_ips: Vec<String> = guard
            .incidents
            .iter()
            .filter(|inc| now_unix - inc.unix_ts <= COORDINATED_WINDOW_SECS && !is_loopback_ip(&inc.client_ip))
            .map(|inc| inc.client_ip.clone())
            .collect();
        if ban_applied {
            distinct_recent_ips.push(ip.clone());
        }
        distinct_recent_ips.sort();
        distinct_recent_ips.dedup();

        let escalated = distinct_recent_ips.len() >= COORDINATED_DISTINCT_IP_THRESHOLD;
        if escalated {
            guard.lockdown_engaged = true;
            guard.lockdown_reason = Some(format!(
                "5분 내 다수 IP({}곳)의 집중 데이터 탈취 시도 포착으로 원격 금고 자동 폐쇄",
                distinct_recent_ips.len()
            ));
        }

        let action = if escalated {
            "2단계 자동 격상: 다중 IP 집중 공격 포착 · 원격 금고 전면 폐쇄(Lockdown) · 백엔드 RAM 소거 · IP 차단"
        } else if ban_applied {
            "1단계 방어: 공격 IP 24시간 자동 차단 · 백엔드 RAM 즉시 소거 (정상 사용자 업무 유지)"
        } else {
            "1단계 방어(로컬 감지): 백엔드 RAM 즉시 소거 · 시도 경로 기록"
        };

        let inc = SecurityIncident {
            id: format!("INC-{}", now.timestamp_millis()),
            timestamp: now.to_rfc3339(),
            unix_ts: now_unix,
            client_ip: ip,
            country,
            method: method.to_string(),
            path: sanitize_log_text(raw_path, 140),
            user_agent: ua,
            actor_email: None,
            category: category.to_string(),
            tier: if escalated { 2 } else { 1 },
            ip_blocked: ban_applied,
            action_taken: action.into(),
        };
        guard.incidents.insert(0, inc);
        guard.incidents.truncate(MAX_INCIDENT_LOGS);
        let _ = write_verified(&self.incidents_path, &*guard).await;
    }

    pub async fn record_tier2_privilege_breach(
        &self,
        headers: &HeaderMap,
        method: &str,
        raw_path: &str,
        actor_email: Option<&str>,
        reason: &str,
    ) {
        // 2단계: 내부 권한 우회 또는 심각한 탈취 시도 -> 즉시 백엔드 RAM 소거 + 원격 금고 전면 폐쇄(Lockdown)
        self.purge_backend_ram().await;
        let (ip, country, ua) = extract_forensic_meta(headers);
        let now = Utc::now();
        let now_unix = now.timestamp();
        let ban_applied = !is_loopback_ip(&ip);

        let mut guard = self.sec_state.write().await;
        guard.lockdown_engaged = true;
        guard.lockdown_reason = Some(reason.to_string());
        if ban_applied {
            guard.banned_ips.insert(ip.clone(), now_unix + 24 * 3600);
        }

        let inc = SecurityIncident {
            id: format!("INC-{}", now.timestamp_millis()),
            timestamp: now.to_rfc3339(),
            unix_ts: now_unix,
            client_ip: ip,
            country,
            method: method.to_string(),
            path: sanitize_log_text(raw_path, 140),
            user_agent: ua,
            actor_email: actor_email.map(|s| s.to_string()),
            category: "권한 우회 · 금고 접근 시도".into(),
            tier: 2,
            ip_blocked: ban_applied,
            action_taken: "2단계 전면 폐쇄: 원격 금고 연결 즉시 차단(Lockdown) · 백엔드 RAM 0바이트 소거".into(),
        };
        guard.incidents.insert(0, inc);
        guard.incidents.truncate(MAX_INCIDENT_LOGS);
        let _ = write_verified(&self.incidents_path, &*guard).await;
    }

    pub async fn owner_set_lockdown(&self, engage: bool) -> Result<OwnerSecurityStatus, String> {
        self.purge_backend_ram().await;
        {
            let mut guard = self.sec_state.write().await;
            guard.lockdown_engaged = engage;
            guard.lockdown_reason = if engage {
                Some("오너 수동 긴급 금고 폐쇄 잠금".into())
            } else {
                None
            };
            let _ = write_verified(&self.incidents_path, &*guard).await;
        }
        Ok(self.owner_security_status().await)
    }

    pub async fn owner_unban_all_ips(&self) -> Result<OwnerSecurityStatus, String> {
        {
            let mut guard = self.sec_state.write().await;
            guard.banned_ips.clear();
            let _ = write_verified(&self.incidents_path, &*guard).await;
        }
        Ok(self.owner_security_status().await)
    }

    pub async fn owner_security_status(&self) -> OwnerSecurityStatus {
        let backend_session = self.build_backend_session_info().await;
        let now = Utc::now().timestamp();
        let guard = self.sec_state.read().await;
        let active_bans: Vec<String> = guard
            .banned_ips
            .iter()
            .filter(|(_, &until)| until > now)
            .map(|(ip, _)| ip.clone())
            .collect();
        OwnerSecurityStatus {
            lockdown_engaged: guard.lockdown_engaged,
            lockdown_reason: guard.lockdown_reason.clone(),
            banned_ip_count: active_bans.len(),
            banned_ips: active_bans,
            backend_session,
            incidents: guard.incidents.clone(),
        }
    }
}

pub fn extract_forensic_meta(headers: &HeaderMap) -> (String, Option<String>, String) {
    let ip = headers
        .get("cf-connecting-ip")
        .and_then(|v| v.to_str().ok())
        .or_else(|| headers.get("x-real-ip").and_then(|v| v.to_str().ok()))
        .or_else(|| {
            headers
                .get("x-forwarded-for")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.split(',').next())
        })
        .unwrap_or("127.0.0.1")
        .trim();

    let clean_ip = sanitize_log_text(ip, 64);
    let country = headers
        .get("cf-ipcountry")
        .and_then(|v| v.to_str().ok())
        .map(|s| sanitize_log_text(s.trim(), 8))
        .filter(|s| !s.is_empty() && s != "XX");
    let ua = headers
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .map(|s| sanitize_log_text(s.trim(), 100))
        .unwrap_or_else(|| "unknown".into());

    (clean_ip, country, ua)
}

fn is_loopback_ip(ip: &str) -> bool {
    matches!(ip, "local" | "127.0.0.1" | "::1" | "localhost")
}

fn sanitize_log_text(raw: &str, max_chars: usize) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .take(max_chars)
        .collect()
}

fn normalize_provider(provider: &str) -> Result<&'static str, String> {
    match provider.trim().to_ascii_lowercase().as_str() {
        "gemini" => Ok("gemini"),
        "claude" | "anthropic" => Ok("claude"),
        _ => Err("지원하지 않는 두뇌 제공자입니다 (gemini 또는 claude).".into()),
    }
}

fn provider_env_var(provider: &str) -> &'static str {
    if provider == "gemini" {
        "GEMINI_API_KEY"
    } else {
        "ANTHROPIC_API_KEY"
    }
}

async fn shred_legacy_local_key_file(path: &Path) {
    if let Ok(meta) = tokio::fs::metadata(path).await {
        let len = meta.len().min(65536) as usize;
        if len > 0 {
            let zeros = vec![0u8; len];
            let _ = tokio::fs::write(path, &zeros).await;
        }
        let _ = tokio::fs::remove_file(path).await;
    }
}

fn sha256_bytes(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{:02x}", b)).collect()
}

async fn write_verified<T: Serialize>(path: &Path, val: &T) -> Result<(), String> {
    let payload_bytes = serde_json::to_vec(val).map_err(|e| e.to_string())?;
    let env = ChecksumFile {
        sha256: sha256_bytes(&payload_bytes),
        payload: val,
    };
    let wrapped = serde_json::to_vec_pretty(&env).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    tokio::fs::write(&tmp, &wrapped)
        .await
        .map_err(|e| e.to_string())?;
    tokio::fs::rename(&tmp, path)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

async fn read_verified<T: for<'de> Deserialize<'de> + Serialize>(path: &Path) -> Option<T> {
    let bytes = tokio::fs::read(path).await.ok()?;
    let env: ChecksumFile<T> = serde_json::from_slice(&bytes).ok()?;
    let payload_bytes = serde_json::to_vec(&env.payload).ok()?;
    if sha256_bytes(&payload_bytes) != env.sha256 {
        return None;
    }
    Some(env.payload)
}
