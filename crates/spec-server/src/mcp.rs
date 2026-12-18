use crate::store::{compute_doc_counts, todo_to_parsed, AppStore};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use spec_core::{
    all_templates, chunk_concept, compose_asset_prompt, extract_ox_proposals,
    scan_cross_doc_mismatches, standard_game_ontology_graph, strip_embedded_ox,
    victorian_factorio_presets, AssetPromptParams, DocForScan, OxDecision, OxPatchItem, OxProposal,
};

#[derive(Debug, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: Option<String>,
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Serialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<Value>,
}

impl JsonRpcResponse {
    pub fn ok(id: Option<Value>, result: Value) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: Some(result),
            error: None,
        }
    }

    pub fn err(id: Option<Value>, code: i64, message: impl Into<String>) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(json!({ "code": code, "message": message.into() })),
        }
    }
}

pub fn mcp_tool_definitions() -> Value {
    json!([
        {
            "name": "ontology_get_mindset",
            "description": "컨텍스트가 저장되지 않은 어떤 AI라도 즉시 게임 기획서(PRD·GDD·DB·ASSET·서버PRD)를 일관된 기준으로 검토·작성하도록 「입력-온톨로지 엔티티 그래프-출력 OX 계약」 데이터 마인드셋을 반환합니다.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "doc_id": { "type": "integer", "description": "특정 문서까지 결합한 완성 패킷이 필요할 때 문서 ID (생략 시 표준 온톨로지 그래프 반환)" }
                }
            }
        },
        {
            "name": "spec_list_docs",
            "description": "Forginator 볼트에 저장된 모든 게임 기획 문서 폴더, 토큰 분량(4,000~10,000 구간), 검토·미결·OX 결재 대기 건수를 조회합니다.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "spec_read_concept",
            "description": "4,000~10,000+ 토큰 분량의 게임 기획 원문을 섹션 청크 단위로 손실 없이 읽습니다.",
            "inputSchema": {
                "type": "object",
                "required": ["doc_id"],
                "properties": {
                    "doc_id": { "type": "integer" },
                    "max_chunk_tokens": { "type": "integer", "default": 4500 },
                    "chunk_index": { "type": "integer" }
                }
            }
        },
        {
            "name": "spec_list_templates",
            "description": "6대 게임 기획 표준 양식과 클린룸 직교 타일 에셋 프롬프트 10종 구조 레시피를 조회합니다.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "spec_scan_mismatches",
            "description": "저장된 다중 기획 문서 사이의 우선순위 충돌, 에셋 파일명 해상도 접미사(`<가로>x<세로>.png`) 누락, 다국어 DB 열 누락(`MM-xx`)을 정적 연산합니다.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "asset_build_prompt",
            "description": "투영법(직교 캐비닛 투영 등), 시대·재질, 팔레트, 배경 알파 규격, 오브젝트 목록을 받아 시각 일관성이 고정된 게임 에셋 시트 프롬프트를 조립합니다.",
            "inputSchema": {
                "type": "object",
                "required": ["subject_items"],
                "properties": {
                    "era_and_style": { "type": "string" },
                    "projection": { "type": "string" },
                    "palette": { "type": "string" },
                    "background_mode": { "type": "string" },
                    "tile_resolution": { "type": "string" },
                    "subject_items": { "type": "string" }
                }
            }
        },
        {
            "name": "spec_propose_ox_patch",
            "description": "Git 저장소에 직접 커밋하기 전, AI가 보완한 요구사항/수식/에셋 명세를 웹 OX 결재판에 상정합니다.",
            "inputSchema": {
                "type": "object",
                "required": ["doc_id", "items"],
                "properties": {
                    "doc_id": { "type": "integer" },
                    "agent_name": { "type": "string", "default": "MCP Agent" },
                    "proposed_full_md": { "type": "string" },
                    "items": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "required": ["summary", "after_text"],
                            "properties": {
                                "id": { "type": "string" },
                                "section": { "type": "string" },
                                "code": { "type": "string" },
                                "summary": { "type": "string" },
                                "before_text": { "type": "string" },
                                "after_text": { "type": "string" },
                                "if_approved": { "type": "string" },
                                "if_rejected": { "type": "string" }
                            }
                        }
                    }
                }
            }
        },
        {
            "name": "spec_poll_updates",
            "description": "1시간 주기 예약작업(/schedule) 또는 CLI 에이전트가 최근 수정된 문서, 미검수 초안, 작가의 O 승인 / X 반려(작가의 말) 결재 결과를 확인합니다.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "spec_export_git_ready",
            "description": "OX 결재판에서 승인 완료된 기획 문서를 Git 리포지토리 커밋용 규격 마크다운으로 반출합니다.",
            "inputSchema": {
                "type": "object",
                "required": ["doc_id"],
                "properties": {
                    "doc_id": { "type": "integer" }
                }
            }
        }
    ])
}

pub async fn handle_mcp_rpc(
    store: &AppStore,
    uid: &str,
    req: JsonRpcRequest,
) -> Option<JsonRpcResponse> {
    let _ = req.jsonrpc;
    match req.method.as_str() {
        "notifications/initialized" | "notifications/cancelled" => None,
        "ping" => Some(JsonRpcResponse::ok(req.id, json!({}))),
        "initialize" => Some(JsonRpcResponse::ok(
            req.id,
            json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {
                    "tools": { "listChanged": false }
                },
                "serverInfo": {
                    "name": "forginator-mcp",
                    "version": "0.2.0"
                }
            }),
        )),
        "tools/list" => Some(JsonRpcResponse::ok(
            req.id,
            json!({ "tools": mcp_tool_definitions() }),
        )),
        "tools/call" => {
            let name = req.params["name"].as_str().unwrap_or("");
            let args = &req.params["arguments"];
            match dispatch_tool(store, uid, name, args).await {
                Ok(val) => {
                    let pretty = serde_json::to_string_pretty(&val).unwrap_or_default();
                    Some(JsonRpcResponse::ok(
                        req.id,
                        json!({
                            "content": [{ "type": "text", "text": pretty }],
                            "isError": false
                        }),
                    ))
                }
                Err(msg) => Some(JsonRpcResponse::ok(
                    req.id,
                    json!({
                        "content": [{ "type": "text", "text": format!("오류: {}", msg) }],
                        "isError": true
                    }),
                )),
            }
        }
        other => Some(JsonRpcResponse::err(
            req.id,
            -32601,
            format!("지원하지 않는 MCP 메서드입니다: {}", other),
        )),
    }
}

async fn dispatch_tool(
    store: &AppStore,
    uid: &str,
    name: &str,
    args: &Value,
) -> Result<Value, String> {
    match name {
        "ontology_get_mindset" => {
            if let Some(doc_id) = args["doc_id"].as_i64() {
                let packet = store.build_doc_ontology_packet(uid, doc_id).await?;
                Ok(serde_json::to_value(packet).unwrap_or_default())
            } else {
                Ok(json!({
                    "schema_version": "game-ontology-v1.0",
                    "principle": "입력(기획 원문) -> 온톨로지 그래프(엔티티·관계·수식·명명 제약) -> 출력(Git 직행 금지 · 웹 OX 결재 안건)",
                    "entity_graph": standard_game_ontology_graph()
                }))
            }
        }
        "spec_list_docs" => {
            let (docs, todos) = store.list_docs_and_todos(uid).await?;
            let (all, _, by_doc) = compute_doc_counts(&docs, &todos);
            let list = docs
                .into_iter()
                .map(|d| {
                    let c = by_doc.get(&d.id).cloned().unwrap_or_default();
                    json!({
                        "id": d.id,
                        "title": d.title,
                        "file_name": d.file_name,
                        "updated_at": d.updated_at,
                        "tokens": c.tokens,
                        "counts": c
                    })
                })
                .collect::<Vec<_>>();
            Ok(json!({ "summary": all, "docs": list }))
        }
        "spec_read_concept" => {
            let doc_id = args["doc_id"]
                .as_i64()
                .ok_or_else(|| "doc_id 정수가 필요합니다.".to_string())?;
            let max_tokens = args["max_chunk_tokens"].as_u64().unwrap_or(4500) as usize;
            let (docs, _) = store.list_docs_and_todos(uid).await?;
            let doc = docs
                .into_iter()
                .find(|d| d.id == doc_id)
                .ok_or_else(|| "문서를 찾을 수 없습니다.".to_string())?;
            let (clean, ox) = extract_ox_proposals(&doc.source_md);
            let chunks = chunk_concept(&clean, max_tokens);
            if let Some(idx) = args["chunk_index"].as_u64() {
                let c = chunks
                    .into_iter()
                    .find(|x| x.index == idx as usize)
                    .ok_or_else(|| "해당 chunk_index가 없습니다.".to_string())?;
                Ok(json!({ "doc_id": doc.id, "title": doc.title, "chunk": c }))
            } else {
                Ok(json!({
                    "doc_id": doc.id,
                    "title": doc.title,
                    "updated_at": doc.updated_at,
                    "ox_proposals_count": ox.len(),
                    "chunks": chunks
                }))
            }
        }
        "spec_list_templates" => Ok(json!({
            "templates": all_templates(),
            "orthogonal_steampunk_asset_presets": victorian_factorio_presets()
        })),
        "spec_scan_mismatches" => {
            let (docs, todos) = store.list_docs_and_todos(uid).await?;
            let scan_docs = docs
                .iter()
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
            let mm = scan_cross_doc_mismatches(&scan_docs);
            Ok(json!({ "mismatch_count": mm.len(), "mismatches": mm }))
        }
        "asset_build_prompt" => {
            let params = AssetPromptParams {
                preset_id: None,
                era_and_style: args["era_and_style"].as_str().unwrap_or("").into(),
                projection: args["projection"].as_str().unwrap_or("").into(),
                palette: args["palette"].as_str().unwrap_or("").into(),
                background_mode: args["background_mode"].as_str().unwrap_or("").into(),
                tile_resolution: args["tile_resolution"].as_str().unwrap_or("").into(),
                subject_items: args["subject_items"]
                    .as_str()
                    .ok_or_else(|| "subject_items가 필요합니다.".to_string())?
                    .into(),
            };
            Ok(json!({ "prompt_en": compose_asset_prompt(&params) }))
        }
        "spec_propose_ox_patch" => {
            let doc_id = args["doc_id"]
                .as_i64()
                .ok_or_else(|| "doc_id가 필요합니다.".to_string())?;
            let (docs, _) = store.list_docs_and_todos(uid).await?;
            let doc = docs
                .iter()
                .find(|d| d.id == doc_id)
                .ok_or_else(|| "대상 문서를 찾을 수 없습니다.".to_string())?;
            let raw_items = args["items"]
                .as_array()
                .ok_or_else(|| "items 배열이 필요합니다.".to_string())?;
            if raw_items.is_empty() {
                return Err("최소 1개 이상의 OX 보완 항목이 필요합니다.".into());
            }
            let items = raw_items
                .iter()
                .enumerate()
                .map(|(i, v)| OxPatchItem {
                    id: v["id"]
                        .as_str()
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| format!("OX-{:02}", i + 1)),
                    section: v["section"].as_str().unwrap_or("AI 보완 제안").into(),
                    code: v["code"].as_str().map(|s| s.to_string()),
                    summary: v["summary"].as_str().unwrap_or("기획 구체화").into(),
                    before_text: v["before_text"].as_str().unwrap_or("").into(),
                    after_text: v["after_text"].as_str().unwrap_or("").into(),
                    if_approved: v["if_approved"]
                        .as_str()
                        .unwrap_or("승인 시 기획 문서에 반영됩니다.")
                        .into(),
                    if_rejected: v["if_rejected"]
                        .as_str()
                        .unwrap_or("반려 시 기존 문장을 유지합니다.")
                        .into(),
                    decision: OxDecision::Pending,
                    author_note: None,
                })
                .collect::<Vec<_>>();

            let prop = OxProposal {
                proposal_id: format!("ox-{}", Utc::now().timestamp_millis()),
                doc_id,
                doc_title: doc.title.clone(),
                agent_name: args["agent_name"].as_str().unwrap_or("MCP Agent").into(),
                created_at: Utc::now().to_rfc3339(),
                proposed_full_md: args["proposed_full_md"].as_str().map(|s| s.to_string()),
                items,
            };
            let saved = store.save_ox_proposal(uid, prop).await?;
            Ok(json!({
                "status": "registered_for_ox_review",
                "proposal_id": saved.proposal_id,
                "verdict_summary": saved.summary()
            }))
        }
        "spec_poll_updates" => {
            let (docs, todos) = store.list_docs_and_todos(uid).await?;
            let mut feed = Vec::new();
            for d in docs {
                let (clean, ox_list) = extract_ox_proposals(&d.source_md);
                let rejected_feedback = ox_list
                    .iter()
                    .flat_map(|p| p.items.iter())
                    .filter(|i| i.decision == OxDecision::Rejected)
                    .map(|i| {
                        json!({
                            "id": i.id,
                            "summary": i.summary,
                            "author_note": i.author_note
                        })
                    })
                    .collect::<Vec<_>>();
                let open_pending = todos
                    .iter()
                    .filter(|t| t.doc_id == Some(d.id) && t.kind == "pending" && !t.is_done)
                    .count();
                feed.push(json!({
                    "doc_id": d.id,
                    "title": d.title,
                    "updated_at": d.updated_at,
                    "tokens": spec_core::estimate_tokens(&clean),
                    "open_pending_items": open_pending,
                    "ox_proposals": ox_list.iter().map(|p| json!({
                        "proposal_id": p.proposal_id,
                        "agent_name": p.agent_name,
                        "summary": p.summary()
                    })).collect::<Vec<_>>(),
                    "rejected_items_needing_rework": rejected_feedback
                }));
            }
            Ok(json!({ "checked_at": Utc::now().to_rfc3339(), "documents": feed }))
        }
        "spec_export_git_ready" => {
            let doc_id = args["doc_id"]
                .as_i64()
                .ok_or_else(|| "doc_id가 필요합니다.".to_string())?;
            let (docs, _) = store.list_docs_and_todos(uid).await?;
            let doc = docs
                .iter()
                .find(|d| d.id == doc_id)
                .ok_or_else(|| "문서를 찾을 수 없습니다.".to_string())?;
            let (_, ox_list) = extract_ox_proposals(&doc.source_md);
            let unapproved: usize = ox_list
                .iter()
                .map(|p| p.summary().pending + p.summary().rejected_x)
                .sum();
            let (title, md) = store.export_doc_markdown(uid, doc_id).await?;
            Ok(json!({
                "doc_id": doc_id,
                "title": title,
                "git_ready": unapproved == 0,
                "unapproved_ox_items": unapproved,
                "markdown": md
            }))
        }
        _ => Err(format!("알 수 없는 도구 이름입니다: {}", name)),
    }
}
