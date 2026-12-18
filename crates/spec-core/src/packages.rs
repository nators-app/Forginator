use crate::memory_find::encode_base36_pair;
use crate::ontology::{standard_game_ontology_graph, OntologyEntityRule};
use crate::templates::{
    all_templates, orthogonal_tile_presets, AssetPreset, SpecTemplate, TemplateField,
};
use serde::{Deserialize, Serialize};

/// 게임 기획뿐만 아니라 웹·앱 서비스, 일반 사업·프로젝트, 사용자 정의 포맷(.json)까지
/// 패키지 단위로 교체·추가하여 구동하는 범용 기획 패키지 규격
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecPackage {
    pub id: String,
    pub name: String,
    pub category_label: String,
    pub summary: String,
    #[serde(default)]
    pub has_asset_builder: bool,
    pub templates: Vec<SpecTemplate>,
    pub ontology_graph: Vec<OntologyEntityRule>,
    #[serde(default)]
    pub hard_rules: Vec<String>,
    #[serde(default)]
    pub asset_presets: Vec<AssetPreset>,
}

pub fn default_hard_rules() -> Vec<String> {
    vec![
        "규칙 1 (문서 단독 판정): 이전 대화를 가정하지 말고 입력된 문서와 현재 패키지의 기준표만으로 판정한다.".into(),
        "규칙 2 (수치·조건 명시): 모호한 수식어는 측정 가능한 수치·완료 조건(Given/When/Then) 또는 `[NEEDS INPUT: 질문]`으로 바꾼다.".into(),
        "규칙 3 (OX 검토 경유): 원문을 임의로 덮어쓰지 않고 항목마다 `before_text`, `after_text`, `if_approved`, `if_rejected`를 갖춘 수정안으로 출력한다.".into(),
        "규칙 4 (담백한 실무 문장): 과장 광고어, 은유적 표현, 느낌표, 이모지 장식을 쓰지 않고 간결한 한국어 실무 문장으로만 적는다.".into(),
        "규칙 5 (보안 경계): API 키, 인증 열쇠, 운영체제 사용자 폴더 경로를 본문에 절대 적지 않는다.".into(),
    ]
}

pub fn builtin_packages() -> Vec<SpecPackage> {
    vec![
        game_studio_package(),
        web_service_package(),
        general_project_package(),
    ]
}

pub fn find_builtin_package(package_id: &str) -> Option<SpecPackage> {
    builtin_packages().into_iter().find(|p| p.id == package_id)
}

/// 모든 패키지에 00_개요 양식(CD = "00")과 36진수 2자리 서식 코드(CD = "01".."ZZ")가 보장되도록 정규화합니다.
pub fn normalize_package_template_codes(mut pkg: SpecPackage) -> SpecPackage {
    let has_zero = pkg
        .templates
        .iter()
        .any(|t| t.code.trim() == "00" || t.name.trim().starts_with("00_"));
    if !has_zero {
        pkg.templates.insert(
            0,
            generic_overview_template(&pkg.id, &pkg.category_label, &pkg.name),
        );
    }

    let mut next_idx: u32 = 0;
    for tpl in &mut pkg.templates {
        let existing = tpl.code.trim().to_ascii_uppercase();
        let valid_pair = existing.len() == 2
            && existing
                .chars()
                .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase());
        if valid_pair {
            tpl.code = existing;
        } else {
            tpl.code = encode_base36_pair(next_idx);
        }
        if tpl.file_prefix.trim().is_empty() {
            let clean_name = tpl
                .name
                .trim()
                .trim_end_matches("(초안)")
                .split('<')
                .next()
                .unwrap_or(tpl.name.trim())
                .trim()
                .trim_end_matches('_')
                .replace(". ", "_");
            if clean_name.starts_with(&format!("{}_", tpl.code)) {
                tpl.file_prefix = clean_name;
            } else {
                tpl.file_prefix = format!("{}_{}", tpl.code, clean_name);
            }
        }
        next_idx = next_idx.saturating_add(1);
    }
    pkg
}

fn generic_overview_template(pkg_id: &str, category_label: &str, pkg_name: &str) -> SpecTemplate {
    SpecTemplate {
        id: format!("{}-overview-note", pkg_id),
        code: "00".into(),
        file_prefix: "00_기획 개요 및 요청노트".into(),
        name: "00_기획 개요 및 요청노트(초안)".into(),
        role: format!("{} 총괄 · 버전 관리 허브", category_label),
        summary: format!(
            "{} 하위 문서들의 최신 버전표와 책임 경계를 관리하고, 산문 요청서로 하위 문서 일괄 초안 생성·갱신을 지시합니다.",
            pkg_name
        ),
        target_tokens: "2,500 ~ 5,000 토큰".into(),
        fields: vec![
            TemplateField {
                key: "version_matrix".into(),
                heading: "하위 문서 버전 현황 및 최신 반영 요약".into(),
                prompt_hint: "하위 기획서(01~0N)의 현재 버전과 반영된 요청서 코드를 한 표로 관리합니다.".into(),
                autocomplete: vec![
                    "- [ ] OV-01 [P0] 하위 문서들의 버전 번호와 변경 요약을 요청서 실행 시 자동으로 동기화한다".into(),
                ],
                example: "| 코드 | 문서명 | 현재 버전 | 상태 | 최근 반영 요청서 |\n|---|---|---|---|---|\n| 01 | 핵심 기획서 | v.0.0.01 | 초안 | 0-01000001 |".into(),
            },
            TemplateField {
                key: "request_summary".into(),
                heading: "기획 의도 원문 및 다음 회차 보완 지시".into(),
                prompt_hint: "형식 없이 작성한 산문 기획 의도와 다음 버전에서 집중 보완할 쟁점을 적습니다.".into(),
                autocomplete: vec![
                    "- [ ] OV-02 [P1] 다음 버전(v.0.0.02)에서 확정할 미결 의사결정 항목을 명시한다".into(),
                ],
                example: "- 핵심 기획 의도: 외출 중 모바일에서도 산문 요청만으로 문서 묶음을 갱신하고 OX로 승인 반영한다.".into(),
            },
        ],
    }
}

pub fn validate_custom_package(mut pkg: SpecPackage) -> Result<SpecPackage, String> {
    pkg.id = pkg.id.trim().to_lowercase();
    if pkg.id.is_empty()
        || pkg.id.len() > 48
        || !pkg
            .id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return Err(
            "패키지 id는 영문 소문자, 숫자, 하이픈(-)만 사용할 수 있습니다 (최대 48자)".into(),
        );
    }
    if pkg.name.trim().is_empty() {
        return Err("패키지 이름(name)이 비어 있습니다".into());
    }
    if pkg.templates.is_empty() {
        return Err("패키지에 최소 1개 이상의 문서 양식(templates)이 있어야 합니다".into());
    }
    if pkg.ontology_graph.is_empty() {
        return Err("패키지에 최소 1개 이상의 검토 기준(ontology_graph)이 있어야 합니다".into());
    }
    if pkg.category_label.trim().is_empty() {
        pkg.category_label = "사용자 패키지".into();
    }
    if pkg.hard_rules.is_empty() {
        pkg.hard_rules = default_hard_rules();
    }
    Ok(normalize_package_template_codes(pkg))
}

pub fn sample_custom_package_json() -> String {
    let sample = SpecPackage {
        id: "content-series-pack".into(),
        name: "콘텐츠 · 영상 시리즈 기획 패키지".into(),
        category_label: "사용자 패키지 예시".into(),
        summary: "00_개요와 회차 구성안, 대본·컷 연출표, 저작권·출시 점검표를 한 묶음으로 관리하는 예시 포맷입니다".into(),
        has_asset_builder: false,
        templates: vec![SpecTemplate {
            id: "episode-plan".into(),
            code: "01".into(),
            file_prefix: "01_시리즈기획".into(),
            name: "01_시리즈기획_<제목>_v.0.0.01(초안)".into(),
            role: "총괄 기획 · 연출".into(),
            summary: "타깃 시청자, 러닝타임, 컷 분할과 핵심 전달 메시지를 고정합니다".into(),
            target_tokens: "3,000 ~ 6,000 토큰".into(),
            fields: vec![TemplateField {
                key: "episode_hook".into(),
                heading: "목표 러닝타임 및 오프닝 3초 구성".into(),
                prompt_hint: "전체 길이(초), 화면 비율, 첫 장면에서 보여줄 핵심 갈등이나 질문을 숫자로 적습니다".into(),
                autocomplete: vec![
                    "- [ ] EP-01 [P0] 세로형 9:16(1080x1920), 총 45초(12컷, 컷당 3~5초) 규격 고정".into(),
                    "- [ ] [미결] 내레이션 성우 톤을 차분한 해설형으로 갈지 대화형 2인극으로 갈지 확정 필요".into(),
                ],
                example: "- 포맷: 9:16 숏폼 시리즈 (총 5화)\n- 1화 목표: 첫 3초 안에 문제 상황을 화면 수치로 제시하고 45초 안에 해결 절차를 완결".into(),
            }],
        }],
        ontology_graph: vec![OntologyEntityRule {
            entity: "EpisodePlan (회차 구성)".into(),
            key_format: "EP-01..EP-20".into(),
            relations: vec!["bounds_duration_of -> CutStoryboard".into()],
            invariant: "모든 회차는 총 러닝타임(초), 화면비, 컷 수 합계가 일치해야 하며 음원·폰트 라이선스 출처를 명시한다.".into(),
        }],
        hard_rules: default_hard_rules(),
        asset_presets: Vec::new(),
    };
    serde_json::to_string_pretty(&normalize_package_template_codes(sample)).unwrap_or_default()
}

pub fn game_studio_package() -> SpecPackage {
    SpecPackage {
        id: "game-studio".into(),
        name: "게임 기획 패키지 (00_개요 · 01_개발 · 02_서버 · 03_역할 · 04_GDD · 05_ASSET · 06_DB)".into(),
        category_label: "게임 개발".into(),
        summary: "00_개발자노트 허브를 중심으로 개발PRD, 서버PRD(TC/SV), 역할PRD, GDD(만분율·적 AI 17종), ASSET, DB(10종 CSV·로그) 7종을 통합 관리합니다".into(),
        has_asset_builder: true,
        templates: all_templates(),
        ontology_graph: standard_game_ontology_graph(),
        hard_rules: default_hard_rules(),
        asset_presets: orthogonal_tile_presets(),
    }
}

pub fn web_service_package() -> SpecPackage {
    normalize_package_template_codes(SpecPackage {
        id: "web-service".into(),
        name: "웹 · 앱 서비스 패키지 (00_개요 · 01_서비스PRD · 02_화면UX · 03_API/DB · 04_보안)".into(),
        category_label: "웹 · 앱 서비스".into(),
        summary: "웹과 모바일 앱의 사용자 흐름, 반응형 화면 규칙, API 입출력 계약, 인증·배포 격리 기준을 함께 관리합니다".into(),
        has_asset_builder: false,
        templates: vec![
            SpecTemplate {
                id: "svc-master-prd".into(),
                code: "01".into(),
                file_prefix: "01_서비스PRD".into(),
                name: "01_서비스PRD_<서비스명>_v.0.0.01(초안)".into(),
                role: "프로덕트 매니저 · 서비스 기획".into(),
                summary: "해결하려는 사용자 불편, 핵심 과업 흐름, 이번 배포 포함·제외 범위(Must / Won't)를 정합니다".into(),
                target_tokens: "4,000 ~ 7,000 토큰".into(),
                fields: vec![
                    TemplateField {
                        key: "problem_and_flow".into(),
                        heading: "문제 정의 및 핵심 사용 흐름".into(),
                        prompt_hint: "사용자가 언제 어디서 접속해 몇 번의 조작으로 목적을 달성하는지 단계별로 적습니다".into(),
                        autocomplete: vec![
                            "- [ ] SV-FLOW-01 [P0] 첫 접속 후 로그인부터 첫 문서 저장까지 3단계(60초 이내) 안에 완료된다".into(),
                            "- [ ] SV-FLOW-02 [P0] 비로그인 상태에서 보호 경로 접근 시 즉시 로그인 화면으로 전환하고 민감 데이터를 내려주지 않는다".into(),
                        ],
                        example: "- 핵심 사용자: 외출 중 스마트폰으로 초안을 적고 데스크톱에서 최종 검토하는 1인 개발자·기획자\n- 제외 범위(Won't): 실시간 다인 동시 커서 편집, 공개 커뮤니티 피드, 외부 광고 SDK".into(),
                    },
                    TemplateField {
                        key: "scope_cut".into(),
                        heading: "출시 범위 (Must / Won't) 및 미결 질문".into(),
                        prompt_hint: "이번 버전에 넣을 기능과 의도적으로 뺀 기능을 명확히 나눕니다".into(),
                        autocomplete: vec![
                            "- [ ] SV-SC-01 [P0] 제외 기능(Won't) 최소 5개를 명시해 일정 지연을 막는다".into(),
                            "- [ ] [미결] 외부 협업자 읽기 전용 공유 링크를 v1.1에 열지 오너 단독 모드로 유지할지 결정 필요".into(),
                        ],
                        example: "Must: 계정 로그인, 양식 기반 작성, AI 수정안 OX 승인/반려, .md 내보내기\nWon't: 결제 구독 모듈, 소셜 로그인 5종, 네이티브 푸시 알림".into(),
                    },
                ],
            },
            SpecTemplate {
                id: "svc-mobile-ux".into(),
                code: "02".into(),
                file_prefix: "02_화면UX".into(),
                name: "02_화면UX_<서비스명>_v.0.0.01(초안)".into(),
                role: "UI/UX 디자이너 · 프론트엔드".into(),
                summary: "360~390px 좁은 폰 화면과 1440px 데스크톱 양쪽의 네비게이션, 터치 크기, 상태 표시를 정의합니다".into(),
                target_tokens: "3,500 ~ 6,500 토큰".into(),
                fields: vec![TemplateField {
                    key: "responsive_rules".into(),
                    heading: "모바일 · 데스크톱 브레이크포인트 및 터치 규칙".into(),
                    prompt_hint: "가로 스크롤 방지, 하단 탭 바, 입력창 글자 크기(16px 이상), 5가지 화면 상태(로딩·빈 화면·오류·완료·비활성)를 적습니다".into(),
                    autocomplete: vec![
                        "- [ ] UX-01 [P0] 375px 모바일 폭에서 가로 넘침이 0px이고 모든 버튼·드롭박스 높이는 48px 이상으로 맞춘다".into(),
                        "- [ ] UX-02 [P0] 모바일 입력창과 드롭박스 글자 크기는 16px 이상으로 지정해 탭 시 브라우저 자동 줌을 막는다".into(),
                        "- [ ] UX-03 [P1] 768px 이하에서는 좌측 긴 사이드바를 숨기고 하단 고정 4탭 바와 상단 문서 선택 바로 전환한다".into(),
                    ],
                    example: "- 768px 이하: 상단 문서 선택 바 + 본문 단일 열 + 하단 4탭 바(Safe-Area 여백 확보)\n- 769px 이상: 좌측 264px 고정 사이드바 + 우측 본문 작업 영역".into(),
                }],
            },
            SpecTemplate {
                id: "svc-api-data".into(),
                code: "03".into(),
                file_prefix: "03_API_DB".into(),
                name: "03_API_DB_<서비스명>_v.0.0.01(초안)".into(),
                role: "백엔드 엔지니어".into(),
                summary: "엔드포인트별 메서드, 요청·응답 JSON 필드, 오류 상태 코드(400/401/403/404), 원자적 저장 규칙을 적습니다".into(),
                target_tokens: "4,000 ~ 8,000 토큰".into(),
                fields: vec![TemplateField {
                    key: "api_endpoints".into(),
                    heading: "핵심 API 엔드포인트 및 상태 코드".into(),
                    prompt_hint: "정상 응답뿐 아니라 권한 없음(401), 차단 경로(403), 잘못된 입력(400) 처리 기준을 함께 적습니다".into(),
                    autocomplete: vec![
                        "- [ ] API-01 [P0] 모든 데이터 변경 요청(POST/PATCH/DELETE)은 세션 쿠키와 Origin 헤더를 함께 검증한다".into(),
                        "- [ ] API-02 [P0] 파일 저장은 임시 파일 기록 후 SHA-256 체크섬을 확인하고 원자적 이름 교체로 반영한다".into(),
                    ],
                    example: "| 메서드 | 경로 | 권한 | 응답 |\n|---|---|---|---|\n| POST | `/api/ai/review/:doc_id` | 오너 세션 | 선택된 두뇌 모델로 수정안 생성 후 OX 목록 반환 |\n| POST | `/mcp` | `Bearer agw_...` | JSON-RPC 2.0 도구 실행 결과 반환 |".into(),
                }],
            },
            SpecTemplate {
                id: "svc-sec-deploy".into(),
                code: "04".into(),
                file_prefix: "04_보안배포".into(),
                name: "04_보안배포_<서비스명>_v.0.0.01(초안)".into(),
                role: "인프라 · 보안 담당".into(),
                summary: "서버 비밀키 격리 경로, 외부 파일 스캐닝 차단, 헬스체크 및 롤백 절차를 정리합니다".into(),
                target_tokens: "3,500 ~ 6,000 토큰".into(),
                fields: vec![TemplateField {
                    key: "isolation_guard".into(),
                    heading: "비밀키 외부 격리 및 경로 다운로드 차단".into(),
                    prompt_hint: "`.gitignore`와 서버 외부 환경파일 권한(`chmod 600`), 웹 경로 화이트리스트 정책을 명시합니다".into(),
                    autocomplete: vec![
                        "- [ ] SEC-01 [P0] API 키는 Git 저장소에 올리지 않고 원격 격리 금고 또는 외부 환경파일(`chmod 600`)에서만 주입한다".into(),
                        "- [ ] SEC-02 [P0] `/.env`, `/.git`, `/data`, `*.exe`, `*.toml` 등 서버 파일 탐색 요청은 미들웨어에서 즉시 403으로 차단한다".into(),
                        "- [ ] SEC-03 [P0] 운영 도메인 기동 시 최초 오너 계정 등록 후 외부 임의 회원가입을 자동 잠금한다".into(),
                    ],
                    example: "검증 방법: `curl -i https://forgi.nators.app/.env` 호출 시 `403 Forbidden` 및 `Cache-Control: no-store` 반환 확인".into(),
                }],
            },
        ],
        ontology_graph: vec![
            OntologyEntityRule {
                entity: "ServicePRD (서비스 범위 · 흐름)".into(),
                key_format: "SV-FLOW-01, SV-SC-01".into(),
                relations: vec![
                    "defines_screens_for -> MobileDesktopUX".into(),
                    "bounds_endpoints_of -> ApiDataContract".into(),
                ],
                invariant: "모든 사용자 흐름은 단계 수와 실패 시 안내 문구를 포함하며 제외 범위(Won't)를 명시한다.".into(),
            },
            OntologyEntityRule {
                entity: "MobileDesktopUX (반응형 화면)".into(),
                key_format: "UX-01..UX-20".into(),
                relations: vec!["calls_endpoint -> ApiDataContract".into()],
                invariant: "375px 모바일 가로 넘침 0px, 터치 타깃 44~48px 이상, 입력 글자 16px 이상, 로딩·빈 화면·오류 상태를 모두 정의한다.".into(),
            },
            OntologyEntityRule {
                entity: "ApiDataContract & SecurityGuard".into(),
                key_format: "API-01..API-20, SEC-01..SEC-20".into(),
                relations: vec!["protects_assets_of -> ServicePRD".into()],
                invariant: "클라이언트로 서버 API 키나 로컬 경로를 절대 직렬화하지 않고, 민감 파일 경로 접근은 403으로 원천 차단한다.".into(),
            },
        ],
        hard_rules: default_hard_rules(),
        asset_presets: Vec::new(),
    })
}

pub fn general_project_package() -> SpecPackage {
    normalize_package_template_codes(SpecPackage {
        id: "general-project".into(),
        name: "일반 사업 · 프로젝트 패키지 (00_개요 · 01_목표지표 · 02_실행계획 · 03_일정예산 · 04_검수표)".into(),
        category_label: "일반 기획 · 사업".into(),
        summary: "게임이나 소프트웨어가 아닌 일반 신규 사업, 연구 과제, 운영 프로젝트 기획서를 수치와 일정 중심으로 검증합니다".into(),
        has_asset_builder: false,
        templates: vec![
            SpecTemplate {
                id: "gen-overview".into(),
                code: "01".into(),
                file_prefix: "01_목표지표".into(),
                name: "01_목표지표_<과제명>_v.0.0.01(초안)".into(),
                role: "기획 총괄 · PM".into(),
                summary: "추진 배경, 대상 고객/수요처, 정량 목표(KPI)와 범위 경계를 한눈에 정리합니다".into(),
                target_tokens: "3,500 ~ 6,500 토큰".into(),
                fields: vec![TemplateField {
                    key: "goal_kpi".into(),
                    heading: "현황 문제점 및 정량 목표 수치".into(),
                    prompt_hint: "추상적인 개선 표현 대신 현재 기준값(Baseline)과 목표 달성 수치를 비교 가능하게 적습니다".into(),
                    autocomplete: vec![
                        "- [ ] GP-01 [P0] 모든 성과 지표는 `현재 기준값 -> 목표값 (측정 기한 및 산출 산식)` 형식으로 적는다".into(),
                        "- [ ] [미결] 1차 시범 운영 대상을 내부 팀(10명)으로 한정할지 협력사(3곳)까지 포함할지 확정 필요".into(),
                    ],
                    example: "- 현황: 문서 버전이 메신저와 개인 폴더에 흩어져 주간 취합에 평균 4.5시간 소요\n- 목표: 단일 웹 검토판 도입 후 주간 문서 취합·승인 시간을 4.5시간 -> 40분 이내로 단축".into(),
                }],
            },
            SpecTemplate {
                id: "gen-execution".into(),
                code: "02".into(),
                file_prefix: "02_실행계획".into(),
                name: "02_실행계획_<과제명>_v.0.0.01(초안)".into(),
                role: "실무 리드 · 파트장".into(),
                summary: "주차·월별 과업 단위(WBS), 담당 역할, 각 단계 완료를 증명하는 실제 산출물을 지정합니다".into(),
                target_tokens: "4,000 ~ 8,000 토큰".into(),
                fields: vec![TemplateField {
                    key: "wbs_deliverables".into(),
                    heading: "단계별 과업 및 검증 산출물".into(),
                    prompt_hint: "각 단계가 끝났다고 판정할 수 있는 문서·시연물·집계표를 1:1로 매핑합니다".into(),
                    autocomplete: vec![
                        "- [ ] EX-01 [P0] 모든 세부 과업에는 단일 책임 역할과 완료 증빙 산출물 파일/양식 이름을 적는다".into(),
                        "- [ ] EX-02 [P1] 선행 과업이 지연될 때 대체할 축소 운영안(Plan B)을 함께 명시한다".into(),
                    ],
                    example: "| 단계 | 기간 | 핵심 과업 | 완료 산출물 |\n|---|---|---|---|\n| 1단계 | 1~2주차 | 기준 양식 확정 및 파일럿 적용 | 표준 양식 4종, 시범 운영 결과표 |\n| 2단계 | 3~4주차 | 피드백 반영 및 정식 전환 | 운영 매뉴얼, 월간 점검 체크리스트 |".into(),
                }],
            },
            SpecTemplate {
                id: "gen-budget-risk".into(),
                code: "03".into(),
                file_prefix: "03_일정예산".into(),
                name: "03_일정예산_<과제명>_v.0.0.01(초안)".into(),
                role: "운영 · 재무 관리".into(),
                summary: "항목별 소요 예산 산출 근거, 일정 병목 구간, 법규·계약·운영 위험 대응책을 맞춥니다".into(),
                target_tokens: "3,500 ~ 7,000 토큰".into(),
                fields: vec![TemplateField {
                    key: "budget_and_risk".into(),
                    heading: "예산 산식 및 주요 위험 대응".into(),
                    prompt_hint: "단가 × 수량 × 기간 산식이 맞는지, 총액이 상한선을 넘지 않는지 적습니다".into(),
                    autocomplete: vec![
                        "- [ ] BG-01 [P0] 모든 비용 항목은 `단가 x 수량 x 기간 = 소계` 산식을 적고 세부 합계와 총액이 정확히 일치해야 한다".into(),
                        "- [ ] RK-01 [P0] 외부 의존도(인허가, 외부 API, 납품 지연) 위험마다 발생 신호와 즉시 전환할 우회 절차를 적는다".into(),
                    ],
                    example: "| 구분 | 산출 내역 | 금액 | 비고 |\n|---|---|---|---|\n| 클라우드 인프라 | 소형 서버 1식 x 12개월 | 월 비용 기준 산정 | 백업 스토리지 포함 |".into(),
                }],
            },
            SpecTemplate {
                id: "gen-review-gate".into(),
                code: "04".into(),
                file_prefix: "04_결재검수표".into(),
                name: "04_결재검수표_<과제명>_v.0.0.01(초안)".into(),
                role: "최종 승인권자".into(),
                summary: "제출 또는 시행 직전 수치 불일치, 필수 첨부 누락, 개인정보·보안 위반 여부를 최종 점검합니다".into(),
                target_tokens: "3,000 ~ 5,500 토큰".into(),
                fields: vec![TemplateField {
                    key: "final_gate".into(),
                    heading: "제출 전 필수 대조 항목".into(),
                    prompt_hint: "요약본과 본문 표의 숫자가 다른 곳은 없는지 체크리스트로 묶습니다".into(),
                    autocomplete: vec![
                        "- [ ] QA-GEN-01 [P0] 개요의 총예산·일정·목표 수치가 세부 실행 계획 표의 합계와 100% 일치하는지 대조 확인".into(),
                        "- [ ] QA-GEN-02 [P0] 대외 문서에 내부 비밀키, 개인 연락처, 비공개 경로가 포함되지 않았는지 점검".into(),
                    ],
                    example: "최종 확인: 요약표 수치 = 본문 세부표 합계 일치 확인 완료, 미결 항목 0건 확인 후 배포".into(),
                }],
            },
        ],
        ontology_graph: vec![
            OntologyEntityRule {
                entity: "ProjectOverview (목표 · 범위)".into(),
                key_format: "GP-01..GP-20".into(),
                relations: vec![
                    "drives_tasks_in -> ExecutionPlan".into(),
                    "constrained_by -> BudgetAndRisk".into(),
                ],
                invariant: "모든 핵심 목표는 현재 기준값과 목표 수치, 측정 기한을 함께 적는다.".into(),
            },
            OntologyEntityRule {
                entity: "ExecutionPlan & BudgetRisk (일정 · 예산 · 위험)".into(),
                key_format: "EX-01..EX-20, BG-01..BG-20, RK-01..RK-20".into(),
                relations: vec!["verified_by -> FinalReviewGate".into()],
                invariant: "과업별 완료 산출물이 명시되어야 하며, 예산 산식(`단가 x 수량 x 기간`) 합계가 개요 총액과 어긋나지 않아야 한다.".into(),
            },
        ],
        hard_rules: default_hard_rules(),
        asset_presets: Vec::new(),
    })
}
