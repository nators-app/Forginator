mod ai_brain;
mod mcp;
mod security_shield;
mod store;
mod tunnel_seal;
mod ui;

use ai_brain::{
    brain_catalog_status_live, invalidate_brain_catalog_cache, parse_ai_json_output,
    run_ontology_review, BrainProfileReq, SanitizedBrainProfile,
};
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, Method, Request, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{delete, get, patch, post},
    Json, Router,
};
use chrono::Utc;
use mcp::{handle_mcp_rpc, JsonRpcRequest};
use rand::RngCore;
use serde::Deserialize;
use serde_json::{json, Value};
use spec_core::{
    all_templates, deterministic_ontology_review, extract_ox_proposals, orthogonal_tile_presets,
    sample_custom_package_json, OxDecision, OxProposal, SpecPackage,
};
use std::collections::HashSet;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use store::{
    compute_doc_counts, AppStore, AuthContext, ExecuteRequestInput, SaveRequestDraftInput,
};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tunnel_seal::check_supabase_key_safety;

const SESSION_COOKIE_NAME: &str = "forgi_session";

#[derive(Clone)]
pub struct ServerState {
    pub store: AppStore,
    pub is_https: bool,
    pub allowed_hosts: Arc<HashSet<String>>,
    pub allowed_origins: Arc<HashSet<String>>,
}

#[tokio::main]
async fn main() {
    // 저장소 바깥에 격리된 환경파일(예: /etc/forginator/brain.env)이 있으면 우선 로드하고,
    // 로컬 개발 등에서는 작업 폴더의 .env 를 읽습니다.
    let ext_env = std::env::var("BRAIN_ENV_FILE")
        .unwrap_or_else(|_| "/etc/forginator/brain.env".to_string());
    if std::path::Path::new(&ext_env).exists() {
        let _ = dotenvy::from_path(&ext_env);
    }
    let _ = dotenvy::dotenv();

    let args: Vec<String> = std::env::args().collect();

    if args.get(1).map(|s| s.as_str()) == Some("local-worker") {
        if let Err(e) = run_local_worker_cli(&args[2..]).await {
            eprintln!("local-worker 오류: {}", e);
            std::process::exit(1);
        }
        return;
    }

    if args.get(1).map(|s| s.as_str()) == Some("mcp-stdio") {
        if let Err(e) = run_mcp_stdio_bridge(&args[2..]).await {
            eprintln!("mcp-stdio 오류: {}", e);
            std::process::exit(1);
        }
        return;
    }

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);

    let sb_url = std::env::var("SUPABASE_URL").ok();
    let sb_anon = std::env::var("SUPABASE_PUBLISHABLE_KEY").ok();
    if let Some(k) = &sb_anon {
        if let Err(msg) = check_supabase_key_safety(k) {
            eprintln!("보안 가드 기동 차단: {}", msg);
            std::process::exit(1);
        }
    }

    // AWS/VPS(PUBLIC_ORIGIN) 뿐 아니라 무료 클라우드 호스팅(Render RENDER_EXTERNAL_URL,
    // Railway RAILWAY_PUBLIC_DOMAIN, Fly.io FLY_APP_NAME)의 자동 주입 도메인도 즉시 인식합니다.
    let public_origin = std::env::var("PUBLIC_ORIGIN")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            std::env::var("RENDER_EXTERNAL_URL")
                .ok()
                .filter(|s| !s.trim().is_empty())
        })
        .or_else(|| {
            std::env::var("RAILWAY_PUBLIC_DOMAIN")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .map(|d| format!("https://{}", d.trim()))
        })
        .or_else(|| {
            std::env::var("FLY_APP_NAME")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .map(|app| format!("https://{}.fly.dev", app.trim()))
        })
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty());

    let mut allowed_hosts = HashSet::from([
        format!("localhost:{}", port),
        format!("127.0.0.1:{}", port),
        "localhost".into(),
        "127.0.0.1".into(),
    ]);
    let mut allowed_origins = HashSet::from([
        format!("http://localhost:{}", port),
        format!("http://127.0.0.1:{}", port),
    ]);
    let mut is_https = false;
    let mut bind_host = [127, 0, 0, 1];

    if let Some(orig) = &public_origin {
        let Ok(parsed) = reqwest::Url::parse(orig) else {
            eprintln!("설정 오류: PUBLIC_ORIGIN 은 https://forgi.nators.app 형식이어야 합니다.");
            std::process::exit(1);
        };
        is_https = parsed.scheme() == "https";
        bind_host = [0, 0, 0, 0];
        if let Some(h) = parsed.host_str() {
            match parsed.port() {
                Some(p) => {
                    allowed_hosts.insert(format!("{}:{}", h, p));
                }
                None => {
                    allowed_hosts.insert(h.to_string());
                }
            }
        }
        allowed_origins.insert(orig.clone());
    }

    let secret = load_or_generate_secret();
    let data_dir = std::env::var("DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("./data"));

    let store = AppStore::new(sb_url, sb_anon, secret, data_dir).await;
    let state = ServerState {
        store,
        is_https,
        allowed_hosts: Arc::new(allowed_hosts),
        allowed_origins: Arc::new(allowed_origins),
    };

    let app = build_router(state);
    let addr = SocketAddr::from((bind_host, port));
    println!(
        "Forginator 폐쇄형 기획 저장소 서버 가동: {}",
        public_origin.unwrap_or_else(|| format!("http://localhost:{}", port))
    );
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("포트 바인딩 실패");
    axum::serve(listener, app).await.expect("서버 실행 오류");
}

fn load_or_generate_secret() -> Vec<u8> {
    if let Ok(s) = std::env::var("MCP_TUNNEL_SECRET") {
        let t = s.trim();
        if t.len() >= 16 {
            return t.as_bytes().to_vec();
        }
    }
    let mut rnd = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut rnd);
    rnd.to_vec()
}

/// 외부 스캐너·해커가 URL 조작으로 `.env`, 바이너리, 내부 데이터 파일, 소스 파일을
/// 내려받으려 시도할 때 인증 전 단계에서 즉시 403으로 원천 차단합니다.
pub fn is_blocked_probe_path(path: &str, query: Option<&str>) -> bool {
    let lower = path.to_ascii_lowercase();
    let q_lower = query.unwrap_or("").to_ascii_lowercase();

    if lower.contains("..")
        || lower.contains('\\')
        || lower.contains("%2e")
        || lower.contains("%2f")
        || lower.contains("%5c")
        || lower.contains('\0')
        || q_lower.contains("..")
        || q_lower.contains("%2e")
    {
        return true;
    }

    for seg in lower.split('/') {
        if seg.starts_with('.') && seg.len() > 1 {
            return true;
        }
    }

    const BLOCKED_PREFIXES: &[&str] = &[
        "/data",
        "/vault",
        "/accounts",
        "/users",
        "/aws",
        "/supabase",
        "/backup",
        "/dump",
        "/security",
        "/etc",
        "/proc",
        "/var",
        "/opt",
        "/target",
        "/crates",
        "/src",
        "/cargo",
        "/dockerfile",
    ];
    for pref in BLOCKED_PREFIXES {
        if lower == *pref || lower.starts_with(&format!("{}/", pref)) {
            return true;
        }
    }

    const BLOCKED_EXTS: &[&str] = &[
        ".env", ".exe", ".bin", ".sh", ".toml", ".lock", ".rs", ".key", ".pem", ".db", ".sqlite",
        ".sqlite3", ".sql", ".bak", ".tar", ".zip", ".gz", ".json",
    ];
    if !lower.starts_with("/api/") {
        for ext in BLOCKED_EXTS {
            if lower.ends_with(ext) {
                return true;
            }
        }
    }

    false
}

pub fn build_router(state: ServerState) -> Router {
    let protected = Router::new()
        .route("/", get(index_page))
        .route("/assets/ui.css", get(asset_css))
        .route("/assets/wasm-boot.js", get(asset_js))
        .route("/assets/spec_wasm.wasm", get(asset_wasm))
        .route("/assets/forge-hero.jpg", get(asset_hero))
        .route("/api/auth/gate", get(api_auth_gate))
        .route("/api/auth/login", post(api_login))
        .route("/api/auth/signup", post(api_signup))
        .route("/api/auth/logout", post(api_logout))
        .route("/api/auth/me", get(api_me))
        .route("/api/templates", get(api_templates))
        .route("/api/packages", get(api_get_packages).post(api_install_package))
        .route("/api/brain/catalog", get(api_brain_catalog))
        .route("/api/brain/keys", get(api_get_brain_keys).post(api_set_brain_key))
        .route(
            "/api/brain/keys/:provider",
            patch(api_toggle_brain_key).delete(api_delete_brain_key),
        )
        .route("/api/security/status", get(api_security_status))
        .route("/api/security/purge-ram", post(api_security_purge_ram))
        .route("/api/security/lockdown", post(api_security_lockdown))
        .route("/api/security/unban-ips", post(api_security_unban_ips))
        .route("/api/security/shred-keys", post(api_security_shred_keys))
        .route("/api/team/members", get(api_list_team_members).post(api_add_team_member))
        .route("/api/team/members/:email", delete(api_remove_team_member))
        .route("/api/workspace", get(api_workspace))
        .route("/api/authoring/state", get(api_authoring_state))
        .route("/api/projects", post(api_create_project))
        .route("/api/requests/new-note", post(api_new_request_note))
        .route("/api/requests/draft", post(api_save_request_draft))
        .route("/api/requests/execute", post(api_execute_request))
        .route("/api/requests/:code/export", get(api_export_request_sheet))
        .route("/api/memory/search", get(api_memory_search))
        .route("/api/prd/import", post(api_prd_import))
        .route("/api/docs/:id", delete(api_delete_doc))
        .route("/api/docs/:id/export", get(api_export_doc))
        .route("/api/todos", post(api_add_todo))
        .route("/api/todos/:id", patch(api_patch_todo).delete(api_delete_todo))
        .route("/api/ox/decide", post(api_ox_decide))
        .route("/api/ai/review/:doc_id", post(api_ai_review))
        .route("/api/jobs/enqueue/:doc_id", post(api_enqueue_job))
        .route("/api/jobs/poll", get(api_poll_job))
        .route("/api/jobs/:job_id/complete", post(api_complete_job))
        .route("/api/mcp/status", get(api_mcp_status))
        .route("/api/mcp/engine", post(api_set_mcp_engine))
        .route("/api/mcp/token", post(api_issue_mcp_token))
        .route("/api/mcp/revoke", post(api_revoke_mcp_tokens))
        .route("/mcp", post(api_mcp_endpoint))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            host_and_origin_guard,
        ));

    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .merge(protected)
        .with_state(state)
}

fn attach_security_headers(mut resp: Response, is_static_asset: bool) -> Response {
    let hdrs = resp.headers_mut();
    hdrs.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    hdrs.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    hdrs.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    hdrs.insert(
        "x-robots-tag",
        HeaderValue::from_static("noindex, nofollow, noarchive"),
    );
    if !is_static_asset {
        hdrs.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, no-store, no-cache, must-revalidate"),
        );
    }
    resp
}

async fn host_and_origin_guard(
    State(st): State<ServerState>,
    req: Request<Body>,
    next: Next,
) -> Response {
    let path = req.uri().path().to_string();
    let query = req.uri().query().map(|q| q.to_string());
    let (client_ip, _, _) = security_shield::extract_forensic_meta(req.headers());

    if st.store.security_vault.is_ip_banned(&client_ip).await {
        return attach_security_headers(
            (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "탈취·스캔 시도가 감지되어 차단된 접근 IP입니다." })),
            )
                .into_response(),
            false,
        );
    }

    if is_blocked_probe_path(&path, query.as_deref()) {
        st.store
            .security_vault
            .record_tier1_probe(
                req.headers(),
                req.method().as_str(),
                &path,
                "경로·DB 파일 탈취 시도",
            )
            .await;
        return attach_security_headers(
            (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "차단된 경로입니다. 인증되지 않은 파일 접근은 허용되지 않습니다." })),
            )
                .into_response(),
            false,
        );
    }

    let has_bearer = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| s.starts_with("Bearer agw_"));

    if let Some(host) = req.headers().get(header::HOST).and_then(|h| h.to_str().ok()) {
        if !st.allowed_hosts.contains(host) {
            return attach_security_headers(
                (StatusCode::FORBIDDEN, "Forbidden host").into_response(),
                false,
            );
        }
    }

    if req.method() != Method::GET && !has_bearer && path != "/mcp" {
        if let Some(orig) = req.headers().get(header::ORIGIN).and_then(|o| o.to_str().ok()) {
            if !st.allowed_origins.contains(orig) {
                return attach_security_headers(
                    (StatusCode::FORBIDDEN, "Forbidden origin").into_response(),
                    false,
                );
            }
        }
    }

    let is_static = path.starts_with("/assets/");
    let resp = next.run(req).await;
    attach_security_headers(resp, is_static)
}

// ── Static Assets & SSR ───────────────────────────────────────
async fn index_page() -> Html<&'static str> {
    Html(ui::render_index_html())
}

async fn asset_css() -> Response {
    ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], ui::UI_CSS).into_response()
}

async fn asset_js() -> Response {
    (
        [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
        ui::WASM_BOOT_JS,
    )
        .into_response()
}

async fn asset_wasm() -> Response {
    (
        [(header::CONTENT_TYPE, "application/wasm")],
        ui::SPEC_WASM_BYTES,
    )
        .into_response()
}

async fn asset_hero() -> Response {
    (
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        ui::FORGE_HERO_JPG,
    )
        .into_response()
}

// ── Auth Helpers ──────────────────────────────────────────────
async fn extract_auth(st: &ServerState, headers: &HeaderMap) -> Result<AuthContext, Response> {
    if let Some(auth_hdr) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(tok) = auth_hdr.strip_prefix("Bearer ") {
            return st
                .store
                .verify_auth_token(tok.trim())
                .await
                .map_err(|msg| json_err(StatusCode::UNAUTHORIZED, &msg));
        }
    }
    if let Some(cookie_hdr) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) {
        for part in cookie_hdr.split(';') {
            let trimmed = part.trim();
            if let Some(val) = trimmed.strip_prefix(&format!("{}=", SESSION_COOKIE_NAME)) {
                return st
                    .store
                    .verify_auth_token(val)
                    .await
                    .map_err(|msg| json_err(StatusCode::UNAUTHORIZED, &msg));
            }
        }
    }
    Err(json_err(
        StatusCode::UNAUTHORIZED,
        "인증이 필요합니다. 로그인하지 않은 요청으로는 기획서 자료를 조회하거나 내려받을 수 없습니다.",
    ))
}

async fn require_owner(
    st: &ServerState,
    headers: &HeaderMap,
    method: &str,
    path: &str,
) -> Result<AuthContext, Response> {
    let auth = extract_auth(st, headers).await?;
    if !auth.is_owner() {
        st.store
            .security_vault
            .record_tier2_privilege_breach(
                headers,
                method,
                path,
                Some(&auth.email),
                &format!(
                    "비오너 계정({})의 금고·보안 전용 API 접근 시도로 원격 금고 자동 폐쇄",
                    auth.email
                ),
            )
            .await;
        return Err(json_err(
            StatusCode::FORBIDDEN,
            "오너 전용 보안 영역입니다. 팀원 계정은 API 키 금고나 일괄 차단 기능에 접근할 수 없습니다.",
        ));
    }
    Ok(auth)
}

fn client_rate_key(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .unwrap_or("local")
        .trim()
        .to_string()
}

fn build_set_cookie(token: &str, is_https: bool, max_age_secs: i64) -> String {
    let secure = if is_https { "; Secure" } else { "" };
    format!(
        "{}={}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}{}",
        SESSION_COOKIE_NAME, token, max_age_secs, secure
    )
}

fn json_err(code: StatusCode, msg: &str) -> Response {
    (code, Json(json!({ "error": msg }))).into_response()
}

// ── Auth Routes ───────────────────────────────────────────────
async fn api_auth_gate(State(st): State<ServerState>) -> Response {
    let gate = st.store.auth_gate_status().await;
    Json(gate).into_response()
}

#[derive(Deserialize)]
struct AuthReq {
    email: String,
    password: String,
}

async fn api_login(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Json(req): Json<AuthReq>,
) -> Response {
    let key = client_rate_key(&headers);
    match st.store.login(&req.email, &req.password, &key).await {
        Ok(sess) => {
            let gate = st.store.auth_gate_status().await;
            let cookie = build_set_cookie(&sess.session_cookie, st.is_https, 30 * 24 * 3600);
            (
                StatusCode::OK,
                [(header::SET_COOKIE, cookie)],
                Json(json!({
                    "uid": sess.uid,
                    "workspace_uid": sess.workspace_uid,
                    "email": sess.email,
                    "role": sess.role,
                    "auth_provider": sess.auth_provider,
                    "closed_vault_locked": gate.closed_vault_locked
                })),
            )
                .into_response()
        }
        Err(msg) => json_err(StatusCode::UNAUTHORIZED, &msg),
    }
}

async fn api_signup(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Json(req): Json<AuthReq>,
) -> Response {
    let gate = st.store.auth_gate_status().await;
    if !gate.signup_open {
        return json_err(
            StatusCode::FORBIDDEN,
            "폐쇄형 기획서 저장소입니다. 이미 오너 계정이 등록되어 외부 가입이 차단되어 있습니다.",
        );
    }
    let key = client_rate_key(&headers);
    match st.store.signup(&req.email, &req.password, &key).await {
        Ok((Some(sess), message)) => {
            let gate_after = st.store.auth_gate_status().await;
            let cookie = build_set_cookie(&sess.session_cookie, st.is_https, 30 * 24 * 3600);
            (
                StatusCode::CREATED,
                [(header::SET_COOKIE, cookie)],
                Json(json!({
                    "uid": sess.uid,
                    "workspace_uid": sess.workspace_uid,
                    "email": sess.email,
                    "role": sess.role,
                    "auth_provider": sess.auth_provider,
                    "closed_vault_locked": gate_after.closed_vault_locked,
                    "message": message
                })),
            )
                .into_response()
        }
        Ok((None, message)) => (StatusCode::ACCEPTED, Json(json!({ "message": message }))).into_response(),
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

async fn api_logout(State(st): State<ServerState>) -> Response {
    let clear = build_set_cookie("", st.is_https, 0);
    (StatusCode::NO_CONTENT, [(header::SET_COOKIE, clear)]).into_response()
}

async fn api_me(State(st): State<ServerState>, headers: HeaderMap) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let provider = if st.store.is_supabase_auth_shield() {
        "supabase-auth-shield"
    } else {
        "pure-rust-pbkdf2"
    };
    let gate = st.store.auth_gate_status().await;
    Json(json!({
        "uid": auth.caller_uid,
        "workspace_uid": auth.workspace_uid,
        "email": auth.email,
        "role": auth.role,
        "auth_provider": provider,
        "closed_vault_locked": gate.closed_vault_locked
    }))
    .into_response()
}

// ── Packages, Brain Catalog, Hot-Swappable Keys & Team Routes ──
async fn api_templates(State(st): State<ServerState>, headers: HeaderMap) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let packages = st.store.list_packages(&auth.workspace_uid).await;
    Json(json!({
        "packages": packages,
        "templates": all_templates(),
        "asset_presets": orthogonal_tile_presets(),
        "sample_package_json": sample_custom_package_json()
    }))
    .into_response()
}

async fn api_get_packages(State(st): State<ServerState>, headers: HeaderMap) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let packages = st.store.list_packages(&auth.workspace_uid).await;
    Json(json!({
        "packages": packages,
        "sample_package_json": sample_custom_package_json()
    }))
    .into_response()
}

async fn api_install_package(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Json(raw_pkg): Json<SpecPackage>,
) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st
        .store
        .install_custom_package(&auth.workspace_uid, raw_pkg)
        .await
    {
        Ok(pkg) => (StatusCode::CREATED, Json(pkg)).into_response(),
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

#[derive(Deserialize, Default)]
struct CatalogQuery {
    refresh: Option<String>,
}

async fn api_brain_catalog(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Query(q): Query<CatalogQuery>,
) -> Response {
    if let Err(r) = extract_auth(&st, &headers).await {
        return r;
    }
    let force = q
        .refresh
        .as_deref()
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
    let cat =
        brain_catalog_status_live(&st.store.http, &st.store.security_vault, force).await;
    Json(cat).into_response()
}

// ── Owner-Only Remote Encrypted Key Vault & Intrusion Shield Routes ──
async fn api_get_brain_keys(State(st): State<ServerState>, headers: HeaderMap) -> Response {
    if let Err(r) = require_owner(&st, &headers, "GET", "/api/brain/keys").await {
        return r;
    }
    Json(st.store.security_vault.owner_vault_status().await).into_response()
}

#[derive(Deserialize)]
struct SetBrainKeyReq {
    provider: String,
    api_key: String,
}

async fn api_set_brain_key(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Json(req): Json<SetBrainKeyReq>,
) -> Response {
    if let Err(r) = require_owner(&st, &headers, "POST", "/api/brain/keys").await {
        return r;
    }
    match st
        .store
        .security_vault
        .owner_save_api_key(&req.provider, &req.api_key)
        .await
    {
        Ok(status) => {
            invalidate_brain_catalog_cache().await;
            Json(status).into_response()
        }
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

#[derive(Deserialize)]
struct ToggleBrainKeyReq {
    enabled: bool,
}

async fn api_toggle_brain_key(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Path(provider): Path<String>,
    Json(req): Json<ToggleBrainKeyReq>,
) -> Response {
    if let Err(r) =
        require_owner(&st, &headers, "PATCH", &format!("/api/brain/keys/{}", provider)).await
    {
        return r;
    }
    match st
        .store
        .security_vault
        .owner_set_key_enabled(&provider, req.enabled)
        .await
    {
        Ok(status) => {
            invalidate_brain_catalog_cache().await;
            Json(status).into_response()
        }
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

async fn api_delete_brain_key(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Path(provider): Path<String>,
) -> Response {
    if let Err(r) =
        require_owner(&st, &headers, "DELETE", &format!("/api/brain/keys/{}", provider)).await
    {
        return r;
    }
    match st
        .store
        .security_vault
        .owner_delete_api_key(&provider)
        .await
    {
        Ok(status) => {
            invalidate_brain_catalog_cache().await;
            Json(status).into_response()
        }
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

async fn api_security_status(State(st): State<ServerState>, headers: HeaderMap) -> Response {
    if let Err(r) = require_owner(&st, &headers, "GET", "/api/security/status").await {
        return r;
    }
    Json(st.store.security_vault.owner_security_status().await).into_response()
}

async fn api_security_purge_ram(State(st): State<ServerState>, headers: HeaderMap) -> Response {
    if let Err(r) = require_owner(&st, &headers, "POST", "/api/security/purge-ram").await {
        return r;
    }
    st.store.security_vault.purge_backend_ram().await;
    Json(st.store.security_vault.owner_security_status().await).into_response()
}

#[derive(Deserialize)]
struct LockdownReq {
    engage: bool,
}

async fn api_security_lockdown(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Json(req): Json<LockdownReq>,
) -> Response {
    if let Err(r) = require_owner(&st, &headers, "POST", "/api/security/lockdown").await {
        return r;
    }
    match st.store.security_vault.owner_set_lockdown(req.engage).await {
        Ok(status) => {
            invalidate_brain_catalog_cache().await;
            Json(status).into_response()
        }
        Err(msg) => json_err(StatusCode::INTERNAL_SERVER_ERROR, &msg),
    }
}

async fn api_security_unban_ips(State(st): State<ServerState>, headers: HeaderMap) -> Response {
    if let Err(r) = require_owner(&st, &headers, "POST", "/api/security/unban-ips").await {
        return r;
    }
    match st.store.security_vault.owner_unban_all_ips().await {
        Ok(status) => Json(status).into_response(),
        Err(msg) => json_err(StatusCode::INTERNAL_SERVER_ERROR, &msg),
    }
}

async fn api_security_shred_keys(State(st): State<ServerState>, headers: HeaderMap) -> Response {
    let auth = match require_owner(&st, &headers, "POST", "/api/security/shred-keys").await {
        Ok(a) => a,
        Err(r) => return r,
    };
    let vault_res = st.store.security_vault.owner_emergency_shred_all_keys().await;
    let next_gen = st
        .store
        .revoke_all_mcp_tokens(&auth.workspace_uid)
        .await
        .unwrap_or(1);
    invalidate_brain_catalog_cache().await;
    match vault_res {
        Ok(()) => Json(json!({
            "status": "shredded",
            "key_generation": next_gen,
            "vault": st.store.security_vault.owner_vault_status().await,
            "security": st.store.security_vault.owner_security_status().await
        }))
        .into_response(),
        Err(msg) => json_err(StatusCode::BAD_GATEWAY, &msg),
    }
}

async fn api_list_team_members(State(st): State<ServerState>, headers: HeaderMap) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let members = st.store.list_team_members(&auth).await;
    Json(json!({
        "is_owner": auth.is_owner(),
        "members": members
    }))
    .into_response()
}

async fn api_add_team_member(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Json(req): Json<AuthReq>,
) -> Response {
    let auth = match require_owner(&st, &headers, "POST", "/api/team/members").await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st
        .store
        .add_team_member(&auth, &req.email, &req.password)
        .await
    {
        Ok(member) => (StatusCode::CREATED, Json(member)).into_response(),
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

async fn api_remove_team_member(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Path(email): Path<String>,
) -> Response {
    let auth = match require_owner(
        &st,
        &headers,
        "DELETE",
        &format!("/api/team/members/{}", email),
    )
    .await
    {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.store.remove_team_member(&auth, &email).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

async fn api_workspace(State(st): State<ServerState>, headers: HeaderMap) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.store.list_docs_and_todos(&auth.workspace_uid).await {
        Ok((docs, todos)) => {
            let (all, none, by_doc) = compute_doc_counts(&docs, &todos);
            let enriched_docs = docs
                .into_iter()
                .map(|d| {
                    let counts = by_doc.get(&d.id).cloned().unwrap_or_default();
                    let (clean_md, ox_list) = extract_ox_proposals(&d.source_md);
                    let ox_json = ox_list
                        .into_iter()
                        .map(|p| {
                            let s = p.summary();
                            json!({
                                "proposal_id": p.proposal_id,
                                "doc_id": p.doc_id,
                                "doc_title": p.doc_title,
                                "agent_name": p.agent_name,
                                "created_at": p.created_at,
                                "summary": s,
                                "items": p.items
                            })
                        })
                        .collect::<Vec<_>>();
                    json!({
                        "id": d.id,
                        "package_id": d.package_id,
                        "project_ab": d.project_ab,
                        "template_cd": d.template_cd,
                        "version_label": d.version_label,
                        "title": d.title,
                        "file_name": d.file_name,
                        "updated_at": d.updated_at,
                        "clean_md": clean_md,
                        "counts": counts,
                        "ox_proposals": ox_json
                    })
                })
                .collect::<Vec<_>>();
            let authoring = st
                .store
                .get_authoring_workspace(&auth.workspace_uid)
                .await
                .ok();
            Json(json!({
                "summary": all,
                "unassigned": none,
                "docs": enriched_docs,
                "todos": todos,
                "jobs": st.store.list_cli_jobs(&auth.workspace_uid).await,
                "authoring": authoring
            }))
            .into_response()
        }
        Err(msg) => json_err(StatusCode::INTERNAL_SERVER_ERROR, &msg),
    }
}

async fn api_authoring_state(State(st): State<ServerState>, headers: HeaderMap) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.store.get_authoring_workspace(&auth.workspace_uid).await {
        Ok(ws) => Json(ws).into_response(),
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

#[derive(Deserialize)]
struct CreateProjectReq {
    title: String,
    #[serde(default)]
    package_id: String,
}

async fn api_create_project(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Json(req): Json<CreateProjectReq>,
) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st
        .store
        .create_project(&auth.workspace_uid, &req.title, &req.package_id)
        .await
    {
        Ok((project, request_sheet)) => (
            StatusCode::CREATED,
            Json(json!({
                "project": project,
                "request_sheet": request_sheet
            })),
        )
            .into_response(),
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

#[derive(Deserialize)]
struct NewRequestNoteReq {
    project_ab: String,
    #[serde(default)]
    template_cd: String,
}

async fn api_new_request_note(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Json(req): Json<NewRequestNoteReq>,
) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st
        .store
        .add_new_request_note(&auth.workspace_uid, &req.project_ab, &req.template_cd)
        .await
    {
        Ok(sheet) => (StatusCode::CREATED, Json(sheet)).into_response(),
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

async fn api_save_request_draft(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Json(req): Json<SaveRequestDraftInput>,
) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.store.save_request_draft(&auth.workspace_uid, req).await {
        Ok((project, request_sheet)) => Json(json!({
            "project": project,
            "request_sheet": request_sheet
        }))
        .into_response(),
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

async fn api_execute_request(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Json(req): Json<ExecuteRequestInput>,
) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st
        .store
        .execute_request_sheet(&auth.workspace_uid, req)
        .await
    {
        Ok(outcome) => Json(outcome).into_response(),
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

async fn api_export_request_sheet(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Path(code): Path<String>,
) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => {
            st.store
                .security_vault
                .record_tier1_probe(
                    &headers,
                    "GET",
                    &format!("/api/requests/{}/export", code),
                    "비인증 요청서 내려받기 시도",
                )
                .await;
            return r;
        }
    };
    match st
        .store
        .open_request_sheet_markdown(&auth.workspace_uid, &code)
        .await
    {
        Ok((sheet, md)) => {
            let safe = sheet
                .file_name
                .replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "_");
            (
                [
                    (
                        header::CONTENT_TYPE,
                        "text/markdown; charset=utf-8".to_string(),
                    ),
                    (
                        header::CONTENT_DISPOSITION,
                        format!("attachment; filename=\"{}\"", safe),
                    ),
                ],
                md,
            )
                .into_response()
        }
        Err(msg) => json_err(StatusCode::NOT_FOUND, &msg),
    }
}

#[derive(Deserialize, Default)]
struct MemorySearchQuery {
    q: Option<String>,
    project_ab: Option<String>,
    rounds: Option<usize>,
    budget: Option<usize>,
}

async fn api_memory_search(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Query(params): Query<MemorySearchQuery>,
) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let q = params.q.unwrap_or_default();
    let rounds = params.rounds.unwrap_or(3).clamp(1, 3);
    let budget = params.budget.unwrap_or(10_000).clamp(1_500, 30_000);
    match st
        .store
        .search_memory_vault(
            &auth.workspace_uid,
            &q,
            params.project_ab.as_deref(),
            rounds,
            budget,
        )
        .await
    {
        Ok(rep) => Json(rep).into_response(),
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

#[derive(Deserialize)]
struct ImportReq {
    text: String,
    file_name: Option<String>,
    package_id: Option<String>,
}

async fn api_prd_import(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Json(req): Json<ImportReq>,
) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if req.text.trim().is_empty() {
        return json_err(StatusCode::BAD_REQUEST, "기획 문서 본문이 비어 있습니다.");
    }
    match st
        .store
        .upsert_prd_markdown_with_package(
            &auth.workspace_uid,
            req.file_name,
            &req.text,
            req.package_id,
        )
        .await
    {
        Ok((doc, added, updated)) => Json(json!({
            "doc_id": doc.id,
            "package_id": doc.package_id,
            "title": doc.title,
            "added": added,
            "updated": updated
        }))
        .into_response(),
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

async fn api_delete_doc(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.store.delete_doc(&auth.workspace_uid, id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(msg) => json_err(StatusCode::NOT_FOUND, &msg),
    }
}

async fn api_export_doc(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => {
            st.store
                .security_vault
                .record_tier1_probe(
                    &headers,
                    "GET",
                    &format!("/api/docs/{}/export", id),
                    "비인증 문서 내려받기 시도",
                )
                .await;
            return r;
        }
    };
    match st.store.export_doc_markdown(&auth.workspace_uid, id).await {
        Ok((title, md)) => {
            let safe = title.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "_");
            (
                [
                    (header::CONTENT_TYPE, "text/markdown; charset=utf-8".to_string()),
                    (
                        header::CONTENT_DISPOSITION,
                        format!("attachment; filename=\"{}.md\"", safe),
                    ),
                ],
                md,
            )
                .into_response()
        }
        Err(msg) => json_err(StatusCode::NOT_FOUND, &msg),
    }
}

#[derive(Deserialize)]
struct AddTodoReq {
    doc_id: Option<i64>,
    title: String,
    due_date: Option<String>,
    kind: Option<String>,
}

async fn api_add_todo(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Json(req): Json<AddTodoReq>,
) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st
        .store
        .add_todo(
            &auth.workspace_uid,
            req.doc_id,
            &req.title,
            req.due_date,
            req.kind.as_deref(),
        )
        .await
    {
        Ok(rec) => (StatusCode::CREATED, Json(rec)).into_response(),
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

#[derive(Deserialize)]
struct PatchTodoReq {
    is_done: Option<bool>,
    note: Option<String>,
}

async fn api_patch_todo(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<PatchTodoReq>,
) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st
        .store
        .patch_todo(&auth.workspace_uid, id, req.is_done, req.note)
        .await
    {
        Ok(rec) => Json(rec).into_response(),
        Err(msg) => json_err(StatusCode::NOT_FOUND, &msg),
    }
}

async fn api_delete_todo(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.store.delete_todo(&auth.workspace_uid, id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(msg) => json_err(StatusCode::NOT_FOUND, &msg),
    }
}

// ── OX Pre-Git Approval & Dual Brain (Gemini / Claude CLI·API) ──
#[derive(Deserialize)]
struct OxDecideReq {
    doc_id: i64,
    proposal_id: String,
    item_id: String,
    decision: String,
    author_note: Option<String>,
}

async fn api_ox_decide(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Json(req): Json<OxDecideReq>,
) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let dec = match req.decision.as_str() {
        "approved" | "O" | "o" => OxDecision::Approved,
        "rejected" | "X" | "x" => OxDecision::Rejected,
        _ => OxDecision::Pending,
    };
    match st
        .store
        .decide_ox_item(
            &auth.workspace_uid,
            req.doc_id,
            &req.proposal_id,
            &req.item_id,
            dec,
            req.author_note,
            true,
        )
        .await
    {
        Ok(prop) => Json(prop).into_response(),
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

async fn api_ai_review(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Path(doc_id): Path<i64>,
    maybe_profile: Option<Json<BrainProfileReq>>,
) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let packet = match st
        .store
        .build_doc_ontology_packet(&auth.workspace_uid, doc_id)
        .await
    {
        Ok(p) => p,
        Err(msg) => return json_err(StatusCode::NOT_FOUND, &msg),
    };

    let profile = maybe_profile.map(|Json(p)| p).unwrap_or_default();
    let prop_id = format!("ox-{}", Utc::now().timestamp_millis());
    let now = Utc::now().to_rfc3339();
    let proposal = {
        // 단 1회 검토 호출 동안만 스택에 복호화된 JIT 열쇠를 빌리고 블록 종료 즉시 0x00 소거합니다.
        let jit_keys = st.store.security_vault.checkout_jit_keys_for_review().await;
        run_ontology_review(&st.store.http, &jit_keys, &packet, &prop_id, &now, &profile).await
    };
    match st
        .store
        .save_ox_proposal(&auth.workspace_uid, proposal)
        .await
    {
        Ok(saved) => Json(saved).into_response(),
        Err(msg) => json_err(StatusCode::INTERNAL_SERVER_ERROR, &msg),
    }
}

// ── Outbound Local PC CLI Job Queue Routes ────────────────────
async fn api_enqueue_job(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Path(doc_id): Path<i64>,
    maybe_profile: Option<Json<BrainProfileReq>>,
) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let profile = maybe_profile.map(|Json(p)| p).unwrap_or_default();
    match st
        .store
        .enqueue_cli_job(&auth.workspace_uid, doc_id, profile)
        .await
    {
        Ok(job) => (StatusCode::CREATED, Json(job)).into_response(),
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

async fn api_poll_job(State(st): State<ServerState>, headers: HeaderMap) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.store.poll_next_cli_job(&auth.workspace_uid).await {
        Some(job) => Json(json!({ "job": job })).into_response(),
        None => Json(json!({ "job": Value::Null })).into_response(),
    }
}

#[derive(Deserialize)]
struct CompleteJobReq {
    raw_output: Option<String>,
    agent_name: Option<String>,
    error: Option<String>,
}

async fn api_complete_job(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Path(job_id): Path<String>,
    Json(req): Json<CompleteJobReq>,
) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let jobs = st.store.list_cli_jobs(&auth.workspace_uid).await;
    let Some(target) = jobs.into_iter().find(|j| j.job_id == job_id) else {
        return json_err(StatusCode::NOT_FOUND, "해당 작업 ID를 찾을 수 없습니다.");
    };

    let proposal = if let Some(out) = &req.raw_output {
        if let Some(items) = parse_ai_json_output(out) {
            Some(OxProposal {
                proposal_id: format!("ox-cli-{}", Utc::now().timestamp_millis()),
                doc_id: target.doc_id,
                doc_title: target.doc_title.clone(),
                agent_name: req.agent_name.unwrap_or_else(|| "내 PC CLI 워커".into()),
                created_at: Utc::now().to_rfc3339(),
                proposed_full_md: None,
                items,
            })
        } else {
            Some(deterministic_ontology_review(
                &target.packet,
                &format!("ox-cli-{}", Utc::now().timestamp_millis()),
                &Utc::now().to_rfc3339(),
            ))
        }
    } else {
        None
    };

    match st
        .store
        .complete_cli_job(&auth.workspace_uid, &job_id, proposal, req.error)
        .await
    {
        Ok(done) => Json(done).into_response(),
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

// ── Unified Package MCP Engine & Remote Streamable HTTP Connector ──
async fn api_mcp_status(State(st): State<ServerState>, headers: HeaderMap) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    Json(st.store.get_mcp_status(&auth.workspace_uid).await).into_response()
}

#[derive(Deserialize)]
struct SetMcpEngineReq {
    package_id: String,
}

async fn api_set_mcp_engine(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Json(req): Json<SetMcpEngineReq>,
) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st
        .store
        .set_active_mcp_engine(&auth.workspace_uid, &req.package_id)
        .await
    {
        Ok(status) => Json(status).into_response(),
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

async fn api_issue_mcp_token(State(st): State<ServerState>, headers: HeaderMap) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.store.issue_mcp_tunnel_token(&auth).await {
        Ok((tok, gen)) => Json(json!({
            "token": tok,
            "key_generation": gen,
            "expires_in_days": 90
        }))
        .into_response(),
        Err(msg) => json_err(StatusCode::INTERNAL_SERVER_ERROR, &msg),
    }
}

async fn api_revoke_mcp_tokens(State(st): State<ServerState>, headers: HeaderMap) -> Response {
    let auth = match require_owner(&st, &headers, "POST", "/api/mcp/revoke").await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.store.revoke_all_mcp_tokens(&auth.workspace_uid).await {
        Ok(next_gen) => Json(json!({
            "status": "revoked",
            "key_generation": next_gen
        }))
        .into_response(),
        Err(msg) => json_err(StatusCode::INTERNAL_SERVER_ERROR, &msg),
    }
}

async fn api_mcp_endpoint(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Json(rpc): Json<JsonRpcRequest>,
) -> Response {
    let auth = match extract_auth(&st, &headers).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match handle_mcp_rpc(&st.store, &auth.workspace_uid, rpc).await {
        Some(resp) => Json(resp).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

// ── Subcommand 1: Outbound Local PC CLI Worker ────────────────
async fn run_local_worker_cli(args: &[String]) -> Result<(), String> {
    let server = flag_val(args, "--server").unwrap_or_else(|| "http://localhost:3000".into());
    let token = flag_val(args, "--token")
        .or_else(|| std::env::var("FORGINATOR_TOKEN").ok())
        .ok_or_else(|| "--token agw_... 또는 FORGINATOR_TOKEN 환경변수가 필요합니다.".to_string())?;
    let cli_override = flag_val(args, "--cli");
    let once = args.iter().any(|a| a == "--once");

    println!(
        "Forginator 로컬 PC CLI 워커 시작 (서버: {}, 실행기: {})",
        server,
        cli_override.as_deref().unwrap_or("웹 선택 프로필 자동 연동")
    );
    let client = reqwest::Client::new();
    let poll_url = format!("{}/api/jobs/poll", server.trim_end_matches('/'));

    loop {
        let resp = client
            .get(&poll_url)
            .bearer_auth(&token)
            .send()
            .await
            .map_err(|e| format!("서버 폴링 실패: {}", e))?;
        if resp.status().is_success() {
            let val: Value = resp.json().await.unwrap_or_default();
            if !val["job"].is_null() {
                let job_id = val["job"]["job_id"].as_str().unwrap_or("").to_string();
                let doc_title = val["job"]["doc_title"].as_str().unwrap_or("");
                let prompt = val["job"]["packet"]["compiled_system_prompt"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                let req_prof: BrainProfileReq =
                    serde_json::from_value(val["job"]["brain_profile"].clone()).unwrap_or_default();
                let sanitized = SanitizedBrainProfile::from_req(&req_prof);
                let effective_cli = cli_override
                    .clone()
                    .unwrap_or_else(|| sanitized.local_worker_cli_command());

                println!(
                    "작업 수신: {} ({}) · 실행: {}",
                    job_id, doc_title, effective_cli
                );

                let cli_out = invoke_local_cli_process(&effective_cli, &prompt).await;
                let complete_url = format!(
                    "{}/api/jobs/{}/complete",
                    server.trim_end_matches('/'),
                    job_id
                );
                let payload = match cli_out {
                    Ok(stdout) => json!({
                        "raw_output": stdout,
                        "agent_name": format!("{} (내 PC 워커)", sanitized.summary_badge())
                    }),
                    Err(err) => json!({ "error": err }),
                };
                let _ = client
                    .post(&complete_url)
                    .bearer_auth(&token)
                    .json(&payload)
                    .send()
                    .await;
                println!("작업 완료 회송됨: {}", job_id);
            }
        }
        if once {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    }
    Ok(())
}

async fn invoke_local_cli_process(cli_cmd: &str, prompt: &str) -> Result<String, String> {
    let parts: Vec<&str> = cli_cmd.split_whitespace().collect();
    let Some((bin, rest)) = parts.split_first() else {
        return Err("빈 CLI 명령입니다.".into());
    };
    let mut child = tokio::process::Command::new(bin)
        .args(rest)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("로컬 CLI 실행 실패 ({}): {}", bin, e))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(prompt.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().await.map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

// ── Subcommand 2: Local stdio -> Remote HTTP MCP Bridge ───────
async fn run_mcp_stdio_bridge(args: &[String]) -> Result<(), String> {
    let server = flag_val(args, "--server").unwrap_or_else(|| "http://localhost:3000".into());
    let token = flag_val(args, "--token")
        .or_else(|| std::env::var("FORGINATOR_TOKEN").ok())
        .ok_or_else(|| "--token agw_... 또는 FORGINATOR_TOKEN 이 필요합니다.".to_string())?;
    let endpoint = format!("{}/mcp", server.trim_end_matches('/'));
    let client = reqwest::Client::new();

    let stdin = BufReader::new(tokio::io::stdin());
    let mut lines = stdin.lines();
    let mut stdout = tokio::io::stdout();

    while let Ok(Some(line)) = lines.next_line().await {
        if line.trim().is_empty() {
            continue;
        }
        let resp = client
            .post(&endpoint)
            .bearer_auth(&token)
            .header("Content-Type", "application/json")
            .body(line)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if resp.status() == StatusCode::ACCEPTED {
            continue;
        }
        let text = resp.text().await.map_err(|e| e.to_string())?;
        if !text.trim().is_empty() {
            stdout
                .write_all(text.trim().as_bytes())
                .await
                .map_err(|e| e.to_string())?;
            stdout.write_all(b"\n").await.map_err(|e| e.to_string())?;
            stdout.flush().await.map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn flag_val(args: &[String], name: &str) -> Option<String> {
    args.windows(2)
        .find(|w| w[0] == name)
        .map(|w| w[1].clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_brain::is_safe_model_identifier;

    #[tokio::test]
    async fn closed_vault_blocks_unauthenticated_probes_and_second_signup() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "forginator_closed_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(1)
        ));
        let secret = b"forginator-closed-vault-secret-32b!!".to_vec();
        let store = AppStore::new_with_policy(None, None, secret, tmp_dir.clone(), false).await;

        // 0) 초기 기동 시 데모 계정이 없고 첫 오너 등록만 열려 있는지 확인
        let gate0 = store.auth_gate_status().await;
        assert!(gate0.setup_required);
        assert!(gate0.signup_open);

        // 1) 첫 오너 계정 등록 직후 외부 회원가입이 즉시 잠기는지 확인
        let (_, _) = store
            .signup("owner@forgi.private", "ownerStrongPass123", "ip-owner")
            .await
            .unwrap();
        let gate1 = store.auth_gate_status().await;
        assert!(!gate1.setup_required);
        assert!(!gate1.signup_open);
        assert!(gate1.closed_vault_locked);

        // 제3자 침입 가입 시도는 거절되어야 함
        assert!(store
            .signup("intruder@evil.test", "intruderPass123", "ip-evil")
            .await
            .is_err());

        // 2) 실제 TCP HTTP 서버 기동 후 경로 스캐닝 및 비인증 다운로드 원천 차단 검증
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let host_with_port = format!("127.0.0.1:{}", addr.port());
        let origin = format!("http://{}", host_with_port);

        let state = ServerState {
            store,
            is_https: false,
            allowed_hosts: Arc::new(HashSet::from([host_with_port, "127.0.0.1".into()])),
            allowed_origins: Arc::new(HashSet::from([origin.clone()])),
        };
        let app = build_router(state);
        let srv = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let client = reqwest::Client::new();
        for probe in [
            "/.env",
            "/.env.production",
            "/.git/config",
            "/data/accounts.json",
            "/vault/secret.json",
            "/forginator.exe",
            "/Cargo.toml",
            "/..%2f.env",
        ] {
            let res = client
                .get(format!("{}{}", origin, probe))
                .send()
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::FORBIDDEN, "probe {} must be 403", probe);
        }

        for protected_api in [
            "/api/workspace",
            "/api/docs/1/export",
            "/api/packages",
            "/api/brain/catalog",
        ] {
            let res = client
                .get(format!("{}{}", origin, protected_api))
                .send()
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::UNAUTHORIZED, "api {} must be 401", protected_api);
        }

        // 비인가 제3자 회원가입 POST 요청도 403 차단 확인
        let intruder_res = client
            .post(format!("{}/api/auth/signup", origin))
            .header("Origin", &origin)
            .json(&json!({ "email": "hacker@evil.test", "password": "hackerpassword1" }))
            .send()
            .await
            .unwrap();
        assert_eq!(intruder_res.status(), StatusCode::FORBIDDEN);

        srv.abort();
        let _ = tokio::fs::remove_dir_all(&tmp_dir).await;
    }

    #[tokio::test]
    async fn end_to_end_auth_isolation_packages_brain_ox_and_mcp_work() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "forginator_test_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(2)
        ));
        let secret = b"forginator-unit-test-secret-key-32bytes!".to_vec();
        let store =
            AppStore::new_with_policy(None, None, secret.clone(), tmp_dir.clone(), true).await;

        // 1) 계정 A와 계정 B 물리적 격리 확인
        let (_, _) = store
            .signup("alice@forgi.test", "alicepass123", "ip-1")
            .await
            .unwrap();
        let alice = store
            .login("alice@forgi.test", "alicepass123", "ip-1")
            .await
            .unwrap();
        let (_, _) = store
            .signup("bob@forgi.test", "bobpassword123", "ip-2")
            .await
            .unwrap();
        let bob = store
            .login("bob@forgi.test", "bobpassword123", "ip-2")
            .await
            .unwrap();

        // 2) 범용 기획 패키지(게임 / 웹·앱 서비스 / 일반 사업) 및 커스텀 JSON 패키지 설치 확인
        let default_pkgs = store.list_packages(&alice.uid).await;
        assert_eq!(default_pkgs.len(), 3);

        let custom_pkg: SpecPackage =
            serde_json::from_str(&sample_custom_package_json()).unwrap();
        let installed = store
            .install_custom_package(&alice.uid, custom_pkg)
            .await
            .unwrap();
        assert_eq!(installed.id, "content-series-pack");
        assert_eq!(store.list_packages(&alice.uid).await.len(), 4);
        // 타 계정(bob)에는 영향 없음
        assert_eq!(store.list_packages(&bob.uid).await.len(), 3);

        let (alice_doc, added, _) = store
            .upsert_prd_markdown_with_package(
                &alice.uid,
                Some("alice_service_prd.md".into()),
                "# 앨리스 전용 웹 서비스 기획서\n\n## 확인할 것\n- [ ] UX-01 [P0] 375px 모바일 가로 넘침 0px 검증",
                Some("web-service".into()),
            )
            .await
            .unwrap();
        assert_eq!(added, 1);
        assert_eq!(alice_doc.package_id, "web-service");

        // 패키지별 온톨로지 기준표가 정확히 매핑되는지 확인
        let pkt = store
            .build_doc_ontology_packet(&alice.uid, alice_doc.id)
            .await
            .unwrap();
        assert_eq!(pkt.package_id, "web-service");
        assert!(pkt.compiled_system_prompt.contains("웹 · 앱 서비스 패키지"));

        // 3단 두뇌 프로필(Gemini 4 원소 세대 및 Claude 5.5 / Fable 5.2) 정규화 검증
        let gemini_neon = SanitizedBrainProfile::from_req(&BrainProfileReq {
            family: "gemini".into(),
            model: "gemini-4-neon".into(),
            effort: "extreme".into(),
        });
        assert_eq!(gemini_neon.api_model_id, "gemini-4-neon");
        assert_eq!(gemini_neon.agy_model_arg, "gemini-4-neon-xhigh");

        let gemini_argon = SanitizedBrainProfile::from_req(&BrainProfileReq {
            family: "gemini".into(),
            model: "gemini-4-argon".into(),
            effort: "high".into(),
        });
        assert_eq!(gemini_argon.api_model_id, "gemini-4-argon");

        let claude_fable = SanitizedBrainProfile::from_req(&BrainProfileReq {
            family: "claude".into(),
            model: "claude-fable-5-2".into(),
            effort: "extreme".into(),
        });
        assert_eq!(claude_fable.cli_model_arg, "fable");
        assert_eq!(claude_fable.cli_effort_arg, "xhigh");

        let claude_opus = SanitizedBrainProfile::from_req(&BrainProfileReq {
            family: "claude".into(),
            model: "claude-opus-5-5".into(),
            effort: "max".into(),
        });
        assert_eq!(claude_opus.cli_model_arg, "opus");
        assert_eq!(claude_opus.cli_effort_arg, "max");
        assert!(!is_safe_model_identifier("--evil-flag"));

        let (bob_docs, _) = store.list_docs_and_todos(&bob.uid).await.unwrap();
        assert!(!bob_docs.iter().any(|d| d.title.contains("앨리스 전용")));
        assert!(store.delete_doc(&bob.uid, alice_doc.id + 100).await.is_err());

        // 3) MCP JSON-RPC tools/list (11종 도구) 및 OX 부분 승인·최종 병합 검증
        let init_res = handle_mcp_rpc(
            &store,
            &alice.uid,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(1)),
                method: "tools/list".into(),
                params: json!({}),
            },
        )
        .await
        .unwrap();
        let tools_arr = init_res.result.unwrap()["tools"].as_array().unwrap().len();
        assert_eq!(tools_arr, 15);

        let prop_res = handle_mcp_rpc(
            &store,
            &alice.uid,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(2)),
                method: "tools/call".into(),
                params: json!({
                    "name": "spec_propose_ox_patch",
                    "arguments": {
                        "doc_id": alice_doc.id,
                        "agent_name": "Review Agent",
                        "items": [{
                            "id": "OX-01",
                            "section": "확인할 것",
                            "code": "UX-01",
                            "summary": "모바일 하단 탭 높이 구체화",
                            "before_text": "- [ ] UX-01 [P0] 375px 모바일 가로 넘침 0px 검증",
                            "after_text": "- [ ] UX-01 [P0] 375px 모바일 가로 넘침 0px 및 하단 4탭 48px 터치 검증"
                        }]
                    }
                }),
            },
        )
        .await
        .unwrap();
        let text_payload = prop_res.result.unwrap()["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_string();
        let parsed_payload: Value = serde_json::from_str(&text_payload).unwrap();
        let proposal_id = parsed_payload["proposal_id"].as_str().unwrap().to_string();

        let prop_res2 = handle_mcp_rpc(
            &store,
            &alice.uid,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(3)),
                method: "tools/call".into(),
                params: json!({
                    "name": "spec_propose_ox_patch",
                    "arguments": {
                        "doc_id": alice_doc.id,
                        "agent_name": "Multi-Item Test",
                        "items": [
                            { "id": "OX-A", "section": "확인할 것", "summary": "첫 항목", "after_text": "- [ ] UX-02 [P0] 첫 보강" },
                            { "id": "OX-B", "section": "확인할 것", "summary": "둘째 항목", "after_text": "- [ ] UX-03 [P1] 둘째 보강" }
                        ]
                    }
                }),
            },
        )
        .await
        .unwrap();
        let text2 = prop_res2.result.unwrap()["content"][0]["text"].as_str().unwrap().to_string();
        let pid2 = serde_json::from_str::<Value>(&text2).unwrap()["proposal_id"].as_str().unwrap().to_string();

        let partial = store
            .decide_ox_item(&alice.uid, alice_doc.id, &pid2, "OX-A", OxDecision::Approved, None, true)
            .await
            .unwrap();
        assert_eq!(partial.summary().approved_o, 1);
        assert_eq!(partial.summary().pending, 1);

        let decided = store
            .decide_ox_item(
                &alice.uid,
                alice_doc.id,
                &proposal_id,
                "OX-01",
                OxDecision::Approved,
                Some("하단 4탭 48px 확정".into()),
                true,
            )
            .await
            .unwrap();
        assert!(decided.summary().git_ready);

        let (_, exported_md) = store
            .export_doc_markdown(&alice.uid, alice_doc.id)
            .await
            .unwrap();
        assert!(exported_md.contains("하단 4탭 48px"));

        let _ = tokio::fs::remove_dir_all(&tmp_dir).await;
    }

    #[tokio::test]
    async fn zero_disk_vault_jit_standby_2tier_intrusion_and_owner_member_isolation_work() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "forginator_zerovault_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(3)
        ));
        let _ = tokio::fs::create_dir_all(&tmp_dir).await;
        // 과거 로컬 디스크 키 파일이 있었다고 가정해도 기동 즉시 0x00 덮어쓰기 후 삭제되어야 함
        let legacy_file = tmp_dir.join("brain_vault.json");
        tokio::fs::write(&legacy_file, b"legacy-should-be-shredded")
            .await
            .unwrap();

        let secret = b"forginator-zerovault-32byte-seal!!".to_vec();
        let store =
            AppStore::new_with_policy(None, None, secret, tmp_dir.clone(), false).await;
        assert!(
            !legacy_file.exists(),
            "legacy local brain_vault.json must be shredded and removed on startup"
        );

        // 1) 오너 최초 가입 및 팀원 초대
        let (Some(owner_sess), _) = store
            .signup("lead@forgi.private", "LeadOwnerPass123", "ip-lead")
            .await
            .unwrap()
        else {
            panic!("owner session expected");
        };
        let owner_auth = store
            .verify_auth_token(&owner_sess.session_cookie)
            .await
            .unwrap();
        assert!(owner_auth.is_owner());

        store
            .add_team_member(&owner_auth, "designer@forgi.private", "TeammatePass123")
            .await
            .unwrap();
        let member_sess = store
            .login("designer@forgi.private", "TeammatePass123", "ip-team")
            .await
            .unwrap();

        // 2) 오너 API 키 등록 시 백엔드 디스크(`DATA_DIR`)에 파일 0바이트 & 상태는 오직 `등록/미등록/확인불가`만 반환
        let synthetic_gem = "test-gem-synthetic-alpha-99887766";
        let st_saved = store
            .security_vault
            .owner_save_api_key("gemini", synthetic_gem)
            .await
            .unwrap();
        assert_eq!(st_saved.gemini.status, "등록");
        assert_eq!(st_saved.claude.status, "미등록");
        // 저장 직후 백엔드 세션은 `standby` (비활성 대기 · RAM 비워짐) 상태여야 함
        assert_eq!(st_saved.backend_session.state, "standby");
        assert!(
            !tmp_dir.join("brain_vault.json").exists(),
            "API key must NEVER be persisted to backend DATA_DIR"
        );
        let serialized_status = serde_json::to_string(&st_saved).unwrap();
        assert!(!serialized_status.contains("test"));
        assert!(!serialized_status.contains("7766"));

        // 3) CLI/검토 호출 순간에만 `standby -> active` 전환 후 JIT 복호화, 일괄 차단 시 즉시 다시 `standby` 소거
        {
            let jit = store.security_vault.checkout_jit_keys_for_review().await;
            assert_eq!(
                jit.gemini_key.as_ref().map(|k| k.as_str()),
                Some(synthetic_gem)
            );
        }
        assert_eq!(
            store.security_vault.owner_vault_status().await.backend_session.state,
            "active"
        );

        let (member_mcp_tok, _) = store
            .issue_mcp_tunnel_token(
                &store
                    .verify_auth_token(&member_sess.session_cookie)
                    .await
                    .unwrap(),
            )
            .await
            .unwrap();
        assert!(store.verify_auth_token(&member_mcp_tok).await.is_ok());

        // 오너가 일괄 차단을 실행하면 기존 MCP 열쇠가 무효화되고 백엔드 세션도 즉시 `standby`로 내려감
        store
            .revoke_all_mcp_tokens(&owner_auth.workspace_uid)
            .await
            .unwrap();
        assert!(store.verify_auth_token(&member_mcp_tok).await.is_err());
        assert_eq!(
            store.security_vault.owner_vault_status().await.backend_session.state,
            "standby"
        );

        // 4) 실서버 HTTP 라우터에서 2단계 차등 침입 방어 및 오너/팀원 권한 격리 검증
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let host_with_port = format!("127.0.0.1:{}", addr.port());
        let origin = format!("http://{}", host_with_port);

        let state = ServerState {
            store: store.clone(),
            is_https: false,
            allowed_hosts: Arc::new(HashSet::from([host_with_port, "127.0.0.1".into()])),
            allowed_origins: Arc::new(HashSet::from([origin.clone()])),
        };
        let srv = tokio::spawn(async move {
            let _ = axum::serve(listener, build_router(state)).await;
        });
        let client = reqwest::Client::new();

        // 4-a) 1단계 방어: 외부 공격자 IP(198.51.100.77)가 /.env 탈취를 시도하면 해당 IP만 차단 + RAM 소거, 오너 작업은 유지
        let _ = store.security_vault.checkout_jit_keys_for_review().await;
        let probe_res = client
            .get(format!("{}/.env", origin))
            .header("cf-connecting-ip", "198.51.100.77")
            .header("cf-ipcountry", "US")
            .send()
            .await
            .unwrap();
        assert_eq!(probe_res.status(), StatusCode::FORBIDDEN);
        assert!(store.security_vault.is_ip_banned("198.51.100.77").await);
        assert!(!store.security_vault.is_locked_down().await);
        assert_eq!(
            store.security_vault.owner_vault_status().await.backend_session.state,
            "standby"
        );

        // 차단된 공격자 IP는 일반 페이지(/) 접근조차 즉시 403 거절됨
        let banned_retry = client
            .get(format!("{}/", origin))
            .header("cf-connecting-ip", "198.51.100.77")
            .send()
            .await
            .unwrap();
        assert_eq!(banned_retry.status(), StatusCode::FORBIDDEN);

        // 4-b) 팀원 계정은 전용 MCP 열쇠 발급(200)은 가능하지만, API 키 조회(403)나 일괄 차단(403)은 불가하며
        //      팀원이 금고 API 우회 접근을 시도하면 2단계 전면 금고 폐쇄(Lockdown -> `확인불가`)가 즉시 발동됨
        let member_cookie = format!("{}={}", SESSION_COOKIE_NAME, member_sess.session_cookie);
        let member_issue_ok = client
            .post(format!("{}/api/mcp/token", origin))
            .header("Origin", &origin)
            .header("Cookie", &member_cookie)
            .send()
            .await
            .unwrap();
        assert_eq!(member_issue_ok.status(), StatusCode::OK);

        let member_revoke_denied = client
            .post(format!("{}/api/mcp/revoke", origin))
            .header("Origin", &origin)
            .header("Cookie", &member_cookie)
            .send()
            .await
            .unwrap();
        assert_eq!(member_revoke_denied.status(), StatusCode::FORBIDDEN);
        assert!(
            store.security_vault.is_locked_down().await,
            "privilege escalation attempt must trigger Tier-2 vault lockdown"
        );
        assert_eq!(
            store.security_vault.owner_vault_status().await.gemini.status,
            "확인불가"
        );

        // 4-c) 오너는 침입 추적 로그(공격자 IP·국가·계정)를 조회하고 1클릭 긴급 API 파기를 실행할 수 있음
        let owner_cookie = format!("{}={}", SESSION_COOKIE_NAME, owner_sess.session_cookie);
        let sec_res = client
            .get(format!("{}/api/security/status", origin))
            .header("Cookie", &owner_cookie)
            .send()
            .await
            .unwrap();
        assert_eq!(sec_res.status(), StatusCode::OK);
        let sec_json: Value = sec_res.json().await.unwrap();
        assert!(sec_json["incidents"].as_array().unwrap().len() >= 2);

        let shred_res = client
            .post(format!("{}/api/security/shred-keys", origin))
            .header("Origin", &origin)
            .header("Cookie", &owner_cookie)
            .send()
            .await
            .unwrap();
        assert_eq!(shred_res.status(), StatusCode::OK);

        store
            .security_vault
            .owner_set_lockdown(false)
            .await
            .unwrap();
        assert_eq!(
            store.security_vault.owner_vault_status().await.gemini.status,
            "미등록"
        );

        srv.abort();
        let _ = tokio::fs::remove_dir_all(&tmp_dir).await;
    }

    #[tokio::test]
    async fn authoring_room_00_06_templates_separate_request_sheets_and_3round_memory_search_work() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "forginator_authoring_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(9)
        ));
        let _ = tokio::fs::create_dir_all(&tmp_dir).await;
        let secret = b"forginator-authoring-32byte-seal!".to_vec();
        let store = AppStore::new_with_policy(None, None, secret, tmp_dir.clone(), false).await;

        let (Some(owner), _) = store
            .signup("director@forgi.private", "DirectorPass123", "ip-dir")
            .await
            .unwrap()
        else {
            panic!("owner expected");
        };

        // 1) 신규 게임 프로젝트 생성 -> AB="02" (기본 01 다음) 및 v.0.0.01 요청서 생성
        let (proj, note1) = store
            .create_project(&owner.workspace_uid, "아이언포지", "game-studio")
            .await
            .unwrap();
        assert_eq!(proj.project_ab, "02");
        assert!(note1.code.ends_with("02000001"));
        assert!(note1.file_name.contains("요청서-아이언포지_v.0.0.01.md"));

        // 2) Q1 규칙 검증: CD="00"(00_개요) 선택 후 산문 요청서 실행 시 00~06 7종 초안이 한 번에 생성됨
        let out_v1 = store
            .execute_request_sheet(
                &owner.workspace_uid,
                ExecuteRequestInput {
                    code: Some(note1.code.clone()),
                    project_ab: proj.project_ab.clone(),
                    project_title: Some("아이언포지".into()),
                    package_id: "game-studio".into(),
                    template_cd: "00".into(),
                    prose_md: "정방형 직교 타일 위에서 광산과 제련소를 벨트로 연결하고, 오프라인 세이브는 임시파일 SHA-256 체크섬으로 원자적 교체를 한다. 온라인 대전은 시야 밖 좌표를 패킷에서 제거한다.".into(),
                    force_direct_replace: false,
                    brain_profile: BrainProfileReq::default(),
                },
            )
            .await
            .unwrap();
        assert_eq!(out_v1.direct_docs_written, 7);
        assert_eq!(out_v1.ox_proposals_created, 0);
        assert_eq!(out_v1.request_sheet.status, "applied");

        // 3) `새 노트 추가` -> 기존 v.0.0.01.md와 합쳐지지 않고 별도 v.0.0.02.md 파일로 분리 생성됨
        let note2 = store
            .add_new_request_note(&owner.workspace_uid, &proj.project_ab, "04")
            .await
            .unwrap();
        assert_eq!(note2.serial_nnnn, 2);
        assert_eq!(note2.version_label, "v.0.0.02");
        assert_ne!(note1.file_name, note2.file_name);

        let (_, md_file_1) = store
            .open_request_sheet_markdown(&owner.workspace_uid, &note1.code)
            .await
            .unwrap();
        let (_, md_file_2) = store
            .open_request_sheet_markdown(&owner.workspace_uid, &note2.code)
            .await
            .unwrap();
        assert!(md_file_1.contains("v.0.0.01"));
        assert!(md_file_2.contains("v.0.0.02"));

        // 4) Q2 규칙 검증: 이미 생성된 04_GDD에 대해 v.0.0.02 후속 요청서를 실행하면 덮어쓰지 않고 OX 수정안으로 먼저 상정됨
        let out_v2 = store
            .execute_request_sheet(
                &owner.workspace_uid,
                ExecuteRequestInput {
                    code: Some(note2.code.clone()),
                    project_ab: proj.project_ab.clone(),
                    project_title: Some("아이언포지".into()),
                    package_id: "game-studio".into(),
                    template_cd: "04".into(),
                    prose_md: "보스 페이즈 전환은 HP 65%와 30% 두 구간으로 바꾸고 전조 시간을 1.5초로 고정해 줘.".into(),
                    force_direct_replace: false,
                    brain_profile: BrainProfileReq::default(),
                },
            )
            .await
            .unwrap();
        assert_eq!(out_v2.ox_proposals_created, 1);
        assert_eq!(out_v2.request_sheet.status, "ox_pending");

        // 5) 1~3차 기억검색(MCP `memory_search_requests`) 검증: 자연어 질문으로 요청서 + 연결된 00~06 기획서 구역 동시 복원
        let mcp_search = handle_mcp_rpc(
            &store,
            &owner.workspace_uid,
            JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(77)),
                method: "tools/call".into(),
                params: json!({
                    "name": "memory_search_requests",
                    "arguments": {
                        "query": "시야 밖 좌표를 패킷에서 제거하기로 한 요청서가 뭐였지?",
                        "project_ab": proj.project_ab,
                        "rounds": 3
                    }
                }),
            },
        )
        .await
        .unwrap();
        let search_txt = mcp_search.result.unwrap()["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_string();
        let search_json: Value = serde_json::from_str(&search_txt).unwrap();
        assert!(!search_json["hits"].as_array().unwrap().is_empty());
        assert_eq!(
            search_json["hits"][0]["code"].as_str().unwrap(),
            note1.code.as_str()
        );
        assert!(
            !search_json["hits"][0]["linked_specs"]
                .as_array()
                .unwrap()
                .is_empty()
        );

        let _ = tokio::fs::remove_dir_all(&tmp_dir).await;
    }
}
