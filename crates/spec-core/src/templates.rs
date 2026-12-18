use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateField {
    pub key: String,
    pub heading: String,
    pub prompt_hint: String,
    pub autocomplete: Vec<String>,
    pub example: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecTemplate {
    pub id: String,
    /// 36진수 2자리 문서 서식 코드 (예: "00" = 개요/개발자노트, "01" = 개발PRD .. "06" = DB)
    #[serde(default)]
    pub code: String,
    /// 파일·문서 제목 접두어 (예: "01_개발PRD" -> "01_개발PRD_<게임제목>_v.0.0.01(초안)")
    #[serde(default)]
    pub file_prefix: String,
    pub name: String,
    pub role: String,
    pub summary: String,
    pub target_tokens: String,
    pub fields: Vec<TemplateField>,
}

impl SpecTemplate {
    /// 프로젝트 제목과 버전 문자열을 받아 표준 문서 제목을 조합합니다.
    /// 예: `01_개발PRD_하얀감염_v.0.0.01(초안)` / `00_게임기획 개요 및 개발자노트_하얀감염_v.0.0.01(초안)`
    pub fn format_doc_title(&self, project_title: &str, version_label: &str, stage_suffix: &str) -> String {
        let clean_title = sanitize_title_token(project_title);
        let ver = if version_label.trim().is_empty() {
            "v.0.0.01"
        } else {
            version_label.trim()
        };
        let prefix = if !self.file_prefix.trim().is_empty() {
            self.file_prefix.trim().to_string()
        } else if !self.code.trim().is_empty() {
            format!("{}_{}", self.code.trim(), self.name.trim())
        } else {
            self.name.trim().to_string()
        };
        let suffix = if stage_suffix.trim().is_empty() {
            "".to_string()
        } else {
            format!("({})", stage_suffix.trim())
        };
        format!("{}_{}_{}{}", prefix, clean_title, ver, suffix)
    }
}

pub fn sanitize_title_token(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "신규프로젝트".into();
    }
    let cleaned: String = trimmed
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\r' | '\n' | '\t' => '_',
            _ => c,
        })
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let out: String = collapsed.chars().take(40).collect();
    if out.trim().is_empty() {
        "신규프로젝트".into()
    } else {
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetPreset {
    pub id: String,
    pub number: usize,
    pub category: String,
    pub title_ko: String,
    pub tile_rule: String,
    pub prompt_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetPromptParams {
    pub preset_id: Option<String>,
    pub era_and_style: String,
    pub projection: String,
    pub palette: String,
    pub background_mode: String,
    pub subject_items: String,
    pub tile_resolution: String,
}

pub fn compose_asset_prompt(p: &AssetPromptParams) -> String {
    let projection = if p.projection.trim().is_empty() {
        "Top-down high-angle front-facing orthogonal-oblique 2D game sprite sheet. Strictly axis-aligned north-south/east-west walls parallel to a square tile footprint (classic 2D cabinet projection, NOT 45-degree rotated isometric, NOT diamond angle)"
    } else {
        p.projection.trim()
    };
    let style = if p.era_and_style.trim().is_empty() {
        "classic 2D factory-automation simulation meets 19th-century Victorian Industrial Revolution, gritty yet crisp hand-painted steampunk industrial aesthetic"
    } else {
        p.era_and_style.trim()
    };
    let palette = if p.palette.trim().is_empty() {
        "weathered Slate Blue corrugated metal roofs, Brick Red masonry, Dark Cast Iron machinery, Antique Brass gears and copper piping, glowing amber furnace embers"
    } else {
        p.palette.trim()
    };
    let bg = if p.background_mode.trim().is_empty() {
        "Isolated on a transparent background with native RGBA alpha transparency, soft semi-transparent drop shadows, compact square stone-paved base pad for clean tile placement, no grid lines, no text labels, no watermarks"
    } else {
        p.background_mode.trim()
    };
    let res_note = if p.tile_resolution.trim().is_empty() {
        "integer-scalable tile grid"
    } else {
        p.tile_resolution.trim()
    };
    format!(
        "{projection} in the exact visual style of {style}. Palette & materials: {palette}. {bg}. Target grid spec: {res_note}. Asset subjects arranged with generous even margins: {}.",
        p.subject_items.trim()
    )
}

pub fn orthogonal_tile_presets() -> Vec<AssetPreset> {
    vec![
        AssetPreset {
            id: "vf-01-core-buildings".into(),
            number: 1,
            category: "핵심 생산 시설 5종 (RGBA 투명 스프라이트 시트)".into(),
            title_ko: "1시대 5대 기초 생산 건물 3x2 시트 (벌목장·광산·제련소·기계공방·조립동)".into(),
            tile_rule: "정북-정남 직교 캐비닛 투영 (45도 아이소메트릭 금지) · RGBA 알파 투명 · 건물별 사각 석재 패드".into(),
            prompt_en: "Top-down high-angle front-facing orthogonal-oblique 2D game sprite sheet in the exact visual style of classic 2D factory-automation simulation meets 19th-century Victorian Industrial Revolution. Strictly axis-aligned north-south/east-west building walls parallel to a square tile footprint (classic 2D cabinet projection, NOT 45-degree rotated isometric, NOT diamond angle). Gritty yet crisp hand-painted steampunk industrial aesthetic: weathered Slate Blue corrugated metal roofs, Brick Red masonry, Dark Cast Iron machinery, Antique Brass gears and copper piping, glowing amber furnace embers. Isolated on a transparent background with native RGBA alpha transparency, soft semi-transparent drop shadows, each building neatly contained on its own compact square stone-paved base pad for clean tile placement, no grid lines, no text labels, no watermarks. Five isolated factory buildings arranged in a clean 3x2 sprite sheet layout with generous even margins: 1) Woodcutter sawmill yard with stacked logs, slate-blue shed, circular saw table; 2) Open-pit Mine shaft with wooden headframe, vertical rail ramp, coal minecart; 3) Twin-smokestack Brick Smelter with glowing molten orange front hearth; 4) Slate-Blue Roof Mechanical Workshop with exposed rotating brass gear assembly; 5) Large Riveted Iron Assembly Hall with yellow overhead gantry crane arm.".into(),
        },
        AssetPreset {
            id: "vf-02-env-workers-vfx".into(),
            number: 2,
            category: "지형 타일 · 작업자 5종 · 매연/전기 VFX".into(),
            title_ko: "자갈길·벽돌 육교·운하 타일 및 19세기 작업자 5종·연기·스파크 시트".into(),
            tile_rule: "정사각 타일 그리드 일치 카메라각 · 분리용 중성 석재/양피지 배경 · 라벨/워터마크 금지".into(),
            prompt_en: "Top-down high-angle orthogonal-oblique 2D/2.5D game art asset sheet in the exact visual style of classic 2D factory-automation simulation meets 19th-century Victorian Industrial Revolution. Gritty yet crisp hand-painted steampunk industrial aesthetic: weathered Slate Blue corrugated metal roofs, Brick Red masonry, Dark Cast Iron machinery, Antique Brass gears and copper piping, glowing amber furnace embers. Consistent top-down camera angle matching a square factory tile grid, subtle drop shadows, clean neutral stone-gray/parchment grid background for easy separation, no text labels, no watermarks. Top-down environment tiles, bridges, workers & VFX sheet arranged cleanly: 5 miniature top-down 19th-century workers (blue-cap miner, overseer in coat, engineer, mechanic, crate carrier), modular cobblestone road tiles, brick-arched overpass bridge for belts/roads, stone canal/dock water edge tile, dark gray/amber chimney smoke plumes, and glowing cyan electric arc spark.".into(),
        },
        AssetPreset {
            id: "vf-03-ingame-hud-mockup".into(),
            number: 3,
            category: "16:9 인게임 화면 & 황동 HUD 프레임 목업".into(),
            title_ko: "인게임 플레이 뷰 + 상단 자원바·오염도 아날로그 게이지·황동 미니맵·6슬롯 빌드바".into(),
            tile_rule: "16:9 와이드 인게임 검증 스크린샷 · 주철/앤티크 황동 UI 프레임 · 송전탑 청록 동심원 반경".into(),
            prompt_en: "Full 16:9 high-angle top-down in-game screenshot of a classic 2D factory-automation 19th-century Victorian Industrial Revolution simulation game matching the uploaded reference UI layout: subtle weathered stone-and-earth square grid map, active top-down smelters with glowing orange ore belts, blue-roofed workshops, red/yellow/blue mechanical inserters, train track with steam locomotive, and power pylons with cyan concentric ripple rings. UI overlay in weathered dark iron & antique brass frames: top-center horizontal resource counter bar with warm parchment/dark slots and analog pollution dial gauge, top-right ornate circular brass minimap/compass, and bottom-center 6-slot riveted brass build toolbar with crisp isometric-style building icons.".into(),
        },
        AssetPreset {
            id: "vf-04-chemical-research".into(),
            number: 4,
            category: "3시대 화학 공정 · 유리돔 연구소 · 플라스크 벨트".into(),
            title_ko: "벽돌 화학공장·팔각 유리돔 연구소·크리스탈 조립기·3색 연구 플라스크 컨베이어".into(),
            tile_rule: "정사각 타일 그리드 정렬 · 녹색/청록 반응조 발광 대비 · 텍스트 라벨 금지".into(),
            prompt_en: "Top-down high-angle orthogonal-oblique 2D/2.5D game art asset sheet in the exact visual style of classic 2D factory-automation simulation meets 19th-century Victorian Industrial Revolution. Gritty yet crisp hand-painted steampunk industrial aesthetic: weathered Slate Blue corrugated metal roofs, Brick Red masonry, Dark Cast Iron machinery, Antique Brass gears and copper piping, glowing amber furnace embers. Consistent top-down camera angle matching a square factory tile grid, subtle drop shadows, clean neutral stone-gray/parchment grid background for easy separation, no text labels, no watermarks. Top-down Victorian chemical processing & research buildings arranged neatly: Brick Chemical Plant with glowing green and cyan glass reaction vats and copper pipes, Octagonal Glass-Domed Research Laboratory glowing soft blue inside, Crystal/Component Assembly Machine with dual robotic arms, and straight conveyor belt segments carrying glowing red, green, and blue glass flasks.".into(),
        },
        AssetPreset {
            id: "vf-05-oil-piping-kit".into(),
            number: 5,
            category: "원유 시추 · 정유탑 · 동 파이프 모듈 키트".into(),
            title_ko: "원유 웅덩이 펌프잭·증류 정유탑·구리 저장탱크·직선/엘보/T자 배관·증기 화물트럭".into(),
            tile_rule: "직선/90도 엘보/T자 배관 타일 경계 정확 일치 · 중성 배경 분리형".into(),
            prompt_en: "Top-down high-angle orthogonal-oblique 2D/2.5D game art asset sheet in the exact visual style of classic 2D factory-automation simulation meets 19th-century Victorian Industrial Revolution. Gritty yet crisp hand-painted steampunk industrial aesthetic: weathered Slate Blue corrugated metal roofs, Brick Red masonry, Dark Cast Iron machinery, Antique Brass gears and copper piping, glowing amber furnace embers. Consistent top-down camera angle matching a square factory tile grid, subtle drop shadows, clean neutral stone-gray/parchment grid background for easy separation, no text labels, no watermarks. Top-down 19th-century oil extraction & fluid piping kit arranged neatly: crude oil dark pool with mechanical wooden-and-iron Pumpjack rig, tall cylindrical Distillation Oil Refinery tower with smokestack, paired riveted Copper Fluid Storage Tanks, modular straight/elbow/T-junction copper & steel pipe segments, and a small vintage Victorian steam cargo truck.".into(),
        },
        AssetPreset {
            id: "vf-06-cargo-items-4x3".into(),
            number: 6,
            category: "벨트 적재 화물 & 자원 아이콘 12종 (4x3 그리드)".into(),
            title_ko: "원목·석탄·철광석·구리광석·강철빔·철판·황동기어·회로·3색 플라스크·보급상자 12종".into(),
            tile_rule: "4x3 균등 배열 · 벨트 위 소형 축소 시에도 실루엣과 색상만으로 즉시 식별 가능해야 함".into(),
            prompt_en: "Top-down high-angle orthogonal-oblique 2D/2.5D game art asset sheet in the exact visual style of classic 2D factory-automation simulation meets 19th-century Victorian Industrial Revolution. Gritty yet crisp hand-painted steampunk industrial aesthetic: weathered Slate Blue corrugated metal roofs, Brick Red masonry, Dark Cast Iron machinery, Antique Brass gears and copper piping, glowing amber furnace embers. Consistent top-down camera angle matching a square factory tile grid, subtle drop shadows, clean neutral stone-gray/parchment grid background for easy separation, no text labels, no watermarks. Clean 4x3 grid of 12 distinct top-down high-contrast factory cargo items & belt objects on light neutral slate background (no text): stacked timber logs, black coal lump, reddish iron ore, copper ore, riveted steel I-beam, steel plate stack, brass gear wheel, green circuit board tile, red chemical flask, green chemical flask, blue energy crystal flask, wooden supply crate.".into(),
        },
        AssetPreset {
            id: "vf-07-power-safety-tiers".into(),
            number: 7,
            category: "2~3시대 전력 · 방화벽 · 공기정화 돔 5종".into(),
            title_ko: "증기 보일러 발전소·송전탑(8셀 파동)·T1 방화벽 게이트·T2 재난 감시탑·T3 공기정화 돔".into(),
            tile_rule: "2주차 전력(반경 8셀) 및 매연 정화 시스템 연동 에셋 5종".into(),
            prompt_en: "Top-down high-angle orthogonal-oblique 2D/2.5D game art asset sheet in the exact visual style of classic 2D factory-automation simulation meets 19th-century Victorian Industrial Revolution. Gritty yet crisp hand-painted steampunk industrial aesthetic: weathered Slate Blue corrugated metal roofs, Brick Red masonry, Dark Cast Iron machinery, Antique Brass gears and copper piping, glowing amber furnace embers. Consistent top-down camera angle matching a square factory tile grid, subtle drop shadows, clean neutral stone-gray/parchment grid background for easy separation, no text labels, no watermarks. Five isolated top-down industrial power & safety buildings arranged neatly on a subtle grid: 1) Twin-furnace Steam Boiler Power Plant with glowing orange fireboxes and thick copper steam manifold; 2) Wrought-iron Power Transmission Pylon radiating concentric translucent cyan-teal circular ripple rings; 3) Tier-1 Riveted Brick & Steel Firewall Barrier Gate; 4) Tier-2 Disaster Command Watchtower with brass siren & water tank; 5) Tier-3 Octagonal Glass-and-Copper Dome Air Purifier.".into(),
        },
        AssetPreset {
            id: "vf-08-logistics-belts-inserters".into(),
            number: 8,
            category: "자동화 물류 벨트 · 분배기 · 지하터널 · 3색 인서터".into(),
            title_ko: "직선/곡선 컨베이어·T자 황동 분배기·벽돌 지하벨트 입출구·3색 기계팔(황/청/적)·보관상자".into(),
            tile_rule: "타일 이음매 연속성 필수 · 기계팔 색상별 속도/사거리 구분(표준 노랑·고속 파랑·장거리 빨강)".into(),
            prompt_en: "Top-down high-angle orthogonal-oblique 2D/2.5D game art asset sheet in the exact visual style of classic 2D factory-automation simulation meets 19th-century Victorian Industrial Revolution. Gritty yet crisp hand-painted steampunk industrial aesthetic: weathered Slate Blue corrugated metal roofs, Brick Red masonry, Dark Cast Iron machinery, Antique Brass gears and copper piping, glowing amber furnace embers. Consistent top-down camera angle matching a square factory tile grid, subtle drop shadows, clean neutral stone-gray/parchment grid background for easy separation, no text labels, no watermarks. Modular top-down factory automation logistics parts kit arranged neatly with spacing: straight industrial conveyor belt tiles, 90-degree curved conveyor belt, T-splitter brass-rimmed distribution box, brick-arched underground conveyor belt tunnel entrance and exit pair, 3 color-coded mechanical robotic inserter arms (yellow standard, blue fast, red long-handed), and riveted wooden/iron storage crates.".into(),
        },
        AssetPreset {
            id: "vf-09-railway-locomotive".into(),
            number: 9,
            category: "2시대 철도 선로 · 증기기관차 · 하역역 · 전차대".into(),
            title_ko: "직선/곡선 침목 철로·Y자 분기점·신호등·석탄 화차 증기기관차·하역 플랫폼·원형 전차대".into(),
            tile_rule: "선로 폭 및 분기 각도 모듈화 · 청색 고속 인서터 하역 플랫폼 일체형".into(),
            prompt_en: "Top-down high-angle orthogonal-oblique 2D/2.5D game art asset sheet in the exact visual style of classic 2D factory-automation simulation meets 19th-century Victorian Industrial Revolution. Gritty yet crisp hand-painted steampunk industrial aesthetic: weathered Slate Blue corrugated metal roofs, Brick Red masonry, Dark Cast Iron machinery, Antique Brass gears and copper piping, glowing amber furnace embers. Consistent top-down camera angle matching a square factory tile grid, subtle drop shadows, clean neutral stone-gray/parchment grid background for easy separation, no text labels, no watermarks. Top-down 19th-century industrial railway & train station kit arranged cleanly: straight and curved wooden-tie iron rail tracks, Y-switch junction, red and green Victorian rail signal lights, detailed black-and-brass Steam Locomotive pulling coal hopper wagons, stone train unloading station platform with row of blue inserter arms, and a circular sunken brick-and-iron Railway Turntable.".into(),
        },
        AssetPreset {
            id: "vf-10-buildings-row-strip".into(),
            number: 10,
            category: "기초 생산시설 5종 1열 비교 스트립 (실루엣 계층 검수용)".into(),
            title_ko: "벌목장·광산·제련소·기계공방·조립동 1열 나란히 배치 (높이·지붕색·화구 대비 검수)".into(),
            tile_rule: "1열 수평 정렬 · 티어 및 기능별 실루엣 계층(Silhouette Hierarchy) 육안 비교용".into(),
            prompt_en: "Top-down high-angle orthogonal-oblique 2D/2.5D game art asset sheet in the exact visual style of classic 2D factory-automation simulation meets 19th-century Victorian Industrial Revolution. Gritty yet crisp hand-painted steampunk industrial aesthetic: weathered Slate Blue corrugated metal roofs, Brick Red masonry, Dark Cast Iron machinery, Antique Brass gears and copper piping, glowing amber furnace embers. Consistent top-down camera angle matching a square factory tile grid, subtle drop shadows, clean neutral stone-gray/parchment grid background for easy separation, no text labels, no watermarks. Five isolated top-down factory buildings arranged cleanly in a row with generous spacing: 1) Woodcutter sawmill yard with stacked logs, slate-blue shed, circular saw table; 2) Open-pit Mine shaft with wooden headframe, rail ramp, coal minecart; 3) Twin-smokestack Brick Smelter with glowing molten orange hearth; 4) Clean Slate-Blue Roof Mechanical Workshop with exposed rotating brass gear assembly; 5) Large Riveted Iron Assembly Hall with yellow overhead gantry crane arm.".into(),
        },
    ]
}

/// 샘플 PRD 6종(마스터·기술·서버·역할)과 게임기획 학원 실무 엑셀 7시트(만분율 공식·17종 적 AI·10종 CSV·사건 로그)를
/// 클린룸 표준으로 통합한 00~06 7종 게임 기획 패키지 양식
pub fn all_templates() -> Vec<SpecTemplate> {
    vec![
        // 00. 게임기획 개요 및 개발자노트
        SpecTemplate {
            id: "game-overview-note".into(),
            code: "00".into(),
            file_prefix: "00_게임기획 개요 및 개발자노트".into(),
            name: "00_게임기획 개요 및 개발자노트(초안)".into(),
            role: "총괄 PD · 개발자 노트 허브".into(),
            summary: "01~06 기획서의 최신 버전 현황과 문서 간 책임 경계를 묶고, 산문 요청서로 01~06 초안 일괄 생성·갱신을 지시합니다.".into(),
            target_tokens: "2,500 ~ 5,000 토큰".into(),
            fields: vec![
                TemplateField {
                    key: "version_matrix".into(),
                    heading: "01~06 하위 문서 버전 현황 및 최신 반영 요약".into(),
                    prompt_hint: "01_개발PRD부터 06_DB까지 각 문서의 현재 버전(v.0.0.XX), 확정 상태, 마지막 반영 요청서 코드를 한 표로 관리합니다.".into(),
                    autocomplete: vec![
                        "- [ ] OV-01 [P0] 01_개발PRD ~ 06_DB 6종 하위 문서의 버전 번호와 핵심 변경 사유를 요청서 실행 시 자동 동기화한다".into(),
                        "- [ ] OV-02 [P0] 한 문서의 수식이나 테이블 컬럼이 바뀌면 연관된 하위 문서의 정합성 점검 항목(MM-xx)을 함께 기록한다".into(),
                    ],
                    example: "| 코드 | 문서 구분 | 현재 버전 | 상태 | 최근 반영 요청서 | 핵심 역할 |\n|---|---|---|---|---|---|\n| 01 | 01_개발PRD | v.0.0.01 | 초안 | 0-01000001 | 문제 정의·코어 루프·In/Out Scope·KPI |\n| 02 | 02_서버PRD | v.0.0.01 | 초안 | 0-01000001 | 헤드리스 분리(TC)·서버 권위 판정·시야 보안(SV) |\n| 03 | 03_역할PRD | v.0.0.01 | 초안 | 0-01000001 | 직군 에이전트 MAY / MUST ASK / STOP 경계 |\n| 04 | 04_GDD | v.0.0.01 | 초안 | 0-01000001 | 만분율(10000) 스탯 수식·피해 순서·적 AI 17종 |\n| 05 | 05_ASSET | v.0.0.01 | 초안 | 0-01000001 | 투영법 잠금·팔레트·파일명 규약·10종 시트 |\n| 06 | 06_DB | v.0.0.01 | 초안 | 0-01000001 | CSV 2행 헤더·메모_ 무시·10종 테이블·로그(201~604) |".into(),
                },
                TemplateField {
                    key: "doc_boundary".into(),
                    heading: "문서 간 책임 경계표 (중복 주제 단일 기준원)".into(),
                    prompt_hint: "같은 주제가 여러 문서에 걸칠 때 어느 문서를 최종 기준원(Single Source of Truth)으로 삼을지 못 박습니다.".into(),
                    autocomplete: vec![
                        "- [ ] OV-03 [P0] 출시 범위·유저 경험·KPI는 01_개발PRD, 세이브 무결성·온라인 권위 판정은 02_서버PRD를 단일 기준원으로 삼는다".into(),
                        "- [ ] OV-04 [P0] 전투·성장 수식은 04_GDD에서 정의하고, 실제 테이블 컬럼명과 외래키 규칙은 06_DB에서만 확정한다".into(),
                    ],
                    example: "| 중복 가능 주제 | 최종 기준 문서 | 참조만 하는 문서 | 충돌 시 판정 원칙 |\n|---|---|---|---|\n| 오프라인/온라인 출시 단계 | 01_개발PRD | 02_서버PRD | 01의 In/Out Scope 표를 우선 적용 |\n| 결정론 틱 및 세이브 체크섬 | 02_서버PRD | 04_GDD | 02의 TC-02·TC-09 원자적 저장 규격 우선 |\n| 스탯 연산 및 적 행동 패턴 | 04_GDD | 06_DB | 04의 만분율 공식에 맞춰 06 formulas.csv 갱신 |\n| 에셋 파일명 및 해상도 접미사 | 05_ASSET | 06_DB | 05의 `<이름>_<가로>x<세로>_<장수>f.png` 규약 고정 |".into(),
                },
                TemplateField {
                    key: "dev_note_hub".into(),
                    heading: "개발자 노트 · 기획 의도 원문 및 다음 회차 보완 지시".into(),
                    prompt_hint: "형식에 얽매이지 않고 게임의 핵심 재미, 레퍼런스 경험, 바꾸고 싶은 방향을 산문으로 적으면 AI가 01~06 구조로 풀어냅니다.".into(),
                    autocomplete: vec![
                        "- [ ] OV-05 [P1] 다음 버전(v.0.0.02) 보완 목표와 아직 확정하지 못한 핵심 밸런스 질문을 개발자 노트에 남긴다".into(),
                        "- [ ] [미결] 1차 프로토타입 검증 범위를 오프라인 코어 루프 완결로 둘지 2인 교전 테스트까지 포함할지 확정 필요".into(),
                    ],
                    example: "- 초안 기획 메모: 플레이어가 짧은 한 판(15~20분) 안에도 병목이나 전술 실수를 눈으로 즉시 파악하고 배치를 고쳐 돌파하는 감각이 핵심이다.\n- 다음 버전 지시: 초반 학습 장벽을 낮추기 위해 1단계 등장 요소를 5종 이하로 줄이고, 온라인 기능은 데이터 지문(TC-08) 훅만 먼저 심어 둔다.".into(),
                },
            ],
        },
        // 01. 개발PRD
        SpecTemplate {
            id: "game-pd-prd".into(),
            code: "01".into(),
            file_prefix: "01_개발PRD".into(),
            name: "01_개발PRD_<게임제목>_v.0.0.01(초안)".into(),
            role: "게임 PD · 리드 기획".into(),
            summary: "프로젝트의 문제 정의, 코어 루프, 시대/단계 범위(In/Out Scope), KPI와 승인 기준을 한 문서로 고정합니다.".into(),
            target_tokens: "4,000 ~ 7,500 토큰".into(),
            fields: vec![
                TemplateField {
                    key: "why_concept".into(),
                    heading: "1. 배경 · 문제 정의 · 핵심 가설 및 설계 원칙".into(),
                    prompt_hint: "모호한 형용사('재미있는', '혁신적인') 대신 타깃 유저가 겪는 기존 장르의 피로도와 본작의 검증 가설을 수치로 적습니다.".into(),
                    autocomplete: vec![
                        "- [ ] PD-01 [P0] 첫 접속 후 3분 안에 핵심 조작과 첫 보상 피드백(채집·교전·건설 중 핵심 1사이클)을 완주하도록 설계한다".into(),
                        "- [ ] PD-02 [P0] 모든 화면 정보는 암산 없이 시각 게이지·예고선·병목 표시만으로 원인을 즉시 파악할 수 있어야 한다".into(),
                    ],
                    example: "| 항목 | 정의 |\n|---|---|\n| 문서 역할 | 제품 목표·범위·인수 기준 확정 (구현 상세는 02/04/06으로 분리) |\n| 핵심 문제 | 초반 30분 동안 복잡한 수치 표만 읽다가 핵심 루프를 경험하기 전에 이탈함 |\n| 검증 가설 | 첫 15분 세션 안에 병목 발견 -> 배치/전술 수정 -> 처리량 즉시 상승을 경험하면 D1 잔존율이 목표치를 넘는다 |".into(),
                },
                TemplateField {
                    key: "core_loop_kpi".into(),
                    heading: "2. 단기·중기·장기 코어 루프 및 D1/D7/D30 목표 KPI".into(),
                    prompt_hint: "단기(1~3분), 중기(1세션), 장기(시대/챕터 전환) 흐름을 `입력 -> 변환 -> 보상`으로 적고 Primary·Guardrail 지표를 함께 고정합니다.".into(),
                    autocomplete: vec![
                        "- [ ] LP-01 [P0] 단기(3분) -> 중기(20분 세션) -> 장기(3단계 티어 해금) 코어 루프의 투입 자원과 산출 보상을 빠짐없이 연결한다".into(),
                        "- [ ] LP-02 [P0] Primary KPI(세션 완주율·잔존율)와 함께 플레이 피로를 막는 Guardrail KPI(초반 강제 실패율·로딩 시간)를 명시한다".into(),
                        "- [ ] LP-03 [P1] D1 / D7 / D30 누적 진행도(연구 포인트·해금 단계) 기준표를 두어 콘텐츠 소모 속도를 통제한다".into(),
                    ],
                    example: "| 지표 구분 | 측정 항목 | 목표 기준 | 가드레일(하한/상한) |\n|---|---|---|---|\n| Primary KPI | 첫 세션 코어 루프 완주율 | 70% 이상 | 튜토리얼 중도 이탈 25% 이하 |\n| Secondary KPI | 평균 1회 세션 체류 시간 | 18 ~ 25분 | 초기 로딩 3.0초 이내 |\n| 장기 페이싱 | D1 / D7 / D30 누적 진행량 | 1티어 완결 / 2티어 중반 / 3티어 엔드게임 | 단일 병목 구간 정체 15분 이하 |".into(),
                },
                TemplateField {
                    key: "scope_moscow".into(),
                    heading: "3. 타깃 유저 및 단계별 범위 경계 (In-Scope / Out-of-Scope)".into(),
                    prompt_hint: "이번 마일스톤에 반드시 들어갈 In-Scope(Must)와 일정 지연을 막기 위해 의도적으로 제외한 Out-of-Scope(Won't)를 표로 자릅니다.".into(),
                    autocomplete: vec![
                        "- [ ] SC-01 [P0] Phase 1(오프라인/봇 코어 완결)과 Phase 2(온라인 서버 연동)의 포함·제외 기능을 표로 명확히 분리한다".into(),
                        "- [ ] SC-02 [P0] 일정 잠식을 막기 위해 이번 버전에서 만들지 않을 제외 범위(Out-of-Scope)를 최소 5개 이상 명시한다".into(),
                    ],
                    example: "| 구분 | Phase 1 (코어 검증 빌드) | Phase 2 (확장·온라인 빌드) | Out-of-Scope (이번 출시 제외) |\n|---|---|---|---|---|---|\n| 플레이 구조 | 싱글/로컬 결정론 코어 루프 완결 | 권위 서버 매칭 및 결과 정산 | 자유 시점 3D 카메라 회전 |\n| 콘텐츠 폭 | 핵심 시설/유닛 5~8종, 3단계 티어 | 시즌 랭킹 및 리플레이 검증 | 유저 간 실시간 현금 경매장 |".into(),
                },
                TemplateField {
                    key: "functional_req".into(),
                    heading: "4. 기능 요구사항 (FR-01..FR-NN · P0/P1/P2) 및 눈검증 완료 기준".into(),
                    prompt_hint: "기능마다 우선순위(P0/P1/P2), 사용자 스토리, 제3자가 눈으로 바로 판정할 수 있는 인수 조건(Acceptance Criteria)을 적습니다.".into(),
                    autocomplete: vec![
                        "- [ ] FR-01 [P0] 모든 P0 기능 요구사항은 추상적 설명 대신 `조작 입력 -> 화면/수치 변화 -> 실패 시 안내` 인수 기준을 포함한다".into(),
                        "- [ ] FR-02 [P1] 데이터 파일(CSV/JSON) 수치만 바꿔 재실행했을 때 코드 재컴파일 없이 밸런스 변경이 반영되는지 확인한다".into(),
                    ],
                    example: "| ID | 우선순위 | 기능명 | 사용자 스토리 | 완료 판정 기준 (Acceptance Criteria) |\n|---|---|---|---|---|\n| FR-01 | P0 | 코어 배치·실행 루프 | 유저가 핵심 유닛/시설을 배치하고 즉시 결과를 본다 | 배치 후 1틱 내 연결 상태와 예상 산출량이 HUD에 숫자로 표시됨 |\n| FR-02 | P0 | 병목·위험 시각 경고 | 자원 고갈이나 과부하 지점을 즉시 인지한다 | 임계치(85%) 도달 시 해당 타일 테두리와 상단 게이지가 동시에 경고 표시됨 |".into(),
                },
                TemplateField {
                    key: "edge_rollout_signoff".into(),
                    heading: "5. 화면 흐름 · 예외 처리(Edge Case) · 미결 질문 및 승인란".into(),
                    prompt_hint: "타이틀->로비->인게임->정산 화면 흐름, 비정상 종료/빈 입력 예외 처리, 미결 질문과 직군별 승인 서명표를 정리합니다.".into(),
                    autocomplete: vec![
                        "- [ ] ED-01 [P0] 인벤토리/저장소 가득 참, 필수 연결 끊김, 강제 종료 후 재실행 3대 예외 상황의 복구 동작을 명시한다".into(),
                        "- [ ] [미결] 초반 자원 고갈 시 구제 장치를 무료 기본 보급으로 둘지 시설 해체 100% 환급으로 둘지 밸런스 검토 필요".into(),
                    ],
                    example: "| 승인 역할 | 검토 항목 | 판정 (대기/승인/보류) | 비고 |\n|---|---|---|---|\n| 게임 PD | 코어 루프 · 출시 범위(In/Out) | 대기 | v.0.0.01 초안 |\n| 시스템/밸런스 | 04_GDD 수식 · 성장 페이싱 정합성 | 대기 | |\n| 서버/엔진 | 02_서버PRD 세이브·권위 판정 경계 | 대기 | |\n| QA | FR 인수 기준 테스트 가능 여부 | 대기 | |".into(),
                },
            ],
        },
        // 02. 서버PRD
        SpecTemplate {
            id: "server-tech-prd".into(),
            code: "02".into(),
            file_prefix: "02_서버PRD".into(),
            name: "02_서버PRD_<게임제목>_v.0.0.01(초안)".into(),
            role: "백엔드 · 엔진 리드".into(),
            summary: "클라이언트 헤드리스 시뮬레이션 분리(TC)와 온라인 서버 권위 판정·시야 필터링·데이터 지문 대조(SV)를 정의합니다.".into(),
            target_tokens: "4,500 ~ 8,500 토큰".into(),
            fields: vec![
                TemplateField {
                    key: "headless_save_tc".into(),
                    heading: "1. 헤드리스 시뮬레이션 분리 · 원자적 세이브 · 데이터 지문 (TC-01~16)".into(),
                    prompt_hint: "렌더러와 분리된 순정 코어 시뮬레이션, 임시파일+체크섬 원자적 저장, 마스터 CSV SHA-256 지문 대조 규칙을 적습니다.".into(),
                    autocomplete: vec![
                        "- [ ] TC-02 [P0] 세이브 파일은 `.tmp`에 먼저 기록하고 SHA-256 체크섬 검증 후 원자적 교체(Atomic Swap)하며 직전 정상 백업 `.bak` 1개를 유지한다".into(),
                        "- [ ] TC-08 [P0] 시작 시 마스터 데이터(CSV) 묶음의 SHA-256 데이터 지문을 계산해 서버와 지문이 다른 클라이언트의 매칭을 즉시 차단한다".into(),
                        "- [ ] TC-09 [P0] 전투·물류·판정 코어는 렌더링 엔진 의존성이 없는 순정 라이브러리 크레이트로 분리해 클라이언트와 권위 서버가 100% 동일 코드를 공유한다".into(),
                    ],
                    example: "| 번호 | 기술 요구사항 | 현재 상태(있음/일부/없음) | 검증 방법 |\n|---|---|---|---|\n| TC-02 | 체크섬 + 원자적 세이브 교체 | 초안 설계 | 세이브/로드 100회 및 강제 종료 20회 손상 0건 |\n| TC-08 | 마스터 CSV SHA-256 지문 대조 | 초안 설계 | 1바이트 변조 클라이언트 접속 시 409/불일치 거부 |\n| TC-09 | 헤드리스 시뮬레이션 크레이트 분리 | 초안 설계 | 창 없이 동일 시드+입력 리플레이 시 결과 해시 100% 일치 |".into(),
                },
                TemplateField {
                    key: "server_authority_sv".into(),
                    heading: "2. 온라인 권위 서버 판정 및 시야 밖 패킷 제거 (SV-01~17)".into(),
                    prompt_hint: "클라이언트는 조작 의도(Command)만 보내고, 명중·피해·재화 증감·시야 마스킹은 서버만 수행하도록 못 박습니다.".into(),
                    autocomplete: vec![
                        "- [ ] SV-01 [P0] 이동 가능 여부, 명중·피해량, 재화·아이템 증감, 탈출·승패 판정은 서버 단일 권위로만 계산하며 클라이언트의 결과 통보는 무시한다".into(),
                        "- [ ] SV-02 [P0] 전장의 안개(LOS·시야 반경) 바깥에 있는 타 플레이어와 은신 개체 좌표는 패킷 직렬화 단계에서 제거해 월핵을 원천 차단한다".into(),
                        "- [ ] SV-04 [P1] 플레이어가 진입한 활성 방·구역만 틱 루프를 가동하는 온디맨드 시계 모델로 유휴 서버 비용을 줄인다".into(),
                    ],
                    example: "- 클라이언트 송신 허용: `{ tick, input_seq, move_dir, action_slot, target_cell }` (조작 입력만 전송)\n- 클라이언트 송신 금지(서버 즉시 폐기): `damage_dealt`, `hp_remaining`, `item_spawned`, `gold_delta`".into(),
                },
                TemplateField {
                    key: "room_state_sync".into(),
                    heading: "3. 방/세션 상태 머신 · 틱 동기화 · 재접속 복구".into(),
                    prompt_hint: "`대기실 -> 준비(지문 검증) -> 진행 -> 결과 정산 -> 종료` 상태 전이 조건과 일시 단선 시 복구 유예 시간을 표로 정의합니다.".into(),
                    autocomplete: vec![
                        "- [ ] SV-07 [P0] 방 상태 머신은 `대기실 -> 준비(TC-08 지문 대조) -> 진행 -> 정산 -> 닫힘` 단방향 전이를 따르며 정산 결과는 멱등키로 중복 지급을 막는다".into(),
                        "- [ ] SV-09 [P1] 네트워크 일시 단선 시 45초 동안 세션 슬롯을 보존하고 재접속 시 최신 권위 스냅샷으로 즉시 동기화한다".into(),
                    ],
                    example: "| 상태 | 진입 조건 | 서버 동작 | 이탈/타임아웃 처리 |\n|---|---|---|---|\n| 대기실 | 방 생성 또는 매칭 입장 | 정원 확인 · 준비 상태 수집 | 전원 이탈 시 즉시 방 소거 |\n| 준비 | 정원 충족 · 시작 신호 | TC-08 데이터 지문 및 버전 검증 | 불일치 인원 제외 후 대기실 복귀 |\n| 진행 | 카운트다운 완료 | 고정 틱 시뮬레이션 · 시야 필터 브로드캐스트 | 단선 45초 유예 후 안전 이탈/봇 전환 |\n| 정산 | 승리·탈출·시간 종료 | 서버 권위 보상 확정 · 사건 로그(401/403) 기록 | 멱등 트랜잭션 커밋 후 닫힘 |".into(),
                },
                TemplateField {
                    key: "arch_tradeoff_killswitch".into(),
                    heading: "4. 아키텍처 대안 비교(가/나/다) · 비기능 한계 · 긴급 킬스위치".into(),
                    prompt_hint: "서버 구조 대안별 비용·보안·지연 장단점을 비교하고, 장애 발생 시 코드 재배포 없이 온라인만 닫는 킬스위치를 명시합니다.".into(),
                    autocomplete: vec![
                        "- [ ] SV-14 [P0] 온라인 매칭 서버 장애 시 클라이언트 재배포 없이 설정 플래그 하나로 오프라인 싱글/연습 모드로 안전 전환하는 킬스위치를 둔다".into(),
                        "- [ ] [미결] 출시 초기 서버 토폴로지를 단일 리전 경량 권위 서버(나 안)로 시작할지 매치메이킹 분리형(다 안)으로 갈지 동접 목표 확정 필요".into(),
                    ],
                    example: "| 대안 | 구조 요약 | 치트 방어 | 월 인프라 부담 | 채택 판단 |\n|---|---|---|---|---|\n| 가 안 | 클라이언트 호스트(P2P) | 취약(호스트 변조 가능) | 최저 | 비채택 (경쟁·보상 정산 불가) |\n| 나 안 | 단일 바이너리 순정 Rust 권위 서버 | 강함(서버 단일 판정+시야 제거) | 낮음(소형 VPS 가동) | 1차 출시 채택 |\n| 다 안 | 매치메이커 + 다중 리전 데디 플릿 | 강함 | 높음 | 동접 임계치 돌파 시 전환 |".into(),
                },
            ],
        },
        // 03. 역할PRD
        SpecTemplate {
            id: "role-agent-prd".into(),
            code: "03".into(),
            file_prefix: "03_역할PRD".into(),
            name: "03_역할PRD_<게임제목>_v.0.0.01(초안)".into(),
            role: "총괄 아키텍트 · AI 오케스트레이터".into(),
            summary: "게임 PD·시스템·밸런스·서버·아트 에이전트 각각의 권한(MAY), 사전 결재 필수(MUST ASK), 멈춤 조건을 정의합니다.".into(),
            target_tokens: "3,500 ~ 6,500 토큰".into(),
            fields: vec![
                TemplateField {
                    key: "role_matrix".into(),
                    heading: "1. 직군별 담당 에이전트 책임 범위 및 소유 문서 매트릭스".into(),
                    prompt_hint: "게임 PD, 시스템, 밸런스/DB, 서버/엔진, 아트 에이전트 5종이 각각 수정할 수 있는 문서와 침범 금지 경계를 표로 나눕니다.".into(),
                    autocomplete: vec![
                        "- [ ] RL-01 [P0] 각 에이전트는 자신이 소유한 문서 번호(01~06)만 초안을 갱신할 수 있으며, 타 직군 문서 변경이 필요하면 교차 불일치(MM-xx) 요청으로 상정한다".into(),
                        "- [ ] RL-02 [P0] 모든 규범 문장은 MUST / MUST NOT / SHOULD / MAY로 적고 근거 옆에 `[Observed]` `[Inferred]` `[Assumed]` 출처 태그를 붙인다".into(),
                    ],
                    example: "| 역할 에이전트 | 주 담당 문서 | 핵심 책임 | 단독 변경 금지 영역 |\n|---|---|---|---|\n| 게임 PD 에이전트 | 00_개요, 01_개발PRD | 코어 루프, In/Out Scope, KPI, 우선순위 | 02 서버 패킷 규격, 06 CSV 영문 컬럼명 |\n| 시스템·밸런스 에이전트 | 04_GDD, 06_DB | 만분율 수식, 피해 파이프라인, 적 AI 17종, 마스터 표 | 01 출시 범위 임의 확대 |\n| 서버·엔진 에이전트 | 02_서버PRD | 헤드리스 분리(TC), 권위 판정·시야 마스킹(SV) | 게임 코어 룰 및 보상 배율 임의 조정 |\n| 테크니컬 아트 에이전트 | 05_ASSET | 투영법 잠금, 5층 팔레트, 파일명·매니페스트 규격 | 인게임 판정 히트박스 크기 단독 변경 |".into(),
                },
                TemplateField {
                    key: "may_must_ask_stop".into(),
                    heading: "2. 자율 권한(MAY) · 사전 결재 필수(MUST ASK) · 즉시 멈춤(STOP)".into(),
                    prompt_hint: "AI가 혼자 진행해도 되는 일과 반드시 웹 OX 수정안 결재를 받아야 하는 멈춤 조건을 `WHEN ... SHALL ...` 문장으로 고정합니다.".into(),
                    autocomplete: vec![
                        "- [ ] RL-03 [P0] 타 직군 마스터 CSV 컬럼을 추가·삭제하거나 P0 범위를 늘리는 변경은 원문을 덮어쓰지 않고 반드시 웹 OX 수정안으로 먼저 상정한다(MUST ASK)".into(),
                        "- [ ] RL-04 [P0] 필수 수치나 정책이 비어 있을 때 AI가 임의로 추측해 확정하지 않고 `[NEEDS INPUT: 구체적 질문]`으로 멈춘다(STOP)".into(),
                    ],
                    example: "- 자율 수행(MAY): 문장 다듬기, 기존 공식에 맞춘 예시 수치표 보강, 문서 간 코드 누락(`MM-xx`) 검출 리포트 작성\n- 사전 결재 필수(MUST ASK): 코어 루프 단계 증감, `06_DB` CSV 컬럼 변경, 기본 타일 해상도 변경, Git 저장소 반영\n- 즉시 멈춤(STOP): 보안 규칙 위반(API 키·로컬 경로 노출), 상용 타사 저작물 고유명사 인용 감지, 세이브 하위 호환 파괴".into(),
                },
                TemplateField {
                    key: "escalation_handoff".into(),
                    heading: "3. 요청서 기억 코드 연동 및 OX 결재 인계 프로토콜".into(),
                    prompt_hint: "대화 컨텍스트가 초기화되더라도 `0-ABCDNNNN` 요청서 기억검색으로 맥락을 복원해 이어서 작업하는 절차를 적습니다.".into(),
                    autocomplete: vec![
                        "- [ ] RL-05 [P0] 새 세션의 AI 에이전트는 작업 착수 전 1~3차 요청서 기억검색(약 1만 토큰 예산)으로 직전 요청서와 변경 구역을 먼저 복원한다".into(),
                        "- [ ] RL-06 [P1] OX 검토에서 반려(X)된 항목의 반려 사유 메모는 다음 요청서 실행 시 최우선 제약 조건으로 반영한다".into(),
                    ],
                    example: "작업 순서: `1~3차 요청서 기억검색 -> 00_개요 책임 경계 확인 -> 대상 문서 수정안 작성 -> 웹 OX 결재 상정 -> 승인(O) 항목만 버전업 반영`".into(),
                },
            ],
        },
        // 04. GDD
        SpecTemplate {
            id: "gdd-combat-ai".into(),
            code: "04".into(),
            file_prefix: "04_GDD".into(),
            name: "04_GDD_<게임제목>_v.0.0.01(초안)".into(),
            role: "시스템 기획 · 밸런스 기획".into(),
            summary: "고정소수점 만분율(10000) 능력치 성장 수식, 명중·피해 연산 순서, 적 AI 17종 조건->행동 패턴과 보스 페이즈 전환 규칙을 명세합니다.".into(),
            target_tokens: "5,000 ~ 9,500 토큰".into(),
            fields: vec![
                TemplateField {
                    key: "formula_rules".into(),
                    heading: "1. 고정소수점 만분율(10000) 능력치 합산 공식 및 성장 곡선".into(),
                    prompt_hint: "클라이언트와 서버의 부동소수점 오차를 없애기 위해 만분율(`10000 = 100%`) 정수 연산 순서와 성장 곡선을 명시합니다.".into(),
                    autocomplete: vec![
                        "- [ ] FM-01 [P0] 표준 능력치 합산 공식: `Const = ((base + equip_val) * ((10000 + equip_pct) / 10000) + buff_val) * ((10000 + buff_pct) / 10000)` 순서로 정수 연산한다".into(),
                        "- [ ] FM-02 [P0] 단계별 성장 곡선(`F001~`): `최종 기본값 = 시작값 + 표준증가량 * (단계 ^ 지수)`로 계산 후 소수점 아래는 버림(Floor) 처리한다".into(),
                        "- [ ] FM-03 [P0] 동일 시드(Seed)와 동일 입력 시퀀스가 주어지면 오프라인과 온라인 서버가 1틱의 오차도 없이 같은 수치를 산출한다".into(),
                    ],
                    example: "| 공식 ID | 명칭 | 표준 수식 (만분율 10000 기준) | 비고 |\n|---|---|---|---|\n| F001 | 최종 스탯 합산 | `((base + equip_val) * (10000 + equip_pct) / 10000 + buff_val) * (10000 + buff_pct) / 10000` | 장비 합/곱 확정 후 버프 합/곱 적용 |\n| F002 | 기본 체력 곡선 | `120 + 18 * (level ^ 1.15)` | 아군 기본 캐릭터 C001~C006 |\n| F003 | 적 위협 성장 곡선 | `(80 + 24 * (tier ^ 1.35)) * grade_permille / 10000` | 일반(10000)·정예(16500)·보스(32000) |".into(),
                },
                TemplateField {
                    key: "damage_aggro_pipeline".into(),
                    heading: "2. 명중 · 피해 연산 파이프라인 7단계 및 어그로(위협) 산식".into(),
                    prompt_hint: "스탯 확정부터 스킬 배율, 관통·방어 감쇄, 치명타, 속성, 레벨차 보정, 최소 피해 1 보장까지 연산 순서를 고정합니다.".into(),
                    autocomplete: vec![
                        "- [ ] FM-04 [P0] 피해 연산 7단계: `1)공격 스탯 확정 -> 2)스킬 만분율 배율 -> 3)방어 관통 및 방어 감쇄 -> 4)치명타 판정 -> 5)속성 상성 -> 6)PvE 레벨차 보정 -> 7)최소 피해 1 보장` 순서를 절대 바꾸지 않는다".into(),
                        "- [ ] FM-05 [P1] 적 표적 선정용 어그로 산식: `Aggro = 유효피해 * 위협배율 + 아군회복량 * 5000 / 10000 + 도발고정치` 기준으로 최고점 대상을 추격한다".into(),
                    ],
                    example: "방어 감쇄 표준식: `감쇄 후 피해 = 원피해 * 10000 / (10000 + 유효방어력 * 100)` (유효방어력 = `max(0, 적방어 - 관통고정) * (10000 - 관통만분율) / 10000`)".into(),
                },
                TemplateField {
                    key: "enemy_ai_patterns".into(),
                    heading: "3. 적 AI 17종 조건 -> 행동 패턴표 (아군 자율 묶음 금지 원칙 분리)".into(),
                    prompt_hint: "적 개체별 선공·사거리 전환·회복·호출·자폭·리더 동조 등 17종 조건->행동 갈래를 표로 정의하고 플레이어 조작 영역과 분리합니다.".into(),
                    autocomplete: vec![
                        "- [ ] AI-01 [P0] 적 AI는 17종 표준 패턴(근접 일반/강타/광역, 원거리 A[접근 시 근접 강타]/B[후퇴 사격], 장판, 동료회복, 아군버프, 구속디버프, 사슬링크, 자폭돌진, 리더동조, 동료호출, 은신기습, 방패수비, 거점수호, 도주보급) 조합으로 데이터 표에서 지정한다".into(),
                        "- [ ] AI-02 [P0] 플레이어 아군 유닛에는 적 전용 자율 폭주 묶음을 적용하지 않고 유저의 명시적 전술 명령과 지정 사거리 규칙만 수행한다".into(),
                    ],
                    example: "| 패턴 코드 | 패턴 갈래 | 발동 조건 (Condition) | 수행 행동 (Action) | 쿨타임/제한 |\n|---|---|---|---|---|\n| AI_01~03 | 근접 일반·강타·범위 | 사거리 내 표적 진입 / 반경 2셀 PC 2명+ | 기본 타격 / 전조 후 강타 / 전방 부채꼴 휘두르기 | 1.5초 ~ 6초 |\n| AI_04 | 원거리 딜러 A형 | 원거리 사격 중 적이 2.5m 이내 근접 | 즉시 고위력 근접 밀치기 타격으로 전환 | 5초 |\n| AI_05 | 원거리 딜러 B형 | 적이 3.5m 이내 접근 | 반대 방향 3셀 후퇴 이동 후 사격 재개 | 7초 |\n| AI_07~09 | 회복·버프·구속 | 반경 6셀 동료 HP 50% 이하 / 교전 개시 | 동료 회복 투여 / 공격속도 버프 / 이동속도 감쇄탄 | 12초 ~ 16초 |\n| AI_11~13 | 자폭·리더동조·호출 | HP 25% 이하 / 분대장 표적 갱신 / 3초 교전 지속 | 1.0초 점멸 후 자폭 / 분대장 표적 일제 사격 / 12셀 동료 호출 | 전투당 1~2회 |".into(),
                },
                TemplateField {
                    key: "boss_phase_transition".into(),
                    heading: "4. 보스 HP 구간별 페이즈 전환 및 전조(Telegraph) 규칙".into(),
                    prompt_hint: "보스의 체력 임계치(예: 70% / 35%), 전조 경고 시간, 패턴 페이지 전환과 해제 가능한 기믹 조건을 명시합니다.".into(),
                    autocomplete: vec![
                        "- [ ] AI-03 [P0] 모든 보스 광역기와 페이즈 전환기는 최소 1.0~1.5초의 시각·사운드 전조(Telegraph)를 먼저 출력한 뒤 판정을 실행한다".into(),
                        "- [ ] [미결] 보스 최종 페이즈(HP 35% 이하) 광폭화 시 방어력 상승 대신 공격 주기 단축으로 긴장감을 줄지 테스트 필요".into(),
                    ],
                    example: "| 보스 ID | 페이즈 | 진입 조건 | 전조 시간 | 핵심 추가 패턴 및 파훼법 |\n|---|---|---|---|---|\n| B001 | Phase 1 | 전투 시작 (100%~71%) | 1.0초 | 직선 돌진 + 기본 근접 2연격 (측면 회피 유도) |\n| B001 | Phase 2 | HP 70% 이하 돌파 | 1.2초 | 방어막 전개 + 하위 개체 2기 호출 (호출 개체 처치 시 방어막 해제) |\n| B001 | Phase 3 | HP 35% 이하 돌파 | 1.5초 | 외곽 오염 장판 활성화 + 중앙 안전 구역 교전 |".into(),
                },
            ],
        },
        // 05. ASSET
        SpecTemplate {
            id: "game-asset-pipeline".into(),
            code: "05".into(),
            file_prefix: "05_ASSET".into(),
            name: "05_ASSET_<게임제목>_v.0.0.01(초안)".into(),
            role: "테크니컬 아티스트 · 아트 디렉터".into(),
            summary: "투영법(직교 캐비닛 vs 도트 정수배), 팔레트, 파일명(`<이름>_<가로>x<세로>_<장수>f.png`), 자리 표(Manifest), 10종 검증 프롬프트를 관리합니다.".into(),
            target_tokens: "4,000 ~ 10,000 토큰".into(),
            fields: vec![
                TemplateField {
                    key: "asset_rules".into(),
                    heading: "1. 카메라 투영법 잠금 및 5층 재질·색상 팔레트 기준".into(),
                    prompt_hint: "정북-정남 직교 캐비닛 투영 또는 도트 정수배(2x/3x) 중 하나로 잠그고, 45도 회전 아이소메트릭 혼입을 금지합니다.".into(),
                    autocomplete: vec![
                        "- [ ] AS-01 [P0] 모든 건물·지형 벽면은 정방형 타일 격자에 평행한 직교 캐비닛 투영(또는 고정 정수배 픽셀 그리드)으로 통일하고 45도 다이아몬드 회전 에셋 혼입을 금지한다".into(),
                        "- [ ] AS-02 [P0] 배경 분리형 오브젝트는 네이티브 RGBA 알파 투명 배경과 사각 바닥 패드로 제작하며 그리드 선·텍스트 라벨·워터마크를 배제한다".into(),
                    ],
                    example: "표준 5층 재질 팔레트 예시:\n1. 지붕·상부 구조: 슬레이트 블루 (`#4A607A`)\n2. 외벽·조적조: 적벽돌 (`#8C3B2B`)\n3. 기계·프레임 본체: 무쇠 다크 아이언 (`#2A2D32`)\n4. 동력·배관 포인트: 앤티크 황동 & 구리 (`#B8893A`)\n5. 가동·전력 발광: 화구 호박색 (`#F27D24`) / 전류 청록색 (`#38BDF8`)".into(),
                },
                TemplateField {
                    key: "filename_manifest_rule".into(),
                    heading: "2. 파일 명명 규약 (<이름>_<가로>x<세로>_<장수>f.png) 및 자리 표(Manifest)".into(),
                    prompt_hint: "코드에 파일 경로를 하드코딩하지 않고 `asset_manifest.csv` 한 곳에서만 참조하며, 교체 시 구버전을 아카이브에 보존합니다.".into(),
                    autocomplete: vec![
                        "- [ ] AS-03 [P0] 모든 스프라이트 파일명은 소문자 스네이크 케이스 끝에 `_${가로}x${세로}.png`(애니메이션은 `_${가로}x${세로}_${장수}f.png`)를 붙인다".into(),
                        "- [ ] AS-04 [P0] 게임 코드와 마스터 DB는 파일명을 직접 적지 않고 `asset_manifest.csv`의 `asset_id`만 참조해 무중단 핫스왑을 보장한다".into(),
                        "- [ ] AS-06 [P1] 에셋 리뉴얼 시 기존 파일을 덮어써 지우지 않고 버전 보관 폴더로 이동한 뒤 전후 비교 시트를 남긴다".into(),
                    ],
                    example: "| asset_id | 파일명 규격 예시 | 타일 점유 | 프레임 수 | 용도 |\n|---|---|---|---|---|\n| AST_BLD_SMELTER | `brick_smelter_128x128_4f.png` | 2x2 타일 | 4f (가동 루프) | 기초 제련 시설 |\n| AST_ITM_GEAR | `brass_gear_icon_64x64_1f.png` | 1x1 아이콘 | 1f | 벨트 적재 및 인벤토리 표시 |".into(),
                },
                TemplateField {
                    key: "asset_sheets".into(),
                    heading: "3. 시각 일관성 검증용 10종 시트 목록 및 인게임 축소 QA".into(),
                    prompt_hint: "기초 시설, 지형·작업자, 16:9 HUD, 고급 공정, 배관, 화물 4x3, 전력·방재, 물류 벨트, 수송, 1열 실루엣 비교 시트를 점검합니다.".into(),
                    autocomplete: vec![
                        "- [ ] AS-09 [P0] 소형 아이콘 시트(4x3 그리드 12종)를 인게임 최소 줌(50%)으로 축소했을 때 색상과 외곽 실루엣만으로 1초 내 구분되는지 확인한다".into(),
                        "- [ ] AS-11 [P0] 직선·90도 곡선·T자 분기 타일(벨트·배관·선로·도로)을 연속 배치했을 때 경계선 어긋남이 0px인지 확인한다".into(),
                    ],
                    example: "좌측 하단 「타일 에셋 프롬프트 조합기」에서 1~10번 클린룸 구조 레시피를 선택해 프로젝트 세계관에 맞게 변형한 뒤 본문에 삽입합니다.".into(),
                },
            ],
        },
        // 06. DB
        SpecTemplate {
            id: "game-db-schema".into(),
            code: "06".into(),
            file_prefix: "06_DB".into(),
            name: "06_DB_<게임제목>_v.0.0.01(초안)".into(),
            role: "데이터/서버 아키텍트".into(),
            summary: "엑셀·CSV 첫 줄 컬럼명, 둘째 줄 설명, `메모_` 무시 규칙과 10종 마스터 테이블 및 사건 로그 번호(201~604)를 정의합니다.".into(),
            target_tokens: "4,500 ~ 8,500 토큰".into(),
            fields: vec![
                TemplateField {
                    key: "csv_conventions".into(),
                    heading: "1. 엑셀·CSV 2행 헤더 규약 · 메모_ 무시 규칙 · 외래키 무결성(TC-06)".into(),
                    prompt_hint: "1행 영문 필드명, 2행 한글 설명/타입, `메모_` 열 및 `//` 주석 행 파서 무시 규칙과 시작 시 외래키·줄번호 오류 보고 기준을 적습니다.".into(),
                    autocomplete: vec![
                        "- [ ] DB-01 [P0] 모든 마스터 표는 UTF-8 CSV로 내보내며 1행은 고정 영문 컬럼명, 2행은 한글 설명·자료형으로 두고 `메모_` 접두어 열과 `//` 시작 행은 파서가 자동 무시한다".into(),
                        "- [ ] DB-02 [P0] 게임 기동 시 10종 마스터 표 전체의 PK 중복·외래키(FK) 누락·숫자 범위 오류를 전수 검사(TC-06)해 파일명과 정확한 줄 번호를 즉시 출력한다".into(),
                        "- [ ] DB-03 [P0] 모든 표시 문자열은 테이블마다 흩어 적지 않고 `texts.csv`(`text_id`, `text_ko`, `text_en`, `speaker_id`) 외래키로 통합한다".into(),
                    ],
                    example: "CSV 헤더 표준 예시:\n1행(영문 키): `item_id,name_text_id,item_type,max_stack,메모_기획자노트,asset_id`\n2행(설명/형): `고유코드(PK),명칭참조(FK),분류열거값,최대중첩(i32),파서무시열,에셋참조(FK)`\n3행(데이터): `I001,T_ITM_001,MATERIAL,50,초반광석,AST_ITM_ORE`".into(),
                },
                TemplateField {
                    key: "master_10_tables".into(),
                    heading: "2. 10종 마스터 데이터 테이블 스키마 및 참조 관계".into(),
                    prompt_hint: "코드를 다시 빌드하지 않고 CSV 행 추가만으로 캐릭터·스킬·적·보스·무기·아이템·드랍·방사건·수식·텍스트가 작동하도록 정의합니다.".into(),
                    autocomplete: vec![
                        "- [ ] DB-04 [P0] 10종 마스터 테이블(`characters`, `skills`, `enemies`, `boss_phases`, `weapons`, `items`, `drops`, `room_scripts`, `formulas`, `texts`)의 PK 접두어와 FK 참조 대상을 고정한다".into(),
                        "- [ ] DB-05 [P1] 분류 열거값(등급·속성·타깃종류·패턴코드)은 임의 한글 문자열 대신 고정 대문자 코드표를 사용해 오타를 막는다".into(),
                    ],
                    example: "| 순번 | 파일명 | PK 형식 | 핵심 컬럼 및 외래키(FK) 연결 |\n|---|---|---|---|---|---|\n| 1 | `characters.csv` | `C001~` | 기본 스탯, 성장 공식(`formula_id`), 초기 스킬(`skill_id`), `asset_id` |\n| 2 | `skills.csv` | `S001~` | 계수(만분율), 쿨타임(ms), 사거리, 상태이상 코드, 이펙트 `asset_id` |\n| 3 | `enemies.csv` | `E001~` | 등급 배율, AI 패턴(`AI_01~17`), 드랍 묶음(`drop_group_id`) |\n| 4 | `boss_phases.csv` | `P001~` | 대상 `enemy_id`, 진입 HP 만분율, 전조 시간(ms), 전환 스킬 묶음 |\n| 5 | `weapons.csv` | `W001~` | 공격력, 관통치, 탄약 `item_id`, 소음/사거리 반경 |\n| 6 | `items.csv` | `I001~` | 분류 코드, 가방 격자 크기, 최대 중첩, 아이콘 `asset_id` |\n| 7 | `drops.csv` | `D001~` | `drop_group_id`, 보상 `item_id`, 가중치 확률(만분율), 최소·최대 수량 |\n| 8 | `room_scripts.csv` | `R001~` | 방/구역 사건 발동 조건 -> 수행 행동 -> 후속 활성화 줄 번호 |\n| 9 | `formulas.csv` | `F001~` | 시작값, 표준증가량, 지수, 상한/하한 클램프 |\n| 10 | `texts.csv` | `T_001~` | `text_ko`, `text_en`, 화자 ID, 출력 조건 |".into(),
                },
                TemplateField {
                    key: "telemetry_logs".into(),
                    heading: "3. 운영 · 밸런스 사건 로그 번호 체계 (201~604 · 개인정보 0바이트)".into(),
                    prompt_hint: "실명·IP·로컬 OS 경로를 일절 기록하지 않고 익명 세션 태그만으로 경제·전투·던전 병목을 추적하는 로그 번호표를 정의합니다.".into(),
                    autocomplete: vec![
                        "- [ ] LG-01 [P0] 사건 로그에는 사용자 실명, 이메일, IP, 운영체제 로컬 폴더 경로를 절대 기록하지 않고 임시 익명 `session_tag`만 남긴다".into(),
                        "- [ ] LG-02 [P0] 재화·아이템·스킬·캐릭터·전투·PvP·퀘스트·파티·구역 완주 로그를 200~600번대 고정 사건 번호로 표준화한다".into(),
                    ],
                    example: "| 로그 번호 | 로그명 | 기록 시점 | 핵심 필드 (익명 밸런스 전용) |\n|---|---|---|---|\n| 201 | `goodslog` | 재화·핵심 자원 획득/소비/정산 | `session_tag, tick, goods_code, delta, remain, reason_code` |\n| 202 | `itemlog` | 주요 장비·아이템 획득/제작/소멸 | `session_tag, tick, item_id, qty_delta, source_id` |\n| 301 | `skilllog` | 주요 스킬 발동 및 적중 집계 | `session_tag, skill_id, cast_count, hit_count, total_dmg` |\n| 305 | `charlog` | 캐릭터 단계 상승·사망·탈출 상태 변화 | `session_tag, char_id, level, state_code` |\n| 401 | `fightlog` | PvE 교전/보스전 시작·종료·소요 시간 | `session_tag, stage_id, duration_ms, result, wipe_cause` |\n| 403 | `pvplog` | 온라인 교전·탈출 정산 결과 | `session_tag, match_id, duration_ms, rank_or_exit, loot_score` |\n| 501 | `questlog` | 목표/연구 노드 해금 및 완료 | `session_tag, quest_or_tech_id, elapsed_sec` |\n| 602 | `partylog` | 분대/파티 편성 조합 기록 | `session_tag, slot_1..slot_n, synergy_tag` |\n| 604 | `dungeonlog` | 구역/세션 입장·층별 도달·완주 | `session_tag, zone_id, max_phase, clear_flag` |".into(),
                },
            ],
        },
    ]
}

pub fn find_template(id: &str) -> Option<SpecTemplate> {
    all_templates().into_iter().find(|t| t.id == id)
}
