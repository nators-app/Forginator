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

> **1GB 메모리 소형 서버 운영 팁:** `GEMINI_API_KEY`와 `ANTHROPIC_API_KEY`만 위 파일에 넣어 두면(`PREFER_CLI_BRAIN=false`), Node.js 런타임을 띄우지 않고도 4MB 순정 Rust 서버가 직접 Gemini 3/2.5 API와 Claude Extended Thinking API를 호출하므로 추가 메모리가 거의 들지 않습니다.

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

| 웹 대분류 | 웹 중분류 (모델 드롭박스) | 웹 소분류 (추론 강도) | 서버 내부 실행 규격 |
| --- | --- | --- | --- |
| `Gemini` | `Gemini 3.1 Pro` / `Gemini 3 Flash` / `Gemini 2.5 Pro` / `Gemini 2.5 Flash` | `Low` · `Middle` · `High` | `gemini --model <모델ID> -p ...` (API 모드 시 `thinkingLevel` / `thinkingBudget` 자동 매핑) |
| `Claude` | `Claude Opus 4.6` (`opus`) / `Claude Sonnet 4.6` (`sonnet`) / `Claude OpusPlan` (`opusplan`) / `Claude Haiku 4.5` (`haiku`) | `Low` (`low`) · `Middle` (`medium`) · `High` (`high`) · `Extreme` (`xhigh` + `ultrathink`) · `Max` (`max` / 32k Thinking) | `claude -p --model <별칭> --effort <강도> --output-format text` (`stdin` 격리 전달) |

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
