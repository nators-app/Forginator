use crate::security_shield::{JitBrainKeys, SecurityVaultController};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use spec_core::{
    deterministic_ontology_review, OntologyPacket, OxDecision, OxPatchItem, OxProposal,
};
use std::process::Stdio;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio::sync::RwLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrainProfileReq {
    #[serde(default = "default_family")]
    pub family: String,
    #[serde(default = "default_model")]
    pub model: String,
    #[serde(default = "default_effort")]
    pub effort: String,
}

fn default_family() -> String {
    "gemini".into()
}
fn default_model() -> String {
    "gemini-4-neon".into()
}
fn default_effort() -> String {
    "high".into()
}

impl Default for BrainProfileReq {
    fn default() -> Self {
        Self {
            family: default_family(),
            model: default_model(),
            effort: default_effort(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrainFamily {
    Gemini,
    Claude,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReasoningEffort {
    Low,
    Middle,
    High,
    Extreme,
    Max,
}

/// CLI 플래그 주입(Flag Injection)이나 셸 메타문자가 절대 섞일 수 없도록
/// 영문 소문자·숫자·점(.)·하이픈(-)·밑줄(_)로만 이루어진 모델 식별자인지 검증합니다.
pub fn is_safe_model_identifier(raw: &str) -> bool {
    let s = raw.trim();
    if s.len() < 2 || s.len() > 64 {
        return false;
    }
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.'))
}

#[derive(Debug, Clone)]
pub struct SanitizedBrainProfile {
    pub family: BrainFamily,
    pub model_id: String,
    pub cli_model_arg: String,
    pub agy_model_arg: String,
    pub api_model_id: String,
    pub display_model: String,
    pub effort: ReasoningEffort,
    pub effort_label: &'static str,
    pub cli_effort_arg: &'static str,
}

impl SanitizedBrainProfile {
    pub fn from_req(req: &BrainProfileReq) -> Self {
        let fam = if req.family.trim().eq_ignore_ascii_case("gemini") {
            BrainFamily::Gemini
        } else {
            BrainFamily::Claude
        };

        let raw_model = req.model.trim().to_ascii_lowercase();

        match fam {
            BrainFamily::Gemini => {
                // Gemini 4 원소 라인업(Carbon / Neon / Argon / Hydrogen / Helium)은 Low / Middle / High / Extreme(XHigh) 지원
                let (effort, effort_label, cli_effort_arg) =
                    match req.effort.trim().to_ascii_lowercase().as_str() {
                        "low" => (ReasoningEffort::Low, "Low", "low"),
                        "middle" | "medium" => (ReasoningEffort::Middle, "Middle", "medium"),
                        "extreme" | "xhigh" | "max" => {
                            (ReasoningEffort::Extreme, "Extreme", "xhigh")
                        }
                        _ => (ReasoningEffort::High, "High", "high"),
                    };

                let (model_id, api_id, display_model) = match raw_model.as_str() {
                    "gemini-4-carbon" => ("gemini-4-carbon", "gemini-4-carbon", "Gemini 4 Carbon"),
                    "gemini-4-neon" => ("gemini-4-neon", "gemini-4-neon", "Gemini 4 Neon"),
                    "gemini-4-argon" => ("gemini-4-argon", "gemini-4-argon", "Gemini 4 Argon"),
                    "gemini-4-hydrogen" => {
                        ("gemini-4-hydrogen", "gemini-4-hydrogen", "Gemini 4 Hydrogen")
                    }
                    "gemini-helium" => ("gemini-helium", "gemini-4-hydrogen", "Gemini Helium"),
                    "gemini-3.5-flash" => {
                        ("gemini-3.5-flash", "gemini-3.5-flash", "Gemini 3.5 Flash")
                    }
                    other if is_safe_model_identifier(other) => {
                        return Self {
                            family: BrainFamily::Gemini,
                            model_id: other.to_string(),
                            cli_model_arg: other.to_string(),
                            agy_model_arg: other.to_string(),
                            api_model_id: other.to_string(),
                            display_model: other.to_string(),
                            effort,
                            effort_label,
                            cli_effort_arg,
                        };
                    }
                    _ => ("gemini-4-neon", "gemini-4-neon", "Gemini 4 Neon"),
                };

                // agy models 규격: gemini-4-neon-high, gemini-4-carbon-high 등 (Carbon은 xhigh 미제공 시 high로 매핑)
                let agy_suffix = if model_id == "gemini-4-carbon" && cli_effort_arg == "xhigh" {
                    "high"
                } else {
                    cli_effort_arg
                };
                let agy_model_arg = match model_id {
                    "gemini-4-carbon" | "gemini-4-neon" | "gemini-4-hydrogen" | "gemini-helium" => {
                        format!("{}-{}", model_id, agy_suffix)
                    }
                    _ => model_id.to_string(),
                };

                Self {
                    family: BrainFamily::Gemini,
                    model_id: model_id.to_string(),
                    cli_model_arg: model_id.to_string(),
                    agy_model_arg,
                    api_model_id: api_id.to_string(),
                    display_model: display_model.to_string(),
                    effort,
                    effort_label,
                    cli_effort_arg,
                }
            }
            BrainFamily::Claude => {
                // Claude 5.5 및 Fable 5.2 세대: Low / Middle / High / Extreme(xhigh·ultrathink) / Max 5단계
                let (effort, effort_label, cli_effort_arg) =
                    match req.effort.trim().to_ascii_lowercase().as_str() {
                        "low" => (ReasoningEffort::Low, "Low", "low"),
                        "middle" | "medium" => (ReasoningEffort::Middle, "Middle", "medium"),
                        "extreme" | "xhigh" | "ultrathink" => {
                            (ReasoningEffort::Extreme, "Extreme", "xhigh")
                        }
                        "max" => (ReasoningEffort::Max, "Max", "max"),
                        _ => (ReasoningEffort::High, "High", "high"),
                    };

                let (model_id, cli_arg, api_id, display_model) = match raw_model.as_str() {
                    "claude-fable-5-2" | "fable" => (
                        "claude-fable-5-2",
                        "fable",
                        "claude-fable-5-2",
                        "Claude Fable 5.2",
                    ),
                    "claude-opus-5-5" | "opus" => (
                        "claude-opus-5-5",
                        "opus",
                        "claude-opus-5-5",
                        "Claude Opus 5.5",
                    ),
                    "claude-sonnet-5-5" | "sonnet" => (
                        "claude-sonnet-5-5",
                        "sonnet",
                        "claude-sonnet-5-5",
                        "Claude Sonnet 5.5",
                    ),
                    "claude-haiku-5-5" | "haiku" => (
                        "claude-haiku-5-5",
                        "haiku",
                        "claude-haiku-5-5",
                        "Claude Haiku 5.5",
                    ),
                    "opusplan" => (
                        "opusplan",
                        "opusplan",
                        "claude-opus-5-5",
                        "Claude OpusPlan",
                    ),
                    other if is_safe_model_identifier(other) => {
                        return Self {
                            family: BrainFamily::Claude,
                            model_id: other.to_string(),
                            cli_model_arg: other.to_string(),
                            agy_model_arg: other.to_string(),
                            api_model_id: other.to_string(),
                            display_model: other.to_string(),
                            effort,
                            effort_label,
                            cli_effort_arg,
                        };
                    }
                    _ => (
                        "claude-opus-5-5",
                        "opus",
                        "claude-opus-5-5",
                        "Claude Opus 5.5",
                    ),
                };

                let agy_eff = match effort {
                    ReasoningEffort::Low => "low",
                    ReasoningEffort::Middle => "medium",
                    _ => "high",
                };
                let agy_model_arg = match model_id {
                    "claude-opus-5-5" | "claude-sonnet-5-5" => {
                        format!("{}-{}", model_id, agy_eff)
                    }
                    _ => format!("claude-opus-5-5-{}", agy_eff),
                };

                Self {
                    family: BrainFamily::Claude,
                    model_id: model_id.to_string(),
                    cli_model_arg: cli_arg.to_string(),
                    agy_model_arg,
                    api_model_id: api_id.to_string(),
                    display_model: display_model.to_string(),
                    effort,
                    effort_label,
                    cli_effort_arg,
                }
            }
        }
    }

    pub fn summary_badge(&self) -> String {
        format!("{} · {}", self.display_model, self.effort_label)
    }

    pub fn local_worker_cli_command(&self) -> String {
        match self.family {
            BrainFamily::Gemini => {
                let agy_bin = std::env::var("AGY_CLI_BIN").unwrap_or_else(|_| "agy".into());
                if cli_binary_exists(&agy_bin) {
                    format!(
                        "agy -p --model {} --effort {}",
                        self.agy_model_arg, self.cli_effort_arg
                    )
                } else {
                    format!("gemini --model {} -p", self.cli_model_arg)
                }
            }
            BrainFamily::Claude => format!(
                "claude -p --model {} --effort {}",
                self.cli_model_arg, self.cli_effort_arg
            ),
        }
    }
}

fn cli_binary_exists(bin_name: &str) -> bool {
    let check_cmd = if cfg!(windows) { "where" } else { "which" };
    std::process::Command::new(check_cmd)
        .arg(bin_name)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[derive(Clone)]
struct CachedCatalog {
    fetched_at: Instant,
    payload: Value,
}

static CATALOG_CACHE: OnceLock<RwLock<Option<CachedCatalog>>> = OnceLock::new();

pub async fn invalidate_brain_catalog_cache() {
    if let Some(lock) = CATALOG_CACHE.get() {
        let mut guard = lock.write().await;
        *guard = None;
    }
}

fn base_gemini_models() -> Vec<(String, String)> {
    vec![
        (
            "gemini-4-carbon".into(),
            "Gemini 4 Carbon (최상위 심층 설계)".into(),
        ),
        (
            "gemini-4-neon".into(),
            "Gemini 4 Neon (균형 정밀 분석)".into(),
        ),
        (
            "gemini-4-argon".into(),
            "Gemini 4 Argon (구조 · 엔지니어링)".into(),
        ),
        (
            "gemini-4-hydrogen".into(),
            "Gemini 4 Hydrogen (고속 일상 검토)".into(),
        ),
        (
            "gemini-helium".into(),
            "Gemini Helium (초고속 경량)".into(),
        ),
        (
            "gemini-3.5-flash".into(),
            "Gemini 3.5 Flash (Gemini CLI 호환)".into(),
        ),
    ]
}

fn base_claude_models() -> Vec<(String, String)> {
    vec![
        (
            "claude-fable-5-2".into(),
            "Claude Fable 5.2 (최상위 초장기 추론 · fable)".into(),
        ),
        (
            "claude-opus-5-5".into(),
            "Claude Opus 5.5 (대규모 구조 감사 · opus)".into(),
        ),
        (
            "claude-sonnet-5-5".into(),
            "Claude Sonnet 5.5 (고속 정밀 균형 · sonnet)".into(),
        ),
        (
            "claude-haiku-5-5".into(),
            "Claude Haiku 5.5 (빠른 규칙 점검 · haiku)".into(),
        ),
        (
            "opusplan".into(),
            "Claude OpusPlan (CLI 설계 플래닝 · opusplan)".into(),
        ),
    ]
}

/// 서버 암호화 저장소(또는 환경변수)에 등록된 API 키(`/v1beta/models`, `/v1/models`) 및 로컬 설치된 CLI(`agy models`)에서
/// 실시간으로 사용 가능한 최신 모델을 조회해 기본 라인업(Gemini 4 원소 계열 · Claude 5.5/Fable 5.2)과 병합합니다.
pub async fn brain_catalog_status_live(
    http: &Client,
    vault: &SecurityVaultController,
    force_refresh: bool,
) -> Value {
    let lock = CATALOG_CACHE.get_or_init(|| RwLock::new(None));
    if !force_refresh {
        let guard = lock.read().await;
        if let Some(cached) = &*guard {
            if cached.fetched_at.elapsed() < Duration::from_secs(600) {
                return cached.payload.clone();
            }
        }
    }

    let (gem_configured, cld_configured) = vault.peek_configured_flags().await;
    let jit = if force_refresh {
        Some(vault.checkout_jit_keys_for_review().await)
    } else {
        None
    };
    let gemini_key = jit
        .as_ref()
        .and_then(|j| j.gemini_key.as_ref())
        .map(|k| k.as_str().to_string());
    let claude_key = jit
        .as_ref()
        .and_then(|j| j.claude_key.as_ref())
        .map(|k| k.as_str().to_string());

    let agy_bin = std::env::var("AGY_CLI_BIN").unwrap_or_else(|_| "agy".into());
    let gemini_bin = std::env::var("GEMINI_CLI_BIN").unwrap_or_else(|_| "gemini".into());
    let claude_bin = std::env::var("CLAUDE_CLI_BIN").unwrap_or_else(|_| "claude".into());

    let agy_cli = cli_binary_exists(&agy_bin);
    let gemini_cli = cli_binary_exists(&gemini_bin);
    let claude_cli = cli_binary_exists(&claude_bin);

    let mut gemini_models = base_gemini_models();
    let mut claude_models = base_claude_models();
    let mut live_sources: Vec<&'static str> = Vec::new();

    // 1) Gemini API 실시간 모델 목록 병합 (연결된 경우 새 모델 자동 추가)
    if let Some(gk) = &gemini_key {
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models?key={}",
            gk
        );
        if let Ok(Ok(resp)) =
            tokio::time::timeout(Duration::from_secs(4), http.get(&url).send()).await
        {
            if resp.status().is_success() {
                if let Ok(val) = resp.json::<Value>().await {
                    if let Some(arr) = val["models"].as_array() {
                        live_sources.push("gemini-api");
                        for m in arr {
                            let supports_gen = m["supportedGenerationMethods"]
                                .as_array()
                                .is_some_and(|methods| {
                                    methods.iter().any(|x| x.as_str() == Some("generateContent"))
                                });
                            if !supports_gen {
                                continue;
                            }
                            let raw_name = m["name"].as_str().unwrap_or("");
                            let id = raw_name.strip_prefix("models/").unwrap_or(raw_name);
                            if id.starts_with("gemini-4")
                                || id.starts_with("gemini-5")
                                || id.contains("hydrogen")
                                || id.contains("argon")
                                || id.contains("neon")
                                || id.contains("carbon")
                                || id.contains("helium")
                            {
                                if is_safe_model_identifier(id)
                                    && !gemini_models.iter().any(|(eid, _)| eid == id)
                                {
                                    let disp = m["displayName"]
                                        .as_str()
                                        .map(|d| format!("{} (API 실시간)", d))
                                        .unwrap_or_else(|| format!("{} (API 실시간)", id));
                                    gemini_models.push((id.to_string(), disp));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 2) Anthropic API `/v1/models` 실시간 모델 목록 병합
    if let Some(ck) = &claude_key {
        let req = http
            .get("https://api.anthropic.com/v1/models")
            .header("x-api-key", ck)
            .header("anthropic-version", "2023-06-01");
        if let Ok(Ok(resp)) = tokio::time::timeout(Duration::from_secs(4), req.send()).await {
            if resp.status().is_success() {
                if let Ok(val) = resp.json::<Value>().await {
                    if let Some(arr) = val["data"].as_array() {
                        live_sources.push("anthropic-api");
                        for m in arr {
                            let id = m["id"].as_str().unwrap_or("");
                            if (id.starts_with("claude-fable")
                                || id.starts_with("claude-opus-5")
                                || id.starts_with("claude-sonnet-5")
                                || id.starts_with("claude-haiku-5")
                                || id.starts_with("claude-6"))
                                && is_safe_model_identifier(id)
                                && !claude_models.iter().any(|(eid, _)| eid == id)
                            {
                                let disp = m["display_name"]
                                    .as_str()
                                    .map(|d| format!("{} (API 실시간)", d))
                                    .unwrap_or_else(|| format!("{} (API 실시간)", id));
                                claude_models.push((id.to_string(), disp));
                            }
                        }
                    }
                }
            }
        }
    }

    let payload = json!({
        "server_status": {
            "agy_cli_installed": agy_cli,
            "gemini_cli_installed": gemini_cli || agy_cli,
            "gemini_api_configured": gem_configured || gemini_key.is_some(),
            "claude_cli_installed": claude_cli,
            "claude_api_configured": cld_configured || claude_key.is_some(),
            "live_sources": live_sources,
        },
        "families": [
            {
                "id": "gemini",
                "label": "Gemini (AGY · Gemini CLI · API)",
                "models": gemini_models.into_iter().map(|(id, label)| json!({ "id": id, "label": label })).collect::<Vec<_>>(),
                "efforts": [
                    { "id": "low", "label": "Low (경량 · 빠른 응답)" },
                    { "id": "middle", "label": "Middle (표준 · 균형 추론)" },
                    { "id": "high", "label": "High (심층 · 다단계 정밀 검증)" },
                    { "id": "extreme", "label": "Extreme (초심층 · XHigh 추론)" }
                ]
            },
            {
                "id": "claude",
                "label": "Claude (Claude CLI · API)",
                "models": claude_models.into_iter().map(|(id, label)| json!({ "id": id, "label": label })).collect::<Vec<_>>(),
                "efforts": [
                    { "id": "low", "label": "Low (경량 · --effort low)" },
                    { "id": "middle", "label": "Middle (표준 · --effort medium)" },
                    { "id": "high", "label": "High (심층 · --effort high)" },
                    { "id": "extreme", "label": "Extreme (초심층 · --effort xhigh / ultrathink)" },
                    { "id": "max", "label": "Max (최대 한계 추론 · --effort max)" }
                ]
            }
        ]
    });

    {
        let mut guard = lock.write().await;
        *guard = Some(CachedCatalog {
            fetched_at: Instant::now(),
            payload: payload.clone(),
        });
    }

    payload
}

#[derive(Debug, Deserialize)]
struct RawOxItems {
    items: Vec<RawOxItem>,
}

#[derive(Debug, Deserialize)]
struct RawOxItem {
    id: Option<String>,
    section: Option<String>,
    code: Option<String>,
    summary: String,
    #[serde(default)]
    before_text: String,
    after_text: String,
    #[serde(default)]
    if_approved: String,
    #[serde(default)]
    if_rejected: String,
}

/// 서버 내부 암호화 저장소(또는 환경변수)에 격리된 API 키 및 CLI(agy / gemini / claude)로만
/// 기획서 검토를 수행합니다. 클라이언트로 원본 API 키를 내려보내지 않습니다.
pub async fn run_ontology_review(
    http: &Client,
    keys: &JitBrainKeys,
    packet: &OntologyPacket,
    proposal_id: &str,
    now_iso: &str,
    profile_req: &BrainProfileReq,
) -> OxProposal {
    let profile = SanitizedBrainProfile::from_req(profile_req);
    let prefer_cli = std::env::var("PREFER_CLI_BRAIN")
        .ok()
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));

    match profile.family {
        BrainFamily::Gemini => {
            if prefer_cli {
                if let Ok((agent, items)) = call_gemini_or_agy_cli(&profile, packet, keys).await {
                    if !items.is_empty() {
                        return wrap_proposal(packet, proposal_id, now_iso, &agent, items);
                    }
                }
            }
            if let Some(k) = &keys.gemini_key {
                let ks = k.as_str().trim();
                if !ks.is_empty() {
                    if let Ok((agent, items)) = call_gemini_api(http, ks, &profile, packet).await {
                        if !items.is_empty() {
                            return wrap_proposal(packet, proposal_id, now_iso, &agent, items);
                        }
                    }
                }
            }
            if !prefer_cli {
                if let Ok((agent, items)) = call_gemini_or_agy_cli(&profile, packet, keys).await {
                    if !items.is_empty() {
                        return wrap_proposal(packet, proposal_id, now_iso, &agent, items);
                    }
                }
            }
        }
        BrainFamily::Claude => {
            let try_cli_first = prefer_cli || profile.model_id == "opusplan";
            if try_cli_first {
                if let Ok((agent, items)) = call_claude_cli(&profile, packet, keys).await {
                    if !items.is_empty() {
                        return wrap_proposal(packet, proposal_id, now_iso, &agent, items);
                    }
                }
            }
            if let Some(k) = &keys.claude_key {
                let ks = k.as_str().trim();
                if !ks.is_empty() {
                    if let Ok((agent, items)) =
                        call_anthropic_api(http, ks, &profile, packet).await
                    {
                        if !items.is_empty() {
                            return wrap_proposal(packet, proposal_id, now_iso, &agent, items);
                        }
                    }
                }
            }
            if !try_cli_first {
                if let Ok((agent, items)) = call_claude_cli(&profile, packet, keys).await {
                    if !items.is_empty() {
                        return wrap_proposal(packet, proposal_id, now_iso, &agent, items);
                    }
                }
            }
        }
    }

    let mut fallback = deterministic_ontology_review(packet, proposal_id, now_iso);
    fallback.agent_name = format!(
        "내장 기준표 검토 (선택 프로필: {} · 서버 CLI/API 키 등록 대기)",
        profile.summary_badge()
    );
    fallback
}

pub fn parse_ai_json_output(raw_text: &str) -> Option<Vec<OxPatchItem>> {
    let trimmed = raw_text.trim();
    let json_slice = if let Some(start) = trimmed.find('{') {
        let end = trimmed.rfind('}')?;
        &trimmed[start..=end]
    } else {
        trimmed
    };
    let parsed: RawOxItems = serde_json::from_str(json_slice).ok()?;
    let items = parsed
        .items
        .into_iter()
        .enumerate()
        .map(|(idx, r)| OxPatchItem {
            id: r.id.unwrap_or_else(|| format!("OX-{:02}", idx + 1)),
            section: r.section.unwrap_or_else(|| "기준표 보완".into()),
            code: r.code,
            summary: r.summary,
            before_text: r.before_text,
            after_text: r.after_text,
            if_approved: if r.if_approved.is_empty() {
                "O 승인 시 문서 본문과 체크리스트에 반영됩니다.".into()
            } else {
                r.if_approved
            },
            if_rejected: if r.if_rejected.is_empty() {
                "X 반려 시 원문을 유지하고 메모를 다음 검토 금지 기준으로 기록합니다.".into()
            } else {
                r.if_rejected
            },
            decision: OxDecision::Pending,
            author_note: None,
        })
        .collect::<Vec<_>>();
    Some(items)
}

fn wrap_proposal(
    packet: &OntologyPacket,
    proposal_id: &str,
    now_iso: &str,
    agent_name: &str,
    items: Vec<OxPatchItem>,
) -> OxProposal {
    OxProposal {
        proposal_id: proposal_id.to_string(),
        doc_id: packet.target_doc_id,
        doc_title: packet.target_doc_title.clone(),
        agent_name: agent_name.to_string(),
        created_at: now_iso.to_string(),
        proposed_full_md: None,
        items,
    }
}

/// 셸(sh -c / cmd /C)을 절대 거치지 않고, 허용된 바이너리와 배열 인자·stdin 파이프만으로
/// 헤드리스 Claude Code CLI를 격리 실행합니다.
async fn call_claude_cli(
    profile: &SanitizedBrainProfile,
    packet: &OntologyPacket,
    keys: &JitBrainKeys,
) -> Result<(String, Vec<OxPatchItem>), String> {
    let bin = std::env::var("CLAUDE_CLI_BIN").unwrap_or_else(|_| "claude".into());
    let instruction = match profile.effort {
        ReasoningEffort::Extreme | ReasoningEffort::Max => {
            "표준 입력(stdin)으로 전달된 기획 문서와 패키지 기준표를 대조해 JSON 객체({\"items\":[...]}) 하나만 출력하세요. ultrathink"
        }
        _ => "표준 입력(stdin)으로 전달된 기획 문서와 패키지 기준표를 대조해 JSON 객체({\"items\":[...]}) 하나만 출력하세요.",
    };

    let sandbox_dir = std::env::temp_dir().join("forginator-cli-empty");
    let _ = tokio::fs::create_dir_all(&sandbox_dir).await;

    let mut cmd = Command::new(&bin);
    cmd.current_dir(&sandbox_dir)
        .args([
            "-p",
            instruction,
            "--model",
            &profile.cli_model_arg,
            "--effort",
            profile.cli_effort_arg,
            "--no-session-persistence",
            "--tools",
            "",
            "--output-format",
            "text",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(ck) = &keys.claude_key {
        cmd.env("ANTHROPIC_API_KEY", ck.as_str());
    } else if keys.claude_env_blocked {
        cmd.env_remove("ANTHROPIC_API_KEY");
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Claude CLI 실행 불가: {}", e))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(packet.compiled_system_prompt.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
    }

    let out = tokio::time::timeout(Duration::from_secs(120), child.wait_with_output())
        .await
        .map_err(|_| "Claude CLI 응답 시간 초과(120초)".to_string())?
        .map_err(|e| e.to_string())?;

    if !out.status.success() {
        return Err("Claude CLI 비정상 종료".into());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let items = parse_ai_json_output(&text).ok_or_else(|| "Claude CLI JSON 파싱 실패".to_string())?;
    Ok((format!("{} (Server CLI)", profile.summary_badge()), items))
}

/// agy CLI(원소 모델 직접 지원)가 있으면 우선 호출하고, 없으면 gemini CLI를 격리 호출합니다.
async fn call_gemini_or_agy_cli(
    profile: &SanitizedBrainProfile,
    packet: &OntologyPacket,
    keys: &JitBrainKeys,
) -> Result<(String, Vec<OxPatchItem>), String> {
    let agy_bin = std::env::var("AGY_CLI_BIN").unwrap_or_else(|_| "agy".into());
    let sandbox_dir = std::env::temp_dir().join("forginator-cli-empty");
    let _ = tokio::fs::create_dir_all(&sandbox_dir).await;
    let instruction = "표준 입력(stdin)으로 전달된 기획 문서와 패키지 기준표를 대조해 JSON 객체({\"items\":[...]}) 하나만 출력하세요.";

    if cli_binary_exists(&agy_bin) {
        let mut agy_cmd = Command::new(&agy_bin);
        agy_cmd
            .current_dir(&sandbox_dir)
            .args([
                "-p",
                instruction,
                "--model",
                &profile.agy_model_arg,
                "--effort",
                profile.cli_effort_arg,
                "--mode",
                "plan",
                "--disable-slash-commands",
                "--output-format",
                "text",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(gk) = &keys.gemini_key {
            agy_cmd.env("GEMINI_API_KEY", gk.as_str());
        } else if keys.gemini_env_blocked {
            agy_cmd.env_remove("GEMINI_API_KEY");
        }
        if let Ok(mut child) = agy_cmd.spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin
                    .write_all(packet.compiled_system_prompt.as_bytes())
                    .await;
            }
            if let Ok(Ok(out)) =
                tokio::time::timeout(Duration::from_secs(65), child.wait_with_output()).await
            {
                if out.status.success() {
                    let text = String::from_utf8_lossy(&out.stdout);
                    if let Some(items) = parse_ai_json_output(&text) {
                        return Ok((format!("{} (AGY CLI)", profile.summary_badge()), items));
                    }
                }
            }
        }
    }

    let bin = std::env::var("GEMINI_CLI_BIN").unwrap_or_else(|_| "gemini".into());
    let mut gem_cmd = Command::new(&bin);
    gem_cmd
        .current_dir(&sandbox_dir)
        .args([
            "--model",
            &profile.cli_model_arg,
            "-p",
            instruction,
            "--approval-mode",
            "plan",
            "--output-format",
            "text",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(gk) = &keys.gemini_key {
        gem_cmd.env("GEMINI_API_KEY", gk.as_str());
    } else if keys.gemini_env_blocked {
        gem_cmd.env_remove("GEMINI_API_KEY");
    }
    let mut child = gem_cmd
        .spawn()
        .map_err(|e| format!("Gemini CLI 실행 불가: {}", e))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(packet.compiled_system_prompt.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
    }

    let out = tokio::time::timeout(Duration::from_secs(120), child.wait_with_output())
        .await
        .map_err(|_| "Gemini CLI 응답 시간 초과(120초)".to_string())?
        .map_err(|e| e.to_string())?;

    if !out.status.success() {
        return Err("Gemini CLI 비정상 종료".into());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let items = parse_ai_json_output(&text).ok_or_else(|| "Gemini CLI JSON 파싱 실패".to_string())?;
    Ok((format!("{} (Gemini CLI)", profile.summary_badge()), items))
}

async fn call_gemini_api(
    http: &Client,
    api_key: &str,
    profile: &SanitizedBrainProfile,
    packet: &OntologyPacket,
) -> Result<(String, Vec<OxPatchItem>), String> {
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
        profile.api_model_id, api_key
    );

    let lvl = match profile.effort {
        ReasoningEffort::Low => "LOW",
        ReasoningEffort::Middle => "MEDIUM",
        ReasoningEffort::Extreme | ReasoningEffort::Max => "XHIGH",
        ReasoningEffort::High => "HIGH",
    };

    let body = json!({
        "contents": [{ "parts": [{ "text": packet.compiled_system_prompt }] }],
        "generationConfig": {
            "responseMimeType": "application/json",
            "thinkingConfig": { "thinkingLevel": lvl }
        }
    });

    let mut resp = http
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    // 일부 원소 모델(예: Carbon)에서 XHIGH 대신 HIGH만 허용할 경우 자동 폴백
    if resp.status().as_u16() == 400 && lvl == "XHIGH" {
        let fallback_body = json!({
            "contents": [{ "parts": [{ "text": packet.compiled_system_prompt }] }],
            "generationConfig": {
                "responseMimeType": "application/json",
                "thinkingConfig": { "thinkingLevel": "HIGH" }
            }
        });
        resp = http
            .post(&url)
            .json(&fallback_body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
    }

    if !resp.status().is_success() {
        return Err(format!("Gemini HTTP {}", resp.status()));
    }
    let val: Value = resp.json().await.map_err(|e| e.to_string())?;
    let parts = val["candidates"][0]["content"]["parts"]
        .as_array()
        .ok_or_else(|| "응답 파트 없음".to_string())?;
    let text = parts
        .iter()
        .rev()
        .find(|p| p.get("thought").and_then(|t| t.as_bool()) != Some(true))
        .and_then(|p| p["text"].as_str())
        .or_else(|| parts.last().and_then(|p| p["text"].as_str()))
        .ok_or_else(|| "응답 텍스트 없음".to_string())?;
    let items = parse_ai_json_output(text).ok_or_else(|| "JSON 파싱 실패".to_string())?;
    Ok((format!("{} (Server API)", profile.summary_badge()), items))
}

async fn call_anthropic_api(
    http: &Client,
    api_key: &str,
    profile: &SanitizedBrainProfile,
    packet: &OntologyPacket,
) -> Result<(String, Vec<OxPatchItem>), String> {
    let effort_str = match profile.effort {
        ReasoningEffort::Low => "low",
        ReasoningEffort::Middle => "medium",
        ReasoningEffort::High => "high",
        ReasoningEffort::Extreme => "xhigh",
        ReasoningEffort::Max => "max",
    };

    // Claude 5.5 및 Fable 5.2 세대 표준 output_config.effort 적용
    let body = json!({
        "model": profile.api_model_id,
        "max_tokens": 16384,
        "output_config": {
            "effort": effort_str
        },
        "messages": [{ "role": "user", "content": packet.compiled_system_prompt }]
    });

    let mut resp = http
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", api_key)
        .header("anthropic-version", "2023-06-01")
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    // 하위 세대 모델 선택 등으로 output_config 미지원(400) 시 thinking.budget_tokens 로 자동 폴백
    if resp.status().as_u16() == 400 {
        let budget: u32 = match profile.effort {
            ReasoningEffort::Low => 2048,
            ReasoningEffort::Middle => 4096,
            ReasoningEffort::High => 12000,
            ReasoningEffort::Extreme => 24000,
            ReasoningEffort::Max => 31999,
        };
        let legacy_body = json!({
            "model": profile.api_model_id,
            "max_tokens": budget + 4096,
            "thinking": { "type": "enabled", "budget_tokens": budget },
            "messages": [{ "role": "user", "content": packet.compiled_system_prompt }]
        });
        resp = http
            .post("https://api.anthropic.com/v1/messages")
            .header("x-api-key", api_key)
            .header("anthropic-version", "2023-06-01")
            .json(&legacy_body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
    }

    if !resp.status().is_success() {
        return Err(format!("Anthropic HTTP {}", resp.status()));
    }
    let val: Value = resp.json().await.map_err(|e| e.to_string())?;
    let blocks = val["content"]
        .as_array()
        .ok_or_else(|| "응답 블록 없음".to_string())?;
    let text = blocks
        .iter()
        .find(|b| b["type"].as_str() == Some("text"))
        .and_then(|b| b["text"].as_str())
        .or_else(|| blocks.first().and_then(|b| b["text"].as_str()))
        .ok_or_else(|| "응답 텍스트 없음".to_string())?;
    let items = parse_ai_json_output(text).ok_or_else(|| "JSON 파싱 실패".to_string())?;
    Ok((format!("{} (Server API)", profile.summary_badge()), items))
}

/// 산문 요청서 + 1~3차 기억검색 복원 맥락 + 패키지 양식을 받아
/// AWS에 설치된 CLI(agy / gemini / claude) 또는 원격 격리 금고 API로 기획서 마크다운 원문을 작성합니다.
pub async fn generate_spec_markdown_with_brain(
    http: &Client,
    keys: &JitBrainKeys,
    profile_req: &BrainProfileReq,
    compiled_draft_prompt: &str,
) -> Option<(String, String)> {
    if cfg!(test) && std::env::var("FORGINATOR_TEST_LIVE_BRAIN").ok().as_deref() != Some("1") {
        return None;
    }
    let profile = SanitizedBrainProfile::from_req(profile_req);
    let prefer_cli = std::env::var("PREFER_CLI_BRAIN")
        .ok()
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));

    match profile.family {
        BrainFamily::Gemini => {
            if prefer_cli {
                if let Ok((agent, md)) =
                    call_gemini_or_agy_cli_markdown(&profile, compiled_draft_prompt, keys).await
                {
                    return Some((agent, md));
                }
            }
            if let Some(k) = &keys.gemini_key {
                let ks = k.as_str().trim();
                if !ks.is_empty() {
                    if let Ok((agent, md)) =
                        call_gemini_api_markdown(http, ks, &profile, compiled_draft_prompt).await
                    {
                        return Some((agent, md));
                    }
                }
            }
            if !prefer_cli {
                if let Ok((agent, md)) =
                    call_gemini_or_agy_cli_markdown(&profile, compiled_draft_prompt, keys).await
                {
                    return Some((agent, md));
                }
            }
        }
        BrainFamily::Claude => {
            let try_cli_first = prefer_cli || profile.model_id == "opusplan";
            if try_cli_first {
                if let Ok((agent, md)) =
                    call_claude_cli_markdown(&profile, compiled_draft_prompt, keys).await
                {
                    return Some((agent, md));
                }
            }
            if let Some(k) = &keys.claude_key {
                let ks = k.as_str().trim();
                if !ks.is_empty() {
                    if let Ok((agent, md)) =
                        call_anthropic_api_markdown(http, ks, &profile, compiled_draft_prompt).await
                    {
                        return Some((agent, md));
                    }
                }
            }
            if !try_cli_first {
                if let Ok((agent, md)) =
                    call_claude_cli_markdown(&profile, compiled_draft_prompt, keys).await
                {
                    return Some((agent, md));
                }
            }
        }
    }
    None
}

pub fn normalize_ai_markdown_output(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    if let Some(rest) = s.strip_prefix("```markdown") {
        s = rest.trim_start();
        if let Some(inner) = s.strip_suffix("```") {
            s = inner.trim();
        }
    } else if let Some(rest) = s.strip_prefix("```md") {
        s = rest.trim_start();
        if let Some(inner) = s.strip_suffix("```") {
            s = inner.trim();
        }
    } else if let Some(rest) = s.strip_prefix("```") {
        s = rest.trim_start();
        if let Some(inner) = s.strip_suffix("```") {
            s = inner.trim();
        }
    }
    if s.chars().count() < 120 || !s.contains("# ") {
        return None;
    }
    Some(s.to_string())
}

async fn call_claude_cli_markdown(
    profile: &SanitizedBrainProfile,
    prompt_text: &str,
    keys: &JitBrainKeys,
) -> Result<(String, String), String> {
    let bin = std::env::var("CLAUDE_CLI_BIN").unwrap_or_else(|_| "claude".into());
    if !cli_binary_exists(&bin) {
        return Err("Claude CLI 미설치".into());
    }
    let instruction = match profile.effort {
        ReasoningEffort::Extreme | ReasoningEffort::Max => {
            "표준 입력(stdin)의 요청서와 패키지 양식을 바탕으로 완성된 기획서 마크다운 원문만 출력하세요. 설명 인사말 없이 `# 제목`부터 바로 시작하세요. ultrathink"
        }
        _ => "표준 입력(stdin)의 요청서와 패키지 양식을 바탕으로 완성된 기획서 마크다운 원문만 출력하세요. 설명 인사말 없이 `# 제목`부터 바로 시작하세요.",
    };
    let sandbox_dir = std::env::temp_dir().join("forginator-cli-empty");
    let _ = tokio::fs::create_dir_all(&sandbox_dir).await;

    let mut cmd = Command::new(&bin);
    cmd.current_dir(&sandbox_dir)
        .args([
            "-p",
            instruction,
            "--model",
            &profile.cli_model_arg,
            "--effort",
            profile.cli_effort_arg,
            "--no-session-persistence",
            "--tools",
            "",
            "--output-format",
            "text",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(ck) = &keys.claude_key {
        cmd.env("ANTHROPIC_API_KEY", ck.as_str());
    } else if keys.claude_env_blocked {
        cmd.env_remove("ANTHROPIC_API_KEY");
    }

    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(prompt_text.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
    }
    let out = tokio::time::timeout(Duration::from_secs(65), child.wait_with_output())
        .await
        .map_err(|_| "Claude CLI 시간 초과".to_string())?
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("Claude CLI 종료 오류".into());
    }
    let md = normalize_ai_markdown_output(&String::from_utf8_lossy(&out.stdout))
        .ok_or_else(|| "마크다운 형식 검증 실패".to_string())?;
    Ok((format!("{} (Server CLI)", profile.summary_badge()), md))
}

async fn call_gemini_or_agy_cli_markdown(
    profile: &SanitizedBrainProfile,
    prompt_text: &str,
    keys: &JitBrainKeys,
) -> Result<(String, String), String> {
    let agy_bin = std::env::var("AGY_CLI_BIN").unwrap_or_else(|_| "agy".into());
    let sandbox_dir = std::env::temp_dir().join("forginator-cli-empty");
    let _ = tokio::fs::create_dir_all(&sandbox_dir).await;
    let instruction = "표준 입력(stdin)의 요청서와 패키지 양식을 바탕으로 완성된 기획서 마크다운 원문만 출력하세요. 설명 인사말 없이 `# 제목`부터 바로 시작하세요.";

    if cli_binary_exists(&agy_bin) {
        let mut agy_cmd = Command::new(&agy_bin);
        agy_cmd
            .current_dir(&sandbox_dir)
            .args([
                "-p",
                instruction,
                "--model",
                &profile.agy_model_arg,
                "--effort",
                profile.cli_effort_arg,
                "--mode",
                "plan",
                "--disable-slash-commands",
                "--output-format",
                "text",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(gk) = &keys.gemini_key {
            agy_cmd.env("GEMINI_API_KEY", gk.as_str());
        } else if keys.gemini_env_blocked {
            agy_cmd.env_remove("GEMINI_API_KEY");
        }
        if let Ok(mut child) = agy_cmd.spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(prompt_text.as_bytes()).await;
            }
            if let Ok(Ok(out)) =
                tokio::time::timeout(Duration::from_secs(65), child.wait_with_output()).await
            {
                if out.status.success() {
                    if let Some(md) =
                        normalize_ai_markdown_output(&String::from_utf8_lossy(&out.stdout))
                    {
                        return Ok((format!("{} (AGY CLI)", profile.summary_badge()), md));
                    }
                }
            }
        }
    }

    let bin = std::env::var("GEMINI_CLI_BIN").unwrap_or_else(|_| "gemini".into());
    if !cli_binary_exists(&bin) {
        return Err("Gemini CLI 미설치".into());
    }
    let mut gem_cmd = Command::new(&bin);
    gem_cmd
        .current_dir(&sandbox_dir)
        .args([
            "--model",
            &profile.cli_model_arg,
            "-p",
            instruction,
            "--approval-mode",
            "plan",
            "--output-format",
            "text",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(gk) = &keys.gemini_key {
        gem_cmd.env("GEMINI_API_KEY", gk.as_str());
    } else if keys.gemini_env_blocked {
        gem_cmd.env_remove("GEMINI_API_KEY");
    }
    let mut child = gem_cmd.spawn().map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(prompt_text.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
    }
    let out = tokio::time::timeout(Duration::from_secs(65), child.wait_with_output())
        .await
        .map_err(|_| "Gemini CLI 시간 초과".to_string())?
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("Gemini CLI 종료 오류".into());
    }
    let md = normalize_ai_markdown_output(&String::from_utf8_lossy(&out.stdout))
        .ok_or_else(|| "마크다운 형식 검증 실패".to_string())?;
    Ok((format!("{} (Gemini CLI)", profile.summary_badge()), md))
}

async fn call_gemini_api_markdown(
    http: &Client,
    api_key: &str,
    profile: &SanitizedBrainProfile,
    prompt_text: &str,
) -> Result<(String, String), String> {
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
        profile.api_model_id, api_key
    );
    let lvl = match profile.effort {
        ReasoningEffort::Low => "LOW",
        ReasoningEffort::Middle => "MEDIUM",
        ReasoningEffort::Extreme | ReasoningEffort::Max => "XHIGH",
        ReasoningEffort::High => "HIGH",
    };
    let body = json!({
        "contents": [{ "parts": [{ "text": prompt_text }] }],
        "generationConfig": {
            "thinkingConfig": { "thinkingLevel": lvl }
        }
    });
    let mut resp = http.post(&url).json(&body).send().await.map_err(|e| e.to_string())?;
    if resp.status().as_u16() == 400 && lvl == "XHIGH" {
        let fb = json!({
            "contents": [{ "parts": [{ "text": prompt_text }] }],
            "generationConfig": { "thinkingConfig": { "thinkingLevel": "HIGH" } }
        });
        resp = http.post(&url).json(&fb).send().await.map_err(|e| e.to_string())?;
    }
    if !resp.status().is_success() {
        return Err(format!("Gemini HTTP {}", resp.status()));
    }
    let val: Value = resp.json().await.map_err(|e| e.to_string())?;
    let parts = val["candidates"][0]["content"]["parts"]
        .as_array()
        .ok_or_else(|| "응답 파트 없음".to_string())?;
    let text = parts
        .iter()
        .rev()
        .find(|p| p.get("thought").and_then(|t| t.as_bool()) != Some(true))
        .and_then(|p| p["text"].as_str())
        .or_else(|| parts.last().and_then(|p| p["text"].as_str()))
        .ok_or_else(|| "응답 텍스트 없음".to_string())?;
    let md = normalize_ai_markdown_output(text).ok_or_else(|| "마크다운 형식 검증 실패".to_string())?;
    Ok((format!("{} (Server API)", profile.summary_badge()), md))
}

async fn call_anthropic_api_markdown(
    http: &Client,
    api_key: &str,
    profile: &SanitizedBrainProfile,
    prompt_text: &str,
) -> Result<(String, String), String> {
    let effort_str = match profile.effort {
        ReasoningEffort::Low => "low",
        ReasoningEffort::Middle => "medium",
        ReasoningEffort::High => "high",
        ReasoningEffort::Extreme => "xhigh",
        ReasoningEffort::Max => "max",
    };
    let body = json!({
        "model": profile.api_model_id,
        "max_tokens": 16384,
        "output_config": { "effort": effort_str },
        "messages": [{ "role": "user", "content": prompt_text }]
    });
    let mut resp = http
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", api_key)
        .header("anthropic-version", "2023-06-01")
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().as_u16() == 400 {
        let legacy_body = json!({
            "model": profile.api_model_id,
            "max_tokens": 8192,
            "messages": [{ "role": "user", "content": prompt_text }]
        });
        resp = http
            .post("https://api.anthropic.com/v1/messages")
            .header("x-api-key", api_key)
            .header("anthropic-version", "2023-06-01")
            .json(&legacy_body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
    }
    if !resp.status().is_success() {
        return Err(format!("Anthropic HTTP {}", resp.status()));
    }
    let val: Value = resp.json().await.map_err(|e| e.to_string())?;
    let blocks = val["content"]
        .as_array()
        .ok_or_else(|| "응답 블록 없음".to_string())?;
    let text = blocks
        .iter()
        .find(|b| b["type"].as_str() == Some("text"))
        .and_then(|b| b["text"].as_str())
        .or_else(|| blocks.first().and_then(|b| b["text"].as_str()))
        .ok_or_else(|| "응답 텍스트 없음".to_string())?;
    let md = normalize_ai_markdown_output(text).ok_or_else(|| "마크다운 형식 검증 실패".to_string())?;
    Ok((format!("{} (Server API)", profile.summary_badge()), md))
}
