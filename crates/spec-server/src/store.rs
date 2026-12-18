use crate::ai_brain::{generate_spec_markdown_with_brain, BrainProfileReq};
use crate::security_shield::SecurityVaultController;
use crate::tunnel_seal::{open_tunnel_token, seal_tunnel_token, AgentTunnelClaims};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chrono::{Datelike, Utc};
use hmac::{Hmac, Mac};
use rand::RngCore;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use spec_core::{
    build_ontology_packet_for_package, builtin_packages, embed_ox_proposals, encode_base36_pair,
    estimate_tokens, extract_ox_proposals, format_request_code, format_request_filename,
    format_version_label, game_studio_package, item_key, normalize_pair_code, parse_prd,
    render_request_sheet_markdown, sanitize_title_token, search_request_memory, strip_embedded_ox,
    sync_overview_matrix_markdown, synthesize_template_draft_from_prose, to_markdown,
    validate_custom_package, DocForScan, ItemKind, LinkedSpecChange, MemoryRequestSheet,
    MemorySearchReport, OntologyPacket, OxDecision, OxPatchItem, OxProposal, ParsedItem,
    SpecPackage,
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
pub struct ProjectRecord {
    pub project_ab: String,
    pub title: String,
    pub package_id: String,
    pub next_serial: u32,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthoringWorkspaceState {
    pub projects: Vec<ProjectRecord>,
    pub request_sheets: Vec<MemoryRequestSheet>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveRequestDraftInput {
    pub code: Option<String>,
    pub project_ab: String,
    pub project_title: Option<String>,
    pub package_id: String,
    pub template_cd: String,
    pub prose_md: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExecuteRequestInput {
    pub code: Option<String>,
    pub project_ab: String,
    pub project_title: Option<String>,
    pub package_id: String,
    pub template_cd: String,
    pub prose_md: String,
    #[serde(default)]
    pub force_direct_replace: bool,
    #[serde(default)]
    pub brain_profile: BrainProfileReq,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExecuteRequestOutcome {
    pub request_sheet: MemoryRequestSheet,
    pub project: ProjectRecord,
    pub primary_doc_id: Option<i64>,
    pub affected_doc_ids: Vec<i64>,
    pub ox_proposals_created: usize,
    pub direct_docs_written: usize,
    pub agent_used: String,
    pub memory_used_tokens: usize,
    pub memory_hits_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocRecord {
    pub id: i64,
    pub user_id: String,
    #[serde(default = "default_doc_package_id")]
    pub package_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub project_ab: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub template_cd: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub version_label: String,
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
    #[serde(default)]
    next_project_index: u32,
    #[serde(default)]
    projects: Vec<ProjectRecord>,
    #[serde(default)]
    request_sheets: Vec<MemoryRequestSheet>,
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
    pub security_vault: SecurityVaultController,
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

        let http = Client::builder()
            .timeout(std::time::Duration::from_secs(90))
            .build()
            .unwrap_or_default();
        let clean_sb_url = supabase_auth_url.filter(|s| !s.trim().is_empty());
        let security_vault = SecurityVaultController::new(
            http.clone(),
            session_secret.clone(),
            &data_dir,
            clean_sb_url.clone(),
        )
        .await;

        Self {
            http,
            supabase_auth_url: clean_sb_url,
            supabase_anon_key: supabase_anon_key.filter(|s| !s.trim().is_empty()),
            session_secret,
            allow_multi_signup,
            pinned_owner_email,
            data_dir,
            accounts: Arc::new(RwLock::new(accounts_map)),
            security_vault,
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

    fn user_requests_dir(&self, uid: &str) -> PathBuf {
        let safe_id = sha256_hex(uid);
        self.data_dir
            .join("users")
            .join(format!("requests_{}", &safe_id[..24]))
    }

    async fn persist_request_sheet_md_file(
        &self,
        uid: &str,
        sheet: &MemoryRequestSheet,
        old_file_name: Option<&str>,
    ) -> Result<(), String> {
        let dir = self.user_requests_dir(uid);
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|e| format!("요청서 보관 폴더 생성 실패: {}", e))?;
        if let Some(prev) = old_file_name {
            if !prev.is_empty() && prev != sheet.file_name {
                let _ = tokio::fs::remove_file(dir.join(prev)).await;
            }
        }
        let target = dir.join(&sheet.file_name);
        let tmp = dir.join(format!("{}.tmp", sheet.file_name));
        let md = render_request_sheet_markdown(sheet);
        tokio::fs::write(&tmp, md.as_bytes())
            .await
            .map_err(|e| format!("요청서 임시 기록 실패: {}", e))?;
        tokio::fs::rename(&tmp, &target)
            .await
            .map_err(|e| format!("요청서 원자적 저장 실패: {}", e))?;
        Ok(())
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
        if !auth.is_owner() || self.is_supabase_auth_shield() {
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

    // ── Unified Package MCP Engine & Instant MCP Key Revocation ───
    fn format_engine_title(pkg_name: &str) -> String {
        let head = pkg_name.split('(').next().unwrap_or(pkg_name).trim();
        let base = head
            .trim_end_matches(" 패키지")
            .trim_end_matches("패키지")
            .trim();
        if base.ends_with("기획") {
            format!("{}서 엔진 (15종 모두 실행)", base)
        } else {
            format!("{} 기획서 엔진 (15종 모두 실행)", base)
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
                    tools_count: 15,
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
            tools_count: 15,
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
        // 일괄 차단 요청 시 세대 번호만 DB에 기록하고 백엔드 메모리에 적재된 API 세션은 즉시 비활성으로 소거합니다.
        self.security_vault.purge_backend_ram().await;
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
                project_ab: String::new(),
                template_cd: String::new(),
                version_label: String::new(),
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
        if !doc.project_ab.is_empty() && !doc.template_cd.is_empty() {
            let parsed_after = parse_prd(&clean_md, &doc.title);
            let next_ver = extract_version_token_from_title(&parsed_after.title)
                .unwrap_or_else(|| doc.version_label.clone());
            let _ = self
                .upsert_project_spec_doc(
                    uid,
                    &doc.package_id,
                    &doc.project_ab,
                    &doc.template_cd,
                    &next_ver,
                    doc.file_name,
                    &packed,
                )
                .await?;
            // 해당 문서와 연결된 요청서의 상태를 applied 로 갱신
            let mut v = self.ensure_user_vault(uid).await;
            let mut touched_sheet: Option<MemoryRequestSheet> = None;
            for sh in &mut v.request_sheets {
                let mut hit = false;
                for lc in &mut sh.linked_changes {
                    if lc.doc_id == doc_id && lc.mode == "ox_proposed" && updated_prop.summary().git_ready {
                        lc.mode = "updated".into();
                        lc.doc_title = parsed_after.title.clone();
                        lc.version_label = next_ver.clone();
                        hit = true;
                    }
                }
                if hit && sh.linked_changes.iter().all(|c| c.mode != "ox_proposed") {
                    sh.status = "applied".into();
                    sh.updated_at = Utc::now().to_rfc3339();
                    touched_sheet = Some(sh.clone());
                }
            }
            if let Some(sh) = touched_sheet {
                let _ = self.persist_request_sheet_md_file(uid, &sh, None).await;
                let _ = self.save_user_vault(uid, v).await;
            }
        } else {
            let _ = self.upsert_prd_markdown(uid, doc.file_name, &packed).await?;
        }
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

    // ── 기획서 작성방(Authoring Room) · 36진수 요청서 기억보관소 ────────
    pub async fn get_authoring_workspace(&self, uid: &str) -> Result<AuthoringWorkspaceState, String> {
        let mut vault = self.ensure_user_vault(uid).await;
        if vault.projects.is_empty() {
            let pkg_id = vault.active_mcp_package_id.clone();
            let now = Utc::now();
            let now_iso = now.to_rfc3339();
            let yymmdd = format!("{:02}{:02}{:02}", now.year() % 100, now.month(), now.day());
            let ab = "01".to_string();
            let title = "신규 기획 프로젝트".to_string();
            let ver = format_version_label(1);
            let code = format_request_code(now.year(), &ab, "00", 1);
            let fname = format_request_filename(&code, &yymmdd, &title, &ver);
            let proj = ProjectRecord {
                project_ab: ab.clone(),
                title: title.clone(),
                package_id: pkg_id.clone(),
                next_serial: 2,
                created_at: now_iso.clone(),
                updated_at: now_iso.clone(),
            };
            let sheet = MemoryRequestSheet {
                code,
                file_name: fname,
                project_ab: ab,
                project_title: title,
                package_id: pkg_id,
                template_cd: "00".into(),
                serial_nnnn: 1,
                version_label: ver,
                yymmdd,
                status: "draft".into(),
                prose_md: String::new(),
                ai_summary: String::new(),
                linked_changes: Vec::new(),
                created_at: now_iso.clone(),
                updated_at: now_iso,
            };
            vault.next_project_index = 2;
            vault.projects.push(proj);
            let _ = self.persist_request_sheet_md_file(uid, &sheet, None).await;
            vault.request_sheets.push(sheet);
            self.save_user_vault(uid, vault.clone()).await?;
        }

        let mut sheets = vault.request_sheets.clone();
        sheets.sort_by(|a, b| {
            a.project_ab
                .cmp(&b.project_ab)
                .then_with(|| b.serial_nnnn.cmp(&a.serial_nnnn))
        });

        Ok(AuthoringWorkspaceState {
            projects: vault.projects,
            request_sheets: sheets,
        })
    }

    pub async fn create_project(
        &self,
        uid: &str,
        raw_title: &str,
        package_id: &str,
    ) -> Result<(ProjectRecord, MemoryRequestSheet), String> {
        let _ = self.get_authoring_workspace(uid).await?;
        let mut vault = self.ensure_user_vault(uid).await;
        if vault.projects.len() >= 1296 {
            return Err("36진수 2자리(AB) 프로젝트 한도(1,296개)에 도달했습니다.".into());
        }

        // 01..ZZ(1..1295) 우선 할당 후 마지막 슬롯으로 00 사용 (총 1,296개)
        let candidate_idx = vault.next_project_index.max(1);
        let mut chosen_ab = None;
        for step in 0..1296u32 {
            let slot = ((candidate_idx + step) % 1296) as u32;
            let ab = encode_base36_pair(slot);
            if !vault.projects.iter().any(|p| p.project_ab == ab) {
                chosen_ab = Some((slot, ab));
                break;
            }
        }
        let (used_slot, ab) =
            chosen_ab.ok_or_else(|| "사용 가능한 프로젝트 코드(AB)가 없습니다.".to_string())?;
        vault.next_project_index = used_slot.saturating_add(1) % 1296;

        let pkgs = self.list_packages(uid).await;
        let pkg_clean = if pkgs.iter().any(|p| p.id == package_id.trim()) {
            package_id.trim().to_string()
        } else {
            default_doc_package_id()
        };

        let title = sanitize_title_token(raw_title);
        let now = Utc::now();
        let now_iso = now.to_rfc3339();
        let yymmdd = format!("{:02}{:02}{:02}", now.year() % 100, now.month(), now.day());
        let ver = format_version_label(1);
        let code = format_request_code(now.year(), &ab, "00", 1);
        let fname = format_request_filename(&code, &yymmdd, &title, &ver);

        let proj = ProjectRecord {
            project_ab: ab.clone(),
            title: title.clone(),
            package_id: pkg_clean.clone(),
            next_serial: 2,
            created_at: now_iso.clone(),
            updated_at: now_iso.clone(),
        };
        let sheet = MemoryRequestSheet {
            code,
            file_name: fname,
            project_ab: ab,
            project_title: title,
            package_id: pkg_clean,
            template_cd: "00".into(),
            serial_nnnn: 1,
            version_label: ver,
            yymmdd,
            status: "draft".into(),
            prose_md: String::new(),
            ai_summary: String::new(),
            linked_changes: Vec::new(),
            created_at: now_iso.clone(),
            updated_at: now_iso,
        };

        self.persist_request_sheet_md_file(uid, &sheet, None).await?;
        vault.projects.push(proj.clone());
        vault.request_sheets.push(sheet.clone());
        self.save_user_vault(uid, vault).await?;
        Ok((proj, sheet))
    }

    /// `새 노트 추가` — 기존 요청서(.md)와 절대 합치지 않고 `v.0.0.02`, `v.0.0.03` 별도 `.md` 요청서를 새로 생성합니다.
    pub async fn add_new_request_note(
        &self,
        uid: &str,
        project_ab: &str,
        template_cd: &str,
    ) -> Result<MemoryRequestSheet, String> {
        let _ = self.get_authoring_workspace(uid).await?;
        let mut vault = self.ensure_user_vault(uid).await;
        let ab = normalize_pair_code(project_ab, "01");
        let cd = normalize_pair_code(template_cd, "00");

        let proj_idx = vault
            .projects
            .iter()
            .position(|p| p.project_ab == ab)
            .ok_or_else(|| "대상 프로젝트를 찾을 수 없습니다.".to_string())?;

        let serial = vault.projects[proj_idx].next_serial.max(1);
        if serial > 9999 {
            return Err("프로젝트당 요청서 일련번호 한도(9,999건)에 도달했습니다.".into());
        }
        vault.projects[proj_idx].next_serial = serial + 1;
        let now = Utc::now();
        let now_iso = now.to_rfc3339();
        vault.projects[proj_idx].updated_at = now_iso.clone();

        let p_title = vault.projects[proj_idx].title.clone();
        let p_pkg = vault.projects[proj_idx].package_id.clone();
        let yymmdd = format!("{:02}{:02}{:02}", now.year() % 100, now.month(), now.day());
        let ver = format_version_label(serial);
        let code = format_request_code(now.year(), &ab, &cd, serial);
        let fname = format_request_filename(&code, &yymmdd, &p_title, &ver);

        let sheet = MemoryRequestSheet {
            code,
            file_name: fname,
            project_ab: ab,
            project_title: p_title,
            package_id: p_pkg,
            template_cd: cd,
            serial_nnnn: serial,
            version_label: ver,
            yymmdd,
            status: "draft".into(),
            prose_md: String::new(),
            ai_summary: String::new(),
            linked_changes: Vec::new(),
            created_at: now_iso.clone(),
            updated_at: now_iso,
        };

        self.persist_request_sheet_md_file(uid, &sheet, None).await?;
        vault.request_sheets.push(sheet.clone());
        self.save_user_vault(uid, vault).await?;
        Ok(sheet)
    }

    /// `임시저장` — 이미 실행 완료된 과거 요청서(applied/ox_pending)는 보존하고,
    /// 초안(draft) 상태 요청서만 갱신하거나 자동으로 새 버전 요청서(.md)를 분리 생성해 저장합니다.
    pub async fn save_request_draft(
        &self,
        uid: &str,
        input: SaveRequestDraftInput,
    ) -> Result<(ProjectRecord, MemoryRequestSheet), String> {
        let _ = self.get_authoring_workspace(uid).await?;
        let mut vault = self.ensure_user_vault(uid).await;
        let ab = normalize_pair_code(&input.project_ab, "01");
        let cd = normalize_pair_code(&input.template_cd, "00");
        let now = Utc::now();
        let now_iso = now.to_rfc3339();
        let yymmdd = format!("{:02}{:02}{:02}", now.year() % 100, now.month(), now.day());

        let proj_idx = vault
            .projects
            .iter()
            .position(|p| p.project_ab == ab)
            .ok_or_else(|| "대상 프로젝트를 찾을 수 없습니다.".to_string())?;

        if let Some(raw_t) = &input.project_title {
            if !raw_t.trim().is_empty() {
                vault.projects[proj_idx].title = sanitize_title_token(raw_t);
            }
        }
        if !input.package_id.trim().is_empty() {
            vault.projects[proj_idx].package_id = input.package_id.trim().to_string();
        }
        vault.projects[proj_idx].updated_at = now_iso.clone();
        let proj = vault.projects[proj_idx].clone();

        // 기존 초안(draft) 찾기
        let draft_pos = if let Some(req_code) = input.code.as_deref() {
            vault
                .request_sheets
                .iter()
                .position(|s| s.code == req_code.trim() && s.project_ab == ab && s.status == "draft")
        } else {
            vault
                .request_sheets
                .iter()
                .rposition(|s| s.project_ab == ab && s.status == "draft")
        };

        let saved_sheet = if let Some(pos) = draft_pos {
            let old_fname = vault.request_sheets[pos].file_name.clone();
            let serial = vault.request_sheets[pos].serial_nnnn;
            let ver = vault.request_sheets[pos].version_label.clone();
            let new_code = format_request_code(now.year(), &ab, &cd, serial);
            let new_fname = format_request_filename(&new_code, &yymmdd, &proj.title, &ver);

            vault.request_sheets[pos].code = new_code;
            vault.request_sheets[pos].file_name = new_fname;
            vault.request_sheets[pos].project_title = proj.title.clone();
            vault.request_sheets[pos].package_id = proj.package_id.clone();
            vault.request_sheets[pos].template_cd = cd;
            vault.request_sheets[pos].prose_md = input.prose_md;
            vault.request_sheets[pos].updated_at = now_iso;
            let sh = vault.request_sheets[pos].clone();
            self.persist_request_sheet_md_file(uid, &sh, Some(&old_fname))
                .await?;
            sh
        } else {
            // 과거 확정 요청서를 건드리지 않고 새 일련번호·새 버전 파일로 분리 저장
            let serial = vault.projects[proj_idx].next_serial.max(1);
            vault.projects[proj_idx].next_serial = serial + 1;
            let ver = format_version_label(serial);
            let new_code = format_request_code(now.year(), &ab, &cd, serial);
            let new_fname = format_request_filename(&new_code, &yymmdd, &proj.title, &ver);
            let sh = MemoryRequestSheet {
                code: new_code,
                file_name: new_fname,
                project_ab: ab,
                project_title: proj.title.clone(),
                package_id: proj.package_id.clone(),
                template_cd: cd,
                serial_nnnn: serial,
                version_label: ver,
                yymmdd,
                status: "draft".into(),
                prose_md: input.prose_md,
                ai_summary: String::new(),
                linked_changes: Vec::new(),
                created_at: now_iso.clone(),
                updated_at: now_iso,
            };
            self.persist_request_sheet_md_file(uid, &sh, None).await?;
            vault.request_sheets.push(sh.clone());
            sh
        };

        let updated_proj = vault.projects[proj_idx].clone();
        self.save_user_vault(uid, vault).await?;
        Ok((updated_proj, saved_sheet))
    }

    pub async fn open_request_sheet_markdown(
        &self,
        uid: &str,
        code: &str,
    ) -> Result<(MemoryRequestSheet, String), String> {
        let vault = self.ensure_user_vault(uid).await;
        let sheet = vault
            .request_sheets
            .into_iter()
            .find(|s| s.code.eq_ignore_ascii_case(code.trim()))
            .ok_or_else(|| "해당 코드의 요청서를 찾을 수 없습니다.".to_string())?;
        let path = self.user_requests_dir(uid).join(&sheet.file_name);
        let md = match tokio::fs::read_to_string(&path).await {
            Ok(txt) => txt,
            Err(_) => {
                let rendered = render_request_sheet_markdown(&sheet);
                let _ = self.persist_request_sheet_md_file(uid, &sheet, None).await;
                rendered
            }
        };
        Ok((sheet, md))
    }

    pub async fn search_memory_vault(
        &self,
        uid: &str,
        query: &str,
        project_ab: Option<&str>,
        rounds: usize,
        budget_tokens: usize,
    ) -> Result<MemorySearchReport, String> {
        let vault = self.ensure_user_vault(uid).await;
        let live_docs: Vec<(i64, String, String)> = vault
            .docs
            .iter()
            .map(|d| (d.id, d.title.clone(), strip_embedded_ox(&d.source_md)))
            .collect();
        Ok(search_request_memory(
            query,
            &vault.request_sheets,
            &live_docs,
            project_ab,
            rounds,
            budget_tokens,
        ))
    }

    pub async fn upsert_project_spec_doc(
        &self,
        uid: &str,
        package_id: &str,
        project_ab: &str,
        template_cd: &str,
        version_label: &str,
        file_name: Option<String>,
        raw_markdown: &str,
    ) -> Result<DocRecord, String> {
        let (clean_input, incoming_ox) = extract_ox_proposals(raw_markdown);
        let parsed = parse_prd(&clean_input, file_name.as_deref().unwrap_or("기획 문서"));
        let now = Utc::now().to_rfc3339();

        let mut vault = self.ensure_user_vault(uid).await;
        let doc_idx = vault
            .docs
            .iter()
            .position(|d| d.project_ab == project_ab && d.template_cd == template_cd)
            .or_else(|| vault.docs.iter().position(|d| d.title == parsed.title));

        let doc_record = if let Some(idx) = doc_idx {
            let (_, mut prev_ox) = extract_ox_proposals(&vault.docs[idx].source_md);
            for p in incoming_ox {
                if let Some(pos) = prev_ox.iter().position(|x| x.proposal_id == p.proposal_id) {
                    prev_ox[pos] = p;
                } else {
                    prev_ox.push(p);
                }
            }
            vault.docs[idx].package_id = package_id.to_string();
            vault.docs[idx].project_ab = project_ab.to_string();
            vault.docs[idx].template_cd = template_cd.to_string();
            vault.docs[idx].version_label = version_label.to_string();
            vault.docs[idx].title = parsed.title.clone();
            if file_name.is_some() {
                vault.docs[idx].file_name = file_name;
            }
            vault.docs[idx].source_md = embed_ox_proposals(&clean_input, &prev_ox);
            vault.docs[idx].updated_at = now.clone();
            vault.docs[idx].clone()
        } else {
            vault.next_doc_id += 1;
            let id = vault.next_doc_id;
            let rec = DocRecord {
                id,
                user_id: uid.to_string(),
                package_id: package_id.to_string(),
                project_ab: project_ab.to_string(),
                template_cd: template_cd.to_string(),
                version_label: version_label.to_string(),
                title: parsed.title.clone(),
                file_name,
                source_md: embed_ox_proposals(&clean_input, &incoming_ox),
                updated_at: now.clone(),
            };
            vault.docs.push(rec.clone());
            rec
        };

        for item in &parsed.items {
            let k = item_key(item.code.as_deref(), &item.title);
            if let Some(existing) = vault.todos.iter_mut().find(|t| {
                t.doc_id == Some(doc_record.id) && item_key(t.code.as_deref(), &t.title) == k
            }) {
                if item.is_done && !existing.is_done {
                    existing.is_done = true;
                }
                if existing.note.is_none() && item.note.is_some() {
                    existing.note = item.note.clone();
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
            }
        }

        self.save_user_vault(uid, vault).await?;
        Ok(doc_record)
    }

    /// 산문 요청서를 실행해 00~06 기획서 초안을 작성하거나 기존 문서에 OX 수정안을 상정하고,
    /// 요청서(.md)에 변경된 기획서 구역을 연결해 기억보관소에 봉인합니다.
    pub async fn execute_request_sheet(
        &self,
        uid: &str,
        input: ExecuteRequestInput,
    ) -> Result<ExecuteRequestOutcome, String> {
        let prose_trimmed = input.prose_md.trim().to_string();
        if prose_trimmed.chars().count() < 4 {
            return Err("요청서에 기획 의도나 변경할 내용을 한 줄 이상 적어 주세요.".into());
        }

        let (proj, mut sheet) = self
            .save_request_draft(
                uid,
                SaveRequestDraftInput {
                    code: input.code.clone(),
                    project_ab: input.project_ab.clone(),
                    project_title: input.project_title.clone(),
                    package_id: input.package_id.clone(),
                    template_cd: input.template_cd.clone(),
                    prose_md: prose_trimmed.clone(),
                },
            )
            .await?;

        let pkgs = self.list_packages(uid).await;
        let pkg = pkgs
            .into_iter()
            .find(|p| p.id == proj.package_id)
            .unwrap_or_else(game_studio_package);

        // 1~3차 기억검색으로 이전 요청서 및 연결된 기획서 구역을 약 1만 토큰 예산 내로 복원
        let vault_snapshot = self.ensure_user_vault(uid).await;
        let prior_sheets: Vec<MemoryRequestSheet> = vault_snapshot
            .request_sheets
            .iter()
            .filter(|s| s.code != sheet.code)
            .cloned()
            .collect();
        let live_docs: Vec<(i64, String, String)> = vault_snapshot
            .docs
            .iter()
            .map(|d| (d.id, d.title.clone(), strip_embedded_ox(&d.source_md)))
            .collect();
        let mem_report = search_request_memory(
            &prose_trimmed,
            &prior_sheets,
            &live_docs,
            Some(&proj.project_ab),
            3,
            10_000,
        );

        // Q1 확정 규칙:
        // - CD == "00" 선택 시: 패키지의 모든 하위 양식(01..0N)을 생성/갱신한 뒤 00_개요까지 일괄 동기화
        // - CD != "00" 선택 시: 해당 단일 양식(CD)만 집중 작성/갱신하고 00_개요 버전표만 자동 동기화
        let target_templates: Vec<spec_core::SpecTemplate> = if sheet.template_cd == "00" {
            pkg.templates
                .iter()
                .filter(|t| t.code != "00")
                .cloned()
                .collect()
        } else {
            pkg.templates
                .iter()
                .filter(|t| t.code == sheet.template_cd)
                .cloned()
                .collect()
        };

        let jit_keys = self.security_vault.checkout_jit_keys_for_review().await;
        let exec_started = std::time::Instant::now();
        let mut agent_used = String::from("내장 온톨로지 초안 합성기 (서버 CLI/API 대기 모드)");
        let mut linked_changes: Vec<LinkedSpecChange> = Vec::new();
        let mut affected_doc_ids: Vec<i64> = Vec::new();
        let mut primary_doc_id: Option<i64> = None;
        let mut ox_proposals_created = 0usize;
        let mut direct_docs_written = 0usize;

        for tpl in &target_templates {
            let cur_vault = self.ensure_user_vault(uid).await;
            let existing_doc = cur_vault
                .docs
                .iter()
                .find(|d| d.project_ab == proj.project_ab && d.template_cd == tpl.code)
                .cloned();

            let target_ver = sheet.version_label.clone();
            let doc_title_target = tpl.format_doc_title(&proj.title, &target_ver, "초안");

            let draft_prompt = build_ai_drafting_prompt(
                &pkg,
                tpl,
                &proj.title,
                &target_ver,
                &sheet.code,
                &prose_trimmed,
                existing_doc
                    .as_ref()
                    .map(|d| strip_embedded_ox(&d.source_md))
                    .as_deref(),
                &mem_report.recovered_context_md,
            );

            let drafted_md = if exec_started.elapsed() < std::time::Duration::from_secs(70) {
                if let Some((badge, ai_md)) = generate_spec_markdown_with_brain(
                    &self.http,
                    &jit_keys,
                    &input.brain_profile,
                    &draft_prompt,
                )
                .await
                {
                    agent_used = badge;
                    ensure_markdown_title(&ai_md, &doc_title_target)
                } else {
                    synthesize_template_draft_from_prose(
                        &pkg,
                        tpl,
                        &proj.title,
                        &target_ver,
                        &sheet.code,
                        &prose_trimmed,
                        &[],
                    )
                }
            } else {
                synthesize_template_draft_from_prose(
                    &pkg,
                    tpl,
                    &proj.title,
                    &target_ver,
                    &sheet.code,
                    &prose_trimmed,
                    &[],
                )
            };

            let parsed_draft = parse_prd(&drafted_md, &doc_title_target);

            // Q2 확정 규칙:
            // - 첫 생성(기존 문서 없음) 또는 `force_direct_replace == true` 이면 본문에 바로 반영
            // - 이미 저장된 문서를 고치는 후속 요청서(v.0.0.02+)이면 OX 수정안 검토로 먼저 상정
            if let Some(existing) = existing_doc.as_ref().filter(|_| !input.force_direct_replace) {
                let old_clean = strip_embedded_ox(&existing.source_md);
                let ox_items =
                    build_section_ox_items(&old_clean, &drafted_md, &sheet.code, &target_ver);
                let prop = OxProposal {
                    proposal_id: format!("ox-req-{}-{}", sheet.code.to_lowercase(), tpl.code.to_lowercase()),
                    doc_id: existing.id,
                    doc_title: existing.title.clone(),
                    agent_name: format!("{} · 요청서 {}", agent_used, sheet.code),
                    created_at: Utc::now().to_rfc3339(),
                    proposed_full_md: Some(drafted_md.clone()),
                    items: ox_items,
                };
                let _ = self.save_ox_proposal(uid, prop).await?;
                ox_proposals_created += 1;
                if primary_doc_id.is_none() {
                    primary_doc_id = Some(existing.id);
                }
                affected_doc_ids.push(existing.id);
                linked_changes.push(LinkedSpecChange {
                    doc_id: existing.id,
                    template_cd: tpl.code.clone(),
                    doc_title: existing.title.clone(),
                    version_label: target_ver,
                    mode: "ox_proposed".into(),
                    changed_sections: parsed_draft.sections,
                    section_excerpt_md: drafted_md.chars().take(1_800).collect(),
                });
            } else {
                let is_new = existing_doc.is_none();
                let fname = Some(format!("{}.md", doc_title_target.replace(' ', "_")));
                let saved_doc = self
                    .upsert_project_spec_doc(
                        uid,
                        &pkg.id,
                        &proj.project_ab,
                        &tpl.code,
                        &target_ver,
                        fname,
                        &drafted_md,
                    )
                    .await?;
                direct_docs_written += 1;
                if primary_doc_id.is_none() {
                    primary_doc_id = Some(saved_doc.id);
                }
                affected_doc_ids.push(saved_doc.id);
                linked_changes.push(LinkedSpecChange {
                    doc_id: saved_doc.id,
                    template_cd: tpl.code.clone(),
                    doc_title: saved_doc.title.clone(),
                    version_label: target_ver,
                    mode: if is_new { "created".into() } else { "updated".into() },
                    changed_sections: parsed_draft.sections,
                    section_excerpt_md: drafted_md.chars().take(1_800).collect(),
                });
            }
        }

        // 00_개요 및 개발자노트 버전 현황표 자동 생성·동기화
        if let Some(ov_tpl) = pkg.templates.iter().find(|t| t.code == "00") {
            let cur_vault = self.ensure_user_vault(uid).await;
            let existing_ov = cur_vault
                .docs
                .iter()
                .find(|d| d.project_ab == proj.project_ab && d.template_cd == "00")
                .cloned();

            let mut sibling_versions: Vec<(String, String, String, String)> = Vec::new();
            for sub in pkg.templates.iter().filter(|t| t.code != "00") {
                if let Some(d) = cur_vault
                    .docs
                    .iter()
                    .find(|doc| doc.project_ab == proj.project_ab && doc.template_cd == sub.code)
                {
                    let (_, oxs) = extract_ox_proposals(&d.source_md);
                    let has_pending_ox = oxs.iter().any(|p| p.summary().pending > 0);
                    let st = if has_pending_ox {
                        "OX 결재 대기".to_string()
                    } else {
                        "초안 반영".to_string()
                    };
                    sibling_versions.push((
                        sub.code.clone(),
                        d.title.clone(),
                        if d.version_label.is_empty() {
                            sheet.version_label.clone()
                        } else {
                            d.version_label.clone()
                        },
                        st,
                    ));
                } else {
                    sibling_versions.push((
                        sub.code.clone(),
                        sub.format_doc_title(&proj.title, "미생성", ""),
                        "-".into(),
                        "미생성".into(),
                    ));
                }
            }

            let ov_md = sync_overview_matrix_markdown(
                existing_ov
                    .as_ref()
                    .map(|d| strip_embedded_ox(&d.source_md))
                    .unwrap_or_default()
                    .as_str(),
                &pkg,
                &proj.title,
                &sheet.version_label,
                &sheet.code,
                &prose_trimmed,
                &sibling_versions,
            );
            let ov_title = ov_tpl.format_doc_title(&proj.title, &sheet.version_label, "초안");
            let ov_doc = self
                .upsert_project_spec_doc(
                    uid,
                    &pkg.id,
                    &proj.project_ab,
                    "00",
                    &sheet.version_label,
                    Some(format!("{}.md", ov_title.replace(' ', "_"))),
                    &ov_md,
                )
                .await?;
            if sheet.template_cd == "00" {
                primary_doc_id = Some(ov_doc.id);
                direct_docs_written += 1;
            }
            if !affected_doc_ids.contains(&ov_doc.id) {
                affected_doc_ids.insert(0, ov_doc.id);
            }
            linked_changes.insert(
                0,
                LinkedSpecChange {
                    doc_id: ov_doc.id,
                    template_cd: "00".into(),
                    doc_title: ov_doc.title.clone(),
                    version_label: sheet.version_label.clone(),
                    mode: if existing_ov.is_none() {
                        "created".into()
                    } else {
                        "updated".into()
                    },
                    changed_sections: vec!["01~06 하위 문서 버전 현황 및 최신 반영 요약".into()],
                    section_excerpt_md: ov_md.chars().take(1_400).collect(),
                },
            );
        }

        // 요청서 봉인 및 별도 `.md` 파일 갱신
        sheet.status = if ox_proposals_created > 0 {
            "ox_pending".into()
        } else {
            "applied".into()
        };
        sheet.ai_summary = if ox_proposals_created > 0 {
            format!(
                "{} 실행 -> 기존 문서 {}종에 OX 수정안 상정 (승인 시 {} 버전 확정)",
                agent_used, ox_proposals_created, sheet.version_label
            )
        } else {
            format!(
                "{} 실행 -> 기획 문서 {}종 {} 초안 반영 완료",
                agent_used, direct_docs_written, sheet.version_label
            )
        };
        sheet.linked_changes = linked_changes;
        sheet.updated_at = Utc::now().to_rfc3339();

        self.persist_request_sheet_md_file(uid, &sheet, None).await?;
        let mut vault_final = self.ensure_user_vault(uid).await;
        if let Some(pos) = vault_final
            .request_sheets
            .iter()
            .position(|s| s.code == sheet.code)
        {
            vault_final.request_sheets[pos] = sheet.clone();
        } else {
            vault_final.request_sheets.push(sheet.clone());
        }
        self.save_user_vault(uid, vault_final).await?;

        Ok(ExecuteRequestOutcome {
            request_sheet: sheet,
            project: proj,
            primary_doc_id,
            affected_doc_ids,
            ox_proposals_created,
            direct_docs_written,
            agent_used,
            memory_used_tokens: mem_report.used_tokens,
            memory_hits_count: mem_report.hits.len(),
        })
    }

    /// 외부 웹 MCP 에이전트(Claude / Gemini / 로컬 CLI)가 요청서(Y-ABCDNNNN)를 읽고 작성한 마크다운 원문을
    /// Q2 규칙(첫 초안 즉시 반영 / v.0.0.02+ OX 결재 상정)에 맞춰 반영하고 요청서 기억 링크를 갱신합니다.
    pub async fn apply_mcp_agent_markdown_for_request(
        &self,
        uid: &str,
        req_code: Option<&str>,
        project_ab: &str,
        template_cd: &str,
        drafted_md: &str,
        agent_name: &str,
        force_direct_replace: bool,
    ) -> Result<Value, String> {
        let _ = self.get_authoring_workspace(uid).await?;
        let ab = normalize_pair_code(project_ab, "01");
        let cd = normalize_pair_code(template_cd, "01");
        let vault = self.ensure_user_vault(uid).await;

        let proj = vault
            .projects
            .iter()
            .find(|p| p.project_ab == ab)
            .cloned()
            .ok_or_else(|| "대상 프로젝트를 찾을 수 없습니다.".to_string())?;

        let mut sheet = if let Some(c) = req_code.filter(|s| !s.trim().is_empty()) {
            vault
                .request_sheets
                .iter()
                .find(|s| s.code.eq_ignore_ascii_case(c.trim()))
                .cloned()
                .ok_or_else(|| "지정한 요청서 코드를 찾을 수 없습니다.".to_string())?
        } else {
            vault
                .request_sheets
                .iter()
                .rev()
                .find(|s| s.project_ab == ab)
                .cloned()
                .ok_or_else(|| "연결할 요청서가 없습니다.".to_string())?
        };

        let pkgs = self.list_packages(uid).await;
        let pkg = pkgs
            .into_iter()
            .find(|p| p.id == proj.package_id)
            .unwrap_or_else(game_studio_package);
        let tpl = pkg
            .templates
            .iter()
            .find(|t| t.code == cd)
            .or_else(|| pkg.templates.first())
            .ok_or_else(|| "대상 문서 서식을 찾을 수 없습니다.".to_string())?;

        let target_ver = sheet.version_label.clone();
        let expected_title = tpl.format_doc_title(&proj.title, &target_ver, "초안");
        let normalized_md = ensure_markdown_title(drafted_md, &expected_title);
        let parsed = parse_prd(&normalized_md, &expected_title);

        let existing_doc = vault
            .docs
            .iter()
            .find(|d| d.project_ab == ab && d.template_cd == tpl.code)
            .cloned();

        let (doc_id, mode_str) = if let Some(existing) =
            existing_doc.as_ref().filter(|_| !force_direct_replace && tpl.code != "00")
        {
            let old_clean = strip_embedded_ox(&existing.source_md);
            let ox_items =
                build_section_ox_items(&old_clean, &normalized_md, &sheet.code, &target_ver);
            let prop = OxProposal {
                proposal_id: format!(
                    "ox-mcp-{}-{}",
                    sheet.code.to_lowercase(),
                    tpl.code.to_lowercase()
                ),
                doc_id: existing.id,
                doc_title: existing.title.clone(),
                agent_name: format!("{} · 요청서 {}", agent_name, sheet.code),
                created_at: Utc::now().to_rfc3339(),
                proposed_full_md: Some(normalized_md.clone()),
                items: ox_items,
            };
            let _ = self.save_ox_proposal(uid, prop).await?;
            (existing.id, "ox_proposed")
        } else {
            let is_new = existing_doc.is_none();
            let saved = self
                .upsert_project_spec_doc(
                    uid,
                    &pkg.id,
                    &ab,
                    &tpl.code,
                    &target_ver,
                    Some(format!("{}.md", expected_title.replace(' ', "_"))),
                    &normalized_md,
                )
                .await?;
            (saved.id, if is_new { "created" } else { "updated" })
        };

        sheet.status = if mode_str == "ox_proposed" {
            "ox_pending".into()
        } else {
            "applied".into()
        };
        sheet.ai_summary = format!(
            "{} 반영 -> [{}] {} ({})",
            agent_name, tpl.code, expected_title, mode_str
        );
        sheet
            .linked_changes
            .retain(|c| !(c.doc_id == doc_id && c.template_cd == tpl.code));
        sheet.linked_changes.push(LinkedSpecChange {
            doc_id,
            template_cd: tpl.code.clone(),
            doc_title: expected_title.clone(),
            version_label: target_ver.clone(),
            mode: mode_str.into(),
            changed_sections: parsed.sections,
            section_excerpt_md: normalized_md.chars().take(1_800).collect(),
        });
        sheet.updated_at = Utc::now().to_rfc3339();

        self.persist_request_sheet_md_file(uid, &sheet, None).await?;
        let mut v_after = self.ensure_user_vault(uid).await;
        if let Some(pos) = v_after
            .request_sheets
            .iter()
            .position(|s| s.code == sheet.code)
        {
            v_after.request_sheets[pos] = sheet.clone();
        }
        self.save_user_vault(uid, v_after).await?;

        Ok(json!({
            "status": mode_str,
            "request_code": sheet.code,
            "doc_id": doc_id,
            "doc_title": expected_title,
            "version_label": target_ver
        }))
    }
}

fn extract_version_token_from_title(title: &str) -> Option<String> {
    for part in title.split(['_', ' ', '(', ')']) {
        if part.starts_with("v.0.") {
            return Some(part.to_string());
        }
    }
    None
}

fn ensure_markdown_title(md: &str, expected_title: &str) -> String {
    let mut lines: Vec<String> = md.lines().map(|l| l.to_string()).collect();
    if let Some(first_h1) = lines.iter_mut().find(|l| l.trim_start().starts_with("# ")) {
        *first_h1 = format!("# {}", expected_title);
        lines.join("\n")
    } else {
        format!("# {}\n\n{}", expected_title, md.trim())
    }
}

fn split_md_by_h2(md: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut cur_head = String::from("문서 머리말");
    let mut cur_body = String::new();
    for line in md.lines() {
        if let Some(h) = line.trim_start().strip_prefix("## ") {
            if !cur_body.trim().is_empty() {
                out.push((cur_head.clone(), cur_body.trim().to_string()));
            }
            cur_head = h.trim().to_string();
            cur_body.clear();
        } else {
            cur_body.push_str(line);
            cur_body.push('\n');
        }
    }
    if !cur_body.trim().is_empty() {
        out.push((cur_head, cur_body.trim().to_string()));
    }
    out
}

fn build_section_ox_items(
    old_md: &str,
    new_md: &str,
    request_code: &str,
    target_ver: &str,
) -> Vec<OxPatchItem> {
    let old_secs = split_md_by_h2(old_md);
    let new_secs = split_md_by_h2(new_md);
    let mut items = Vec::new();

    for (idx, (head, new_body)) in new_secs.iter().enumerate() {
        if head == "문서 머리말" {
            continue;
        }
        let old_body = old_secs
            .iter()
            .find(|(oh, _)| oh == head)
            .map(|(_, b)| b.as_str())
            .unwrap_or("");
        if old_body.trim() == new_body.trim() {
            continue;
        }
        items.push(OxPatchItem {
            id: format!("OX-{:02}", items.len() + 1),
            section: head.clone(),
            code: Some(format!("REQ-{:02}", idx)),
            summary: format!(
                "[{} -> {}] '{}' 구역 보완안",
                request_code, target_ver, head
            ),
            before_text: old_body.chars().take(600).collect(),
            after_text: new_body.chars().take(900).collect(),
            if_approved: format!(
                "O 승인 시 '{}' 구역이 {} 요청서 기준으로 갱신됩니다.",
                head, target_ver
            ),
            if_rejected: "X 반려 시 기존 구역 원문을 유지하고 반려 메모를 다음 요청 제약으로 남깁니다."
                .into(),
            decision: OxDecision::Pending,
            author_note: None,
        });
    }

    if items.is_empty() {
        items.push(OxPatchItem {
            id: "OX-01".into(),
            section: "전체 문서 버전 갱신".into(),
            code: Some("REQ-01".into()),
            summary: format!("[{}] {} 버전 전체 초안 교체 승인", request_code, target_ver),
            before_text: old_md.chars().take(500).collect(),
            after_text: new_md.chars().take(800).collect(),
            if_approved: format!("O 승인 시 문서 버전이 {}로 올라갑니다.", target_ver),
            if_rejected: "X 반려 시 직전 버전을 그대로 유지합니다.".into(),
            decision: OxDecision::Pending,
            author_note: None,
        });
    }
    items
}

#[allow(clippy::too_many_arguments)]
fn build_ai_drafting_prompt(
    pkg: &SpecPackage,
    tpl: &spec_core::SpecTemplate,
    project_title: &str,
    version_label: &str,
    request_code: &str,
    prose: &str,
    existing_md: Option<&str>,
    memory_context_md: &str,
) -> String {
    let target_title = tpl.format_doc_title(project_title, version_label, "초안");
    let mut p = String::new();
    p.push_str("당신은 실무 기획서 아키텍트입니다. 아래 규칙과 양식에 맞춰 완성된 한국어 마크다운 기획서 본문만 출력하세요.\n\n");
    p.push_str("[절대 규칙]\n");
    for hr in &pkg.hard_rules {
        p.push_str(&format!("- {}\n", hr));
    }
    p.push_str("- 제3자 상용 게임·저작물의 고유 제목이나 이미지를 절대 인용하지 말고 순수 구조·수식·시스템 용어로만 서술한다.\n");
    p.push_str(&format!("- 첫 줄은 반드시 `# {}` 로 시작한다.\n", target_title));
    p.push_str("- 각 필수 구역은 `## 구역명`으로 작성하고 핵심 요구사항은 `- [ ] 코드 [P0] 내용`, 미확정 질문은 `- [ ] [미결] 질문` 형식을 사용한다.\n\n");

    p.push_str(&format!(
        "[대상 양식: {} (역할: {}, 권장 분량: {})]\n",
        tpl.name, tpl.role, tpl.target_tokens
    ));
    for f in &tpl.fields {
        p.push_str(&format!("- 필수 구역 `## {}`: {}\n", f.heading, f.prompt_hint));
    }
    p.push('\n');

    if !memory_context_md.trim().is_empty()
        && !memory_context_md.contains("저장된 요청서 기억 기록이 아직 없습니다")
    {
        p.push_str("[1~3차 요청서 기억보관소 복원 맥락]\n");
        p.push_str(memory_context_md);
        p.push_str("\n\n");
    }

    if let Some(prev) = existing_md {
        if !prev.trim().is_empty() {
            p.push_str("[현재 저장된 직전 버전 기획서 원문]\n");
            let clipped: String = prev.chars().take(12_000).collect();
            p.push_str(&clipped);
            p.push_str("\n\n");
        }
    }

    p.push_str(&format!(
        "[이번 요청서 ({} · {}) 작성자 산문 원문]\n{}\n",
        request_code, version_label, prose
    ));
    p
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
        next_project_index: 1,
        projects: Vec::new(),
        request_sheets: Vec::new(),
        docs: vec![
            DocRecord {
                id: 1,
                user_id: uid.to_string(),
                package_id: "game-studio".into(),
                project_ab: String::new(),
                template_cd: String::new(),
                version_label: String::new(),
                title: "직교 타일 자동화 시뮬레이션 표준 예시 (PRD · GDD · ASSET)".into(),
                file_name: Some("orthogonal_factory_preset.md".into()),
                source_md: md1,
                updated_at: now.clone(),
            },
            DocRecord {
                id: 2,
                user_id: uid.to_string(),
                package_id: "game-studio".into(),
                project_ab: String::new(),
                template_cd: String::new(),
                version_label: String::new(),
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
