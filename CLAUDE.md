# Forginator 프로젝트 에이전트 작업 규약 (CLAUDE.md)

모든 코딩 에이전트(Claude Code, Antigravity, 로컬 CLI 워커)는 작업을 시작하기 전 아래 문서와 불변 원칙을 먼저 읽고 따른다.

## 1. 먼저 읽을 문서 순서
1. `PRD.md` (문제 정의, Must 3 / Won't 5 경계, 온톨로지 엔티티 그래프, 검증 현황)
2. `docs/2_TECH_SPEC.md` (순정 Rust 백엔드·WASM 구조, 보안 8대 수칙, `/mcp` 프로토콜 명세)
3. `docs/3_WORK_UNITS.md` (모듈 단위 분할 및 독립 검증 절차)
4. `docs/4_FINAL_CHECKLIST.md` (출하 전 예외·권한·보안 점검표)

## 2. 절대 준수 규칙
- **순정 Rust 단일 스택 유지:** 백엔드(`crates/spec-server`), 공유 온톨로지 코어(`crates/spec-core`), 브라우저 WASM 모듈(`crates/spec-wasm`) 모두 순정 Rust로 유지하며 Node.js나 Python 런타임 의존성을 추가하지 않는다.
- **Git 직행 금지 · OX 결재 우선:** 기획 문서 본문을 AI가 임의로 덮어쓰지 않고 `spec_propose_ox_patch` 또는 `/api/ai/review/:doc_id`를 통해 OX 결재 안건으로 상정한다.
- **저작물 클린룸 준수:** 제3자 게임의 고유 제목이나 이미지를 코드·프리셋·문서에 인용하지 않고 투영법, 재질 계층, 해상도 접미사, 수식 구조만 다룬다.
- **비밀값 및 경로 비노출:** API 키, 세션 비밀키, 터널 토큰(`agw_...`), 운영체제 로컬 사용자 폴더 경로를 소스 코드·문서·커밋 메시지에 절대 적지 않는다. 커밋 전 보안 스캔 통과와 `git diff`를 반드시 확인한다.
- **파괴적 Git 명령 금지:** `git reset --hard`나 강제 `push`는 작가의 명시적 승인이 있기 전에는 실행하지 않는다.
