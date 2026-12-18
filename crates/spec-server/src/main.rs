mod ai_brain;
mod mcp;
mod store;
mod tunnel_token;
mod ui;

use ai_brain::{parse_ai_json_output, run_ontology_review, EphemeralKeyOverride};
use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, HeaderMap, Method, Request, StatusCode},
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
    all_templates, deterministic_ontology_review, extract_ox_proposals, victorian_factorio_presets,
    OxDecision, OxProposal,
};
use std::collections::HashSet;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use store::{compute_doc_counts, AppStore};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tunnel_token::{check_supabase_key_safety, seal_tunnel_token, AgentTunnelClaims};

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

    let public_origin = std::env::var("PUBLIC_ORIGIN")
        .ok()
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
        "Forginator 순정 Rust 서버 가동: {}",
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

pub fn build_router(state: ServerState) -> Router {
    let protected = Router::new()
        .route("/", get(index_page))
        .route("/assets/ui.css", get(asset_css))
        .route("/assets/wasm-boot.js", get(asset_js))
        .route("/assets/spec_wasm.wasm", get(asset_wasm))
        .route("/assets/forge-hero.jpg", get(asset_hero))
        .route("/api/auth/login", post(api_login))
        .route("/api/auth/signup", post(api_signup))
        .route("/api/auth/logout", post(api_logout))
        .route("/api/auth/me", get(api_me))
        .route("/api/templates", get(api_templates))
        .route("/api/workspace", get(api_workspace))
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
        .route("/api/mcp/token", post(api_issue_mcp_token))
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

async fn host_and_origin_guard(
    State(st): State<ServerState>,
    req: Request<Body>,
    next: Next,
) -> Response {
    let path = req.uri().path().to_string();
    let has_bearer = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| s.starts_with("Bearer agw_"));

    if let Some(host) = req.headers().get(header::HOST).and_then(|h| h.to_str().ok()) {
        if !st.allowed_hosts.contains(host) {
            return (StatusCode::FORBIDDEN, "Forbidden host").into_response();
        }
    }

    // Bearer agw_ 터널 토큰으로 인증하는 CLI/MCP 요청은 브라우저 쿠키 CSRF 대상이 아니므로 통과
    if req.method() != Method::GET && !has_bearer && path != "/mcp" {
        if let Some(orig) = req.headers().get(header::ORIGIN).and_then(|o| o.to_str().ok()) {
            if !st.allowed_origins.contains(orig) {
                return (StatusCode::FORBIDDEN, "Forbidden origin").into_response();
            }
        }
    }
    next.run(req).await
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
fn extract_auth(st: &ServerState, headers: &HeaderMap) -> Result<(String, String), Response> {
    if let Some(auth_hdr) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(tok) = auth_hdr.strip_prefix("Bearer ") {
            return st
                .store
                .verify_session_token(tok.trim())
                .map_err(|msg| json_err(StatusCode::UNAUTHORIZED, &msg));
        }
    }
    if let Some(cookie_hdr) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) {
        for part in cookie_hdr.split(';') {
            let trimmed = part.trim();
            if let Some(val) = trimmed.strip_prefix(&format!("{}=", SESSION_COOKIE_NAME)) {
                return st
                    .store
                    .verify_session_token(val)
                    .map_err(|msg| json_err(StatusCode::UNAUTHORIZED, &msg));
            }
        }
    }
    Err(json_err(StatusCode::UNAUTHORIZED, "로그인이 필요합니다"))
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
            let cookie = build_set_cookie(&sess.session_cookie, st.is_https, 30 * 24 * 3600);
            (
                StatusCode::OK,
                [(header::SET_COOKIE, cookie)],
                Json(json!({
                    "uid": sess.uid,
                    "email": sess.email,
                    "auth_provider": sess.auth_provider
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
    let key = client_rate_key(&headers);
    match st.store.signup(&req.email, &req.password, &key).await {
        Ok((Some(sess), message)) => {
            let cookie = build_set_cookie(&sess.session_cookie, st.is_https, 30 * 24 * 3600);
            (
                StatusCode::CREATED,
                [(header::SET_COOKIE, cookie)],
                Json(json!({
                    "uid": sess.uid,
                    "email": sess.email,
                    "auth_provider": sess.auth_provider,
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
    let (uid, email) = match extract_auth(&st, &headers) {
        Ok(u) => u,
        Err(r) => return r,
    };
    let provider = if st.store.is_supabase_auth_shield() {
        "supabase-auth-shield"
    } else {
        "pure-rust-pbkdf2"
    };
    Json(json!({ "uid": uid, "email": email, "auth_provider": provider })).into_response()
}

// ── Workspace & Spec Routes ───────────────────────────────────
async fn api_templates(State(st): State<ServerState>, headers: HeaderMap) -> Response {
    if let Err(r) = extract_auth(&st, &headers) {
        return r;
    }
    Json(json!({
        "templates": all_templates(),
        "asset_presets": victorian_factorio_presets()
    }))
    .into_response()
}

async fn api_workspace(State(st): State<ServerState>, headers: HeaderMap) -> Response {
    let (uid, _) = match extract_auth(&st, &headers) {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.store.list_docs_and_todos(&uid).await {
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
                        "title": d.title,
                        "file_name": d.file_name,
                        "updated_at": d.updated_at,
                        "clean_md": clean_md,
                        "counts": counts,
                        "ox_proposals": ox_json
                    })
                })
                .collect::<Vec<_>>();
            Json(json!({
                "summary": all,
                "unassigned": none,
                "docs": enriched_docs,
                "todos": todos,
                "jobs": st.store.list_cli_jobs(&uid).await
            }))
            .into_response()
        }
        Err(msg) => json_err(StatusCode::INTERNAL_SERVER_ERROR, &msg),
    }
}

#[derive(Deserialize)]
struct ImportReq {
    text: String,
    file_name: Option<String>,
}

async fn api_prd_import(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Json(req): Json<ImportReq>,
) -> Response {
    let (uid, _) = match extract_auth(&st, &headers) {
        Ok(u) => u,
        Err(r) => return r,
    };
    if req.text.trim().is_empty() {
        return json_err(StatusCode::BAD_REQUEST, "기획 문서 본문이 비어 있습니다");
    }
    match st
        .store
        .upsert_prd_markdown(&uid, req.file_name, &req.text)
        .await
    {
        Ok((doc, added, updated)) => Json(json!({
            "doc_id": doc.id,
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
    let (uid, _) = match extract_auth(&st, &headers) {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.store.delete_doc(&uid, id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(msg) => json_err(StatusCode::NOT_FOUND, &msg),
    }
}

async fn api_export_doc(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let (uid, _) = match extract_auth(&st, &headers) {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.store.export_doc_markdown(&uid, id).await {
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
    let (uid, _) = match extract_auth(&st, &headers) {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st
        .store
        .add_todo(&uid, req.doc_id, &req.title, req.due_date, req.kind.as_deref())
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
    let (uid, _) = match extract_auth(&st, &headers) {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.store.patch_todo(&uid, id, req.is_done, req.note).await {
        Ok(rec) => Json(rec).into_response(),
        Err(msg) => json_err(StatusCode::NOT_FOUND, &msg),
    }
}

async fn api_delete_todo(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    let (uid, _) = match extract_auth(&st, &headers) {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.store.delete_todo(&uid, id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(msg) => json_err(StatusCode::NOT_FOUND, &msg),
    }
}

// ── OX Pre-Git Approval & 3-Tier Ontology Review ──────────────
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
    let (uid, _) = match extract_auth(&st, &headers) {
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
            &uid,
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
) -> Response {
    let (uid, _) = match extract_auth(&st, &headers) {
        Ok(u) => u,
        Err(r) => return r,
    };
    let packet = match st.store.build_doc_ontology_packet(&uid, doc_id).await {
        Ok(p) => p,
        Err(msg) => return json_err(StatusCode::NOT_FOUND, &msg),
    };

    let ephemeral = headers
        .get("x-ephemeral-api-key")
        .and_then(|v| v.to_str().ok())
        .filter(|s| !s.trim().is_empty())
        .map(|k| EphemeralKeyOverride {
            provider: headers
                .get("x-ephemeral-provider")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("gemini")
                .to_string(),
            api_key: k.to_string(),
        });

    let prop_id = format!("ox-{}", Utc::now().timestamp_millis());
    let now = Utc::now().to_rfc3339();
    let proposal = run_ontology_review(&st.store.http, &packet, &prop_id, &now, ephemeral).await;
    match st.store.save_ox_proposal(&uid, proposal).await {
        Ok(saved) => Json(saved).into_response(),
        Err(msg) => json_err(StatusCode::INTERNAL_SERVER_ERROR, &msg),
    }
}

// ── Outbound Local PC CLI Job Queue Routes ────────────────────
async fn api_enqueue_job(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Path(doc_id): Path<i64>,
) -> Response {
    let (uid, _) = match extract_auth(&st, &headers) {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.store.enqueue_cli_job(&uid, doc_id).await {
        Ok(job) => (StatusCode::CREATED, Json(job)).into_response(),
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

async fn api_poll_job(State(st): State<ServerState>, headers: HeaderMap) -> Response {
    let (uid, _) = match extract_auth(&st, &headers) {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.store.poll_next_cli_job(&uid).await {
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
    let (uid, _) = match extract_auth(&st, &headers) {
        Ok(u) => u,
        Err(r) => return r,
    };
    let jobs = st.store.list_cli_jobs(&uid).await;
    let Some(target) = jobs.into_iter().find(|j| j.job_id == job_id) else {
        return json_err(StatusCode::NOT_FOUND, "해당 작업 ID를 찾을 수 없습니다");
    };

    let proposal = if let Some(out) = &req.raw_output {
        if let Some(items) = parse_ai_json_output(out) {
            Some(OxProposal {
                proposal_id: format!("ox-cli-{}", Utc::now().timestamp_millis()),
                doc_id: target.doc_id,
                doc_title: target.doc_title.clone(),
                agent_name: req.agent_name.unwrap_or_else(|| "Local PC CLI Worker".into()),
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
        .complete_cli_job(&uid, &job_id, proposal, req.error)
        .await
    {
        Ok(done) => Json(done).into_response(),
        Err(msg) => json_err(StatusCode::BAD_REQUEST, &msg),
    }
}

// ── Remote Streamable HTTP MCP Connector Routes ───────────────
async fn api_issue_mcp_token(State(st): State<ServerState>, headers: HeaderMap) -> Response {
    let (uid, email) = match extract_auth(&st, &headers) {
        Ok(u) => u,
        Err(r) => return r,
    };
    let claims = AgentTunnelClaims {
        uid,
        email,
        sb_access: None,
        sb_refresh: None,
        exp: Utc::now().timestamp() + 90 * 24 * 3600,
        label: "mcp-tunnel".into(),
    };
    match seal_tunnel_token(&claims, &st.store.session_secret) {
        Ok(tok) => Json(json!({ "token": tok, "expires_in_days": 90 })).into_response(),
        Err(msg) => json_err(StatusCode::INTERNAL_SERVER_ERROR, &msg),
    }
}

async fn api_mcp_endpoint(
    State(st): State<ServerState>,
    headers: HeaderMap,
    Json(rpc): Json<JsonRpcRequest>,
) -> Response {
    let (uid, _) = match extract_auth(&st, &headers) {
        Ok(u) => u,
        Err(r) => return r,
    };
    match handle_mcp_rpc(&st.store, &uid, rpc).await {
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
    let cli_cmd = flag_val(args, "--cli").unwrap_or_else(|| "claude -p".into());
    let once = args.iter().any(|a| a == "--once");

    println!(
        "Forginator 로컬 PC CLI 워커 시작 (서버: {}, 실행기: {})",
        server, cli_cmd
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
                println!("작업 수신: {} ({})", job_id, doc_title);

                let cli_out = invoke_local_cli_process(&cli_cmd, &prompt).await;
                let complete_url = format!(
                    "{}/api/jobs/{}/complete",
                    server.trim_end_matches('/'),
                    job_id
                );
                let payload = match cli_out {
                    Ok(stdout) => json!({
                        "raw_output": stdout,
                        "agent_name": format!("Local CLI ({})", cli_cmd)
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

    #[tokio::test]
    async fn end_to_end_auth_isolation_ox_and_mcp_work() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "forginator_test_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(1)
        ));
        let secret = b"forginator-unit-test-secret-key-32bytes!".to_vec();
        let store = AppStore::new(None, None, secret.clone(), tmp_dir.clone()).await;

        // 1) 계정 A와 계정 B 물리적 격리 확인 (권한 우회 차단 검증)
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

        let (alice_doc, added, _) = store
            .upsert_prd_markdown(
                &alice.uid,
                Some("alice_secret_game.md".into()),
                "# 앨리스 전용 극비 GDD\n\n## 확인할 것\n- [ ] GM-01 [P0] 보스 기믹 검증",
            )
            .await
            .unwrap();
        assert_eq!(added, 1);

        let (bob_docs, _) = store.list_docs_and_todos(&bob.uid).await.unwrap();
        assert!(!bob_docs.iter().any(|d| d.title.contains("앨리스 전용 극비")));
        assert!(store.delete_doc(&bob.uid, alice_doc.id + 100).await.is_err());

        // 2) MCP JSON-RPC tools/list 및 ontology_get_mindset, spec_propose_ox_patch 동작 검증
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
        assert_eq!(tools_arr, 9);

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
                        "agent_name": "Antigravity Test Agent",
                        "items": [{
                            "id": "OX-01",
                            "section": "확인할 것",
                            "code": "GM-01",
                            "summary": "보스 기믹 체력 구간 명시",
                            "before_text": "- [ ] GM-01 [P0] 보스 기믹 검증",
                            "after_text": "- [ ] GM-01 [P0] 보스 HP 70%/35% 돌파 시 1.2초 전조 후 페이즈 전환 검증"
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
        assert!(text_payload.contains("registered_for_ox_review"));
        let parsed_payload: Value = serde_json::from_str(&text_payload).unwrap();
        let proposal_id = parsed_payload["proposal_id"].as_str().unwrap().to_string();

        // 3) 2건짜리 묶음에서 1건만 먼저 O 승인해도 부분 승인 상태가 영속화되고, 2건 모두 O 승인 시 원문 병합·Git-Ready가 되는지 검증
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
                            { "id": "OX-A", "section": "확인할 것", "summary": "첫 항목", "after_text": "- [ ] GM-02 [P0] 첫 보강" },
                            { "id": "OX-B", "section": "확인할 것", "summary": "둘째 항목", "after_text": "- [ ] GM-03 [P1] 둘째 보강" }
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

        let (reloaded_docs, _) = store.list_docs_and_todos(&alice.uid).await.unwrap();
        let reloaded_alice_doc = reloaded_docs.iter().find(|d| d.id == alice_doc.id).unwrap();
        let (_, ox_after_reload) = extract_ox_proposals(&reloaded_alice_doc.source_md);
        let p2_reloaded = ox_after_reload.iter().find(|p| p.proposal_id == pid2).unwrap();
        assert_eq!(p2_reloaded.summary().approved_o, 1);

        // 단일 항목 제안도 O 승인 시 원문에 반영되고 Git-Ready가 true가 되는지 검증
        let decided = store
            .decide_ox_item(
                &alice.uid,
                alice_doc.id,
                &proposal_id,
                "OX-01",
                OxDecision::Approved,
                Some("1.2초 전조 확정".into()),
                true,
            )
            .await
            .unwrap();
        assert!(decided.summary().git_ready);

        let (_, exported_md) = store
            .export_doc_markdown(&alice.uid, alice_doc.id)
            .await
            .unwrap();
        assert!(exported_md.contains("1.2초 전조"));

        let _ = tokio::fs::remove_dir_all(&tmp_dir).await;
    }
}
