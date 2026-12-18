# Forginator 서버 배포 안내 (`https://forgi.nators.app`)

GitHub 저장소(`https://github.com/nators-app/Forginator`)의 `main` 브랜치를 AWS, 개인 클라우드 또는 컨테이너 서비스에 배포하는 기준 문서다. Gemini·Claude CLI 및 외부 환경파일(`/etc/forginator/brain.env`) 상세 격리 절차는 [AWS_BRAIN_CLI_SETUP.md](AWS_BRAIN_CLI_SETUP.md)에 정리되어 있다.

## 1. 배포 구성 요약

| 항목 | 설정값 |
|---|---|
| 저장소 및 브랜치 | `https://github.com/nators-app/Forginator` (`main`) |
| 빌드 방식 | 루트 `Dockerfile` 또는 `cargo build --release -p spec-wasm --target wasm32-unknown-unknown` 후 `cargo build --release -p spec-server` |
| 서비스 포트 | `3000` (`PORT` 환경변수로 변경 가능) |
| 헬스체크 경로 | `GET /healthz` (`200 ok`) |
| 데이터 저장 경로 | 컨테이너 `/app/data` 또는 호스트 `/var/lib/forginator/data` (`DATA_DIR`) |
| 외부 비밀파일 경로 | `/etc/forginator/brain.env` (`BRAIN_ENV_FILE`, 앱 폴더 바깥 격리) |

## 2. 서버 환경변수 설정

| 변수명 | 필수 여부 | 설명 |
|---|---|---|
| `PUBLIC_ORIGIN` | 필수 | `https://forgi.nators.app` (허용되지 않은 Host/Origin 요청을 403으로 차단하고 Secure 쿠키 활성화) |
| `MCP_TUNNEL_SECRET` | 필수 | 32자 이상 난수 문자열 (세션 및 `agw_...` 원격 MCP 연결 열쇠 서명값) |
| `DATA_DIR` | 권장 | 영구 디스크 볼륨 경로 |
| `ALLOW_SIGNUP` | 권장 | 기본 `false` (첫 오너 1인 등록 즉시 외부 임의 가입 영구 잠금) |
| `OWNER_EMAIL` | 선택 | 오너 계정 이메일을 특정 주소 하나로 고정할 때 지정 |
| `GEMINI_API_KEY` | 선택 | 서버 Gemini 4 원소 계열(Carbon / Neon / Argon / Hydrogen) 실행 및 실시간 모델 동기화용 키 |
| `ANTHROPIC_API_KEY` | 선택 | 서버 Claude 5.5 / Fable 5.2 실행 및 실시간 모델 동기화용 키 |
| `PREFER_CLI_BRAIN` | 선택 | 서버에 설치된 `gemini` / `claude` CLI 프로세스를 우선 호출할 때 `true` (1GB 소형 서버는 `false` 권장) |

## 3. 도메인 기동 후 확인 순서

1. `https://forgi.nators.app/healthz` 접속 시 `ok` 응답을 확인한다.
2. 브라우저에서 첫 접속 후 사용할 본인 오너 이메일과 비밀번호(8자 이상)를 등록해 외부 가입을 잠근다.
3. **두뇌 · MCP 연결** 탭에서 전용 연결 열쇠(`agw_...`)를 발급해 외부 CLI나 내 PC 워커에 등록한다:
   ```bash
   claude mcp add --transport http forginator "https://forgi.nators.app/mcp" --header "Authorization: Bearer <발급받은_agw_열쇠>"
   forginator local-worker --server "https://forgi.nators.app" --token "<발급받은_agw_열쇠>"
   ```
