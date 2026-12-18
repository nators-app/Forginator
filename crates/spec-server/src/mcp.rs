use crate::store::{compute_doc_counts, todo_to_parsed, AppStore};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use spec_core::{
    all_templates, chunk_concept, compose_asset_prompt, extract_ox_proposals,
    orthogonal_tile_presets, sample_custom_package_json, scan_cross_doc_mismatches,
    strip_embedded_ox, AssetPromptParams, DocForScan, OxDecision, OxPatchItem, OxProposal,
    SpecPackage,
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
            "description": "이전 대화 기억이 없는 AI도 현재 패키지의 기준표대로 기획서를 검토·작성할 수 있게 「입력 문서 - 패키지 기준표 - OX 출력 계약」 패킷을 반환합니다.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "doc_id": { "type": "integer", "description": "특정 문서까지 묶은 완성 패킷이 필요할 때 문서 ID (생략 시 현재 패키지 기준표 반환)" },
                    "package_id": { "type": "string", "description": "패키지 ID (예: game-studio, web-service, general-project)" }
                }
            }
        },
        {
            "name": "spec_list_packages",
            "description": "설치된 기획 패키지 목록(게임 기획 패키지, 웹·앱 서비스 패키지, 일반 사업·프로젝트 패키지 및 사용자 등록 패키지)과 패키지별 양식·기준표를 조회합니다.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "spec_install_package",
            "description": "게임 외 새로운 분야의 기획 패키지 포맷(양식·자동완성·검토 기준표 JSON)을 저장소에 추가하거나 갱신합니다.",
            "inputSchema": {
                "type": "object",
                "required": ["package"],
                "properties": {
                    "package": { "type": "object", "description": "SpecPackage 규격 JSON 객체" }
                }
            }
        },
        {
            "name": "spec_list_docs",
            "description": "저장소에 있는 내 기획 문서 목록, 패키지 종류, 토큰 분량(4,000~10,000 구간), 검토·미결·OX 대기 건수를 조회합니다.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "spec_read_concept",
            "description": "4,000~10,000+ 토큰 분량의 기획서 원문을 구역 청크 단위로 손실 없이 읽습니다.",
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
            "description": "선택한 기획 패키지(기본: 모든 패키지)의 문서 양식과 타일 에셋 프롬프트 10종 레시피를 조회합니다.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "package_id": { "type": "string" }
                }
            }
        },
        {
            "name": "spec_scan_mismatches",
            "description": "저장된 다중 기획 문서 사이의 우선순위 충돌, 파일명 해상도 접미사(`<가로>x<세로>.png`) 누락, 다국어 표 열 누락(`MM-xx`)을 검사합니다.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "asset_build_prompt",
            "description": "투영 각도, 시대·재질, 색상 팔레트, 투명 배경 조건, 오브젝트 목록을 받아 시각 일관성이 맞춰진 타일 에셋 프롬프트를 조합합니다.",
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
            "description": "Git에 바로 반영하기 전, AI가 다듬은 요구사항·수식·명세 수정안을 웹 OX 검토 화면에 올립니다.",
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
            "description": "주기적 예약 작업이나 CLI 에이전트가 최근 수정된 문서, 미검토 초안, O 승인 / X 반려(작가 메모) 결과를 확인합니다.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "spec_export_git_ready",
            "description": "OX 검토에서 승인된 기획 문서를 Git 커밋용 마크다운으로 내보냅니다.",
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
                    "version": "0.3.2"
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
                let pkgs = store.list_packages(uid).await;
                let active_default = store.get_active_mcp_package_id(uid).await;
                let wanted = args["package_id"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(active_default.as_str());
                let pkg = pkgs
                    .iter()
                    .find(|p| p.id == wanted)
                    .cloned()
                    .unwrap_or_else(spec_core::game_studio_package);
                Ok(json!({
                    "schema_version": "spec-ontology-v2.0",
                    "package_id": pkg.id,
                    "package_name": pkg.name,
                    "active_engine": true,
                    "principle": "입력(기획 원문) -> 패키지 기준표(엔티티·관계·수치 제약) -> 출력(OX 검토 수정안)",
                    "entity_graph": pkg.ontology_graph
                }))
            }
        }
        "spec_list_packages" => {
            let pkgs = store.list_packages(uid).await;
            let active_id = store.get_active_mcp_package_id(uid).await;
            Ok(json!({
                "package_count": pkgs.len(),
                "active_mcp_package_id": active_id,
                "packages": pkgs,
                "sample_custom_package_format": serde_json::from_str::<Value>(&sample_custom_package_json()).unwrap_or_default()
            }))
        }
        "spec_install_package" => {
            let raw_pkg: SpecPackage = serde_json::from_value(args["package"].clone())
                .map_err(|e| format!("SpecPackage JSON 형식 오류: {}", e))?;
            let installed = store.install_custom_package(uid, raw_pkg).await?;
            Ok(json!({
                "status": "installed",
                "package_id": installed.id,
                "name": installed.name,
                "templates_count": installed.templates.len()
            }))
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
                        "package_id": d.package_id,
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
        "spec_list_templates" => {
            let pkgs = store.list_packages(uid).await;
            if let Some(pid) = args["package_id"].as_str() {
                let pkg = pkgs
                    .into_iter()
                    .find(|p| p.id == pid)
                    .ok_or_else(|| "해당 package_id를 찾을 수 없습니다.".to_string())?;
                Ok(json!({
                    "package_id": pkg.id,
                    "package_name": pkg.name,
                    "templates": pkg.templates,
                    "asset_presets": pkg.asset_presets
                }))
            } else {
                let active_id = store.get_active_mcp_package_id(uid).await;
                Ok(json!({
                    "active_mcp_package_id": active_id,
                    "packages": pkgs,
                    "templates": all_templates(),
                    "orthogonal_tile_asset_presets": orthogonal_tile_presets()
                }))
            }
        }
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
