# Forginator AWS 배포 인계서 (`https://forgi.nators.app`)

GitHub 저장소(`https://github.com/nators-app/Forginator`)의 `main` 브랜치를 AWS 컨테이너 서비스에 연결해 배포하는 기준 문서다. 모든 비밀값은 GitHub에 올리지 않고 AWS 환경변수 설정 화면에서만 주입한다.

## 1. 배포 구성 요약

| 항목 | 설정값 |
|---|---|
| 저장소 및 브랜치 | `https://github.com/nators-app/Forginator` (`main`) |
| 빌드 방식 | 루트 `Dockerfile` (멀티스테이지 순정 Rust + WASM 단일 바이너리 빌드) |
| 컨테이너 포트 | `3000` (`PORT` 환경변수로 변경 가능) |
| 헬스체크 경로 | `GET /healthz` (`200 ok`) |
| 영구 볼륨 마운트 | 컨테이너 내부 `/app/data` (`DATA_DIR=/app/data`) |
| 권장 사양 | 0.25 ~ 0.5 vCPU · 0.5 GB RAM (순정 Rust 단일 프로세스라 초경량으로 구동됨) |

## 2. AWS 환경변수 설정 (Secrets / Environment Variables)

| 변수명 | 필수 여부 | 설명 |
|---|---|---|
| `PUBLIC_ORIGIN` | 필수 | `https://forgi.nators.app` (허용되지 않은 Host/Origin 요청을 403으로 차단하고 Secure 쿠키를 켬) |
| `MCP_TUNNEL_SECRET` | 필수 | 32자 이상 임의 난수 문자열 (세션 및 `agw_...` 원격 MCP 터널 서명 키) |
| `DATA_DIR` | 권장 | `/app/data` (EFS 또는 Lightsail/ECS 영구 볼륨 마운트 경로) |
| `GEMINI_API_KEY` | 선택 | 집 PC가 꺼져 있을 때 웹에서 단독으로 온톨로지 AI 검토를 돌릴 서버 전용 키 |
| `ANTHROPIC_API_KEY` | 선택 | Claude 기반 서버 온톨로지 검토용 서버 전용 키 |
| `SUPABASE_URL` | 선택 | 계정 신원 확인(Auth-Only 방패)을 외부로 분리할 때만 입력 |
| `SUPABASE_PUBLISHABLE_KEY` | 선택 | 반드시 publishable(`anon`) 키만 입력 (`service_role` 입력 시 기동 거부) |

## 3. 도메인 및 원격 MCP 연결 확인

1. Route 53(또는 DNS)에서 `forgi.nators.app`을 AWS 컨테이너 엔드포인트로 연결하고 ACM HTTPS 인증서를 적용한다.
2. `https://forgi.nators.app/healthz` 접속 시 `ok`가 반환되는지 확인한다.
3. 로그인 후 **원격 MCP · 로컬 워커** 탭에서 `agw_...` 전용 터널 열쇠를 발급받는다.
4. 외부 에이전트 및 로컬 PC 워커 연결:
   ```bash
   claude mcp add --transport http forginator "https://forgi.nators.app/mcp" --header "Authorization: Bearer <발급받은_agw_토큰>"
   forginator local-worker --server "https://forgi.nators.app" --token "<발급받은_agw_토큰>" --cli "claude -p"
   ```
