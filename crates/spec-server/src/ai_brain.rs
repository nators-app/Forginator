use reqwest::Client;
use serde::Deserialize;
use serde_json::json;
use spec_core::{
    deterministic_ontology_review, OntologyPacket, OxDecision, OxPatchItem, OxProposal,
};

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

#[derive(Debug, Clone)]
pub struct EphemeralKeyOverride {
    pub provider: String,
    pub api_key: String,
}

/// 서버 메모리 환경변수(GEMINI_API_KEY / ANTHROPIC_API_KEY / OPENAI_API_KEY) 또는
/// 저장되지 않는 1회성 메모리 키로 무상태 온톨로지 패킷을 실행하고,
/// 키가 없으면 순정 Rust 내장 온톨로지 규칙 엔진으로 즉시 OX 보완안을 생성합니다.
pub async fn run_ontology_review(
    http: &Client,
    packet: &OntologyPacket,
    proposal_id: &str,
    now_iso: &str,
    ephemeral: Option<EphemeralKeyOverride>,
) -> OxProposal {
    if let Some(ep) = ephemeral {
        if !ep.api_key.trim().is_empty() {
            let res = match ep.provider.as_str() {
                "anthropic" => call_anthropic(http, ep.api_key.trim(), packet).await,
                "openai" => call_openai(http, ep.api_key.trim(), packet).await,
                _ => call_gemini(http, ep.api_key.trim(), packet).await,
            };
            if let Ok((agent, items)) = res {
                if !items.is_empty() {
                    return wrap_proposal(packet, proposal_id, now_iso, &agent, items);
                }
            }
        }
    }

    if let Ok(k) = std::env::var("GEMINI_API_KEY") {
        if !k.trim().is_empty() {
            if let Ok((agent, items)) = call_gemini(http, k.trim(), packet).await {
                if !items.is_empty() {
                    return wrap_proposal(packet, proposal_id, now_iso, &agent, items);
                }
            }
        }
    }
    if let Ok(k) = std::env::var("ANTHROPIC_API_KEY") {
        if !k.trim().is_empty() {
            if let Ok((agent, items)) = call_anthropic(http, k.trim(), packet).await {
                if !items.is_empty() {
                    return wrap_proposal(packet, proposal_id, now_iso, &agent, items);
                }
            }
        }
    }
    if let Ok(k) = std::env::var("OPENAI_API_KEY") {
        if !k.trim().is_empty() {
            if let Ok((agent, items)) = call_openai(http, k.trim(), packet).await {
                if !items.is_empty() {
                    return wrap_proposal(packet, proposal_id, now_iso, &agent, items);
                }
            }
        }
    }

    deterministic_ontology_review(packet, proposal_id, now_iso)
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
            section: r.section.unwrap_or_else(|| "온톨로지 보완".into()),
            code: r.code,
            summary: r.summary,
            before_text: r.before_text,
            after_text: r.after_text,
            if_approved: if r.if_approved.is_empty() {
                "승인 시 기획서 요구사항에 즉시 반영됩니다.".into()
            } else {
                r.if_approved
            },
            if_rejected: if r.if_rejected.is_empty() {
                "반려 시 원문을 유지하고 작가의 말을 토대로 재작성합니다.".into()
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

async fn call_gemini(
    http: &Client,
    api_key: &str,
    packet: &OntologyPacket,
) -> Result<(String, Vec<OxPatchItem>), String> {
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent?key={}",
        api_key
    );
    let body = json!({
        "contents": [{ "parts": [{ "text": packet.compiled_system_prompt }] }],
        "generationConfig": { "responseMimeType": "application/json", "temperature": 0.2 }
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
    let val: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    let text = val["candidates"][0]["content"]["parts"][0]["text"]
        .as_str()
        .ok_or_else(|| "응답 텍스트 없음".to_string())?;
    let items = parse_ai_json_output(text).ok_or_else(|| "JSON 파싱 실패".to_string())?;
    Ok(("Gemini 2.5 Flash (Server Ontology)".into(), items))
}

async fn call_anthropic(
    http: &Client,
    api_key: &str,
    packet: &OntologyPacket,
) -> Result<(String, Vec<OxPatchItem>), String> {
    let body = json!({
        "model": "claude-sonnet-4-5",
        "max_tokens": 2500,
        "temperature": 0.2,
        "messages": [{ "role": "user", "content": packet.compiled_system_prompt }]
    });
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
    let val: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    let text = val["content"][0]["text"]
        .as_str()
        .ok_or_else(|| "응답 텍스트 없음".to_string())?;
    let items = parse_ai_json_output(text).ok_or_else(|| "JSON 파싱 실패".to_string())?;
    Ok(("Claude Sonnet (Server Ontology)".into(), items))
}

async fn call_openai(
    http: &Client,
    api_key: &str,
    packet: &OntologyPacket,
) -> Result<(String, Vec<OxPatchItem>), String> {
    let body = json!({
        "model": "gpt-4.1-mini",
        "temperature": 0.2,
        "response_format": { "type": "json_object" },
        "messages": [{ "role": "user", "content": packet.compiled_system_prompt }]
    });
    let resp = http
        .post("https://api.openai.com/v1/chat/completions")
        .bearer_auth(api_key)
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("OpenAI HTTP {}", resp.status()));
    }
    let val: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    let text = val["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(|| "응답 텍스트 없음".to_string())?;
    let items = parse_ai_json_output(text).ok_or_else(|| "JSON 파싱 실패".to_string())?;
    Ok(("OpenAI (Server Ontology)".into(), items))
}
