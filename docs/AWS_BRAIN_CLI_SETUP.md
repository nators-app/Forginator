# 폐쇄형 서버 격리 및 Gemini · Claude 두뇌(CLI / API) 등록 절차

Forginator는 AWS, 개인 클라우드(VPS), 사내 서버, 로컬 PC 어디에 설치하든 **설치한 사람만 접근할 수 있는 폐쇄형 기획서 저장소**로 동작합니다. 외부 주소(예: `https://forgi.nators.app`)가 열려 있어도 인증을 통과하지 못한 외부 요청으로는 기획서나 설정 파일을 1바이트도 내려받을 수 없습니다.

## 1. `.gitignore`와 서버 비밀키 격리 구조

1. **GitHub 저장소(`.gitignore`):** 코드와 화면 양식만 올라갑니다. `.env` 파일, API 키, 런타임 데이터(`data/`)는 Git 추적에서 제외됩니다.
2. **운영 서버(`/etc/forginator/brain.env`):** 서버가 Gemini·Claude 두뇌를 돌리려면 서버 안에는 키 또는 CLI 로그인이 등록되어 있어야 합니다. 이때 프로젝트 폴더 안에 `.env`를 두지 않고, 아예 앱 폴더 바깥인 `/etc/forginator/brain.env`에 `root:forgi` 소유 및 권한 `640`(루트와 서비스 실행 계정만 읽기, 외부 타 계정 접근 불가)으로 격리해 둡니다.
3. **웹 경로 다운로드 원천 차단:**
   - 서버는 폴더 정적 서빙(`ServeDir`)을 쓰지 않고 컴파일된 단일 바이너리로만 응답합니다.
   - `/.env`, `/.git`, `/data`, `/vault`, `/etc`, `*.exe`, `*.toml`, `*.json`, `..` 등 파일 탐색 요청은 인증 전 미들웨어에서 즉시 `403 Forbidden`으로 차단됩니다.
   - 처음 설치 후 **첫 번째 오너 계정이 등록되는 즉시 외부 회원가입(`/api/auth/signup`)이 자동으로 잠깁니다.**

---

## 2. 서버 외부 환경파일 생성 (`/etc/forginator/brain.env`)

서버 터미널에서 아래 순서로 격리 환경파일을 만듭니다.

```bash
sudo mkdir -p /etc/forginator
sudo tee /etc/forginator/brain.env >/dev/null <<'EOF'
PORT=3000
DATA_DIR=/var/lib/forginator/data
PUBLIC_ORIGIN=https://forgi.nators.app

# 32자 이상 임의 서명 열쇠 (openssl rand -hex 32 로 생성)
MCP_TUNNEL_SECRET=여기에_생성한_난수_입력

# 폐쇄형 잠금 (false 유지 시 첫 오너 1인 등록 후 외부 가입 영구 차단)
ALLOW_SIGNUP=false
# 특정 이메일만 오너로 고정하려면 아래에 지정 (선택)
OWNER_EMAIL=

# 서버 전용 두뇌 API 열쇠 (브라우저로 절대 전송·노출되지 않음)
GEMINI_API_KEY=여기에_제미나이_API_키
ANTHROPIC_API_KEY=여기에_클로드_API_키

# 서버에 설치된 gemini / claude CLI 바이너리를 우선 호출하려면 true (1GB 소형 서버는 false 권장)
PREFER_CLI_BRAIN=false
EOF

# 서비스 실행 계정(예: forgi)만 읽을 수 있게 권한 잠금
sudo chown root:forgi /etc/forginator/brain.env
sudo chmod 640 /etc/forginator/brain.env
```

> **1GB 메모리 소형 서버 운영 팁:** `GEMINI_API_KEY`와 `ANTHROPIC_API_KEY`만 설정해 두면(`PREFER_CLI_BRAIN=false`), Node.js 런타임을 띄우지 않고도 순정 Rust 서버가 직접 Gemini 4 원소 모델 API와 Claude 5.5 / Fable 5.2 API를 호출하므로 추가 메모리가 거의 들지 않습니다.

---

## 2-2. 백엔드 디스크 무저장(Supabase 원격 격리 금고) + 1회 호출 후 RAM 즉시 소거 + 2단계 침입 차단

운영 중 서버의 디스크가 통째로 노출되더라도 API 키가 새지 않도록, 웹에서 입력한 API 키를 백엔드 데이터 폴더(`DATA_DIR`)에 남기지 않고 외부 격리 금고(`forginator_key_vault`)로 직송하는 구조입니다.

1. **본인 Supabase 프로젝트에 격리 금고 테이블 생성:**
   - Supabase 대시보드의 SQL Editor에서 [SUPABASE_VAULT_SCHEMA.sql](SUPABASE_VAULT_SCHEMA.sql)을 실행합니다. (`anon`/`authenticated` 권한이 완전히 회수된 RLS 잠금 테이블이 생성됩니다.)
   - 서버의 `/etc/forginator/brain.env`에 `SUPABASE_VAULT_URL`과 서버 전용 `SUPABASE_VAULT_KEY`를 넣습니다.
2. **오너 전용 등록 · 3상태 표시 (`등록 / 미등록 / 확인불가`):**
   - **오너 계정**만 `두뇌 · MCP 연결` 탭에서 API 키 관리 영역과 침입 추적 로그, `기존 발급 열쇠 일괄 차단` 버튼을 볼 수 있습니다. **인증된 팀원 계정**에는 해당 영역이 화면에서 아예 숨겨지며, URL/API로 우회 호출할 경우 `403 Forbidden` 차단과 함께 2단계 금고 전면 폐쇄(`Lockdown`)가 즉시 발동됩니다.
   - 키를 저장하면 `MCP_TUNNEL_SECRET` 파생 키로 암호화(`bvk_...`)되어 Supabase 금고로만 전송되고 백엔드 디스크에는 0바이트만 남습니다. 오너 화면에도 마스킹 글자 없이 **`등록` · `미등록` · `확인불가`**만 표시됩니다.
3. **1회 호출 직후 RAM 0초 즉시 소거(JIT) 및 30분 무활동 대기 전환:**
   - 평상시 백엔드는 `비활성 대기` 상태(메모리 적재 0바이트)로 머뭅니다.
   - `선택한 두뇌로 바로 검토`를 누르면 약 `0.04~0.15초` 만에 원격 금고에서 암호문을 받아 단 1회 호출 동안만 스택 메모리에서 복호화하고, 요청이 끝나자마자 `0x00`으로 덮어써 평문을 즉시 지웁니다. 이후 30분(`BRAIN_SESSION_TTL_SECS=1800`) 동안 추가 호출이 없으면 암호문 세션 캐시까지 자동으로 비워집니다.
4. **2단계 차등 침입 방어 · IP 추적 로그 · 1클릭 긴급 API 파기:**
   - **1단계 (외부 스캔·파일 탈취 탐색):** `/.env`, `/data`, `/.aws`, 비인증 `/export` 등을 찌른 공격자 IP를 즉시 24시간 자동 차단(`403`)하고 백엔드 메모리를 비운 뒤 별도 보안 로그에 IP·국가·시도 경로를 남깁니다(정상 로그인한 오너·팀원 업무는 중단되지 않음).
   - **2단계 (권한 우회 · 5분 내 다수 IP 집중 공격):** 원격 금고 조회를 즉시 끊는 전면 폐쇄(`Lockdown`)로 전환되어 상태가 `확인불가`로 잠깁니다. 오너는 추적 로그의 공격자 IP를 확인하고 **`기존 API 키 전체 즉시 파기 + 열쇠 차단`** 버튼 하나로 원격 금고의 기존 키 삭제와 모든 `agw_...` MCP 열쇠 무효화를 동시에 끝낼 수 있습니다.

---

## 3. 서버에 Gemini CLI · Claude CLI를 직접 설치해 연결하는 절차 (`PREFER_CLI_BRAIN=true`)

API 직접 호출 대신 서버에 설치된 공식 CLI(`gemini`, `claude`) 프로세스를 헤드리스로 기동하고 싶다면(2GB 이상 메모리 권장) 아래 절차를 따릅니다.

### 3-1. Node.js 20+ 및 두 CLI 설치

```bash
# Node.js LTS 설치 후 전역 CLI 설치
sudo npm install -g @google/gemini-cli @anthropic-ai/claude-code

# 설치 경로 확인
which gemini
which claude
```

### 3-2. 비루트 서비스 계정(`forgi`)으로 인증 등록

1. **API 키 방식(권장 · 세션 만료 없음):**
   위 2번의 `/etc/forginator/brain.env`에 `GEMINI_API_KEY`와 `ANTHROPIC_API_KEY`를 넣고 `PREFER_CLI_BRAIN=true`로 바꾸면 두 CLI가 해당 환경변수를 자동으로 읽어 비대화형(`-p`)으로 동작합니다.
2. **구독 계정 로그인 방식:**
   서비스 실행 계정(`sudo -u forgi -i`)으로 전환한 뒤 한 번 로그인 세션을 생성합니다.
   ```bash
   sudo -u forgi -i
   claude login
   gemini
   exit
   ```

### 3-3. 서버 내부 CLI 안전 호출 규격

Forginator의 `ai_brain.rs`는 명령어 주입(Command Injection)을 막기 위해 셸(`sh -c`)을 절대 쓰지 않고, 화이트리스트를 통과한 모델·강도 값만 배열 인자로 넘기며 기획서 본문은 표준 입력(`stdin`) 파이프로만 전달합니다.

| 웹 대분류 | 웹 중분류 (모델 드롭박스 · API 실시간 병합 지원) | 웹 소분류 (추론 강도) | 서버 내부 실행 규격 |
| --- | --- | --- | --- |
| `Gemini` | `Gemini 4 Carbon` (`gemini-4-carbon`) · `Gemini 4 Neon` (`gemini-4-neon`) · `Gemini 4 Argon` (`gemini-4-argon`) · `Gemini 4 Hydrogen` (`gemini-4-hydrogen`) · `Gemini Helium` · `Gemini 3.5 Flash` | `Low` · `Middle` · `High` · `Extreme` (`xhigh`) | `agy -p --model gemini-4-neon-high --effort high` 또는 `gemini --model <모델ID> -p` (API 모드 시 `thinkingLevel: LOW..XHIGH` + `/v1beta/models` 실시간 조회) |
| `Claude` | `Claude Fable 5.2` (`fable`) · `Claude Opus 5.5` (`opus`) · `Claude Sonnet 5.5` (`sonnet`) · `Claude Haiku 5.5` (`haiku`) · `Claude OpusPlan` (`opusplan`) | `Low` (`low`) · `Middle` (`medium`) · `High` (`high`) · `Extreme` (`xhigh` + `ultrathink`) · `Max` (`max`) | `claude -p --model <별칭> --effort <강도> --no-session-persistence --tools "" --output-format text` (API 모드 시 `output_config.effort` + `/v1/models` 실시간 조회) |

---

## 4. systemd 서비스 연결 및 차단 검증

`/etc/systemd/system/forgi.service` 예시:

```ini
[Unit]
Description=Forginator Closed Spec Vault & Remote MCP
After=network.target

[Service]
User=forgi
Group=forgi
WorkingDirectory=/var/lib/forginator
EnvironmentFile=/etc/forginator/brain.env
ExecStart=/usr/local/bin/forginator
Restart=always
RestartSec=3
NoNewPrivileges=true
ProtectSystem=strict
ReadWritePaths=/var/lib/forginator/data /tmp

[Install]
WantedBy=multi-user.target
```

기동 후 외부 다운로드 차단 검증:

```bash
# 1. 상태 확인 (200 ok)
curl -i http://127.0.0.1:3000/healthz

# 2. 민감 경로 침투 시험 (모두 403 Forbidden 반환 확인)
curl -i http://127.0.0.1:3000/.env
curl -i http://127.0.0.1:3000/data/accounts.json

# 3. 비인증 문서 다운로드 시험 (401 Unauthorized 반환 확인)
curl -i http://127.0.0.1:3000/api/docs/1/export
```
