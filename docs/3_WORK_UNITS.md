# 3. 단위 작업 명세서 (docs/3_WORK_UNITS.md)

각 모듈은 독립된 테스트와 실행 확인 기준을 가지며 순서대로 검증한다.

## M1. 공유 온톨로지 및 규격 파서 코어 (`crates/spec-core`)
- **구현 내용:** 체크리스트·마크다운 표 파서(`parser.rs`), 한국어·영문 토큰 추정 및 섹션 청크 분할기, 다중 문서 불일치 스캐너(`MM-xx`), 6대 기획 양식 및 클린룸 직교 에셋 10종 구조 레시피(`templates.rs`), 무상태 온톨로지 패킷 조립기(`ontology.rs`), OX 결재 병합기(`ox.rs`).
- **독립 검증:** `cargo test -p spec-core` 전 항목 통과 및 경고 0건.

## M2. 순정 Rust 브라우저 WASM 분석 엔진 (`crates/spec-wasm`)
- **구현 내용:** `wasm32-unknown-unknown` 타깃 C-ABI 메모리 할당 및 `wasm_analyze_markdown` 실시간 토큰·구역·항목 분석기.
- **독립 검증:** `cargo build --release -p spec-wasm --target wasm32-unknown-unknown` 산출물 생성 확인.

## M3. 원자적 격리 볼트 및 하이브리드 보안 인증 (`crates/spec-server/src/store.rs`, `tunnel_token.rs`)
- **구현 내용:** 600,000회 PBKDF2-HMAC-SHA256 계정 저장, 연속 실패 속도 제한, `agw_...` HMAC-SHA256 봉인 세션·터널 토큰, SHA-256 체크섬 검증 원자적 파일 교체 볼트.
- **독립 검증:** 계정 A·B 교차 접근 차단 및 볼트 무결성 통합 테스트 통과.

## M4. 원격 HTTP MCP 서버 & 3중 하이브리드 두뇌 (`mcp.rs`, `ai_brain.rs`, `main.rs`)
- **구현 내용:** `POST /mcp` JSON-RPC 2.0 도구 9종, 서버 환경변수 기반 무노출 AI 검토 프록시, `forginator local-worker` 로컬 PC CLI 워커 및 `forginator mcp-stdio` 브리지.
- **독립 검증:** `/mcp` `tools/list` 및 `spec_propose_ox_patch` -> `O 승인` -> `Git-Ready` 반출 통합 테스트 통과.

## M5. 제도판 라이트·단조실 다크 웹 UI 및 출하 보안 감사 (`ui.rs`, `assets/*`)
- **구현 내용:** `/ui-taste` · `/unslop` 기준 4탭 워크벤치, 라이트/다크 전환, 5가지 UI 상태(평소·눌림·비활성·스켈레톤 로딩·빈 안내·인라인 오류), 나노바나나 직교 도면 키비주얼 배치.
- **독립 검증:** 실브라우저 기동 후 화면 조작·캡처 확인 및 `security_audit.py` 전수 검사 `PASS`.
