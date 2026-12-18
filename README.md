# Forginator

웹과 스마트폰에서 패키지 양식에 맞춰 기획서를 적고, 서버에 연결된 Gemini·Claude 두뇌가 패키지 기준표로 검토한 수정안을 Git에 올리기 전 OX로 골라 반영하는 순정 Rust 기반 폐쇄형 기획서 저장소 및 원격 MCP 서버다.

게임 기획 패키지(`00_개요 · 01_개발PRD · 02_서버PRD · 03_역할PRD · 04_GDD · 05_ASSET · 06_DB` 7종)를 기본 탑재하고 있으며, 웹·앱 서비스 패키지와 일반 사업·프로젝트 패키지, 사용자 정의 `.json` 패키지를 교체하거나 추가해 모든 분야의 기획서 작성·기억검색·검토 MCP로 확장할 수 있다.

요구사항과 범위 경계는 [PRD.md](PRD.md), 회고록은 [retrospective.md](retrospective.md), Gemini·Claude CLI 및 격리 환경 등록 절차는 [docs/AWS_BRAIN_CLI_SETUP.md](docs/AWS_BRAIN_CLI_SETUP.md), 진입 장벽 해소 및 상용 확장 연구는 [docs/ROADMAP_RESEARCH.md](docs/ROADMAP_RESEARCH.md)에 정리되어 있다.

---

# 1. 배포 URL

- **운영 도메인 (AWS · Cloudflare 터널 연결):** `https://forgi.nators.app`
- **헬스체크 경로:** `https://forgi.nators.app/healthz` (`200 ok`)
- **원격 HTTP MCP 엔드포인트:** `https://forgi.nators.app/mcp` (서명된 `Bearer agw_...` 전용 연결 열쇠 인증)
- **로컬 및 자체 서버 실행 주소:** `http://localhost:3000` (외부 DB 없이 단일 바이너리로 즉시 기동)

---

# 2. APP 소개

### 해결하는 문제
1. 밖에서 스마트폰으로 기획서를 고치려 할 때 모바일 AI 앱에서는 로컬 `stdio` MCP 플러그인이 열리지 않는다.
2. 새 대화방을 열거나 다른 AI를 부르면 이전에 정해 둔 투영 각도, 파일 해상도 접미사(`_48x48.png`), 테이블 컬럼 규칙, 반려 사유를 잊고 문서를 덮어쓴다.
3. 공개 도메인이 연결된 개인 서버에 기획서를 둘 때 비인가 외부인이 경로나 API를 찔러 자료를 내려받지 못하도록 폐쇄형 잠금이 필요하다.

### 핵심 구조 7가지
- **00~06 표준 기획서 묶음 & 교체 가능한 도메인 기획 패키지 (`SpecPackage`):** 게임 기획 패키지(`00_개발자노트` · `01_개발PRD` · `02_서버PRD(TC/SV)` · `03_역할PRD` · `04_GDD(만분율 10000·적 AI 17종)` · `05_ASSET` · `06_DB(10종 CSV·로그 201~604)`), 웹·앱 서비스 패키지, 일반 사업·프로젝트 패키지를 즉시 전환할 수 있고, 사용자 `.json` 패키지에도 `00_개요`와 36진수 서식 코드(`CD`)가 자동 부여된다.
- **5줄 단위 자동 확장(+5칸) 기획서 작성방 & 마크다운 원문 ↔ 구문보기 스위치:** 작성방 대화창에 형식 없는 산문으로 기획 의도를 적으면 줄이 꽉 찰 때마다 5줄씩(`5 -> 10 -> 15...`) 아래로 확장되며, `00_개요` 선택 시 `00~06` 전체 초안을 일괄 작성하고 개별 문서 선택 시 해당 문서 집중 작성(초안 `v.0.0.01` 즉시 본문 채움, 후속 `v.0.0.02+` OX 결재 상정)과 `00` 버전표 자동 동기화를 수행한다. 본문 상단 스위치 하나로 `마크다운 원문`과 `구문보기 문서`(표·체크리스트·코드 블록 구조화 보기)를 즉시 오갈 수 있다.
- **36진수 기억 코드(`Y-ABCDNNNN`) 요청서 분리 보관 & 1~3차 기억검색 엔진:** 코드는 버전별로 분리 저장되는 독립 요청서(`0-ABCDNNNN_YYMMDD_요청서-<제목>_v.0.0.01.md`, `v.0.0.02.md`...)에만 부여된다(`Y`=2026년 기점 36년치, `AB`=최대 1,296개 프로젝트, `CD`=문서 서식 코드, `NNNN`=일련번호). 대화 기록이 소실되어도 순정 Rust 1~3차 키워드 선별 엔진(3줄 윈도우 IDF + 문서 TF-IDF + 희귀어 + 절 분해 RRF, 약 1만 토큰 예산)이 요청서와 그 요청서가 변경시킨 기획서 구역을 한 묶음으로 복원한다.
- **폐쇄형 오너·팀원 최소권한 분리:** 기본 데모 계정을 두지 않으며 설치 후 첫 오너 등록 즉시 외부 임의 가입(`/api/auth/signup`)이 `403`으로 잠긴다. 오너가 초대한 팀원은 기획서 작업·AI 검토·본인용 `전용 MCP 열쇠 발급`만 쓸 수 있고, API 키 금고 화면·일괄 차단·침입 로그는 팀원 화면에 아예 노출되지 않으며 우회 호출 시 `403`과 함께 금고가 즉시 자동 잠금된다.
- **백엔드 디스크 0바이트 · Supabase 원격 암호화 금고 & JIT 즉시 소거:** 오너가 웹에서 등록한 Gemini·Claude API 키는 서버 서명 키로 암호화(`bvk_`)되어 외부 격리 금고(`forginator_key_vault`)로 직송되며 백엔드 디스크(`DATA_DIR`)에는 남지 않는다. 화면에도 키 힌트 없이 **`등록 / 미등록 / 확인불가`**만 표시되며, 검토 호출 순간에만 메모리에 복호화한 뒤 0초 즉시 덮어써 소거(`Zeroize`)하고 30분 무활동 시 세션 캐시까지 비활성 대기로 내려간다.
- **2단계 차등 침입 방어 · IP 추적 로그 · 1클릭 긴급 API 파기:** `/.env`, `/data`, `/.aws`, 비인증 `/export` 등 탈취 탐색이 포착되면 1단계로 공격자 IP를 자동 차단(`403`)하고 백엔드 RAM을 즉시 비운 채 별도 보안 로그에 IP·국가·경로를 기록한다. 권한 우회나 다중 IP 집중 공격 시에는 2단계 전면 금고 폐쇄(`Lockdown`)가 발동되며, 오너는 로그를 확인하고 1클릭으로 기존 API 키 영구 파기 및 모든 MCP 열쇠 차단을 실행할 수 있다.
- **Gemini 4 · Claude 5.5/Fable 3단 두뇌 선택기 (CLI & API 실시간 모델 동기화):**
  - **대분류:** `Gemini` (AGY · Gemini CLI · API) 또는 `Claude` (Claude CLI · API)
  - **중분류:** 최신 세대 세부 모델 (`Gemini 4 Carbon / Neon / Argon / Hydrogen` · `Gemini Helium` · `Gemini 3.5 Flash` 및 `Claude Fable 5.2 / Opus 5.5 / Sonnet 5.5 / Haiku 5.5 / OpusPlan`, 서버 API 키 등록 시 실시간 신규 모델 자동 병합)
  - **소분류:** 추론 강도 (`Low / Middle / High / Extreme(XHigh · ultrathink)` 및 Claude `Max`)
- **패키지 통합 MCP 엔진 (15종 일괄 구동) & Git 직행 금지 OX 검토:** 문서·양식·충돌 검사·OX 결재·1~3차 요청서 기억검색 등 15종 내부 MCP 도구를 개별 JSON-RPC로 조작할 필요 없이 `게임 기획서 엔진 (15종 모두 실행)`, `웹 · 앱 서비스 기획서 엔진 (15종 모두 실행)` 등 패키지 단위로 묶어 한 번에 적용(`적용됨 (연결됨)`)한다. AI 수정안은 `O 승인`한 항목만 원문에 반영되고 `X 반려` 메모는 재제안 금지 기준으로 전달된다.
- **스마트폰 좁은 화면(360~390px) 최적화:** 모바일에서는 긴 좌측 사이드바 대신 상단 압축 문서 선택 바와 하단 고정 4탭 바, `16px` 입력(자동 줌 방지), `50:50` 엄지 승인·반려 버튼으로 전환된다.

---

# 3. APP 사용 방법

### 로컬 또는 개인 서버에서 바로 실행하기

필요한 도구: Rust (`cargo`, `wasm32-unknown-unknown` 타깃)

```bash
rustup target add wasm32-unknown-unknown
cargo build --release -p spec-wasm --target wasm32-unknown-unknown
cargo run --release -p spec-server
```

브라우저에서 `http://localhost:3000`을 열고 첫 오너 이메일과 비밀번호(8자 이상)를 등록하면 즉시 외부 가입이 잠긴 본인 전용 저장소가 열린다.

이 저장소는 공개 오픈소스 설계도 형태로 제공되어 코드 안에 어떤 개인 AWS 계정·서버 비밀키도 들어 있지 않으므로, **누구나 저장소를 복제해 본인의 개인 AWS(EC2·Lightsail), 무료 호스팅(Render `render.yaml` 원클릭 · Railway · Fly.io), 사내 서버 또는 로컬 PC와 본인 Supabase 금고([docs/SUPABASE_VAULT_SCHEMA.sql](docs/SUPABASE_VAULT_SCHEMA.sql))에 등록해 독립된 개인 폐쇄형 기획서 MCP로 운영**할 수 있다. Render 무료 플랜에서는 루트 [render.yaml](render.yaml) 블루프린트로 연결하면 `RENDER_EXTERNAL_URL`과 서명 열쇠가 자동 주입되어 별도 도메인 설정 없이 바로 작동한다. 상세 서버 등록 절차는 [docs/AWS_BRAIN_CLI_SETUP.md](docs/AWS_BRAIN_CLI_SETUP.md)를 따른다.

### 단계별 작동 화면

#### ① 폐쇄형 로그인 · 초기 오너 등록 화면
첫 오너 등록 후 외부 가입이 자동 차단되며, 인증 쿠키(`HttpOnly; SameSite=Strict`) 없이는 어떤 기획 문서나 패키지 데이터도 내려받을 수 없다.

![로그인 및 폐쇄형 인증 화면](screenshots/forgi-1-login.png)

#### ② 패키지 선택 기반 기획서 작성 & 타일 에셋 프롬프트 조합
게임·웹 서비스·일반 사업 패키지를 바꾸거나 새 `.json` 패키지를 추가해 초안을 작성한다. 타이핑할 때마다 순정 Rust WASM이 실시간 토큰 분량을 계산한다.

![패키지 기반 기획서 작성 화면](screenshots/forgi-2-authoring.png)

#### ③ 내 기획 문서 · 검토/미결 체크리스트 관리
저장하거나 불러온 `.md` 문서에서 요구사항 코드(`LP-01`, `SV-01`, `UX-01` 등)와 미결 질문이 자동 분류되며 항목별 메모를 남길 수 있다.

![문서 및 체크리스트 화면](screenshots/forgi-3-checklist.png)

#### ④ Gemini · Claude 3단 두뇌 선택 & OX 수정안 검토
대분류(`Gemini` / `Claude`), 중분류(세부 모델), 소분류(`Low ~ Max`)를 골라 서버 격리 두뇌 또는 내 PC 워커로 검토를 실행하고 항목마다 `O 승인` / `X 반려`를 결정한다.

![3단 두뇌 선택 및 OX 수정안 검토 화면](screenshots/forgi-4-ox-desk.png)

#### ⑤ 통합 MCP 엔진 · 실시간 API 키 교체 · 인증 팀원 관리 및 모바일 화면
기획서 패키지별 통합 MCP 엔진(`15종 모두 실행 · 적용됨 (연결됨)`) 전환, 버전 업데이트 없는 서버 두뇌 API 키 암호화 저장·연결 해제·삭제, 전용 MCP 열쇠 세대별 일괄 차단, 인증 팀원 계정 추가·해제를 한 화면에서 다루며 스마트폰 375px 화면에서도 한 손 조작이 가능하다.

![통합 MCP 엔진 · 암호화 API 키 · 팀원 관리 화면](screenshots/forgi-5-mcp-console.png)

![스마트폰 375px 모바일 반응형 화면](screenshots/forgi-6-mobile.png)

---

# 4. github 폴더 구조

```text
Forginator/
├── Cargo.toml                     # 순정 Rust 워크스페이스 정의
├── Dockerfile                     # 멀티스테이지 컨테이너 빌드 (AWS · Render · Fly · 로컬 공용)
├── render.yaml                    # Render 무료 플랜(Free Tier) 원클릭 배포 블루프린트
├── .env.example                   # 서버 외부 격리 환경파일 템플릿 (.env 는 Git 제외)
├── PRD.md                         # 제품 요구사항 정의서 및 검증 기록
├── README.md                      # 서비스 소개, 실행법, 화면 시연, 구조 안내
├── retrospective.md               # 프로젝트 회고록
├── CLAUDE.md                      # 에이전트 공통 작업 및 보안 규약
├── crates/
│   ├── spec-core/                 # 범용 기획 패키지(SpecPackage), 기준표 패킷, 파서, 양식·에셋 레시피
│   ├── spec-wasm/                 # 브라우저 실시간 토큰·구역 분석 순정 Rust WASM 모듈
│   └── spec-server/               # Axum 서버, 경로 차단 가드, Gemini/Claude CLI·API 두뇌, /mcp
├── docs/
│   ├── AWS_BRAIN_CLI_SETUP.md     # 개인 AWS · 원격 격리 금고 및 Gemini · Claude CLI/API 등록 절차
│   ├── SUPABASE_VAULT_SCHEMA.sql  # 백엔드 디스크 무저장용 Supabase 암호화 금고 테이블 스키마
│   ├── ROADMAP_RESEARCH.md        # 진입 장벽 해소·상용 확장 4대 대안 및 6대 기술 고도화 연구
│   ├── AWS_DEPLOY_FORGI.md        # forgi.nators.app 배포 인계 안내
│   ├── ORTHOGONAL_ASSET_RECIPES.md# 직교 타일 에셋 10종 구조 프롬프트 규격
│   └── 1_PRD.md ~ 4_FINAL_CHECKLIST.md
├── prd-checklist/                 # 검증용 샘플 기획 체크리스트 데이터
└── screenshots/                   # 데스크톱 및 모바일 실구동 화면 캡처 6종
```
