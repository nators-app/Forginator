use crate::ox::{OxDecision, OxPatchItem, OxProposal};
use crate::packages::{find_builtin_package, game_studio_package, SpecPackage};
use crate::parser::{estimate_tokens, parse_prd, scan_cross_doc_mismatches, DocForScan, ItemKind};
use serde::{Deserialize, Serialize};

/// 이전 대화를 기억하지 못하는 AI(서버 API, 헤드리스 CLI, 새 세션 에이전트)도
/// 같은 기준으로 기획서를 검토하도록 묶어 주는 「입력 문서 - 패키지 기준표 - OX 출력」 패킷
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OntologyEntityRule {
    pub entity: String,
    pub key_format: String,
    pub relations: Vec<String>,
    pub invariant: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OntologyPacket {
    pub schema_version: String,
    #[serde(default = "default_pkg_id")]
    pub package_id: String,
    #[serde(default = "default_pkg_name")]
    pub package_name: String,
    pub target_doc_id: i64,
    pub target_doc_title: String,
    pub input_tokens: usize,
    pub input_markdown: String,
    pub sibling_doc_titles: Vec<String>,
    pub entity_graph: Vec<OntologyEntityRule>,
    pub hard_rules: Vec<String>,
    pub detected_mismatches: Vec<String>,
    #[serde(default)]
    pub author_rejected_constraints: Vec<String>,
    pub output_contract_json_schema: String,
    pub compiled_system_prompt: String,
}

fn default_pkg_id() -> String {
    "game-studio".into()
}
fn default_pkg_name() -> String {
    "게임 기획 패키지".into()
}

pub fn standard_game_ontology_graph() -> Vec<OntologyEntityRule> {
    vec![
        OntologyEntityRule {
            entity: "MasterPRD (게임 PD 기획)".into(),
            key_format: "LP-01, SC-01, FR-01".into(),
            relations: vec![
                "defines_scope_for -> GDD".into(),
                "bounds_authority_of -> ServerTechPRD".into(),
            ],
            invariant: "모든 기능 요구사항은 관찰 가능한 완료 조건과 우선순위([P0]/[P1])를 가지며, 제외 범위(Won't) 최소 5개로 범위 확장을 막는다.".into(),
        },
        OntologyEntityRule {
            entity: "GDD (전투 · 코어 루프 · 적 AI)".into(),
            key_format: "FM-01, AI-01, P001".into(),
            relations: vec![
                "references_formula -> GameDB.formulas(F001~)".into(),
                "binds_enemy_behavior -> GameDB.enemies(E001~)".into(),
            ],
            invariant: "형용사('빠른', '강한') 대신 수치·초(sec)·타일 반경·수식(`시작값 + 표준값 * 단계^지수`)으로 적고, 적 AI 패턴을 아군 자율 제어에 섞지 않는다.".into(),
        },
        OntologyEntityRule {
            entity: "GameDB (10종 마스터 CSV + 로그)".into(),
            key_format: "C001, S001, E001, W001, I001, D010, F001, T_*".into(),
            relations: vec![
                "foreign_key_asset -> AssetManifest(asset_id)".into(),
                "hashed_by -> ServerTechPRD(TC-08 SHA-256 지문)".into(),
            ],
            invariant: "1행 영문 컬럼명, 2행 한글 설명, `메모_` 열 파서 무시, 다국어 글 표(`text_en` + `text_ko`) 단일화, 로그(201~403)에 개인 식별자·OS 경로 저장 금지.".into(),
        },
        OntologyEntityRule {
            entity: "AssetPipeline (아트 규칙 · 프롬프트)".into(),
            key_format: "AS-01..AS-11, vf-01..vf-10".into(),
            relations: vec![
                "supplies_visual_for -> GameDB(characters, items, buildings)".into(),
            ],
            invariant: "투영법(직교 캐비닛 투영 vs 도트 정수배) 혼용 금지, 파일명 끝에 `_${가로}x${세로}.png`(다중 프레임 `_${장수}f.png`) 강제, 구버전 비파괴 보존.".into(),
        },
        OntologyEntityRule {
            entity: "ServerTechPRD (권위 서버 · 세이브)".into(),
            key_format: "SV-01..SV-14, TC-01..TC-16".into(),
            relations: vec![
                "shares_headless_core_with -> GDD(TC-09)".into(),
                "verifies_pack_fingerprint -> GameDB(TC-08)".into(),
            ],
            invariant: "명중·시야(LOS)·재고·정원은 서버 단일 권위로 판정하고, 시야 밖 좌표와 비밀 키는 클라이언트로 절대 직렬화하지 않는다.".into(),
        },
    ]
}

pub fn build_ontology_packet(
    doc_id: i64,
    doc_title: &str,
    markdown: &str,
    all_docs: &[DocForScan],
) -> OntologyPacket {
    let pkg = game_studio_package();
    build_ontology_packet_for_package(doc_id, doc_title, markdown, all_docs, &pkg, &[])
}

pub fn build_ontology_packet_for_package(
    doc_id: i64,
    doc_title: &str,
    markdown: &str,
    all_docs: &[DocForScan],
    package: &SpecPackage,
    rejected_notes: &[String],
) -> OntologyPacket {
    let input_tokens = estimate_tokens(markdown);
    let mismatches = scan_cross_doc_mismatches(all_docs)
        .into_iter()
        .map(|m| format!("{} [{}] ({}): {}", m.code, m.severity, m.docs, m.detail))
        .collect::<Vec<_>>();

    let sibling_doc_titles = all_docs
        .iter()
        .filter(|d| d.title != doc_title)
        .map(|d| d.title.clone())
        .collect::<Vec<_>>();

    let entity_graph = if package.ontology_graph.is_empty() {
        find_builtin_package(&package.id)
            .map(|p| p.ontology_graph)
            .unwrap_or_else(standard_game_ontology_graph)
    } else {
        package.ontology_graph.clone()
    };

    let hard_rules = if package.hard_rules.is_empty() {
        crate::packages::default_hard_rules()
    } else {
        package.hard_rules.clone()
    };

    let output_contract_json_schema = r#"{
  "items": [
    {
      "id": "OX-01",
      "section": "구역 이름",
      "code": "요구사항 코드(없으면 null)",
      "summary": "한 줄 수정 요약",
      "before_text": "원문에서 바꿀 정확한 구절(신규 추가면 빈 문자열)",
      "after_text": "기준에 맞게 다듬은 문장(- [ ] 코드 [P0] ... 형식 권장)",
      "if_approved": "O 승인 시 문서·데이터 정합성이 어떻게 나아지는지",
      "if_rejected": "X 반려 시 유지되는 현재 상태와 남는 위험"
    }
  ]
}"#
    .to_string();

    let graph_json = serde_json::to_string_pretty(&entity_graph).unwrap_or_default();
    let mismatch_block = if mismatches.is_empty() {
        "검출된 자동 불일치 없음".to_string()
    } else {
        mismatches.join("\n- ")
    };
    let rejected_block = if rejected_notes.is_empty() {
        "없음".to_string()
    } else {
        rejected_notes.join("\n- ")
    };

    let compiled_system_prompt = format!(
        "[역할] 패키지 기반 기획서 검토 두뇌 ({pkg_name})\n\
[원칙] 입력 문서 -> 패키지 기준표 -> OX 수정안 JSON 객체 하나만 출력합니다.\n\n\
[적용 패키지 기준표]\n{graph_json}\n\n\
[필수 준수 규칙]\n- {rules}\n\n\
[작가가 이미 반려한 확정 기준 (동일 방향 재제안 금지)]\n- {rejected_block}\n\n\
[같은 저장소의 연결 문서]\n{siblings}\n\n\
[사전 정적 검사 불일치]\n- {mismatch_block}\n\n\
[출력 JSON 스키마 (코드펜스 없이 순수 JSON)]\n{output_contract_json_schema}\n\n\
[입력 기획 문서: {doc_title} (약 {input_tokens} 토큰)]\n{markdown}",
        pkg_name = package.name,
        rules = hard_rules.join("\n- "),
        siblings = if sibling_doc_titles.is_empty() {
            "없음 (단독 문서)".to_string()
        } else {
            sibling_doc_titles.join(", ")
        }
    );

    OntologyPacket {
        schema_version: "spec-ontology-v2.0".into(),
        package_id: package.id.clone(),
        package_name: package.name.clone(),
        target_doc_id: doc_id,
        target_doc_title: doc_title.to_string(),
        input_tokens,
        input_markdown: markdown.to_string(),
        sibling_doc_titles,
        entity_graph,
        hard_rules,
        detected_mismatches: mismatches,
        author_rejected_constraints: rejected_notes.to_vec(),
        output_contract_json_schema,
        compiled_system_prompt,
    }
}

/// 외부 유료 API나 CLI가 아직 연결되지 않은 환경에서도 즉시 동작하는
/// 순정 Rust 내장 규칙 엔진 (문서 불일치·우선순위 누락·분량 보강 -> OX 수정안 생성)
pub fn deterministic_ontology_review(
    packet: &OntologyPacket,
    proposal_id: &str,
    created_at: &str,
) -> OxProposal {
    let parsed = parse_prd(&packet.input_markdown, &packet.target_doc_title);
    let mut patches: Vec<OxPatchItem> = Vec::new();
    let mut idx = 1usize;

    for mm in &packet.detected_mismatches {
        patches.push(OxPatchItem {
            id: format!("OX-{:02}", idx),
            section: "문서 간 정합성".into(),
            code: Some(format!("MM-{:02}", idx)),
            summary: "문서 간 표·명명 규칙 충돌 확인 항목 추가".into(),
            before_text: String::new(),
            after_text: format!("- [ ] [미결] {}", mm),
            if_approved: "문서 간 어긋난 지점이 미결 체크리스트에 등록되어 구현 전 누락을 막습니다.".into(),
            if_rejected: "문서 간 수치·이름 차이가 구두 메모로만 남을 수 있습니다.".into(),
            decision: OxDecision::Pending,
            author_note: None,
        });
        idx += 1;
        if idx > 5 {
            break;
        }
    }

    for item in parsed.items.iter().filter(|i| i.kind == ItemKind::Review) {
        if !item.title.contains("[P0]")
            && !item.title.contains("[P1]")
            && !item.title.contains("[P2]")
        {
            let code_str = item
                .code
                .as_deref()
                .map(|c| format!("{} ", c))
                .unwrap_or_default();
            let before = format!("- [ ] {}{}", code_str, item.title);
            let after = format!(
                "- [ ] {}[P0] {} (완료 확인: 실행 로그 및 화면에서 재현 확인)",
                code_str, item.title
            );
            patches.push(OxPatchItem {
                id: format!("OX-{:02}", idx),
                section: item.section.clone(),
                code: item.code.clone(),
                summary: "우선순위 등급([P0]) 및 완료 확인 기준 추가".into(),
                before_text: before,
                after_text: after,
                if_approved: "우선순위와 통과 조건이 분명해져 작업 단위를 바로 나눌 수 있습니다.".into(),
                if_rejected: "기존 단문 항목을 그대로 유지합니다.".into(),
                decision: OxDecision::Pending,
                author_note: None,
            });
            idx += 1;
            if patches.len() >= 5 {
                break;
            }
        }
    }

    if packet.input_tokens < 4_000 {
        let scope_line = if packet.package_id == "general-project" {
            "- [ ] SC-99 [P0] 이번 과제의 제외 범위 5가지를 명시하고 개요 총예산·일정이 세부 실행표 합계와 일치하는지 대조"
        } else if packet.package_id == "web-service" {
            "- [ ] SC-99 [P0] 이번 배포 제외 기능(Won't 5개) 명시 및 비인증 요청의 파일·데이터 다운로드 401/403 차단 확인"
        } else {
            "- [ ] SC-99 [P0] 이번 마일스톤 제외 기능(Won't 5개) 명시 및 마스터 CSV 데이터 SHA-256 지문(`TC-08`) 검증 연결"
        };
        patches.push(OxPatchItem {
            id: format!("OX-{:02}", idx),
            section: "범위 경계 및 정합성".into(),
            code: Some("SC-99".into()),
            summary: "제외 범위(Won't) 및 핵심 데이터 대조 항목 보강".into(),
            before_text: String::new(),
            after_text: scope_line.into(),
            if_approved: "초안 단계에서 범위가 불어나거나 표 수치가 어긋나는 문제를 미리 막습니다.".into(),
            if_rejected: "현재 초안 구성을 그대로 유지합니다.".into(),
            decision: OxDecision::Pending,
            author_note: None,
        });
    }

    if patches.is_empty() {
        patches.push(OxPatchItem {
            id: "OX-01".into(),
            section: "최종 점검".into(),
            code: Some("QA-01".into()),
            summary: "비인증 접근 차단 및 비정상 입력 방어 시험 추가".into(),
            before_text: String::new(),
            after_text: "- [ ] QA-01 [P0] 비로그인 요청·타 계정 ID 조작·민감 경로 접근 시 서버 단계에서 즉시 거부되는지 로그로 확인".into(),
            if_approved: "배포 전 인증·권한 예외 처리 점검 항목이 체크리스트에 추가됩니다.".into(),
            if_rejected: "현재 체크리스트 항목만 유지합니다.".into(),
            decision: OxDecision::Pending,
            author_note: None,
        });
    }

    OxProposal {
        proposal_id: proposal_id.to_string(),
        doc_id: packet.target_doc_id,
        doc_title: packet.target_doc_title.clone(),
        agent_name: format!("내장 기준표 검토 ({})", packet.package_name),
        created_at: created_at.to_string(),
        proposed_full_md: None,
        items: patches,
    }
}
