# Forginator

모바일과 웹 어디서나 게임 기획서(PRD · GDD · 마스터 데이터 표 · 에셋 프롬프트)를 양식대로 집필하고, 맥락 기억이 없는 AI라도 온톨로지 규칙으로 검토해 올린 보완안을 Git 커밋 전에 OX로 결재하는 순정 Rust 웹 공방이다.

요구사항과 스코프 경계는 [PRD.md](PRD.md), 회고록은 [retrospective.md](retrospective.md), 상세 기술 명세는 [docs/2_TECH_SPEC.md](docs/2_TECH_SPEC.md)에 정리되어 있다.

---

# 1. 배포 URL

- **운영 도메인 (AWS 컨테이너 연결용):** `https://forgi.nators.app`
- **헬스체크 경로:** `https://forgi.nators.app/healthz` (`200 ok`)
- **원격 HTTP MCP 엔드포인트:** `https://forgi.nators.app/mcp` (서명된 `Bearer agw_...` 전용 터널 토큰 인증)
- **로컬 즉시 실행 주소:** `http://localhost:3000` (외부 DB 없이 단일 바이너리로 즉시 기동)

---

# 2. APP 소개

### 왜 만들었나
1. 밖에서 스마트폰으로 기획 아이디어가 떠올랐을 때 모바일 클로드·제미나이 앱에서는 로컬 `stdio` MCP 플러그인이 열리지 않는다.
2. 새 대화방을 열거나 다른 에이전트를 부르면 기존에 정해 둔 투영법, 해상도 접미사(`_48x48.png`), CSV 컬럼 규칙을 잊고 기획서를 제멋대로 고친다.
3. AI가 수정한 내용을 곧바로 Git 저장소에 밀어 넣으면 여러 문서(`PRD`, `GDD`, `DB 정의서`, `서버 PRD`, `ASSET`) 사이의 정합성이 깨진다.

### 핵심 구조 4가지
- **순정 Rust 단일 바이너리 (`Axum` + `Rust WASM`):** 백엔드 서버, 원격 `/mcp` 커넥터, 로컬 PC CLI 워커, 브라우저 실시간 토큰 분석(`wasm32-unknown-unknown`)까지 단일 Rust 코드베이스로 묶어 가볍고 빠르게 돈다.
- **사용자별 물리 격리 볼트 & 원자적 저장:** 무료 클라우드 DB의 용량 한도와 미사용 일시정지 문제를 없애기 위해 문서를 서버 볼륨(`DATA_DIR`)의 계정별 격리 파일에 SHA-256 체크섬 검증 후 원자적 교체로 저장한다. 인증은 600,000회 PBKDF2-HMAC-SHA256 자체 보안 인증을 기본 제공하며, 필요 시 Supabase Auth를 계정 신원 확인 방패로만 선택 연결할 수 있다.
- **무맥락 온톨로지 두뇌 패킷 (`입력 -> 규칙 -> 출력`) & 3중 하이브리드 실행:** 이전 대화를 모르는 어떤 AI라도 동일한 기준으로 불일치(`MM-xx`)와 누락을 잡도록 엔티티 관계 그래프와 출력 계약을 한 패킷으로 묶는다. ① 집 PC가 켜져 있으면 `forginator local-worker`가 아웃바운드 폴링으로 로컬 CLI를 호출하고, ② 밖에서는 AWS 서버 메모리 환경변수 API 키(클라이언트 노출 0바이트)로 즉시 돌며, ③ 키가 없어도 내장 순정 Rust 온톨로지 규칙 엔진이 즉시 보완안을 만든다.
- **Git 직행 금지 · 웹 OX 보완 결재판:** AI가 낸 수정안은 `기존 원문 vs 보완안` 대조 카드로 올라오며, 작가가 전 항목 `O 승인`을 마쳐야만 원문에 반영되고 `Git-Ready` 마크다운 반출이 열린다.

---

# 3. APP 사용 방법

### 로컬에서 바로 실행하기

필요한 도구: Rust (`cargo`, `wasm32-unknown-unknown` 타깃)

```bash
rustup target add wasm32-unknown-unknown
cargo build --release -p spec-wasm --target wasm32-unknown-unknown
cargo run --release -p spec-server
```

브라우저에서 `http://localhost:3000`을 열면 기본 테스트 계정(`author@forgi.local` / `forginator1234`) 또는 신규 회원가입으로 바로 시작할 수 있다.

### 단계별 작동 화면 (시연 흐름)

#### ① 로그인 및 제도판 워크벤치 진입
이메일·비밀번호 인증을 통과하면 `HttpOnly; SameSite=Strict` 서명 세션이 발급되고 본인 볼트만 열린다. 우측 상단 버튼으로 제도판 라이트 테마와 단조실 다크 테마를 전환할 수 있다.

![로그인 화면](screenshots/forgi-1-login.png)

#### ② 양식 기반 기획서 집필 & 클린룸 직교 에셋 프롬프트 조립
6종 게임 기획 양식(게임 PD PRD, GDD 전투·적 AI, 10종 CSV DB 정의서, 서버·기술 PRD, 에셋 파이프라인, 역할 PRD)을 고르고 자동완성 문구와 예시보기로 4,000~10,000토큰 초안을 작성한다. 타이핑할 때마다 순정 Rust WASM이 실시간 토큰 구간을 계산한다.

![양식 집필 및 에셋 프롬프트 빌더](screenshots/forgi-2-authoring.png)

#### ③ 문서 폴더 · 검토/미결 체크리스트 관리
저장하거나 업로드한 `.md` 기획서에서 요구사항 코드(`LP-01`, `SV-01`, `TC-08`, `MM-06` 등)와 검토·미결 항목이 자동 분류된다. 항목마다 완료 체크와 결정 주석을 남길 수 있다.

![문서 폴더 및 체크리스트](screenshots/forgi-3-checklist.png)

#### ④ Git 반영 전 OX 보완 결재판 & 원격 MCP 터널
온톨로지 검토를 실행하면 `기존 원문`과 `보완안`, `승인 시 변화`가 카드로 올라온다. `O 승인`을 누르면 반영되고 `X 반려`를 누르면 작가의 말과 함께 재작성 지시가 기록된다. 원격 MCP 탭에서는 캡차 없이 외부 CLI·1시간 예약작업과 직결되는 `agw_...` 터널 열쇠를 발급하고 내장 MCP 도구 9종을 즉시 시험할 수 있다.

![OX 보완 결재판](screenshots/forgi-4-ox-desk.png)

![원격 MCP 커넥터 및 도구 콘솔](screenshots/forgi-5-mcp-console.png)

---

# 4. github 폴더 구조

```text
Forginator/
├── Cargo.toml                     # 순정 Rust 워크스페이스 정의
├── Dockerfile                     # AWS 컨테이너 배포용 멀티스테이지 빌드
├── .env.example                   # 서버 전용 환경변수 예시 (.env 는 Git 제외)
├── PRD.md                         # 제품 요구사항 정의서 및 검증 기록
├── README.md                      # 서비스 소개, 실행법, 화면 시연, 구조 안내
├── retrospective.md               # 프로젝트 회고록 (스코프 컷·규율·리스크)
├── CLAUDE.md                      # 에이전트 공통 작업 및 보안 규약
├── crates/
│   ├── spec-core/                 # 온톨로지 그래프, 파서, 불일치 스캐너, 양식·에셋 레시피
│   ├── spec-wasm/                 # 브라우저 실시간 토큰·구역 분석 순정 Rust WASM 모듈
│   └── spec-server/               # Axum 웹 서버, 60만 회 PBKDF2 인증, 원자적 볼트, /mcp, 로컬 워커
├── docs/
│   ├── README.md                  # 사전 계획 문서 인덱스
│   ├── 1_PRD.md                   # 기획 배경 및 v1/v2 범위 명세
│   ├── 2_TECH_SPEC.md             # 순정 Rust 아키텍처 및 보안 8대 설계
│   ├── 3_WORK_UNITS.md            # 모듈 단위(M1~M5) 분할 및 검증 기준
│   ├── 4_FINAL_CHECKLIST.md       # 정상 동작·예외·권한·보안 최종 체크리스트
│   ├── AWS_DEPLOY_FORGI.md        # forgi.nators.app AWS 배포 인계서
│   └── ORTHOGONAL_ASSET_RECIPES.md# 클린룸 직교 타일 에셋 10종 구조 프롬프트 규격
├── prd-checklist/                 # 검증용 샘플 기획 체크리스트 데이터
└── screenshots/                   # 실제 구동 화면 캡처 5종
```
