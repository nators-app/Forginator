# 4. 최종 프로젝트 체크리스트 (docs/4_FINAL_CHECKLIST.md)

## 1. 핵심 기능 정상 동작
- [x] `GET /healthz` 요청 시 `200 OK` (`ok`) 응답
- [x] 첫 오너 계정 등록 직후 외부 임의 가입이 자동 잠금되고 새로고침해도 `HttpOnly` 세션이 유지됨
- [x] 3대 기본 기획 패키지(게임 · 웹/앱 서비스 · 일반 사업) 전환 및 새 `.json` 패키지 등록이 즉시 반영됨
- [x] 양식 전환 시 자동완성 문구 삽입, 예시보기, 실시간 Rust WASM 분량 게이지가 즉시 반응함
- [x] 게임 패키지 선택 시 타일 에셋 프롬프트 조합기 10종 예시가 표시되고 타 패키지 전환 시 깔끔히 접힘
- [x] 초안 저장 시 검토·미결 체크리스트가 자동 추출되고 메모 추가·완료 체크가 보존됨
- [x] Gemini · Claude 대·중·소 3단 드롭박스(Claude `Extreme`·`Max` 포함) 선택 후 검토 실행 시 OX 수정안이 생성되고 `O 승인` 완료 시 원문 반영 및 `.md` 내려받기가 동작함
- [x] 전용 MCP 연결 열쇠(`agw_...`) 발급 및 `POST /mcp` 도구 11종 JSON-RPC 호출이 정상 응답함
- [x] 스마트폰 좁은 화면(375px)에서 가로 넘침이 0px이고 상단 문서 선택 바와 하단 고정 4탭 바, `50:50` OX 버튼이 정상 동작함

## 2. 예외 입력 및 비정상 접근 방어
- [x] `/.env`, `/.git/config`, `/data/accounts.json`, `/forginator.exe`, `/Cargo.toml`, `/..%2f.env` 등 파일 탐색 요청 시 `403 Forbidden` 즉시 차단
- [x] 비로그인 상태에서 `/api/workspace`, `/api/docs/1/export`, `/api/packages`, `/api/brain/catalog`, `/mcp` 호출 시 `401 Unauthorized` 차단
- [x] 오너 등록 완료 후 제3자 `/api/auth/signup` 요청 시 `403 Forbidden` 차단
- [x] 잘못된 비밀번호 또는 8자 미만 등록 요청 시 오류 메시지 반환 및 연속 8회 실패 시 속도 제한 작동
- [x] 계정 B 세션으로 계정 A의 문서·패키지 조회·수정·삭제 시도 시 물리적으로 분리된 파일 구조로 차단됨
- [x] `SUPABASE_PUBLISHABLE_KEY`에 `service_role` 또는 `sb_secret_` 키 입력 시 서버 기동 즉시 차단

## 3. 보안 및 저작물 클린룸 점검
- [x] `.gitignore`에 `.env`, `/target/`, `/data/`, `.local-data/`, 비밀키 패턴 등록 및 추적 파일 누락 0건 확인
- [x] 소스 코드·문서·예시 전체에 API 키, 연결 열쇠, 로컬 운영체제 사용자 계정 경로 노출 0건 (`security_audit.py` `PASS`)
- [x] 제3자 외부 게임의 고유 명칭 및 이미지 인용 0건 (중립 투영법·재질·수식 구조 데이터만 수록)
