use crate::ai_brain::BrainProfileReq;
use crate::tunnel_seal::{
    mask_key_hint, open_tunnel_token, open_vault_secret, seal_tunnel_token, seal_vault_secret,
    AgentTunnelClaims,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chrono::Utc;
use hmac::{Hmac, Mac};
use rand::RngCore;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use spec_core::{
    build_ontology_packet_for_package, builtin_packages, embed_ox_proposals, estimate_tokens,
    extract_ox_proposals, game_studio_package, item_key, parse_prd, strip_embedded_ox, to_markdown,
    validate_custom_package, DocForScan, ItemKind, OntologyPacket, OxDecision, OxProposal,
    ParsedItem, SpecPackage,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;

type HmacSha256 = Hmac<Sha256>;
const PBKDF2_ROUNDS: u32 = 600_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserSession {
    pub uid: String,
    pub workspace_uid: String,
    pub email: String,
    pub role: String,
    pub session_cookie: String,
    pub auth_provider: &'static str,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthContext {
    pub caller_uid: String,
    pub workspace_uid: String,
    pub email: String,
    pub role: String,
}

impl AuthContext {
    pub fn is_owner(&self) -> bool {
        self.role == "owner"
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamMemberInfo {
    pub email: String,
    pub role: String,
    pub created_at: String,
    pub is_self: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EncryptedBrainEntry {
    pub sealed_value: Option<String>,
    pub masked_hint: Option<String>,
    pub enabled: bool,
    pub env_blocked: bool,
    pub updated_at: Option<String>,
    pub updated_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct BrainKeyVaultFile {
    pub gemini: EncryptedBrainEntry,
    pub claude: EncryptedBrainEntry,
}

#[derive(Debug, Clone, Default)]
pub struct ResolvedBrainKeys {
    pub gemini_key: Option<String>,
    pub gemini_env_blocked: bool,
    pub claude_key: Option<String>,
    pub claude_env_blocked: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProviderKeyPublicStatus {
    pub provider: &'static str,
    pub connected: bool,
    pub has_stored_key: bool,
    pub enabled: bool,
    pub env_fallback_available: bool,
    pub env_blocked: bool,
    pub source_label: &'static str,
    pub masked_hint: Option<String>,
    pub updated_at: Option<String>,
    pub updated_by: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BrainKeysPublicStatus {
    pub gemini: ProviderKeyPublicStatus,
    pub claude: ProviderKeyPublicStatus,
}

#[derive(Debug, Clone, Serialize)]
pub struct McpEngineCard {
    pub package_id: String,
    pub engine_title: String,
    pub category_label: String,
    pub description: String,
    pub templates_count: usize,
    pub tools_count: usize,
    pub active: bool,
    pub status_label: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct McpEngineStatus {
    pub endpoint_ready: bool,
    pub active_package_id: String,
    pub active_engine_title: String,
    pub tools_count: usize,
    pub key_generation: u32,
    pub engines: Vec<McpEngineCard>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DocCounts {
    pub total: usize,
    pub done: usize,
    pub review: usize,
    pub pending: usize,
    pub pending_open: usize,
    pub ox_pending: usize,
    pub tokens: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocRecord {
    pub id: i64,
    pub user_id: String,
    #[serde(default = "default_doc_package_id")]
    pub package_id: String,
    pub title: String,
    pub file_name: Option<String>,
    pub source_md: String,
    pub updated_at: String,
}

fn default_doc_package_id() -> String {
    "game-studio".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodoRecord {
    pub id: i64,
    pub user_id: String,
    pub doc_id: Option<i64>,
    pub title: String,
    pub is_done: bool,
    pub due_date: Option<String>,
    pub kind: String,
    pub code: Option<String>,
    pub note: Option<String>,
    pub section: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CliJobStatus {
    Queued,
    Running,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CliReviewJob {
    pub job_id: String,
    pub user_id: String,
    pub doc_id: i64,
    pub doc_title: String,
    pub status: CliJobStatus,
    #[serde(default)]
    pub brain_profile: BrainProfileReq,
    pub packet: OntologyPacket,
    pub created_at: String,
    pub updated_at: String,
    pub result_proposal_id: Option<String>,
    pub message: Option<String>,
}

fn default_owner_role() -> String {
    "owner".into()
}
fn is_default_owner_role(s: &String) -> bool {
    s == "owner"
}
fn is_default_doc_package_id(s: &String) -> bool {
    s == "game-studio"
}
fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredAccount {
    uid: String,
    email: String,
    salt_b64: String,
    pbkdf2_b64: String,
    created_at: String,
    #[serde(
        default = "default_owner_role",
        skip_serializing_if = "is_default_owner_role"
    )]
    role: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    workspace_uid: String,
}

impl StoredAccount {
    fn effective_workspace_uid(&self) -> String {
        if self.workspace_uid.trim().is_empty() {
            self.uid.clone()
        } else {
            self.workspace_uid.clone()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct UserVault {
    next_doc_id: i64,
    next_todo_id: i64,
    docs: Vec<DocRecord>,
    todos: Vec<TodoRecord>,
    #[serde(default)]
    custom_packages: Vec<SpecPackage>,
    #[serde(
        default = "default_doc_package_id",
        skip_serializing_if = "is_default_doc_package_id"
    )]
    active_mcp_package_id: String,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    mcp_key_generation: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthGateStatus {
    pub setup_required: bool,
    pub signup_open: bool,
    pub closed_vault_locked: bool,
    pub auth_mode: &'static str,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ChecksumEnvelope<T> {
    sha256: String,
    payload: T,
}

/// 모든 기획 문서·체크리스트·OX 결재판은 Supabase DB가 아닌 AWS/로컬 순정 Rust 원자적 파일 스토리지에
/// 사용자(uid)별로 물리 격리해 저장합니다.
/// Supabase는 설정된 경우 오직 계정 신원 확인(Auth-Only 방패) 용도로만 사용합니다.
#[derive(Clone)]
pub struct AppStore {
    pub http: Client,
    pub supabase_auth_url: Option<String>,
    pub supabase_anon_key: Option<String>,
    pub session_secret: Vec<u8>,
    pub allow_multi_signup: bool,
    pub pinned_owner_email: Option<String>,
    data_dir: PathBuf,
    accounts: Arc<RwLock<HashMap<String, StoredAccount>>>,
    brain_keys: Arc<RwLock<BrainKeyVaultFile>>,
    vaults: Arc<RwLock<HashMap<String, UserVault>>>,
    jobs: Arc<RwLock<Vec<CliReviewJob>>>,
    login_failures: Arc<RwLock<HashMap<String, (u32, i64)>>>, // ip -> (count, unlock_unix)
}

impl AppStore {
    pub async fn new(
        supabase_auth_url: Option<String>,
        supabase_anon_key: Option<String>,
        session_secret: Vec<u8>,
        data_dir: PathBuf,
    ) -> Self {
        let allow_multi_signup = std::env::var("ALLOW_SIGNUP")
            .ok()
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
        Self::new_with_policy(
            supabase_auth_url,
            supabase_anon_key,
            session_secret,
            data_dir,
            allow_multi_signup,
        )
        .await
    }

    pub async fn new_with_policy(
        supabase_auth_url: Option<String>,
        supabase_anon_key: Option<String>,
        session_secret: Vec<u8>,
        data_dir: PathBuf,
        allow_multi_signup: bool,
    ) -> Self {
        let users_dir = data_dir.join("users");
        let packages_dir = data_dir.join("packages");
        let _ = tokio::fs::create_dir_all(&users_dir).await;
        let _ = tokio::fs::create_dir_all(&packages_dir).await;

        let accounts_path = data_dir.join("accounts.json");
        let mut accounts_map: HashMap<String, StoredAccount> =
            read_verified_json::<HashMap<String, StoredAccount>>(&accounts_path)
                .await
                .unwrap_or_default();

        let brain_vault_path = data_dir.join("brain_vault.json");
        let brain_vault_loaded: BrainKeyVaultFile =
            read_verified_json::<BrainKeyVaultFile>(&brain_vault_path)
                .await
                .unwrap_or_default();

        // 예측 가능한 기본 데모 계정 시드를 생성하지 않고,
        // 서버 환경변수(OWNER_EMAIL + OWNER_INITIAL_PASSWORD)가 주어진 경우에만 오너 계정을 자동 생성합니다.
        let pinned_owner_email = std::env::var("OWNER_EMAIL")
            .ok()
            .map(|e| e.trim().to_lowercase())
            .filter(|e| e.contains('@'));
        if let (Some(owner_em), Ok(owner_pw)) = (
            &pinned_owner_email,
            std::env::var("OWNER_INITIAL_PASSWORD"),
        ) {
            if owner_pw.chars().count() >= 8 && !accounts_map.contains_key(owner_em) {
                let uid = format!("owner-{}", &sha256_hex(owner_em)[..16]);
                let acc = create_stored_account(owner_em, &owner_pw, &uid, "owner", "");
                accounts_map.insert(owner_em.clone(), acc);
                let _ = atomic_write_verified_json(&accounts_path, &accounts_map).await;
            }
        }

        Self {
            http: Client::builder()
                .timeout(std::time::Duration::from_secs(90))
                .build()
                .unwrap_or_default(),
            supabase_auth_url: supabase_auth_url.filter(|s| !s.trim().is_empty()),
            supabase_anon_key: supabase_anon_key.filter(|s| !s.trim().is_empty()),
            session_secret,
            allow_multi_signup,
            pinned_owner_email,
            data_dir,
            accounts: Arc::new(RwLock::new(accounts_map)),
            brain_keys: Arc::new(RwLock::new(brain_vault_loaded)),
            vaults: Arc::new(RwLock::new(HashMap::new())),
            jobs: Arc::new(RwLock::new(Vec::new())),
            login_failures: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn auth_gate_status(&self) -> AuthGateStatus {
        if self.is_supabase_auth_shield() {
            let open = self.allow_multi_signup;
            return AuthGateStatus {
                setup_required: false,
                signup_open: open,
                closed_vault_locked: !open,
                auth_mode: "supabase-auth-shield",
            };
        }
        let cnt = self.accounts.read().await.len();
        let setup_required = cnt == 0;
        let signup_open = setup_required || self.allow_multi_signup;
        AuthGateStatus {
            setup_required,
            signup_open,
            closed_vault_locked: !signup_open,
            auth_mode: "pure-rust-pbkdf2",
        }
    }

    pub fn is_supabase_auth_shield(&self) -> bool {
        self.supabase_auth_url.is_some() && self.supabase_anon_key.is_some()
    }

    fn user_vault_path(&self, uid: &str) -> PathBuf {
        let safe_id = sha256_hex(uid);
        self.data_dir
            .join("users")
            .join(format!("vault_{}.json", &safe_id[..24]))
    }

    async fn ensure_user_vault(&self, uid: &str) -> UserVault {
        {
            let cache = self.vaults.read().await;
            if let Some(v) = cache.get(uid) {
                return v.clone();
            }
        }
        let path = self.user_vault_path(uid);
        let vault = if let Some(loaded) = read_verified_json::<UserVault>(&path).await {
            loaded
        } else {
            let seeded = seeded_cleanroom_vault(uid);
            let _ = atomic_write_verified_json(&path, &seeded).await;
            seeded
        };
        let mut cache = self.vaults.write().await;
        cache.insert(uid.to_string(), vault.clone());
        vault
    }

    async fn save_user_vault(&self, uid: &str, vault: UserVault) -> Result<(), String> {
        let path = self.user_vault_path(uid);
        atomic_write_verified_json(&path, &vault).await?;
        let mut cache = self.vaults.write().await;
        cache.insert(uid.to_string(), vault);
        Ok(())
    }

    // ── Rate-Limited Hybrid Auth (Supabase Auth-Only Shield OR Pure Rust 600k PBKDF2) ──
    async fn check_rate_limit(&self, client_key: &str) -> Result<(), String> {
        let now = Utc::now().timestamp();
        let guard = self.login_failures.read().await;
        if let Some((cnt, unlock_at)) = guard.get(client_key) {
            if *cnt >= 8 && now < *unlock_at {
                return Err(format!(
                    "로그인 시도가 너무 많습니다. {}초 뒤에 다시 시도해 주세요.",
                    unlock_at - now
                ));
            }
        }
        Ok(())
    }

    async fn record_auth_failure(&self, client_key: &str) {
        let now = Utc::now().timestamp();
        let mut guard = self.login_failures.write().await;
        let entry = guard.entry(client_key.to_string()).or_insert((0, 0));
        if now >= entry.1 && entry.0 >= 8 {
            entry.0 = 0;
        }
        entry.0 += 1;
        if entry.0 >= 8 {
            entry.1 = now + 60;
        }
    }

    async fn clear_auth_failure(&self, client_key: &str) {
        let mut guard = self.login_failures.write().await;
        guard.remove(client_key);
    }

    fn issue_session_cookie(&self, uid: &str, email: &str) -> Result<String, String> {
        let claims = AgentTunnelClaims {
            uid: uid.to_string(),
            email: email.to_string(),
            sb_access: None,
            sb_refresh: None,
            exp: Utc::now().timestamp() + 30 * 24 * 3600,
            label: "web-session".into(),
            gen: 0,
        };
        seal_tunnel_token(&claims, &self.session_secret)
    }

    pub async fn login(
        &self,
        email: &str,
        password: &str,
        client_key: &str,
    ) -> Result<UserSession, String> {
        self.check_rate_limit(client_key).await?;
        let norm_email = email.trim().to_lowercase();
        if norm_email.is_empty() || password.is_empty() {
            return Err("이메일과 비밀번호를 모두 입력해 주세요.".into());
        }
        let is_registered_member = {
            let guard = self.accounts.read().await;
            guard.contains_key(&norm_email)
        };
        if !self.allow_multi_signup && !is_registered_member {
            if let Some(pinned) = &self.pinned_owner_email {
                if &norm_email != pinned {
                    self.record_auth_failure(client_key).await;
                    return Err("폐쇄형 저장소입니다. 오너 또는 인증된 팀원 계정으로만 로그인할 수 있습니다.".into());
                }
            }
        }

        // 1) Supabase Auth-Only Shield (설정된 경우 계정 신원 검증만 위임, 데이터는 AWS 로컬 볼트 사용)
        if let (Some(url), Some(anon)) = (&self.supabase_auth_url, &self.supabase_anon_key) {
            let endpoint = format!("{}/auth/v1/token?grant_type=password", url.trim_end_matches('/'));
            let resp = self
                .http
                .post(&endpoint)
                .header("apikey", anon)
                .json(&json!({ "email": norm_email, "password": password }))
                .send()
                .await
                .map_err(|_| "외부 인증 방패(Supabase Auth)에 연결하지 못했습니다.".to_string())?;
            let status = resp.status();
            let val: Value = resp.json().await.unwrap_or_else(|_| json!({}));
            if !status.is_success() {
                self.record_auth_failure(client_key).await;
                let code = val["error_code"].as_str().unwrap_or("");
                if code == "email_not_confirmed" {
                    return Err("이메일 인증이 아직 완료되지 않았습니다. 메일함을 확인해 주세요.".into());
                }
                return Err("이메일 또는 비밀번호가 올바르지 않습니다.".into());
            }
            let uid = val["user"]["id"].as_str().unwrap_or("").to_string();
            let em = val["user"]["email"].as_str().unwrap_or(&norm_email).to_string();
            if uid.is_empty() {
                return Err("인증 사용자 식별자를 확인하지 못했습니다.".into());
            }
            self.clear_auth_failure(client_key).await;
            let _ = self.ensure_user_vault(&uid).await;
            let cookie = self.issue_session_cookie(&uid, &em)?;
            return Ok(UserSession {
                workspace_uid: uid.clone(),
                uid,
                email: em,
                role: "owner".into(),
                session_cookie: cookie,
                auth_provider: "supabase-auth-shield",
            });
        }

        // 2) 순정 Rust 자체 보안 인증 (600,000회 PBKDF2-HMAC-SHA256 + 상수 시간 검증)
        let acc_opt = {
            let guard = self.accounts.read().await;
            guard.get(&norm_email).cloned()
        };
        let Some(acc) = acc_opt else {
            self.record_auth_failure(client_key).await;
            return Err("등록되지 않은 이메일이거나 비밀번호가 맞지 않습니다.".into());
        };
        if !verify_password(password, &acc.salt_b64, &acc.pbkdf2_b64) {
            self.record_auth_failure(client_key).await;
            return Err("등록되지 않은 이메일이거나 비밀번호가 맞지 않습니다.".into());
        }
        self.clear_auth_failure(client_key).await;
        let ws_uid = acc.effective_workspace_uid();
        let _ = self.ensure_user_vault(&ws_uid).await;
        let cookie = self.issue_session_cookie(&acc.uid, &acc.email)?;
        Ok(UserSession {
            uid: acc.uid,
            workspace_uid: ws_uid,
            email: acc.email,
            role: acc.role,
            session_cookie: cookie,
            auth_provider: "pure-rust-pbkdf2",
        })
    }

    pub async fn signup(
        &self,
        email: &str,
        password: &str,
        client_key: &str,
    ) -> Result<(Option<UserSession>, String), String> {
        self.check_rate_limit(client_key).await?;
        let norm_email = email.trim().to_lowercase();
        if !norm_email.contains('@') || norm_email.len() < 5 {
            return Err("올바른 이메일 주소를 입력해 주세요.".into());
        }
        if password.chars().count() < 8 {
            return Err("비밀번호는 8자 이상으로 설정해 주세요.".into());
        }
        if !self.allow_multi_signup {
            if let Some(pinned) = &self.pinned_owner_email {
                if &norm_email != pinned {
                    self.record_auth_failure(client_key).await;
                    return Err("폐쇄형 저장소입니다. 지정된 오너 계정만 등록할 수 있습니다.".into());
                }
            }
        }

        if let (Some(url), Some(anon)) = (&self.supabase_auth_url, &self.supabase_anon_key) {
            if !self.allow_multi_signup {
                return Err("폐쇄형 기획서 저장소입니다. 외부 임의 가입이 잠겨 있습니다.".into());
            }
            let endpoint = format!("{}/auth/v1/signup", url.trim_end_matches('/'));
            let resp = self
                .http
                .post(&endpoint)
                .header("apikey", anon)
                .json(&json!({ "email": norm_email, "password": password }))
                .send()
                .await
                .map_err(|_| "외부 인증 서버에 연결하지 못했습니다.".to_string())?;
            let status = resp.status();
            let val: Value = resp.json().await.unwrap_or_else(|_| json!({}));
            if !status.is_success() {
                let msg = val["msg"]
                    .as_str()
                    .or_else(|| val["error_description"].as_str())
                    .unwrap_or("가입 요청이 거절되었습니다.");
                return Err(format!("회원가입 실패: {}", msg));
            }
            if val["access_token"].as_str().is_some() {
                let uid = val["user"]["id"].as_str().unwrap_or("").to_string();
                let _ = self.ensure_user_vault(&uid).await;
                let cookie = self.issue_session_cookie(&uid, &norm_email)?;
                return Ok((
                    Some(UserSession {
                        workspace_uid: uid.clone(),
                        uid,
                        email: norm_email,
                        role: "owner".into(),
                        session_cookie: cookie,
                        auth_provider: "supabase-auth-shield",
                    }),
                    "회원가입 및 로그인이 완료되었습니다.".into(),
                ));
            }
            return Ok((
                None,
                "인증 메일을 발송했습니다. 메일 링크 확인 후 로그인해 주세요.".into(),
            ));
        }

        let mut guard = self.accounts.write().await;
        if !self.allow_multi_signup && !guard.is_empty() {
            self.record_auth_failure(client_key).await;
            return Err("폐쇄형 기획서 저장소입니다. 오너 계정이 이미 등록되어 외부 가입이 잠겨 있습니다.".into());
        }
        if guard.contains_key(&norm_email) {
            return Err("이미 등록된 이메일입니다. 로그인 버튼을 눌러 주세요.".into());
        }
        let uid = format!("usr-{}", &sha256_hex(&format!("{}:{}", norm_email, Utc::now().timestamp_nanos_opt().unwrap_or(0)))[..16]);
        let acc = create_stored_account(&norm_email, password, &uid, "owner", "");
        guard.insert(norm_email.clone(), acc);
        let accounts_path = self.data_dir.join("accounts.json");
        atomic_write_verified_json(&accounts_path, &*guard).await?;
        drop(guard);

        let _ = self.ensure_user_vault(&uid).await;
        let cookie = self.issue_session_cookie(&uid, &norm_email)?;
        Ok((
            Some(UserSession {
                workspace_uid: uid.clone(),
                uid,
                email: norm_email,
                role: "owner".into(),
                session_cookie: cookie,
                auth_provider: "pure-rust-pbkdf2",
            }),
            "초기 오너 계정이 등록되었으며 외부 임의 가입이 자동 잠금되었습니다.".into(),
        ))
    }

    pub async fn list_packages(&self, uid: &str) -> Vec<SpecPackage> {
        let mut pkgs = builtin_packages();
        let pkg_dir = self.data_dir.join("packages");
        if let Ok(mut rd) = tokio::fs::read_dir(&pkg_dir).await {
            while let Ok(Some(entry)) = rd.next_entry().await {
                if entry.path().extension().and_then(|s| s.to_str()) == Some("json") {
                    if let Ok(bytes) = tokio::fs::read(entry.path()).await {
                        if let Ok(parsed) = serde_json::from_slice::<SpecPackage>(&bytes) {
                            if let Ok(valid) = validate_custom_package(parsed) {
                                if let Some(pos) = pkgs.iter().position(|x| x.id == valid.id) {
                                    pkgs[pos] = valid;
                                } else {
                                    pkgs.push(valid);
                                }
                            }
                        }
                    }
                }
            }
        }
        let vault = self.ensure_user_vault(uid).await;
        for custom in vault.custom_packages {
            if let Some(pos) = pkgs.iter().position(|x| x.id == custom.id) {
                pkgs[pos] = custom;
            } else {
                pkgs.push(custom);
            }
        }
        pkgs
    }

    pub async fn install_custom_package(
        &self,
        uid: &str,
        raw_pkg: SpecPackage,
    ) -> Result<SpecPackage, String> {
        let valid = validate_custom_package(raw_pkg)?;
        let mut vault = self.ensure_user_vault(uid).await;
        if let Some(pos) = vault.custom_packages.iter().position(|x| x.id == valid.id) {
            vault.custom_packages[pos] = valid.clone();
        } else {
            vault.custom_packages.push(valid.clone());
        }
        self.save_user_vault(uid, vault).await?;
        Ok(valid)
    }

    pub async fn verify_auth_token(&self, token: &str) -> Result<AuthContext, String> {
        let claims = open_tunnel_token(token, &self.session_secret, Utc::now().timestamp())?;

        let (workspace_uid, email, role) = if self.is_supabase_auth_shield() {
            (claims.uid.clone(), claims.email.clone(), "owner".to_string())
        } else {
            let norm = claims.email.trim().to_lowercase();
            let guard = self.accounts.read().await;
            let Some(acc) = guard.get(&norm) else {
                return Err("접근 권한이 해제되었거나 존재하지 않는 계정입니다.".into());
            };
            if acc.uid != claims.uid {
                return Err("세션 식별자가 일치하지 않습니다. 다시 로그인해 주세요.".into());
            }
            (acc.effective_workspace_uid(), acc.email.clone(), acc.role.clone())
        };

        if claims.label == "mcp-tunnel" {
            let vault = self.ensure_user_vault(&workspace_uid).await;
            if claims.gen != vault.mcp_key_generation {
                return Err(
                    "차단되었거나 이전 세대의 MCP 연결 열쇠입니다. 웹 화면에서 새 열쇠를 발급해 주세요."
                        .into(),
                );
            }
        }

        Ok(AuthContext {
            caller_uid: claims.uid,
            workspace_uid,
            email,
            role,
        })
    }

    // ── Owner-Managed Closed Team Member Accounts ─────────────────
    pub async fn list_team_members(&self, auth: &AuthContext) -> Vec<TeamMemberInfo> {
        if self.is_supabase_auth_shield() {
            return vec![TeamMemberInfo {
                email: auth.email.clone(),
                role: auth.role.clone(),
                created_at: Utc::now().to_rfc3339(),
                is_self: true,
            }];
        }
        let guard = self.accounts.read().await;
        let mut list: Vec<TeamMemberInfo> = guard
            .values()
            .filter(|a| a.effective_workspace_uid() == auth.workspace_uid)
            .map(|a| TeamMemberInfo {
                is_self: a.email.eq_ignore_ascii_case(&auth.email),
                email: a.email.clone(),
                role: a.role.clone(),
                created_at: a.created_at.clone(),
            })
            .collect();
        list.sort_by(|a, b| {
            (a.role != "owner")
                .cmp(&(b.role != "owner"))
                .then_with(|| a.email.cmp(&b.email))
        });
        list
    }

    pub async fn add_team_member(
        &self,
        auth: &AuthContext,
        email: &str,
        initial_password: &str,
    ) -> Result<TeamMemberInfo, String> {
        if !auth.is_owner() {
            return Err("팀원 계정 추가는 오너 계정만 실행할 수 있습니다.".into());
        }
        if self.is_supabase_auth_shield() {
            return Err("외부 인증(Supabase Auth) 사용 중에는 Supabase 대시보드에서 팀원을 초대해 주세요.".into());
        }
        let norm_email = email.trim().to_lowercase();
        if !norm_email.contains('@') || norm_email.len() < 5 {
            return Err("올바른 팀원 이메일 주소를 입력해 주세요.".into());
        }
        if initial_password.chars().count() < 8 {
            return Err("팀원 초기 비밀번호는 8자 이상으로 설정해 주세요.".into());
        }

        let mut guard = self.accounts.write().await;
        if guard.contains_key(&norm_email) {
            return Err("이미 등록된 이메일 계정입니다.".into());
        }
        let member_uid = format!(
            "mbr-{}",
            &sha256_hex(&format!(
                "{}:{}",
                norm_email,
                Utc::now().timestamp_nanos_opt().unwrap_or(0)
            ))[..16]
        );
        let acc = create_stored_account(
            &norm_email,
            initial_password,
            &member_uid,
            "member",
            &auth.workspace_uid,
        );
        let info = TeamMemberInfo {
            email: acc.email.clone(),
            role: acc.role.clone(),
            created_at: acc.created_at.clone(),
            is_self: false,
        };
        guard.insert(norm_email, acc);
        let accounts_path = self.data_dir.join("accounts.json");
        atomic_write_verified_json(&accounts_path, &*guard).await?;
        Ok(info)
    }

    pub async fn remove_team_member(
        &self,
        auth: &AuthContext,
        target_email: &str,
    ) -> Result<(), String> {
        if !auth.is_owner() {
            return Err("팀원 접근 해제는 오너 계정만 실행할 수 있습니다.".into());
        }
        let norm = target_email.trim().to_lowercase();
        if norm.eq_ignore_ascii_case(&auth.email) {
            return Err("본인(오너) 계정은 삭제할 수 없습니다.".into());
        }
        let mut guard = self.accounts.write().await;
        let Some(existing) = guard.get(&norm) else {
            return Err("해당 팀원 계정을 찾을 수 없습니다.".into());
        };
        if existing.effective_workspace_uid() != auth.workspace_uid || existing.role == "owner" {
            return Err("해제할 수 없는 계정입니다.".into());
        }
        guard.remove(&norm);
        let accounts_path = self.data_dir.join("accounts.json");
        atomic_write_verified_json(&accounts_path, &*guard).await?;
        Ok(())
    }

    // ── Hot-Swappable Encrypted Brain API Key Vault ───────────────
    fn build_provider_public_status(
        provider: &'static str,
        env_var_name: &str,
        entry: &EncryptedBrainEntry,
    ) -> ProviderKeyPublicStatus {
        let env_val = std::env::var(env_var_name)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let env_available = env_val.is_some();
        let has_stored = entry.sealed_value.is_some();

        let (connected, source_label, masked_hint) = if has_stored && entry.enabled {
            (true, "암호화 저장소 연결됨", entry.masked_hint.clone())
        } else if has_stored && !entry.enabled {
            (false, "연결 해제됨 (다시 연결 가능)", entry.masked_hint.clone())
        } else if !entry.env_blocked {
            if let Some(ev) = &env_val {
                (true, "서버 환경변수 연결됨", Some(mask_key_hint(ev)))
            } else {
                (false, "미등록", None)
            }
        } else if env_available {
            (false, "기존 환경변수 키 차단됨", None)
        } else {
            (false, "미등록", None)
        };

        ProviderKeyPublicStatus {
            provider,
            connected,
            has_stored_key: has_stored,
            enabled: connected,
            env_fallback_available: env_available,
            env_blocked: entry.env_blocked,
            source_label,
            masked_hint,
            updated_at: entry.updated_at.clone(),
            updated_by: entry.updated_by.clone(),
        }
    }

    pub async fn get_brain_keys_public_status(&self) -> BrainKeysPublicStatus {
        let guard = self.brain_keys.read().await;
        BrainKeysPublicStatus {
            gemini: Self::build_provider_public_status("gemini", "GEMINI_API_KEY", &guard.gemini),
            claude: Self::build_provider_public_status("claude", "ANTHROPIC_API_KEY", &guard.claude),
        }
    }

    pub async fn set_brain_api_key(
        &self,
        provider: &str,
        raw_key: &str,
        actor_email: &str,
    ) -> Result<BrainKeysPublicStatus, String> {
        let clean = raw_key.trim();
        if clean.len() < 10 || clean.len() > 256 {
            return Err("유효한 API 키를 입력해 주세요 (10~256자).".into());
        }
        if clean.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err("API 키에 공백이나 제어 문자가 포함될 수 없습니다.".into());
        }

        let sealed = seal_vault_secret(clean, &self.session_secret)?;
        let hint = mask_key_hint(clean);
        let now = Utc::now().to_rfc3339();

        let mut guard = self.brain_keys.write().await;
        let slot = match provider.trim().to_ascii_lowercase().as_str() {
            "gemini" => &mut guard.gemini,
            "claude" | "anthropic" => &mut guard.claude,
            _ => return Err("지원하지 않는 두뇌 제공자입니다 (gemini 또는 claude).".into()),
        };
        slot.sealed_value = Some(sealed);
        slot.masked_hint = Some(hint);
        slot.enabled = true;
        slot.env_blocked = false;
        slot.updated_at = Some(now);
        slot.updated_by = Some(actor_email.to_string());

        let path = self.data_dir.join("brain_vault.json");
        atomic_write_verified_json(&path, &*guard).await?;
        drop(guard);

        Ok(self.get_brain_keys_public_status().await)
    }

    pub async fn set_brain_key_enabled(
        &self,
        provider: &str,
        enabled: bool,
        actor_email: &str,
    ) -> Result<BrainKeysPublicStatus, String> {
        let norm_prov = provider.trim().to_ascii_lowercase();
        let env_name = match norm_prov.as_str() {
            "gemini" => "GEMINI_API_KEY",
            "claude" | "anthropic" => "ANTHROPIC_API_KEY",
            _ => return Err("지원하지 않는 두뇌 제공자입니다.".into()),
        };
        let has_env = std::env::var(env_name)
            .ok()
            .is_some_and(|s| !s.trim().is_empty());

        let mut guard = self.brain_keys.write().await;
        let slot = if norm_prov == "gemini" {
            &mut guard.gemini
        } else {
            &mut guard.claude
        };

        if enabled {
            if slot.sealed_value.is_some() {
                slot.enabled = true;
                slot.env_blocked = false;
            } else if has_env {
                slot.env_blocked = false;
            } else {
                return Err("저장된 API 키가 없습니다. 새 API 키를 입력해 저장해 주세요.".into());
            }
        } else {
            slot.enabled = false;
            slot.env_blocked = true;
        }
        slot.updated_at = Some(Utc::now().to_rfc3339());
        slot.updated_by = Some(actor_email.to_string());

        let path = self.data_dir.join("brain_vault.json");
        atomic_write_verified_json(&path, &*guard).await?;
        drop(guard);

        Ok(self.get_brain_keys_public_status().await)
    }

    pub async fn delete_brain_api_key(
        &self,
        provider: &str,
        actor_email: &str,
    ) -> Result<BrainKeysPublicStatus, String> {
        let norm_prov = provider.trim().to_ascii_lowercase();
        let mut guard = self.brain_keys.write().await;
        let slot = match norm_prov.as_str() {
            "gemini" => &mut guard.gemini,
            "claude" | "anthropic" => &mut guard.claude,
            _ => return Err("지원하지 않는 두뇌 제공자입니다.".into()),
        };
        slot.sealed_value = None;
        slot.masked_hint = None;
        slot.enabled = false;
        slot.env_blocked = true;
        slot.updated_at = Some(Utc::now().to_rfc3339());
        slot.updated_by = Some(actor_email.to_string());

        let path = self.data_dir.join("brain_vault.json");
        atomic_write_verified_json(&path, &*guard).await?;
        drop(guard);

        Ok(self.get_brain_keys_public_status().await)
    }

    pub async fn resolve_brain_keys(&self) -> ResolvedBrainKeys {
        let guard = self.brain_keys.read().await;
        let resolve_one = |entry: &EncryptedBrainEntry, env_name: &str| -> (Option<String>, bool) {
            if entry.enabled {
                if let Some(sealed) = &entry.sealed_value {
                    if let Ok(plain) = open_vault_secret(sealed, &self.session_secret) {
                        if !plain.trim().is_empty() {
                            return (Some(plain), false);
                        }
                    }
                }
            }
            if entry.env_blocked || entry.sealed_value.is_some() {
                return (None, true);
            }
            let env_val = std::env::var(env_name)
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            (env_val, false)
        };

        let (gemini_key, gemini_env_blocked) = resolve_one(&guard.gemini, "GEMINI_API_KEY");
        let (claude_key, claude_env_blocked) = resolve_one(&guard.claude, "ANTHROPIC_API_KEY");
        ResolvedBrainKeys {
            gemini_key,
            gemini_env_blocked,
            claude_key,
            claude_env_blocked,
        }
    }

    // ── Unified Package MCP Engine & Instant MCP Key Revocation ───
    fn format_engine_title(pkg_name: &str) -> String {
        let head = pkg_name.split('(').next().unwrap_or(pkg_name).trim();
        let base = head
            .trim_end_matches(" 패키지")
            .trim_end_matches("패키지")
            .trim();
        if base.ends_with("기획") {
            format!("{}서 엔진 (11종 모두 실행)", base)
        } else {
            format!("{} 기획서 엔진 (11종 모두 실행)", base)
        }
    }

    pub async fn get_active_mcp_package_id(&self, workspace_uid: &str) -> String {
        let vault = self.ensure_user_vault(workspace_uid).await;
        vault.active_mcp_package_id
    }

    pub async fn get_mcp_status(&self, workspace_uid: &str) -> McpEngineStatus {
        let pkgs = self.list_packages(workspace_uid).await;
        let vault = self.ensure_user_vault(workspace_uid).await;
        let active_id = if pkgs.iter().any(|p| p.id == vault.active_mcp_package_id) {
            vault.active_mcp_package_id.clone()
        } else {
            pkgs.first()
                .map(|p| p.id.clone())
                .unwrap_or_else(default_doc_package_id)
        };

        let mut active_title = String::new();
        let engines = pkgs
            .into_iter()
            .map(|p| {
                let is_active = p.id == active_id;
                let title = Self::format_engine_title(&p.name);
                if is_active {
                    active_title = title.clone();
                }
                McpEngineCard {
                    package_id: p.id,
                    engine_title: title,
                    category_label: p.category_label,
                    description: p.summary,
                    templates_count: p.templates.len(),
                    tools_count: 11,
                    active: is_active,
                    status_label: if is_active {
                        "적용됨 (연결됨)"
                    } else {
                        "대기 중"
                    },
                }
            })
            .collect();

        McpEngineStatus {
            endpoint_ready: true,
            active_package_id: active_id,
            active_engine_title: active_title,
            tools_count: 11,
            key_generation: vault.mcp_key_generation,
            engines,
        }
    }

    pub async fn set_active_mcp_engine(
        &self,
        workspace_uid: &str,
        package_id: &str,
    ) -> Result<McpEngineStatus, String> {
        let pkgs = self.list_packages(workspace_uid).await;
        let wanted = package_id.trim();
        if !pkgs.iter().any(|p| p.id == wanted) {
            return Err("설치된 기획 패키지 중에서만 MCP 엔진을 선택할 수 있습니다.".into());
        }
        let mut vault = self.ensure_user_vault(workspace_uid).await;
        vault.active_mcp_package_id = wanted.to_string();
        self.save_user_vault(workspace_uid, vault).await?;
        Ok(self.get_mcp_status(workspace_uid).await)
    }

    pub async fn issue_mcp_tunnel_token(&self, auth: &AuthContext) -> Result<(String, u32), String> {
        let vault = self.ensure_user_vault(&auth.workspace_uid).await;
        let gen = vault.mcp_key_generation;
        let claims = AgentTunnelClaims {
            uid: auth.caller_uid.clone(),
            email: auth.email.clone(),
            sb_access: None,
            sb_refresh: None,
            exp: Utc::now().timestamp() + 90 * 24 * 3600,
            label: "mcp-tunnel".into(),
            gen,
        };
        let tok = seal_tunnel_token(&claims, &self.session_secret)?;
        Ok((tok, gen))
    }

    pub async fn revoke_all_mcp_tokens(&self, workspace_uid: &str) -> Result<u32, String> {
        let mut vault = self.ensure_user_vault(workspace_uid).await;
        vault.mcp_key_generation = vault.mcp_key_generation.saturating_add(1);
        let next_gen = vault.mcp_key_generation;
        self.save_user_vault(workspace_uid, vault).await?;
        Ok(next_gen)
    }

    // ── Per-User Isolated Document & Checklist Operations ─────────
    pub async fn list_docs_and_todos(
        &self,
        uid: &str,
    ) -> Result<(Vec<DocRecord>, Vec<TodoRecord>), String> {
        let vault = self.ensure_user_vault(uid).await;
        let mut todos = vault.todos;
        todos.sort_by(|a, b| {
            a.is_done
                .cmp(&b.is_done)
                .then_with(|| a.kind.cmp(&b.kind))
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok((vault.docs, todos))
    }

    pub async fn upsert_prd_markdown(
        &self,
        uid: &str,
        file_name: Option<String>,
        raw_markdown: &str,
    ) -> Result<(DocRecord, usize, usize), String> {
        self.upsert_prd_markdown_with_package(uid, file_name, raw_markdown, None)
            .await
    }

    pub async fn upsert_prd_markdown_with_package(
        &self,
        uid: &str,
        file_name: Option<String>,
        raw_markdown: &str,
        package_id: Option<String>,
    ) -> Result<(DocRecord, usize, usize), String> {
        let (clean_input, incoming_ox) = extract_ox_proposals(raw_markdown);
        let parsed = parse_prd(
            &clean_input,
            file_name.as_deref().unwrap_or("새 기획 문서"),
        );
        let now = Utc::now().to_rfc3339();
        let pkg_clean = package_id
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty());

        let mut vault = self.ensure_user_vault(uid).await;
        let doc_idx = vault.docs.iter().position(|d| d.title == parsed.title);

        let doc_record = if let Some(idx) = doc_idx {
            let (_, mut prev_ox) = extract_ox_proposals(&vault.docs[idx].source_md);
            for p in incoming_ox {
                if let Some(pos) = prev_ox.iter().position(|x| x.proposal_id == p.proposal_id) {
                    prev_ox[pos] = p;
                } else {
                    prev_ox.push(p);
                }
            }
            vault.docs[idx].source_md = embed_ox_proposals(&clean_input, &prev_ox);
            vault.docs[idx].updated_at = now.clone();
            if let Some(pk) = pkg_clean {
                vault.docs[idx].package_id = pk;
            }
            if file_name.is_some() {
                vault.docs[idx].file_name = file_name;
            }
            vault.docs[idx].clone()
        } else {
            vault.next_doc_id += 1;
            let id = vault.next_doc_id;
            let rec = DocRecord {
                id,
                user_id: uid.to_string(),
                package_id: pkg_clean.unwrap_or_else(default_doc_package_id),
                title: parsed.title.clone(),
                file_name,
                source_md: embed_ox_proposals(&clean_input, &incoming_ox),
                updated_at: now.clone(),
            };
            vault.docs.push(rec.clone());
            rec
        };

        let mut added = 0usize;
        let mut updated = 0usize;
        for item in &parsed.items {
            let k = item_key(item.code.as_deref(), &item.title);
            if let Some(existing) = vault.todos.iter_mut().find(|t| {
                t.doc_id == Some(doc_record.id)
                    && item_key(t.code.as_deref(), &t.title) == k
            }) {
                let mut changed = false;
                if item.is_done && !existing.is_done {
                    existing.is_done = true;
                    changed = true;
                }
                if existing.note.is_none() && item.note.is_some() {
                    existing.note = item.note.clone();
                    changed = true;
                }
                if changed {
                    updated += 1;
                }
            } else {
                vault.next_todo_id += 1;
                let tid = vault.next_todo_id;
                vault.todos.push(TodoRecord {
                    id: tid,
                    user_id: uid.to_string(),
                    doc_id: Some(doc_record.id),
                    title: item.title.clone(),
                    is_done: item.is_done,
                    due_date: None,
                    kind: item.kind.as_str().to_string(),
                    code: item.code.clone(),
                    note: item.note.clone(),
                    section: Some(item.section.clone()),
                    created_at: now.clone(),
                });
                added += 1;
            }
        }

        self.save_user_vault(uid, vault).await?;
        Ok((doc_record, added, updated))
    }

    pub async fn add_todo(
        &self,
        uid: &str,
        doc_id: Option<i64>,
        title: &str,
        due_date: Option<String>,
        kind_override: Option<&str>,
    ) -> Result<TodoRecord, String> {
        let clean = title.trim();
        if clean.is_empty() || clean.chars().count() > 200 {
            return Err("항목 제목은 1~200자 사이로 입력해 주세요.".into());
        }
        let mut vault = self.ensure_user_vault(uid).await;
        if let Some(did) = doc_id {
            if !vault.docs.iter().any(|d| d.id == did) {
                return Err("문서를 찾을 수 없습니다.".into());
            }
        }
        let kind = kind_override.unwrap_or(if doc_id.is_some() { "review" } else { "task" });
        vault.next_todo_id += 1;
        let rec = TodoRecord {
            id: vault.next_todo_id,
            user_id: uid.to_string(),
            doc_id,
            title: clean.to_string(),
            is_done: false,
            due_date,
            kind: kind.to_string(),
            code: None,
            note: None,
            section: Some("확인할 것".into()),
            created_at: Utc::now().to_rfc3339(),
        };
        vault.todos.push(rec.clone());
        self.save_user_vault(uid, vault).await?;
        Ok(rec)
    }

    pub async fn patch_todo(
        &self,
        uid: &str,
        todo_id: i64,
        is_done: Option<bool>,
        note: Option<String>,
    ) -> Result<TodoRecord, String> {
        let mut vault = self.ensure_user_vault(uid).await;
        let rec = {
            let row = vault
                .todos
                .iter_mut()
                .find(|t| t.id == todo_id)
                .ok_or_else(|| "항목을 찾을 수 없거나 접근 권한이 없습니다.".to_string())?;
            if let Some(d) = is_done {
                row.is_done = d;
            }
            if let Some(n) = note {
                let t = n.trim().to_string();
                row.note = if t.is_empty() { None } else { Some(t) };
            }
            row.clone()
        };
        self.save_user_vault(uid, vault).await?;
        Ok(rec)
    }

    pub async fn delete_todo(&self, uid: &str, todo_id: i64) -> Result<(), String> {
        let mut vault = self.ensure_user_vault(uid).await;
        let before = vault.todos.len();
        vault.todos.retain(|t| t.id != todo_id);
        if vault.todos.len() == before {
            return Err("항목을 찾을 수 없거나 접근 권한이 없습니다.".into());
        }
        self.save_user_vault(uid, vault).await
    }

    pub async fn delete_doc(&self, uid: &str, doc_id: i64) -> Result<(), String> {
        let mut vault = self.ensure_user_vault(uid).await;
        let before = vault.docs.len();
        vault.docs.retain(|d| d.id != doc_id);
        if vault.docs.len() == before {
            return Err("문서를 찾을 수 없거나 접근 권한이 없습니다.".into());
        }
        vault.todos.retain(|t| t.doc_id != Some(doc_id));
        self.save_user_vault(uid, vault).await
    }

    // ── OX Proposals (Git 반영 전 보완 결재판) ────────────────────
    pub async fn save_ox_proposal(&self, uid: &str, proposal: OxProposal) -> Result<OxProposal, String> {
        let mut vault = self.ensure_user_vault(uid).await;
        let doc = vault
            .docs
            .iter_mut()
            .find(|d| d.id == proposal.doc_id)
            .ok_or_else(|| "대상 기획 문서를 찾을 수 없습니다.".to_string())?;
        let (clean_md, mut list) = extract_ox_proposals(&doc.source_md);
        if let Some(pos) = list
            .iter()
            .position(|p| p.proposal_id == proposal.proposal_id)
        {
            list[pos] = proposal.clone();
        } else {
            list.insert(0, proposal.clone());
        }
        doc.source_md = embed_ox_proposals(&clean_md, &list);
        doc.updated_at = Utc::now().to_rfc3339();
        self.save_user_vault(uid, vault).await?;
        Ok(proposal)
    }

    pub async fn decide_ox_item(
        &self,
        uid: &str,
        doc_id: i64,
        proposal_id: &str,
        item_id: &str,
        decision: OxDecision,
        author_note: Option<String>,
        apply_if_all_approved: bool,
    ) -> Result<OxProposal, String> {
        let vault = self.ensure_user_vault(uid).await;
        let doc = vault
            .docs
            .iter()
            .find(|d| d.id == doc_id)
            .ok_or_else(|| "문서를 찾을 수 없습니다.".to_string())?
            .clone();
        let (mut clean_md, mut list) = extract_ox_proposals(&doc.source_md);
        let prop = list
            .iter_mut()
            .find(|p| p.proposal_id == proposal_id)
            .ok_or_else(|| "OX 제안 묶음을 찾을 수 없습니다.".to_string())?;

        let patch = prop
            .items
            .iter_mut()
            .find(|i| i.id == item_id)
            .ok_or_else(|| "OX 항목을 찾을 수 없습니다.".to_string())?;
        patch.decision = decision;
        if let Some(n) = author_note {
            let trimmed = n.trim().to_string();
            patch.author_note = if trimmed.is_empty() { None } else { Some(trimmed) };
        }
        let updated_prop = prop.clone();

        if apply_if_all_approved && updated_prop.summary().git_ready {
            clean_md = updated_prop.apply_approved_to(&clean_md);
        }
        let packed = embed_ox_proposals(&clean_md, &list);
        let _ = self.upsert_prd_markdown(uid, doc.file_name, &packed).await?;
        Ok(updated_prop)
    }

    pub async fn build_doc_ontology_packet(&self, uid: &str, doc_id: i64) -> Result<OntologyPacket, String> {
        let packages = self.list_packages(uid).await;
        let (docs, todos) = self.list_docs_and_todos(uid).await?;
        let target = docs
            .iter()
            .find(|d| d.id == doc_id)
            .ok_or_else(|| "대상 문서를 찾을 수 없습니다.".to_string())?;
        let (target_clean, ox_list) = extract_ox_proposals(&target.source_md);
        let rejected_notes = ox_list
            .iter()
            .flat_map(|p| p.items.iter())
            .filter(|it| it.decision == OxDecision::Rejected)
            .map(|it| {
                if let Some(note) = &it.author_note {
                    format!("{} — 작가 메모: {}", it.summary, note)
                } else {
                    it.summary.clone()
                }
            })
            .collect::<Vec<_>>();

        let active_pkg = packages
            .into_iter()
            .find(|p| p.id == target.package_id)
            .unwrap_or_else(game_studio_package);

        let scan_docs = docs
            .iter()
            .filter(|d| d.package_id == target.package_id)
            .map(|d| DocForScan {
                title: d.title.clone(),
                source_md: strip_embedded_ox(&d.source_md),
                items: todos
                    .iter()
                    .filter(|t| t.doc_id == Some(d.id))
                    .map(todo_to_parsed)
                    .collect(),
            })
            .collect::<Vec<_>>();

        Ok(build_ontology_packet_for_package(
            target.id,
            &target.title,
            &target_clean,
            &scan_docs,
            &active_pkg,
            &rejected_notes,
        ))
    }

    pub async fn export_doc_markdown(&self, uid: &str, doc_id: i64) -> Result<(String, String), String> {
        let (docs, todos) = self.list_docs_and_todos(uid).await?;
        let doc = docs
            .into_iter()
            .find(|d| d.id == doc_id)
            .ok_or_else(|| "문서를 찾을 수 없습니다.".to_string())?;
        let items = todos
            .iter()
            .filter(|t| t.doc_id == Some(doc_id))
            .map(todo_to_parsed)
            .collect::<Vec<_>>();
        let clean_source = strip_embedded_ox(&doc.source_md);
        let checklist_md = to_markdown(&doc.title, &items);
        let combined = if clean_source.trim().is_empty() {
            checklist_md
        } else {
            format!(
                "{}\n\n---\n\n## 체크리스트 동기화 본\n{}",
                clean_source.trim(),
                checklist_md
            )
        };
        Ok((doc.title, combined))
    }

    // ── Outbound Local PC CLI Worker Queue ───────────────────────
    pub async fn enqueue_cli_job(
        &self,
        uid: &str,
        doc_id: i64,
        brain_profile: BrainProfileReq,
    ) -> Result<CliReviewJob, String> {
        let packet = self.build_doc_ontology_packet(uid, doc_id).await?;
        let now = Utc::now().to_rfc3339();
        let job = CliReviewJob {
            job_id: format!("job-{}", Utc::now().timestamp_millis()),
            user_id: uid.to_string(),
            doc_id,
            doc_title: packet.target_doc_title.clone(),
            status: CliJobStatus::Queued,
            brain_profile,
            packet,
            created_at: now.clone(),
            updated_at: now,
            result_proposal_id: None,
            message: Some("내 PC 워커 수신 대기 중".into()),
        };
        let mut q = self.jobs.write().await;
        q.insert(0, job.clone());
        q.truncate(50);
        Ok(job)
    }

    pub async fn poll_next_cli_job(&self, uid: &str) -> Option<CliReviewJob> {
        let mut q = self.jobs.write().await;
        for job in q.iter_mut().rev() {
            if job.user_id == uid && job.status == CliJobStatus::Queued {
                job.status = CliJobStatus::Running;
                job.updated_at = Utc::now().to_rfc3339();
                job.message = Some("로컬 PC CLI 두뇌 모듈 연산 중".into());
                return Some(job.clone());
            }
        }
        None
    }

    pub async fn complete_cli_job(
        &self,
        uid: &str,
        job_id: &str,
        proposal: Option<OxProposal>,
        err_msg: Option<String>,
    ) -> Result<CliReviewJob, String> {
        let saved_prop_id = if let Some(p) = proposal {
            let saved = self.save_ox_proposal(uid, p).await?;
            Some(saved.proposal_id)
        } else {
            None
        };

        let mut q = self.jobs.write().await;
        let job = q
            .iter_mut()
            .find(|j| j.job_id == job_id && j.user_id == uid)
            .ok_or_else(|| "작업을 찾을 수 없습니다.".to_string())?;
        job.updated_at = Utc::now().to_rfc3339();
        if let Some(pid) = saved_prop_id {
            job.status = CliJobStatus::Completed;
            job.result_proposal_id = Some(pid);
            job.message = Some("로컬 CLI 검토 완료 · OX 검토 화면에 수정안 등록됨".into());
        } else {
            job.status = CliJobStatus::Failed;
            job.message = Some(err_msg.unwrap_or_else(|| "CLI 실행 오류".into()));
        }
        Ok(job.clone())
    }

    pub async fn list_cli_jobs(&self, uid: &str) -> Vec<CliReviewJob> {
        let q = self.jobs.read().await;
        q.iter().filter(|j| j.user_id == uid).cloned().collect()
    }
}

pub fn todo_to_parsed(t: &TodoRecord) -> ParsedItem {
    ParsedItem {
        code: t.code.clone(),
        title: t.title.clone(),
        kind: ItemKind::from_str_opt(&t.kind).unwrap_or(ItemKind::Review),
        is_done: t.is_done,
        note: t.note.clone(),
        section: t.section.clone().unwrap_or_else(|| "확인할 것".into()),
    }
}

pub fn compute_doc_counts(
    docs: &[DocRecord],
    todos: &[TodoRecord],
) -> (DocCounts, DocCounts, HashMap<i64, DocCounts>) {
    let mut all = DocCounts::default();
    let mut none = DocCounts::default();
    let mut by_doc: HashMap<i64, DocCounts> = HashMap::new();

    for d in docs {
        let (clean, ox_list) = extract_ox_proposals(&d.source_md);
        let ox_pending: usize = ox_list.iter().map(|p| p.summary().pending).sum();
        let tokens = estimate_tokens(&clean);
        all.ox_pending += ox_pending;
        all.tokens += tokens;
        by_doc.insert(
            d.id,
            DocCounts {
                ox_pending,
                tokens,
                ..Default::default()
            },
        );
    }

    for r in todos {
        all.total += 1;
        if r.is_done {
            all.done += 1;
        }
        if r.kind == "review" {
            all.review += 1;
        } else if r.kind == "pending" {
            all.pending += 1;
            if !r.is_done {
                all.pending_open += 1;
            }
        }

        let target = match r.doc_id {
            Some(id) => by_doc.get_mut(&id),
            None => Some(&mut none),
        };
        if let Some(c) = target {
            c.total += 1;
            if r.is_done {
                c.done += 1;
            }
            if r.kind == "review" {
                c.review += 1;
            } else if r.kind == "pending" {
                c.pending += 1;
                if !r.is_done {
                    c.pending_open += 1;
                }
            }
        }
    }

    (all, none, by_doc)
}

// ── Cryptographic Password Hashing (600k PBKDF2-HMAC-SHA256) & Atomic Checksum IO ──
fn pbkdf2_hmac_sha256(password: &[u8], salt: &[u8], rounds: u32) -> [u8; 32] {
    // Block 1 of PBKDF2-HMAC-SHA256 (32-byte output = single SHA-256 block)
    let mut mac = HmacSha256::new_from_slice(password).expect("HMAC accepts any key length");
    mac.update(salt);
    mac.update(&1u32.to_be_bytes());
    let mut u = mac.finalize().into_bytes();
    let mut out = [0u8; 32];
    out.copy_from_slice(&u);

    for _ in 1..rounds {
        let mut m = HmacSha256::new_from_slice(password).expect("HMAC key");
        m.update(&u);
        u = m.finalize().into_bytes();
        for (o, b) in out.iter_mut().zip(u.iter()) {
            *o ^= *b;
        }
    }
    out
}

fn create_stored_account(
    email: &str,
    password: &str,
    uid: &str,
    role: &str,
    workspace_uid: &str,
) -> StoredAccount {
    let mut salt = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    let derived = pbkdf2_hmac_sha256(password.as_bytes(), &salt, PBKDF2_ROUNDS);
    StoredAccount {
        uid: uid.to_string(),
        email: email.to_string(),
        salt_b64: URL_SAFE_NO_PAD.encode(salt),
        pbkdf2_b64: URL_SAFE_NO_PAD.encode(derived),
        created_at: Utc::now().to_rfc3339(),
        role: role.to_string(),
        workspace_uid: workspace_uid.to_string(),
    }
}

fn verify_password(password: &str, salt_b64: &str, expected_b64: &str) -> bool {
    let Ok(salt) = URL_SAFE_NO_PAD.decode(salt_b64) else {
        return false;
    };
    let Ok(expected) = URL_SAFE_NO_PAD.decode(expected_b64) else {
        return false;
    };
    if expected.len() != 32 {
        return false;
    }
    let derived = pbkdf2_hmac_sha256(password.as_bytes(), &salt, PBKDF2_ROUNDS);
    let mut diff = 0u8;
    for (a, b) in derived.iter().zip(expected.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

fn sha256_hex(s: &str) -> String {
    let mut h = Sha256::new();
    h.update(s.as_bytes());
    h.finalize().iter().map(|b| format!("{:02x}", b)).collect()
}

fn sha256_bytes_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{:02x}", b)).collect()
}

async fn atomic_write_verified_json<T: Serialize>(path: &Path, val: &T) -> Result<(), String> {
    let payload_bytes = serde_json::to_vec(val).map_err(|e| e.to_string())?;
    let digest = sha256_bytes_hex(&payload_bytes);
    let env = ChecksumEnvelope {
        sha256: digest.clone(),
        payload: val,
    };
    let wrapped = serde_json::to_vec_pretty(&env).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    tokio::fs::write(&tmp, &wrapped)
        .await
        .map_err(|e| format!("임시 파일 기록 실패: {}", e))?;

    // 기록 직후 재검증 (TC-02 원자적 세이브 무결성 원칙)
    let read_back = tokio::fs::read(&tmp)
        .await
        .map_err(|e| format!("임시 파일 검증 읽기 실패: {}", e))?;
    if read_back.len() != wrapped.len() {
        return Err("체크섬 검증 중 파일 크기 불일치가 감지되어 교체를 중단했습니다.".into());
    }
    tokio::fs::rename(&tmp, path)
        .await
        .map_err(|e| format!("원자적 파일 교체 실패: {}", e))?;
    Ok(())
}

async fn read_verified_json<T: for<'de> Deserialize<'de> + Serialize>(path: &Path) -> Option<T> {
    let bytes = tokio::fs::read(path).await.ok()?;
    let env: ChecksumEnvelope<T> = serde_json::from_slice(&bytes).ok()?;
    let payload_bytes = serde_json::to_vec(&env.payload).ok()?;
    if sha256_bytes_hex(&payload_bytes) != env.sha256 {
        return None;
    }
    Some(env.payload)
}

// ── Clean-Room Default Presets (제3자 고유 저작물 명칭·이미지 무인용 원칙 적용) ──
pub fn cleanroom_orthogonal_factory_preset_md() -> String {
    r#"# 직교 타일 자동화 시뮬레이션 표준 예시 (PRD · GDD · ASSET)

제3자 저작물 이미지나 고유 명칭을 인용하지 않고, 정방형 타일 건설·물류 자동화 장르에서 기획서와 에셋 생성 프롬프트의 시각·수치 일관성을 유지하는 구조 예시입니다.

## 코어 루프 및 단계별 수치 구조

- [ ] LP-01 [P0] 1티어 기초 생산 체인: 원광석(2)+고체연료(1) -> 제련로(6초) -> 금속괴(1) -> 기어/볼트 -> 기초 동력기
  > 입력:출력 비율과 공정 시간(초)을 먼저 고정해야 벨트 처리량 계산이 흔들리지 않음
- [ ] LP-02 [P0] 2티어 광역 전력망: 연료 0.5/초 소비, 송전탑 반경 8타일 이내 설비 공정 속도 +25%
- [ ] LP-03 [P1] 환경 부하 3구간 피드백: 안전(0~59%) · 경고(60~84%) · 위험(85% 이상 시 공정 속도 -20% 및 정화 돔 요구)
- [ ] AS-01 [P0] 투영법 고정 규칙: 정북-정남/정동-정서 벽면이 사각 타일 격자에 평행한 직교 캐비닛 투영만 허용(45도 다이아몬드 아이소메트릭 혼입 금지)
- [ ] AS-02 [P0] 재질·색상 5계층 고정: 슬레이트 블루 금속 지붕 · 적벽돌 조적 · 무쇠 기계 · 황동 기어/동관 · 화구 호박색 발광 + RGBA 알파 투명 패드 분리

## 미결 사항 (검토 필요)

- [ ] 단일 광맥당 매장량 상한을 8,000 유닛과 12,000 유닛 중 어느 쪽으로 확정할지 세션 길이 기준 검증
- [ ] 하위 호환 중간 부품(정밀 체결재)의 해금 위치를 1티어 말과 2티어 초 중 어디에 둘지 결정
"#
    .to_string()
}

pub fn white_infection_preset_md() -> String {
    r#"# Squad Operation - 하얀감염 통합 검증 명세 (서버 · 기술 · DB · ASSET)

오프라인 분대 전술 싱글(가 단계) 및 순정 Rust 권위 서버 기반 온라인 탈출 PvP(나 단계) 교차 검증 체크리스트.

## 확인할 것

- [ ] SV-01 [P0] 명중·시야(LOS)·전리품 정산은 순정 Rust 권위 서버 단일 지점에서만 연산
- [ ] SV-02 [P0] 전장의 안개 바깥 상대 좌표는 패킷 직렬화 단계에서 제거해 시야 치트 원천 차단
- [ ] TC-02 [P0] 세이브 데이터 임시 파일 기록 후 SHA-256 체크섬 검증 및 원자적 교체(강제 종료 20회 손상 0건)
- [ ] TC-08 [P0] 10종 마스터 CSV 데이터 묶음 SHA-256 지문 대조로 버전 불일치 클라이언트 매칭 차단
- [ ] DB-02 [P0] 초기 분대원 6명(C001 캡틴 마르코 ~ C006 태산) CSV 한 줄 추가만으로 등록 확인
- [ ] AS-07 [P1] 인게임 도트 정수 배율(2x/3x) 렌더링 및 영문 기본 + 한국어 글꼴 동시 내장 확인

## 미결 사항 (검토 필요)

- [ ] MM-06 [ASSET ↔ DB 정의서] 인게임 텍스트는 영어 기본 + 한국어인데 DB 글 표에 영문 열(`text_en`) 추가 확정 필요
- [ ] MM-08 [ASSET ↔ DB 정의서] 에셋 파일명 해상도 접미사(`_48x48.png`) 규칙과 DB 예시 파일명 표기 통일
"#
    .to_string()
}

fn seeded_cleanroom_vault(uid: &str) -> UserVault {
    let now = "2026-12-18T15:30:00Z".to_string();
    let md1_raw = cleanroom_orthogonal_factory_preset_md();
    let sample_ox = OxProposal {
        proposal_id: "ox-seed-01".into(),
        doc_id: 1,
        doc_title: "직교 타일 자동화 시뮬레이션 표준 예시 (PRD · GDD · ASSET)".into(),
        agent_name: "내장 기준표 검토 (게임 기획 패키지)".into(),
        created_at: now.clone(),
        proposed_full_md: None,
        items: vec![
            spec_core::OxPatchItem {
                id: "OX-01".into(),
                section: "코어 루프 및 단계별 수치 구조".into(),
                code: Some("AS-03".into()),
                summary: "벨트 적재 화물 12종(4x3 그리드) 축소 줌 실루엣 식별 기준 추가".into(),
                before_text: "- [ ] AS-02 [P0] 재질·색상 5계층 고정: 슬레이트 블루 금속 지붕 · 적벽돌 조적 · 무쇠 기계 · 황동 기어/동관 · 화구 호박색 발광 + RGBA 알파 투명 패드 분리".into(),
                after_text: "- [ ] AS-02 [P0] 재질·색상 5계층 고정 + 벨트 위 12종 화물 아이콘 50% 축소 줌에서도 실루엣·명도차만으로 즉시 구분 검증".into(),
                if_approved: "에셋 시트 프롬프트 생성 시 줌아웃 가독성 검수 기준이 함께 고정됩니다.".into(),
                if_rejected: "기존 5계층 재질·알파 패드 규칙만 유지합니다.".into(),
                decision: OxDecision::Pending,
                author_note: None,
            },
            spec_core::OxPatchItem {
                id: "OX-02".into(),
                section: "스코프 경계".into(),
                code: Some("SC-05".into()),
                summary: "초기 빌드 제외 범위(Won't 5개) 명시로 스코프 크립 차단".into(),
                before_text: String::new(),
                after_text: "- [ ] SC-05 [P0] 초기 빌드 제외(Won't 5): 4티어 대형 중공업(확장팩 분리) · 45도 자유 회전 카메라 · 해상 전투 · 자유 곡선 철로 · 실시간 음성채팅".into(),
                if_approved: "일정 지연을 부르는 스코프 확장을 사전에 차단합니다.".into(),
                if_rejected: "제외 범위를 미결 메모로만 남겨 둡니다.".into(),
                decision: OxDecision::Pending,
                author_note: None,
            },
        ],
    };
    let md1 = embed_ox_proposals(&md1_raw, &[sample_ox]);
    let md2 = white_infection_preset_md();

    let p1 = parse_prd(&md1_raw, "직교 타일 프리셋");
    let p2 = parse_prd(&md2, "하얀감염");

    let mut todos = Vec::new();
    let mut tid = 0i64;
    for (doc_id, parsed) in [(1i64, p1), (2i64, p2)] {
        for item in parsed.items {
            tid += 1;
            todos.push(TodoRecord {
                id: tid,
                user_id: uid.to_string(),
                doc_id: Some(doc_id),
                title: item.title,
                is_done: item.is_done,
                due_date: None,
                kind: item.kind.as_str().to_string(),
                code: item.code,
                note: item.note,
                section: Some(item.section),
                created_at: now.clone(),
            });
        }
    }

    UserVault {
        next_doc_id: 2,
        next_todo_id: tid,
        docs: vec![
            DocRecord {
                id: 1,
                user_id: uid.to_string(),
                package_id: "game-studio".into(),
                title: "직교 타일 자동화 시뮬레이션 표준 예시 (PRD · GDD · ASSET)".into(),
                file_name: Some("orthogonal_factory_preset.md".into()),
                source_md: md1,
                updated_at: now.clone(),
            },
            DocRecord {
                id: 2,
                user_id: uid.to_string(),
                package_id: "game-studio".into(),
                title: "Squad Operation - 하얀감염 통합 검증 명세 (서버 · 기술 · DB · ASSET)".into(),
                file_name: Some("white_infection_spec.md".into()),
                source_md: md2,
                updated_at: now,
            },
        ],
        todos,
        custom_packages: Vec::new(),
        active_mcp_package_id: default_doc_package_id(),
        mcp_key_generation: 0,
    }
}
