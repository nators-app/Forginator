use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use spec_core::{
    deterministic_ontology_review, OntologyPacket, OxDecision, OxPatchItem, OxProposal,
};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrainProfileReq {
    #[serde(default = "default_family")]
    pub family: String,
    #[serde(default)]
    pub model: String,
    #[serde(default = "default_effort")]
    pub effort: String,
}

fn default_family() -> String {
    "claude".into()
}
fn default_effort() -> String {
    "high".into()
}

impl Default for BrainProfileReq {
    fn default() -> Self {
        Self {
            family: "claude".into(),
            model: "claude-sonnet-4-6".into(),
            effort: "high".into(),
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

#[derive(Debug, Clone)]
pub struct SanitizedBrainProfile {
    pub family: BrainFamily,
    pub model_id: &'static str,
    pub cli_model_arg: &'static str,
    pub api_model_id: &'static str,
    pub display_model: &'static str,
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

        match fam {
            BrainFamily::Gemini => {
                let (model_id, display_model) = match req.model.trim() {
                    "gemini-3.1-pro-preview" => ("gemini-3.1-pro-preview", "Gemini 3.1 Pro"),
                    "gemini-3-flash-preview" => ("gemini-3-flash-preview", "Gemini 3 Flash"),
                    "gemini-2.5-pro" => ("gemini-2.5-pro", "Gemini 2.5 Pro"),
                    "gemini-2.5-flash" => ("gemini-2.5-flash", "Gemini 2.5 Flash"),
                    _ => ("gemini-3.1-pro-preview", "Gemini 3.1 Pro"),
                };
                // Gemini 소분류는 Low / Middle / High 3단계 고정
                let (effort, effort_label, cli_effort_arg) = match req.effort.trim().to_lowercase().as_str() {
                    "low" => (ReasoningEffort::Low, "Low", "low"),
                    "middle" | "medium" => (ReasoningEffort::Middle, "Middle", "medium"),
                    _ => (ReasoningEffort::High, "High", "high"),
                };
                Self {
                    family: BrainFamily::Gemini,
                    model_id,
                    cli_model_arg: model_id,
                    api_model_id: model_id,
                    display_model,
                    effort,
                    effort_label,
                    cli_effort_arg,
                }
            }
            BrainFamily::Claude => {
                let (model_id, cli_arg, api_id, display_model) = match req.model.trim() {
                    "claude-opus-4-6" | "opus" => (
                        "claude-opus-4-6",
                        "opus",
                        "claude-opus-4-6",
                        "Claude Opus 4.6",
                    ),
                    "opusplan" => (
                        "opusplan",
                        "opusplan",
                        "claude-opus-4-6",
                        "Claude OpusPlan",
                    ),
                    "claude-haiku-4-5" | "haiku" => (
                        "claude-haiku-4-5",
                        "haiku",
                        "claude-haiku-4-5",
                        "Claude Haiku 4.5",
                    ),
                    _ => (
                        "claude-sonnet-4-6",
                        "sonnet",
                        "claude-sonnet-4-6",
                        "Claude Sonnet 4.6",
                    ),
                };
                // Claude 소분류는 Low / Middle / High / Extreme(xhigh·ultrathink) / Max 5단계 지원
                let (effort, effort_label, cli_effort_arg) = match req.effort.trim().to_lowercase().as_str() {
                    "low" => (ReasoningEffort::Low, "Low", "low"),
                    "middle" | "medium" => (ReasoningEffort::Middle, "Middle", "medium"),
                    "extreme" | "xhigh" | "ultrathink" => (ReasoningEffort::Extreme, "Extreme", "xhigh"),
                    "max" => (ReasoningEffort::Max, "Max", "max"),
                    _ => (ReasoningEffort::High, "High", "high"),
                };
                Self {
                    family: BrainFamily::Claude,
                    model_id,
                    cli_model_arg: cli_arg,
                    api_model_id: api_id,
                    display_model,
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
            BrainFamily::Gemini => format!("gemini --model {} -p", self.cli_model_arg),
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

pub fn brain_catalog_status() -> Value {
    let gemini_api = std::env::var("GEMINI_API_KEY")
        .ok()
        .is_some_and(|k| !k.trim().is_empty());
    let claude_api = std::env::var("ANTHROPIC_API_KEY")
        .ok()
        .is_some_and(|k| !k.trim().is_empty());
    let gemini_bin = std::env::var("GEMINI_CLI_BIN").unwrap_or_else(|_| "gemini".into());
    let claude_bin = std::env::var("CLAUDE_CLI_BIN").unwrap_or_else(|_| "claude".into());
    let gemini_cli = cli_binary_exists(&gemini_bin);
    let claude_cli = cli_binary_exists(&claude_bin);

    json!({
        "server_status": {
            "gemini_cli_installed": gemini_cli,
            "gemini_api_configured": gemini_api,
            "claude_cli_installed": claude_cli,
            "claude_api_configured": claude_api,
        },
        "families": [
            {
                "id": "gemini",
                "label": "Gemini (Gemini CLI · API)",
                "models": [
                    { "id": "gemini-3.1-pro-preview", "label": "Gemini 3.1 Pro (심층 구조 · 교차 검증)" },
                    { "id": "gemini-3-flash-preview", "label": "Gemini 3 Flash (빠른 표준 검토)" },
                    { "id": "gemini-2.5-pro", "label": "Gemini 2.5 Pro (장문 정밀 검토)" },
                    { "id": "gemini-2.5-flash", "label": "Gemini 2.5 Flash (초안 경량 점검)" }
                ],
                "efforts": [
                    { "id": "low", "label": "Low (경량 · 빠른 응답)" },
                    { "id": "middle", "label": "Middle (표준 · 균형 추론)" },
                    { "id": "high", "label": "High (심층 · 다단계 정밀 검증)" }
                ]
            },
            {
                "id": "claude",
                "label": "Claude (Claude CLI · API)",
                "models": [
                    { "id": "claude-opus-4-6", "label": "Claude Opus 4.6 (최상위 심층 설계 · opus)" },
                    { "id": "claude-sonnet-4-6", "label": "Claude Sonnet 4.6 (표준 균형 검토 · sonnet)" },
                    { "id": "opusplan", "label": "Claude OpusPlan (CLI 아키텍처 설계 · opusplan)" },
                    { "id": "claude-haiku-4-5", "label": "Claude Haiku 4.5 (빠른 규칙·문장 점검 · haiku)" }
                ],
                "efforts": [
                    { "id": "low", "label": "Low (경량 · --effort low)" },
                    { "id": "middle", "label": "Middle (표준 · --effort medium)" },
                    { "id": "high", "label": "High (심층 · --effort high)" },
                    { "id": "extreme", "label": "Extreme (초심층 · --effort xhigh / ultrathink)" },
                    { "id": "max", "label": "Max (최대 한계 추론 · --effort max / 32k)" }
                ]
            }
        ]
    })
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

/// 서버 내부에 격리 등록된 CLI(claude / gemini) 또는 서버 환경변수(ANTHROPIC_API_KEY / GEMINI_API_KEY)로만
/// 기획서 검토를 수행합니다. 클라이언트로 API 키를 받거나 내려보내지 않습니다.
pub async fn run_ontology_review(
    http: &Client,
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
                if let Ok((agent, items)) = call_gemini_cli(&profile, packet).await {
                    if !items.is_empty() {
                        return wrap_proposal(packet, proposal_id, now_iso, &agent, items);
                    }
                }
            }
            if let Ok(k) = std::env::var("GEMINI_API_KEY") {
                if !k.trim().is_empty() {
                    if let Ok((agent, items)) = call_gemini_api(http, k.trim(), &profile, packet).await {
                        if !items.is_empty() {
                            return wrap_proposal(packet, proposal_id, now_iso, &agent, items);
                        }
                    }
                }
            }
            if !prefer_cli {
                if let Ok((agent, items)) = call_gemini_cli(&profile, packet).await {
                    if !items.is_empty() {
                        return wrap_proposal(packet, proposal_id, now_iso, &agent, items);
                    }
                }
            }
        }
        BrainFamily::Claude => {
            // opusplan 은 CLI 특화 별칭이므로 CLI 설치 시 CLI를 먼저 시도합니다.
            let try_cli_first = prefer_cli || profile.model_id == "opusplan";
            if try_cli_first {
                if let Ok((agent, items)) = call_claude_cli(&profile, packet).await {
                    if !items.is_empty() {
                        return wrap_proposal(packet, proposal_id, now_iso, &agent, items);
                    }
                }
            }
            if let Ok(k) = std::env::var("ANTHROPIC_API_KEY") {
                if !k.trim().is_empty() {
                    if let Ok((agent, items)) = call_anthropic_api(http, k.trim(), &profile, packet).await {
                        if !items.is_empty() {
                            return wrap_proposal(packet, proposal_id, now_iso, &agent, items);
                        }
                    }
                }
            }
            if !try_cli_first {
                if let Ok((agent, items)) = call_claude_cli(&profile, packet).await {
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

    let mut child = Command::new(&bin)
        .current_dir(&sandbox_dir)
        .args([
            "-p",
            instruction,
            "--model",
            profile.cli_model_arg,
            "--effort",
            profile.cli_effort_arg,
            "--max-turns",
            "1",
            "--tools",
            "",
            "--output-format",
            "text",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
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

/// 셸을 거치지 않고 배열 인자·stdin 파이프만으로 헤드리스 Gemini CLI를 격리 실행합니다.
async fn call_gemini_cli(
    profile: &SanitizedBrainProfile,
    packet: &OntologyPacket,
) -> Result<(String, Vec<OxPatchItem>), String> {
    let bin = std::env::var("GEMINI_CLI_BIN").unwrap_or_else(|_| "gemini".into());
    let instruction = format!(
        "추론 깊이 [{}] 기준으로 표준 입력(stdin)의 기획 문서와 패키지 기준표를 검토해 JSON 객체({{\"items\":[...]}}) 하나만 출력하세요.",
        profile.effort_label
    );

    let sandbox_dir = std::env::temp_dir().join("forginator-cli-empty");
    let _ = tokio::fs::create_dir_all(&sandbox_dir).await;

    let mut child = Command::new(&bin)
        .current_dir(&sandbox_dir)
        .args([
            "--model",
            profile.cli_model_arg,
            "-p",
            &instruction,
            "--output-format",
            "text",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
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
    Ok((format!("{} (Server CLI)", profile.summary_badge()), items))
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

    let gen_cfg = if profile.api_model_id.starts_with("gemini-3") {
        let lvl = match profile.effort {
            ReasoningEffort::Low => "LOW",
            ReasoningEffort::Middle => "MEDIUM",
            _ => "HIGH",
        };
        json!({
            "responseMimeType": "application/json",
            "thinkingConfig": { "thinkingLevel": lvl }
        })
    } else {
        let budget = match profile.effort {
            ReasoningEffort::Low => 1024,
            ReasoningEffort::Middle => 6144,
            _ => 16384,
        };
        json!({
            "responseMimeType": "application/json",
            "temperature": 0.2,
            "thinkingConfig": { "thinkingBudget": budget }
        })
    };

    let body = json!({
        "contents": [{ "parts": [{ "text": packet.compiled_system_prompt }] }],
        "generationConfig": gen_cfg
    });

    let resp = http
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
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
    let thinking_budget: Option<u32> = match profile.effort {
        ReasoningEffort::Low => None,
        ReasoningEffort::Middle => Some(4096),
        ReasoningEffort::High => Some(12000),
        ReasoningEffort::Extreme => Some(24000),
        ReasoningEffort::Max => Some(31999),
    };

    let body = if let Some(budget) = thinking_budget {
        json!({
            "model": profile.api_model_id,
            "max_tokens": budget + 4096,
            "thinking": {
                "type": "enabled",
                "budget_tokens": budget
            },
            "messages": [{ "role": "user", "content": packet.compiled_system_prompt }]
        })
    } else {
        json!({
            "model": profile.api_model_id,
            "max_tokens": 4096,
            "temperature": 0.2,
            "messages": [{ "role": "user", "content": packet.compiled_system_prompt }]
        })
    };

    let resp = http
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", api_key)
        .header("anthropic-version", "2023-06-01")
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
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
