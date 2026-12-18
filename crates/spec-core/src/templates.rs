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
    pub name: String,
    pub role: String,
    pub summary: String,
    pub target_tokens: String,
    pub fields: Vec<TemplateField>,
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

pub fn victorian_factorio_presets() -> Vec<AssetPreset> {
    orthogonal_tile_presets()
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
            tile_rule: "2주차 전력(반경 8셀) 및 매연 정화 시스템 직결 에셋 5종".into(),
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

pub fn all_templates() -> Vec<SpecTemplate> {
    vec![
        SpecTemplate {
            id: "game-pd-prd".into(),
            name: "01. 게임 PD 마스터 PRD".into(),
            role: "게임 PD · 리드 기획".into(),
            summary: "프로젝트의 문제 정의, 코어 루프, 시대/단계 범위(In/Out Scope), KPI와 승인 기준을 한 문서로 고정합니다.".into(),
            target_tokens: "4,000 ~ 7,000 토큰".into(),
            fields: vec![
                TemplateField {
                    key: "why_concept".into(),
                    heading: "기획 의도와 한 줄 컨셉".into(),
                    prompt_hint: "모호한 형용사('재미있는', '혁신적인') 대신 타깃 유저가 얻는 핵심 경험과 레퍼런스 대비 차별점을 수치와 구조로 적습니다.".into(),
                    autocomplete: vec![
                        "타깃 유저가 1회 세션(15~25분) 안에 생산 병목을 눈으로 찾고 배치를 고쳐 처리량이 즉시 뛰는 쾌감을 얻는다.".into(),
                        "런칭 빌드는 3단계 시대(1시대 증기 -> 2시대 철도·전기 -> 3시대 화학·대량생산)와 25개 테크 노드로 고정한다.".into(),
                        "오프라인 싱글(가 단계) 완결 후 서버 권위 온라인 PvP 탈출전(나 단계)을 순차 개방한다.".into(),
                    ],
                    example: "프로젝트 유형: 직교 타일 공장 자동화 시뮬레이션 (클린룸 구조 예시)\n- 한 줄 컨셉: 정방형 격자 위에서 채집·제련·물류 라인을 설계하고 환경 부하를 정화 설비로 제어하는 2D 직교 캐비닛 투영 건설 시뮬레이션\n- 출시 경계: 코어 3단계 기술 티어(기초 동력 -> 광역 전력·철도 -> 정밀 화학·정화) 완결, 후속 대형 티어는 확장팩으로 분리".into(),
                },
                TemplateField {
                    key: "core_loop".into(),
                    heading: "단기 · 중기 · 장기 코어 루프".into(),
                    prompt_hint: "단기(1회 가동), 중기(세션/시대 전환), 장기(테크트리/엔드게임) 흐름을 입력 -> 변환 -> 보상 수식으로 적습니다.".into(),
                    autocomplete: vec![
                        "- [ ] LP-01 [P0] 1시대 4단계 생산 체인: 철광석(2)+석탄(1) -> 제련소(6초) -> 철괴(1) -> 톱니/나사 -> 증기기".into(),
                        "- [ ] LP-02 [P0] 2시대 전력 보너스: 석탄 0.5/초 소모, 송전탑 반경 8셀 내 시설 처리속도 +25%".into(),
                        "- [ ] LP-03 [P1] 매연 오염 3단계: 안전(0~59%) / 경고(60~84%) / 위험(85% 이상 시 처리속도 -20%)".into(),
                    ],
                    example: "- 단기 루프(3분): 광맥 탐색 -> 광산·벨트 연결 -> 제련소 화구 점화 -> 첫 철괴·황동기어 적재 확인\n- 중기 루프(1시간): 수동 운반 병목 발생 -> 3색 인서터와 T자 분배기 배치 -> 연구 플라스크 생산으로 다음 테크 해금\n- 장기 루프(D1 730 RP / D7 2,620 RP / D30 10,900 RP): 증기 -> 철도·전력망 -> 생석회 재활용·공기정화 돔 완성".into(),
                },
                TemplateField {
                    key: "scope_moscow".into(),
                    heading: "범위 경계 (Must / Won't) 및 미결 사항".into(),
                    prompt_hint: "이번 마일스톤에 반드시 들어갈 Must 요구사항과 스코프 크립을 막기 위해 의도적으로 자른 Won't 항목을 분리합니다.".into(),
                    autocomplete: vec![
                        "- [ ] SC-01 [P0] 5대 기초 시설(벌목장·광산·제련소·기계공방·조립동) 건설 및 벨트 물류 동기화".into(),
                        "- [ ] [미결] 광맥 1개당 자원 매장량 상한을 8,000 유닛으로 둘지 12,000 유닛으로 둘지 밸런스 시뮬레이션 필요".into(),
                        "- [ ] [미결] 공방 하위 호환 부품인 정밀나사를 2시대 초반 노드에 둘지 1시대 말에 열지 결정".into(),
                    ],
                    example: "In-Scope (Must): 직교 그리드 타일 배치, 5대 기초 생산시설, 단방향/곡선 벨트와 인서터 3종, 오염도 게이지\nOut-of-Scope (Won't): 45도 회전 카메라, 멀티플레이 협동 건설, 해상 무역선 전투, 자유 곡선 철도".into(),
                },
            ],
        },
        SpecTemplate {
            id: "gdd-combat-ai".into(),
            name: "02. GDD 시스템 · 전투 공식 · 적 AI 패턴".into(),
            role: "시스템 기획 · 밸런스 기획".into(),
            summary: "능력치 성장 수식, 명중·피해 연산 순서, 적 AI의 17종 조건->행동 패턴과 보스 페이즈 전환 규칙을 명세합니다.".into(),
            target_tokens: "5,000 ~ 9,000 토큰".into(),
            fields: vec![
                TemplateField {
                    key: "formula_rules".into(),
                    heading: "능력치 곡선 및 피해 계산 순서".into(),
                    prompt_hint: "덧셈·곱셈 보정이 적용되는 연산 우선순위를 고정하고, 레벨/단계별 성장 수식을 명시합니다.".into(),
                    autocomplete: vec![
                        "- [ ] FM-01 [P0] 성장 공식: `최종값 = 시작값 + 표준값 * (단계 ^ 지수)` (등급 배율과 난이도 배율은 마지막에 곱연산)".into(),
                        "- [ ] FM-02 [P0] 피해 연산 순서: 기본 공격력 -> 장비 합연산 -> 버프 곱연산 -> 방어 감쇄 -> 치명타 판정 -> 최소 피해 1 보장".into(),
                        "- [ ] FM-03 [P1] 결정론적 틱 시뮬레이션: 동일 시드와 동일 입력 스트림이면 클라이언트와 서버가 100% 같은 판정값을 낸다".into(),
                    ],
                    example: "| 번호 | 공식 이름 | 수식 | 적용 대상 |\n|---|---|---|---|\n| F001 | 분대원 체력 곡선 | `120 + 18 * (단계 ^ 1.15)` | C001~C006 기본 분대원 |\n| F002 | 감염체 위협 곡선 | `80 + 24 * (감염단계 ^ 1.35) * 등급배율` | E001~E040 감염체 및 보스 |".into(),
                },
                TemplateField {
                    key: "enemy_ai_patterns".into(),
                    heading: "적 AI 조건 -> 행동 패턴 (아군 자율 묶음 금지 원칙 구분)".into(),
                    prompt_hint: "적 개체별 선공 조건, 사거리 전환, 동료 호출/회복 링크 규칙을 표로 정의합니다.".into(),
                    autocomplete: vec![
                        "- [ ] AI-01 [P0] 원거리 딜러 A형: 원거리 사격 유지 중 적이 근접 반경 2.5m 안으로 진입하면 즉시 강한 근접 타격으로 전환".into(),
                        "- [ ] AI-02 [P0] 동료 호출형: HP 40% 이하 상태가 3초 지속되면 반경 12타일 내 비전투 동료에게 타깃 좌표를 전파".into(),
                        "- [ ] AI-03 [P0] 보스 페이즈 표: HP 70% / 35% 돌파 시 1.2초 전조 경고 후 하위 개체 소환 쪽(Page)으로 전이".into(),
                    ],
                    example: "| 패턴 갈래 | 조건 | 행동 | 적용 적 개체 |\n|---|---|---|---|\n| 근접 범위 딜러형 | 반경 2타일 내 PC 2명 이상 | 전방 광역 물리 휘두르기 | 누더기 감염체 |\n| 리더 동조형 | 링크된 분대장이 표적 지정 | 동일 표적 집중 사격 | 적 분대원 |\n| 동료 회복형 | 반경 6타일 내 동료 HP 50% 이하 | 회복 키트 투여(쿨타임 14초) | 적 의무병 |".into(),
                },
            ],
        },
        SpecTemplate {
            id: "game-db-schema".into(),
            name: "03. 게임 데이터 표(DB) 정의서 (10종 CSV + 로그)".into(),
            role: "데이터/서버 아키텍트".into(),
            summary: "엑셀·CSV 첫 줄 컬럼명, 둘째 줄 설명, `메모_` 무시 규칙과 10종 마스터 테이블 및 사건 로그 번호(201~403)를 정의합니다.".into(),
            target_tokens: "4,500 ~ 8,500 토큰".into(),
            fields: vec![
                TemplateField {
                    key: "csv_conventions".into(),
                    heading: "CSV 파일 공통 규약 및 외래키 무결성".into(),
                    prompt_hint: "코드를 고치지 않고 CSV 한 줄만 추가해도 캐릭터·무기·아이템·사건이 게임에 등록되는지 검증 기준을 적습니다.".into(),
                    autocomplete: vec![
                        "- [ ] DB-01 [P0] 모든 마스터 표는 UTF-8 CSV이며 1행 영문/고정 컬럼명, 2행 한글 설명, `메모_` 접두어 열은 파서가 무시한다".into(),
                        "- [ ] DB-02 [P0] 글 표(`text_table.csv`)는 `text_id`, `text_en`(기본), `text_ko`(한국어), `speaker_id`, `trigger_cond` 열을 모두 가진다".into(),
                        "- [ ] DB-03 [P0] 에셋 참조 열은 파일명을 직접 흩어 적지 않고 `asset_manifest.csv`의 `asset_id`를 외래키로 가리킨다".into(),
                    ],
                    example: "10대 표준 테이블 구성:\n1. `characters.csv` (C001 캡틴 마르코 ~ C006 태산)\n2. `skills.csv` (S001~ 액티브 스킬·쿨타임·FX)\n3. `enemies.csv` (E001~ 세력·감염단계·드랍묶음)\n4. `boss_phases.csv` (P001~ 전이조건·전조시간)\n5. `weapons.csv` (W001~ 탄약참조·관통·소음반경)\n6. `items.csv` (I001~ 가방격자크기·최대중첩)\n7. `drops.csv` (D010~ 가중치 확률)\n8. `room_scripts.csv` (방 사건 조건->행동->켤 줄)\n9. `formulas.csv` (F001~ 성장 곡선)\n10. `texts.csv` (T_ 다국어 대사·명칭 통합)".into(),
                },
                TemplateField {
                    key: "telemetry_logs".into(),
                    heading: "운영·밸런스 검증용 사건 로그 체계".into(),
                    prompt_hint: "개인정보(IP·실명·OS 로컬 경로)를 수집하지 않고 밸런스 병목만 추적하는 사건 코드표를 적습니다.".into(),
                    autocomplete: vec![
                        "- [ ] LG-01 [P0] 로컬 사용자 폴더 경로나 계정 식별자는 로그에 절대 남기지 않고 임의 익명 세션 태그만 기록한다".into(),
                        "- [ ] LG-02 [P1] 핵심 밸런스 로그 4종: `201 goodslog`(물자 유출입), `305 charlog`(분대원 상태), `401 fightlog`(출격 결과), `403 pvplog`(교전/탈출 정산)".into(),
                    ],
                    example: "| 코드 | 영문명 | 기록 시점 | 필수 필드 |\n|---|---|---|---|\n| 201 | goodslog | 자원 획득·소비·추출 정산 시 | session_tag, tick, item_id, delta, remain |\n| 401 | fightlog | 작전 시작·쓰러짐·기사회생·귀환·실패 시 | session_tag, zone_id, duration_sec, outcome |".into(),
                },
            ],
        },
        SpecTemplate {
            id: "server-tech-prd".into(),
            name: "04. 서버 · 기술 PRD (순정 Rust 권위 서버 & 세이브)".into(),
            role: "백엔드 · 엔진 리드".into(),
            summary: "클라이언트 헤드리스 시뮬레이션 분리(TC)와 온라인 서버 권위 판정·시야 필터링·데이터 지문 대조(SV)를 정의합니다.".into(),
            target_tokens: "4,000 ~ 8,000 토큰".into(),
            fields: vec![
                TemplateField {
                    key: "tech_client".into(),
                    heading: "클라이언트 기술 요구사항 (TC)".into(),
                    prompt_hint: "렌더러와 분리된 순정 Rust 코어 로직, 원자적 저장(체크섬), 데이터 팩 지문(Fingerprint)을 명시합니다.".into(),
                    autocomplete: vec![
                        "- [ ] TC-02 [P0] 세이브 파일은 임시 파일에 먼저 기록한 뒤 체크섬 검증 후 원자적 교체(Atomic Swap)하며 강제 종료 20회에도 손상 0건이어야 한다".into(),
                        "- [ ] TC-08 [P0] 마스터 데이터 CSV 묶음의 SHA-256 지문을 시작 시 계산해 버전 불일치 클라이언트의 온라인 매칭을 차단한다".into(),
                        "- [ ] TC-09 [P0] 전투·물류 코어 시뮬레이션은 엔진 화면 의존성 없는 순정 Rust 크레이트로 분리해 서버와 동일 코드를 공유한다".into(),
                    ],
                    example: "검증 기준: `cargo test --workspace` 경고 0건, 세이브/로드 100회 반복 및 강제 종료 복구 시험 통과, 외부 경로 노출 0건".into(),
                },
                TemplateField {
                    key: "server_authority".into(),
                    heading: "온라인 권위 서버 및 시야 보안 (SV)".into(),
                    prompt_hint: "클라이언트는 입력만 보내고 판정과 시야 밖 좌표 마스킹은 서버만 수행하도록 못 박습니다.".into(),
                    autocomplete: vec![
                        "- [ ] SV-01 [P0] 명중·피해·재고 증감·정원 마감 판정은 서버 단일 권위로만 계산하며 클라이언트의 결과 통보는 무시한다".into(),
                        "- [ ] SV-02 [P0] 전장의 안개(LOS) 바깥에 있는 상대 좌표는 패킷 직렬화 단계에서 제거해 월핵을 원천 차단한다".into(),
                        "- [ ] SV-04 [P0] 구역마다 한 시계 모델: 플레이어가 진입한 활성 구역만 틱 루프를 가동해 서버 비용을 아낀다".into(),
                    ],
                    example: "매치 상태 전이: `대기 -> 준비(데이터 지문 TC-08 대조) -> 진행(150ms 지연 보정) -> 정산(최후 1인 또는 안전 거점 탈출) -> 닫힘`".into(),
                },
            ],
        },
        SpecTemplate {
            id: "game-asset-pipeline".into(),
            name: "05. 게임 에셋 파이프라인 & 직교 타일 프롬프트 10종".into(),
            role: "테크니컬 아티스트 · 아트 디렉터".into(),
            summary: "투영법(직교 캐비닛 vs 도트 정수배), 팔레트, 파일명(`<이름>_<가로>x<세로>_<장수>f.png`), 자리 표(Manifest), 10종 검증 프롬프트를 관리합니다.".into(),
            target_tokens: "4,000 ~ 10,000 토큰".into(),
            fields: vec![
                TemplateField {
                    key: "asset_rules".into(),
                    heading: "아트 바이블 5원칙 및 파일 명명·핫스왑 규격".into(),
                    prompt_hint: "45도 회전 아이소메트릭 혼입 금지, RGBA 알파 투명 배경, 낱장 해상도 접미사 규칙을 체크리스트로 고정합니다.".into(),
                    autocomplete: vec![
                        "- [ ] AS-01 [P0] 모든 건물 벽면은 정북-정남/정동-정서 사각 타일 격자에 평행한 직교 캐비닛 투영으로 통일하고 45도 다이아몬드 회전을 금지한다".into(),
                        "- [ ] AS-02 [P0] 파일명은 소문자 스네이크 케이스 끝에 `_${가로}x${세로}.png`(다중 프레임은 `_${장수}f.png`)를 붙이고 `asset_manifest.csv` 한 곳에서 관리한다".into(),
                        "- [ ] AS-06 [P1] 에셋 교체 시 옛 파일을 삭제하지 않고 버전 폴더에 보존하며 전후 비교 시트를 남긴다".into(),
                    ],
                    example: "핵심 팔레트 5색:\n1. 풍화된 슬레이트 블루 골함석 지붕 (`#4A607A`)\n2. 적벽돌 조적조 (`#8C3B2B`)\n3. 무쇠 기계 본체 (`#2A2D32`)\n4. 앤티크 황동 기어와 구리 배관 (`#B8893A`)\n5. 용광로 호박색 화구 잔불 (`#F27D24`) + 송전탑 청록 전류 파동 (`#38BDF8`)".into(),
                },
                TemplateField {
                    key: "asset_sheets".into(),
                    heading: "시트별 생성 목록 및 QA 검수 항목".into(),
                    prompt_hint: "아래 직교 타일 10종 예시에서 프롬프트를 불러오거나 프로젝트에 맞게 변형해 시트 단위로 점검합니다.".into(),
                    autocomplete: vec![
                        "- [ ] AS-09 [P0] 시트 01·10 기초 생산시설 5종(벌목장·광산·제련소·기계공방·조립동) RGBA 배경 분리 및 사각 석재 패드 정렬 확인".into(),
                        "- [ ] AS-10 [P0] 시트 06 벨트 화물 12종(4x3 그리드)을 인게임 최소 줌(50%)으로 축소해도 철광석·구리광석·석탄·3색 플라스크가 즉시 구분되는지 확인".into(),
                        "- [ ] AS-11 [P1] 시트 08 컨베이어 직선·90도 곡선·T자 분배기·지하터널 입출구를 연속 타일로 이어 붙였을 때 이음매 어긋남이 0px인지 확인".into(),
                    ],
                    example: "하단 「타일 에셋 프롬프트 조합기」에서 1~10번 항목(기초 건물 / 작업자·지형 / 16:9 인게임 HUD / 화학·연구소 / 석유·배관 / 화물 4x3 / 전력·방재 / 벨트·인서터 / 철도·기관차 / 1열 실루엣 비교)을 고르면 영문 프롬프트가 본문에 들어갑니다.".into(),
                },
            ],
        },
        SpecTemplate {
            id: "role-agent-prd".into(),
            name: "06. 직군 역할 에이전트 PRD (결재 · 에스컬레이션 규격)".into(),
            role: "총괄 아키텍트 · AI 오케스트레이터".into(),
            summary: "게임 PD·시스템·밸런스·서버·아트 에이전트 각각의 권한(MAY), 사전 결재 필수(MUST ASK), 멈춤 조건을 정의합니다.".into(),
            target_tokens: "3,500 ~ 6,500 토큰".into(),
            fields: vec![
                TemplateField {
                    key: "authority_boundary".into(),
                    heading: "책임 범위 (MUST) · 단독 권한 (MAY) · 사전 결재 (MUST ASK)".into(),
                    prompt_hint: "AI 에이전트가 임의로 넘어가면 안 되는 승인 단계를 `WHEN <상황> THE ROLE SHALL <멈추고 OX 수정안 등록>` 형식으로 적습니다.".into(),
                    autocomplete: vec![
                        "- [ ] RL-01 [P0] 모든 규범 문장은 MUST / MUST NOT / SHOULD / MAY로 적고 근거 옆에 `[Observed]` `[Inferred]` `[Assumed]` 태그를 붙인다".into(),
                        "- [ ] RL-02 [P0] 타 직군 마스터 테이블 컬럼을 변경하거나 스코프를 늘리는 수정은 Git에 직접 커밋하지 않고 반드시 웹 OX 검토 화면에 수정안으로 먼저 올린다(MUST ASK)".into(),
                        "- [ ] RL-03 [P0] 필수 입력값이 비어 있으면 추측해 메우지 않고 `[NEEDS INPUT: 구체적 질문]`으로 표기해 미결 구역으로 올린다".into(),
                    ],
                    example: "- 단독 결정 가능(MAY): 오탈자 교정, 동일 수식 내 예시 표 추가, 문서 간 번호 불일치(`MM-xx`) 검출 리포트 생성\n- 승인 필수(MUST ASK): 코어 루프 단계 증감, DB CSV 컬럼 추가/삭제, 에셋 기본 타일 해상도 변경, Git 브랜치 반영".into(),
                },
            ],
        },
    ]
}

pub fn find_template(id: &str) -> Option<SpecTemplate> {
    all_templates().into_iter().find(|t| t.id == id)
}
