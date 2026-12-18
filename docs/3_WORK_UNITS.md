# 3. 단위 작업 명세서 (docs/3_WORK_UNITS.md)

각 모듈은 독립된 테스트와 실행 확인 기준을 가지며 순서대로 검증한다.

## M1. 범용 기획 패키지 및 파서 코어 (`crates/spec-core`)
- **구현 내용:** 교체 가능한 기획 패키지(`packages.rs`: 게임 · 웹/앱 서비스 · 일반 사업 + `.json` 검증기), 체크리스트·표 파서(`parser.rs`), 토큰 추정 및 구역 분할기, 다중 문서 충돌 검사기(`MM-xx`), 직교 타일 에셋 10종 레시피(`templates.rs`), 패키지 기준표 패킷 생성기(`ontology.rs`), OX 수정안 병합기(`ox.rs`).
- **독립 검증:** `cargo test -p spec-core` 전 항목 통과 및 경고 0건.

## M2. 순정 Rust 브라우저 WASM 분석 엔진 (`crates/spec-wasm`)
- **구현 내용:** `wasm32-unknown-unknown` 타깃 메모리 할당 및 `wasm_analyze_markdown` 실시간 토큰 분량·구역·항목 수 분석기.
- **독립 검증:** `cargo build --release -p spec-wasm --target wasm32-unknown-unknown` 산출물 생성 확인.

## M3. 폐쇄형 격리 저장소 및 경로 차단 보안 (`crates/spec-server/src/store.rs`, `tunnel_seal.rs`, `main.rs`)
- **구현 내용:** 최초 오너 등록 후 외부 가입 자동 잠금, 민감 경로(`/.env`, `/data`, `*.exe` 등) `403` 원천 차단 가드, 600,000회 PBKDF2-HMAC-SHA256 인증, `agw_...` HMAC-SHA256 봉인 연결 열쇠, SHA-256 체크섬 원자적 파일 교체.
- **독립 검증:** 실서버 TCP 경로 침투 차단(`403`), 비인증 다운로드 차단(`401`), 2차 외부 가입 차단(`403`), 계정 A·B 격리 테스트 통과.

## M4. 원격 HTTP MCP 서버 & Gemini · Claude 3단 두뇌 (`mcp.rs`, `ai_brain.rs`)
- **구현 내용:** `POST /mcp` JSON-RPC 2.0 도구 11종(`spec_list_packages`, `spec_install_package` 포함), 대·중·소 3단 프로필 화이트리스트 매핑, 셸 미경유 `stdin` 헤드리스 CLI 및 Thinking API 호출기, `forginator local-worker` 로컬 워커.
- **독립 검증:** `/mcp` `tools/list`(11종) 및 `spec_propose_ox_patch` -> `O 승인` -> `.md` 내보내기 통합 테스트 통과.

## M5. 데스크톱 · 스마트폰 반응형 UI 및 보안 전수 감사 (`ui.rs`, `assets/*`)
- **구현 내용:** `/humanizer` 실무 문구 폴리싱, 768px 이하 하단 고정 4탭 바 + 상단 압축 문서 선택 바 + `16px` 입력 + `50:50` OX 버튼, 라이트/다크 테마 전환.
- **독립 검증:** 데스크톱(`1440×900`) 및 모바일(`375×812`) 실구동 캡처 6종 확인 및 `security_audit.py` 전수 검사 `PASS`.
