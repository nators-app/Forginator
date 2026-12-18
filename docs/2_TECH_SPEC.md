# 2. 기술 명세서 (docs/2_TECH_SPEC.md)

## 1. 스택 선정 근거 (100% 순정 Rust 단일 바이너리)
- **공유 코어 (`crates/spec-core`):** 범용 도메인 패키지(`packages.rs`), 마크다운 체크리스트·표 파서(`parser.rs`), 토큰 추정 및 구역 분할기, 다중 문서 충돌(`MM-xx`) 검사기, 패키지별 기준표 패킷 생성기(`ontology.rs`), OX 수정안 병합기(`ox.rs`).
- **브라우저 프론트엔드 (`crates/spec-wasm` + SSR):** `wasm32-unknown-unknown` 순정 Rust WASM 모듈이 타이핑 즉시 토큰 분량과 항목 수를 계산한다. 화면은 4px 격자, 44~48px 터치 높이, 모바일 `16px` 입력(자동 줌 방지), 768px 이하 하단 고정 4탭 바와 상단 문서 선택 바를 적용한다.
- **백엔드 & 원격 MCP 서버 (`crates/spec-server`, 실행파일 `forginator`):** `Axum` + `Tokio` + `rustls` 단일 바이너리 안에 웹 화면, REST API, `POST /mcp` JSON-RPC 11종 도구 서버, `forginator local-worker` 워커, `forginator mcp-stdio` 브리지를 모두 내장한다.

## 2. 폐쇄형 저장소 및 인증 아키텍처
- **외부 무료 DB 의존성 제거:** 용량 제한과 미사용 일시정지를 피하기 위해 문서와 사용자 패키지는 자체 서버 디렉터리(`DATA_DIR`) 안의 계정 해시별 격리 파일(`vault_<sha256_prefix>.json`)에 저장한다.
- **원자적 저장 무결성 (`TC-02`):** `.json.tmp` 임시 파일 기록 -> 크기 및 SHA-256 체크섬 검증 -> 원자적 `rename` 교체 순서로 기록해 강제 종료 시에도 기존 파일이 손상되지 않는다.
- **폐쇄형 오너 자동 잠금 및 인증:**
  1. 예측 가능한 기본 데모 계정을 시드하지 않는다. 설치 후 첫 오너 계정이 등록되는 즉시 외부 임의 가입(`POST /api/auth/signup`)이 `403 Forbidden`으로 자동 잠금된다(`ALLOW_SIGNUP=true` 명시 시에만 다중 가입 허용).
  2. CSPRNG 16바이트 솔트 + 600,000회 PBKDF2-HMAC-SHA256 키 스트레칭 + 상수 시간 비교 + IP당 연속 8회 실패 시 60초 잠금을 기본 제공한다.

## 3. 운영 및 보안 8대 설계 항목
1. **비밀키 외부 경로 격리:** `GEMINI_API_KEY`, `ANTHROPIC_API_KEY`, `MCP_TUNNEL_SECRET`은 앱 폴더 바깥의 `/etc/forginator/brain.env` 또는 서버 환경변수에서만 읽으며 브라우저로 1바이트도 내려보내지 않는다.
2. **민감 경로 스캐닝 원천 차단:** `ServeDir`을 쓰지 않으며, `is_blocked_probe_path` 미들웨어가 `/.env*`, `/.git*`, `/data*`, `*.exe`, `*.toml`, `..` 등 모든 파일 탐색 요청을 인증 전 `403 Forbidden`으로 차단한다.
3. **비인증 다운로드 0바이트:** 로그인 쿠키 또는 `Bearer agw_...` 열쇠가 없는 모든 문서·패키지·내보내기 요청은 `401 Unauthorized`로 거부하고 `Cache-Control: private, no-store` 헤더를 부착한다.
4. **무차별 대입 및 CSRF 방어:** 허용된 `Host`·`Origin`만 통과시키며 세션 쿠키에 `HttpOnly; SameSite=Strict; Secure`를 적용한다.
5. **계정 간 물리 분리:** 세션에서 검증된 본인 `uid` 파일만 열 수 있어 타 계정 자료 접근이 불가능하다.
6. **셸 미경유 헤드리스 CLI 격리:** 서버의 `gemini` / `claude` CLI 호출 시 `sh -c`를 절대 쓰지 않고 화이트리스트 배열 인자(`--max-turns 1`, `--tools ""`)와 `stdin` 파이프만 사용해 명령어 주입과 파일 접근을 막는다.
7. **3단 두뇌 프로필 매핑:** 대분류(`Gemini`/`Claude`), 중분류(계열별 4종 모델), 소분류(`Low/Middle/High` 및 Claude `Extreme`·`Max`)가 CLI 플래그와 Thinking API 예산에 1:1 매핑된다.
8. **무정지 내장 폴백:** 서버 CLI나 API 키가 아직 등록되지 않은 상태에서도 순정 Rust 내장 기준표 엔진이 즉시 OX 수정안을 생성한다.
