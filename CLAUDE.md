# Forginator 프로젝트 작업 규약 (CLAUDE.md)

코딩 에이전트와 로컬 CLI 워커는 작업을 시작하기 전 아래 문서와 불변 원칙을 먼저 읽고 따른다.

## 1. 먼저 읽을 문서 순서
1. `PRD.md` (문제 정의, Must 4 / Won't 5 경계, 검증 현황)
2. `docs/2_TECH_SPEC.md` (순정 Rust 백엔드·WASM 구조, 폐쇄형 보안 수칙, `/mcp` 11종 도구 명세)
3. `docs/AWS_BRAIN_CLI_SETUP.md` (서버 외부 키 격리 및 Gemini · Claude CLI/API 연결 규격)
4. `docs/3_WORK_UNITS.md` 및 `docs/4_FINAL_CHECKLIST.md` (모듈 분할 및 출하 점검표)

## 2. 절대 준수 규칙
- **순정 Rust 단일 스택 유지:** 백엔드(`crates/spec-server`), 공유 패키지·기준표 코어(`crates/spec-core`), 브라우저 WASM 모듈(`crates/spec-wasm`) 모두 순정 Rust로 유지한다.
- **Git 직행 금지 · OX 검토 우선:** 기획 문서 원문을 AI가 임의로 덮어쓰지 않고 `spec_propose_ox_patch` 또는 `/api/ai/review/:doc_id`를 통해 OX 검토 화면에 수정안으로 먼저 올린다.
- **저작물 클린룸 준수:** 제3자 상용 게임의 고유 제목이나 이미지를 코드·예시·문서에 인용하지 않고 투영 각도, 재질 계층, 해상도 접미사, 수식 구조만 다룬다.
- **비밀값 및 경로 비노출:** API 키, 세션 서명 열쇠, 연결 열쇠(`agw_...`), 운영체제 로컬 사용자 폴더 경로를 소스 코드·문서·커밋 메시지에 절대 적지 않는다.
- **파괴적 Git 명령 금지:** `git reset --hard`나 강제 `push`는 명시적 승인 전에는 실행하지 않는다.
