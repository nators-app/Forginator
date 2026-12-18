# 2. 기술 명세서 (docs/2_TECH_SPEC.md)

## 1. 스택 선정 근거 (100% 순정 Rust 단일 바이너리)
- **공유 코어 (`crates/spec-core`):** 마크다운 체크리스트·표 파서, 토큰 추정기 및 섹션 청크 분할기, 다중 문서 불일치(`MM-xx`) 스캐너, 온톨로지 패킷 조립기, OX 결재 상태 머신. 서버와 브라우저 WASM이 완전히 같은 Rust 코드를 공유해 파싱 불일치가 없다.
- **브라우저 프론트엔드 (`crates/spec-wasm` + SSR):** `wasm32-unknown-unknown` 타깃으로 컴파일된 순정 Rust WASM 모듈이 타이핑 즉시 서버 왕복 없이 토큰 밀도와 항목 수를 계산한다. 화면 스타일은 `/ui-taste` 및 `/unslop` 기준(4px 격자, 44px 터치 크기, 단선 SVG 아이콘, 라이트 제도판·다크 단조실 테마 전환)을 따른다.
- **백엔드 & 원격 MCP 서버 (`crates/spec-server`, 바이너리명 `forginator`):** `Axum` + `Tokio` + `rustls` 기반 단일 실행 파일 안에 웹 화면, REST API, `POST /mcp` Streamable HTTP MCP 서버, `forginator local-worker`(로컬 PC CLI 아웃바운드 워커), `forginator mcp-stdio` 브리지를 모두 내장한다.

## 2. 데이터 저장소 및 인증 아키텍처
- **외부 SaaS DB 의존성 제거:** 무료 DB 용량 제한(0.5GB)과 7일 미사용 일시정지를 피하기 위해 문서 본문과 OX 결재 기록은 AWS 서버 볼륨(`DATA_DIR`, 기본 `./data`) 안의 사용자 해시별 격리 파일(`vault_<sha256_prefix>.json`)에 저장한다.
- **원자적 저장 무결성 (`TC-02` 기준):** 모든 저장은 `.json.tmp` 임시 파일 기록 -> 바이트 크기 및 SHA-256 체크섬 봉투 검증 -> 원자적 `rename` 교체 순서로 수행해 강제 종료 시에도 기존 볼트가 깨지지 않는다.
- **하이브리드 계정 보안 인증:**
  1. **기본 자체 보안 인증 (`pure-rust-pbkdf2`):** CSPRNG 16바이트 솔트 + 600,000회 PBKDF2-HMAC-SHA256 키 스트레칭 + 상수 시간 해시 비교 + IP당 연속 8회 실패 시 60초 잠금(Brute-force 방어).
  2. **선택적 외부 인증 방패 (`supabase-auth-shield`):** `.env`에 `SUPABASE_URL`과 `SUPABASE_PUBLISHABLE_KEY`를 넣으면 로그인·가입 이메일 검증만 외부 인증 서버로 위임하고 기획 데이터는 동일하게 AWS 자체 볼트에 격리 보관한다. `service_role` 또는 `sb_secret_` 키가 감지되면 서버가 즉시 기동을 거부한다.

## 3. 운영 및 보안 8대 설계 항목
1. **비밀 키·토큰 서버 전용 보관:** `GEMINI_API_KEY`, `ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, `MCP_TUNNEL_SECRET`은 AWS 서버 메모리 환경변수에서만 읽는다. 클라이언트 HTML/JS/WASM이나 어떤 API 응답으로도 키 값이 내려가지 않는다.
2. **이메일 확인 및 외부 인증 전환:** 공개 운영 시 이메일 소유 확인이 필요하면 `SUPABASE_URL` Auth-Only 방패와 커스텀 SMTP를 켜고, 폐쇄형·로컬 운영 시 자체 PBKDF2 인증으로 외부 의존 없이 구동한다.
3. **비밀번호 정책:** 최소 8자 강제 및 60만 회 키 스트레칭 적용.
4. **남용 및 무차별 대입 방어:** IP별 로그인 실패 횟수 추적 및 자동 쿨다운 적용.
5. **사용자 수준 물리적 격리 (Row-Level Security 대등 격리):** 모든 API와 `/mcp` 호출은 서명된 세션 쿠키 또는 `agw_...` 터널 토큰에서 추출한 본인 `uid` 볼트 파일만 열 수 있어 타 계정 문서 접근이 구조적으로 불가능하다.
6. **도메인·HTTPS·CSRF 방어:** `PUBLIC_ORIGIN=https://forgi.nators.app` 설정 시 허용된 `Host`와 `Origin` 외의 브라우저 쓰기 요청을 `403 Forbidden`으로 차단하고 쿠키에 `HttpOnly; SameSite=Strict; Secure`를 강제한다. 단, `Authorization: Bearer agw_...` 헤더를 지닌 원격 CLI/MCP 요청은 캡차 없이 `/mcp` 및 워커 큐에 직결된다.
7. **운영 기본기 및 상태 점검:** `GET /healthz` 무인증 헬스체크 제공, 로컬 운영체제 사용자 경로 비노출, 구버전 비파괴 보존.
8. **3중 하이브리드 AI 호출 폴백:** ① 집 PC가 켜져 있을 때 아웃바운드 폴링(`GET /api/jobs/poll`)으로 붙는 로컬 CLI 워커(공유기 인바운드 포트 개방 불필요), ② 서버 환경변수 API 호출, ③ 외부 키가 전혀 없을 때도 즉시 동작하는 순정 Rust 내장 온톨로지 정적 추론 엔진.
