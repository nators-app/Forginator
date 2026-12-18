use crate::ox::{OxDecision, OxPatchItem, OxProposal};
use crate::parser::{estimate_tokens, parse_prd, scan_cross_doc_mismatches, DocForScan, ItemKind};
use serde::{Deserialize, Serialize};

/// 컨텍스트가 전혀 없는 AI(무상태 API, 로컬 CLI 단발 호출, 새 세션 에이전트)라도
/// 동일한 기준으로 게임 기획서를 분석·보완하도록 주입하는 「입력 - 온톨로지 규칙 - 출력」 표준 패킷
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
    pub target_doc_id: i64,
    pub target_doc_title: String,
    pub input_tokens: usize,
    pub input_markdown: String,
    pub sibling_doc_titles: Vec<String>,
    pub entity_graph: Vec<OntologyEntityRule>,
    pub hard_rules: Vec<String>,
    pub detected_mismatches: Vec<String>,
    pub output_contract_json_schema: String,
    pub compiled_system_prompt: String,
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
            invariant: "모든 기능 요구사항은 관찰 가능한 완료 조건과 우선순위([P0]/[P1])를 가지며, Won't(제외 범위) 최소 5개로 스코프 크립을 차단한다.".into(),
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
            entity: "AssetPipeline (아트 바이블 · 프롬프트)".into(),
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

    let entity_graph = standard_game_ontology_graph();
    let hard_rules = vec![
        "규칙 1 (무맥락 자립성): 이전 대화를 가정하지 말고 오직 이 패킷의 [입력 문서]와 [온톨로지 그래프]만으로 판정한다.".into(),
        "규칙 2 (수치·검증화): 모호한 표현은 측정 가능한 수치·조건(Given/When/Then) 또는 `[NEEDS INPUT: 구체적 질문]`으로 치환한다.".into(),
        "규칙 3 (Git 직행 금지 · OX 결재 상정): 원본을 임의로 덮어쓰지 않고 항목마다 `before_text`, `after_text`, `if_approved`, `if_rejected`를 갖춘 OX 결재 안건으로 출력한다.".into(),
        "규칙 4 (AI 문체 배제): 과장 광고어, 불필요한 수식어, 이모지 장식, 장황한 서론/결론을 쓰지 않고 기획 실무 문장으로만 적는다.".into(),
        "규칙 5 (보안 경계): API 키, 토큰, 운영체제 사용자 폴더 경로를 출력 본문에 절대 포함하지 않는다.".into(),
    ];

    let output_contract_json_schema = r#"{
  "items": [
    {
      "id": "OX-01",
      "section": "구역 이름",
      "code": "SV-01 또는 AS-02 등 관련 코드(없으면 null)",
      "summary": "한 줄 보완 요약",
      "before_text": "원문에서 바꿀 정확한 구절(신규 추가면 빈 문자열)",
      "after_text": "규격에 맞게 구체화한 보완 문장(- [ ] 코드 [P0] ... 형식 권장)",
      "if_approved": "승인(O) 시 문서·데이터 정합성이 어떻게 개선되는지",
      "if_rejected": "반려(X) 시 유지되는 기존 상태와 남는 위험"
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

    let compiled_system_prompt = format!(
        "[역할] 무상태(Zero-Context) 게임 기획 온톨로지 검증 두뇌 모듈\n\
[원칙] 입력 -> 온톨로지 규칙 -> OX 출력 계약만 따르며 JSON 객체 하나만 출력합니다.\n\n\
[온톨로지 엔티티-관계 그래프]\n{graph_json}\n\n\
[필수 준수 규칙]\n- {}\n\n\
[연결된 형제 문서]\n{}\n\n\
[사전 정적 스캔 불일치]\n- {mismatch_block}\n\n\
[출력 JSON 스키마 (코드펜스 없이 순수 JSON 권장)]\n{output_contract_json_schema}\n\n\
[입력 기획 문서: {doc_title} (약 {input_tokens} 토큰)]\n{markdown}",
        hard_rules.join("\n- "),
        if sibling_doc_titles.is_empty() {
            "없음 (단독 문서)".to_string()
        } else {
            sibling_doc_titles.join(", ")
        }
    );

    OntologyPacket {
        schema_version: "game-ontology-v1.0".into(),
        target_doc_id: doc_id,
        target_doc_title: doc_title.to_string(),
        input_tokens,
        input_markdown: markdown.to_string(),
        sibling_doc_titles,
        entity_graph,
        hard_rules,
        detected_mismatches: mismatches,
        output_contract_json_schema,
        compiled_system_prompt,
    }
}

/// 외부 유료 API 키가 설정되지 않은 오프라인/독립 환경에서도 즉시 동작하는
/// 순정 Rust 내장 온톨로지 정적 추론 엔진 (불일치·우선순위 누락·모호어·미결 질문 -> OX 보완안 생성)
pub fn deterministic_ontology_review(
    packet: &OntologyPacket,
    proposal_id: &str,
    created_at: &str,
) -> OxProposal {
    let parsed = parse_prd(&packet.input_markdown, &packet.target_doc_title);
    let mut patches: Vec<OxPatchItem> = Vec::new();
    let mut idx = 1usize;

    // 1) 교차 문서 불일치(MM-xx) -> 즉시 해소용 OX 패치 생성
    for mm in &packet.detected_mismatches {
        patches.push(OxPatchItem {
            id: format!("OX-{:02}", idx),
            section: "온톨로지 정합성 보완".into(),
            code: Some(format!("MM-{:02}", idx)),
            summary: "문서 간 스키마·명명 규칙 불일치 해소 항목 추가".into(),
            before_text: String::new(),
            after_text: format!("- [ ] [미결] {}", mm),
            if_approved: "문서 간 충돌 지점이 공식 미결 추적 항목으로 등록되어 구현 전 누락을 막습니다.".into(),
            if_rejected: "문서 간 불일치가 구두 메모로만 남아 테이블/에셋 통합 시 오류가 날 수 있습니다.".into(),
            decision: OxDecision::Pending,
            author_note: None,
        });
        idx += 1;
        if idx > 5 {
            break;
        }
    }

    // 2) 우선순위([P0]/[P1])가 빠진 검토 항목 구체화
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
                "- [ ] {}[P0] {} (통과 기준: 실행 로그 및 화면에서 재현 확인)",
                code_str, item.title
            );
            patches.push(OxPatchItem {
                id: format!("OX-{:02}", idx),
                section: item.section.clone(),
                code: item.code.clone(),
                summary: "우선순위 등급([P0]) 및 관찰 가능한 검증 기준 명시".into(),
                before_text: before,
                after_text: after,
                if_approved: "구현 우선순위와 통과 판정 기준이 명확해져 작업 단위를 바로 쪼갤 수 있습니다.".into(),
                if_rejected: "기존 단문 항목을 유지합니다.".into(),
                decision: OxDecision::Pending,
                author_note: None,
            });
            idx += 1;
            if patches.len() >= 5 {
                break;
            }
        }
    }

    // 3) 토큰 밀도가 4,000토큰 미만이면 온톨로지 필수 구역(스코프 제외 목록 / 에셋·DB 연결 규약) 보강 제안
    if packet.input_tokens < 4_000 {
        patches.push(OxPatchItem {
            id: format!("OX-{:02}", idx),
            section: "스코프 경계 및 데이터 무결성".into(),
            code: Some("SC-99".into()),
            summary: "스코프 크립 방지용 제외 범위(Won't) 및 데이터 지문 검증 규칙 보강".into(),
            before_text: String::new(),
            after_text: "- [ ] SC-99 [P0] 이번 마일스톤 제외 기능(Won't 5개) 명시 및 마스터 CSV 데이터 SHA-256 지문(`TC-08`) 검증 연결".into(),
            if_approved: "초안 분량에서도 범위 확장(스코프 크립)과 데이터 버전 어긋남을 함께 방어합니다.".into(),
            if_rejected: "현재 초안 구성을 그대로 유지합니다.".into(),
            decision: OxDecision::Pending,
            author_note: None,
        });
    }

    if patches.is_empty() {
        patches.push(OxPatchItem {
            id: "OX-01".into(),
            section: "최종 출하 점검".into(),
            code: Some("QA-01".into()),
            summary: "권한 우회 및 비정상 입력 방어 시험 항목 추가".into(),
            before_text: String::new(),
            after_text: "- [ ] QA-01 [P0] 비로그인 요청·타 계정 ID 조작·동시 중복 요청 시 서버/DB 단계에서 거부되는지 로그로 확인".into(),
            if_approved: "배포 전 보안 및 예외 처리 검증 항목이 체크리스트에 포함됩니다.".into(),
            if_rejected: "현재 체크리스트 항목만 유지합니다.".into(),
            decision: OxDecision::Pending,
            author_note: None,
        });
    }

    OxProposal {
        proposal_id: proposal_id.to_string(),
        doc_id: packet.target_doc_id,
        doc_title: packet.target_doc_title.clone(),
        agent_name: "Ontology Rule Engine (Pure Rust)".into(),
        created_at: created_at.to_string(),
        proposed_full_md: None,
        items: patches,
    }
}
