#!/usr/bin/env bash
# ==============================================================================
# Forginator 1-Line AWS CloudShell -> Lightsail Safe Deploy Script
# - 1GB 소형 운영 서버(기존 서비스 가동 중)에 메모리 부담을 주지 않도록
#   AWS CloudShell(/tmp 대용량 임시 볼륨)에서 순정 Rust + WASM 바이너리를 조립한 뒤
#   단기(Ephemeral) Lightsail SSH 인증서로 `forgi` 서비스 바이너리만 무중단 교체합니다.
# - 기존 서비스(cooknator, todo, cloudflared 등) 및 서버에 이미 생성된 MCP_TUNNEL_SECRET 은
#   절대 덮어쓰거나 건드리지 않습니다.
# ==============================================================================
set -euo pipefail

REGION="${AWS_REGION:-ap-northeast-2}"
REPO_URL="${FORGI_REPO_URL:-https://github.com/nators-app/Forginator.git}"
PUBLIC_URL="${FORGI_PUBLIC_ORIGIN:-https://forgi.nators.app}"

echo "[1/6] 서울(${REGION}) Lightsail 대상 인스턴스 조회 중..."
INSTANCE_NAME="${LIGHTSAIL_INSTANCE:-$(aws lightsail get-instances --region "$REGION" --query 'instances[?state.name==`running`]|[0].name' --output text)}"
if [[ -z "$INSTANCE_NAME" || "$INSTANCE_NAME" == "None" ]]; then
  echo "오류: ${REGION} 리전에서 실행 중인 Lightsail 인스턴스를 찾지 못했습니다."
  exit 1
fi
echo " -> 대상 인스턴스 확인됨: ${INSTANCE_NAME}"

echo "[2/6] CloudShell 빌드 도구(gcc, git, rustup, wasm32) 점검 중..."
if ! command -v cc >/dev/null 2>&1; then
  if command -v dnf >/dev/null 2>&1; then
    sudo dnf install -y gcc git python3 >/dev/null
  elif command -v yum >/dev/null 2>&1; then
    sudo yum install -y gcc git python3 >/dev/null
  fi
fi

# CloudShell $HOME 은 1GB 한도가 있으므로 빌드 산출물은 /tmp 대용량 공간에 둡니다.
export CARGO_TARGET_DIR="/tmp/forginator-target"
if [[ -x "$HOME/.cargo/bin/cargo" ]]; then
  export PATH="$HOME/.cargo/bin:$PATH"
fi

if ! command -v cargo >/dev/null 2>&1; then
  export RUSTUP_HOME="/tmp/forginator-rustup"
  export CARGO_HOME="/tmp/forginator-cargo"
  export PATH="$CARGO_HOME/bin:$PATH"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
fi
rustup target add wasm32-unknown-unknown

echo "[3/6] 최신 GitHub main 소스 다운로드 및 순정 Rust(WASM + 서버) 릴리스 조립 중..."
SRC_DIR="/tmp/forginator-src"
rm -rf "$SRC_DIR"
git clone --depth 1 "$REPO_URL" "$SRC_DIR"
mkdir -p "$CARGO_TARGET_DIR"
ln -sfn "$CARGO_TARGET_DIR" "$SRC_DIR/target"
cd "$SRC_DIR"

cargo build --release -p spec-wasm --target wasm32-unknown-unknown
cargo build --release -p spec-server

BIN_PATH="$CARGO_TARGET_DIR/release/forginator"
if [[ ! -f "$BIN_PATH" ]]; then
  echo "오류: 빌드된 forginator 바이너리를 찾을 수 없습니다."
  exit 1
fi
ls -lh "$BIN_PATH"

echo "[4/6] Lightsail 단기 SSH 인증서 발급 및 서버의 기존 forgi 설정 확인 중..."
SSH_DIR="$(mktemp -d /tmp/forgi-ssh.XXXXXX)"
trap 'rm -rf "$SSH_DIR"' EXIT

aws lightsail get-instance-access-details \
  --region "$REGION" \
  --instance-name "$INSTANCE_NAME" \
  --protocol ssh \
  --output json > "$SSH_DIR/access.json"

SSH_USER="$(python3 -c 'import json,sys; d=json.load(open(sys.argv[1]))["accessDetails"]; print(d["username"])' "$SSH_DIR/access.json")"
SSH_IP="$(python3 -c 'import json,sys; d=json.load(open(sys.argv[1]))["accessDetails"]; print(d["ipAddress"])' "$SSH_DIR/access.json")"
python3 -c 'import json,sys; d=json.load(open(sys.argv[1]))["accessDetails"]; open(sys.argv[2],"w").write(d["privateKey"]); open(sys.argv[3],"w").write(d["certKey"])' \
  "$SSH_DIR/access.json" "$SSH_DIR/id_rsa" "$SSH_DIR/id_rsa-cert.pub"
chmod 600 "$SSH_DIR/id_rsa" "$SSH_DIR/id_rsa-cert.pub"

SSH_OPTS=(-i "$SSH_DIR/id_rsa" -o "CertificateFile=$SSH_DIR/id_rsa-cert.pub" -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=15)

echo "[5/6] 조립된 바이너리를 서버로 전송하고 forgi 서비스만 안전하게 기동합니다..."
scp "${SSH_OPTS[@]}" "$BIN_PATH" "${SSH_USER}@${SSH_IP}:/tmp/forginator.new"

ssh "${SSH_OPTS[@]}" "${SSH_USER}@${SSH_IP}" "PUBLIC_URL='$PUBLIC_URL' bash -s" <<'REMOTE_EOF'
set -euo pipefail

# 1) 기존에 등록된 forgi.service 가 있으면 그 ExecStart 경로와 포트를 그대로 존중합니다.
UNIT_FILE=""
for candidate in /etc/systemd/system/forgi.service /etc/systemd/system/forginator.service; do
  if sudo test -f "$candidate"; then
    UNIT_FILE="$candidate"
    break
  fi
done

# cloudflared 터널 설정에 연결된 forgi.nators.app 로컬 포트가 있으면 자동 감지 (기본 3000)
DETECTED_PORT="$(sudo grep -RhoE -A 3 'forgi\.nators\.app' /etc/cloudflared /root/.cloudflared /home/*/.cloudflared 2>/dev/null | grep -oE 'localhost:[0-9]+|127\.0\.0\.1:[0-9]+' | head -n 1 | cut -d: -f2 || true)"
TARGET_PORT="${DETECTED_PORT:-3000}"

if [[ -n "$UNIT_FILE" ]]; then
  SERVICE_NAME="$(basename "$UNIT_FILE" .service)"
  RAW_EXEC="$(sudo grep -E '^ExecStart=' "$UNIT_FILE" | head -n 1 | cut -d= -f2- | awk '{print $1}')"
  TARGET_BIN="${RAW_EXEC:-/usr/local/bin/forginator}"
  UNIT_PORT="$(sudo grep -oE 'PORT=[0-9]+' "$UNIT_FILE" | head -n 1 | cut -d= -f2 || true)"
  if [[ -n "$UNIT_PORT" ]]; then
    TARGET_PORT="$UNIT_PORT"
  fi
  echo " -> 기존 등록된 서비스 발견: ${SERVICE_NAME} (바이너리 위치: ${TARGET_BIN}, 포트: ${TARGET_PORT})"

  # 외부 환경파일이나 서비스 내에 PUBLIC_ORIGIN 이 빠져 있으면 Cloudflare Tunnel Host 검증 통과용 드롭인만 안전하게 추가합니다.
  ENV_FILE_PATH="$(sudo grep -E '^EnvironmentFile=' "$UNIT_FILE" | head -n 1 | cut -d= -f2- | sed 's/^-//' || true)"
  HAS_ORIGIN="0"
  if sudo grep -q 'PUBLIC_ORIGIN=' "$UNIT_FILE" 2>/dev/null; then
    HAS_ORIGIN="1"
  elif [[ -n "$ENV_FILE_PATH" ]] && sudo test -f "$ENV_FILE_PATH" && sudo grep -q 'PUBLIC_ORIGIN=' "$ENV_FILE_PATH" 2>/dev/null; then
    HAS_ORIGIN="1"
  fi
  if [[ "$HAS_ORIGIN" == "0" ]]; then
    sudo mkdir -p "/etc/systemd/system/${SERVICE_NAME}.service.d"
    sudo tee "/etc/systemd/system/${SERVICE_NAME}.service.d/public-origin.conf" >/dev/null <<DROPIN_EOF
[Service]
Environment="PUBLIC_ORIGIN=${PUBLIC_URL}"
DROPIN_EOF
  fi

  sudo mkdir -p "$(dirname "$TARGET_BIN")"
  sudo install -m 0755 /tmp/forginator.new "$TARGET_BIN"
  rm -f /tmp/forginator.new

  sudo systemctl daemon-reload
  sudo systemctl enable "$SERVICE_NAME" >/dev/null 2>&1 || true
  sudo systemctl restart "$SERVICE_NAME"
else
  SERVICE_NAME="forgi"
  TARGET_BIN="/usr/local/bin/forginator"
  echo " -> 신규 forgi.service 생성 (포트: ${TARGET_PORT})"

  sudo mkdir -p /etc/forginator /var/lib/forginator/data
  if ! sudo test -f /etc/forginator/brain.env; then
    RAND_SEC="$(openssl rand -hex 32)"
    sudo tee /etc/forginator/brain.env >/dev/null <<ENV_EOF
PORT=${TARGET_PORT}
DATA_DIR=/var/lib/forginator/data
PUBLIC_ORIGIN=${PUBLIC_URL}
ALLOW_SIGNUP=false
MCP_TUNNEL_SECRET=${RAND_SEC}
ENV_EOF
    sudo chmod 600 /etc/forginator/brain.env
  fi

  sudo install -m 0755 /tmp/forginator.new "$TARGET_BIN"
  rm -f /tmp/forginator.new

  sudo tee /etc/systemd/system/forgi.service >/dev/null <<SVC_EOF
[Unit]
Description=Forginator Closed Spec Vault & Remote MCP
After=network.target

[Service]
Type=simple
WorkingDirectory=/var/lib/forginator
EnvironmentFile=/etc/forginator/brain.env
ExecStart=/usr/local/bin/forginator
Restart=always
RestartSec=3

[Install]
WantedBy=multi-user.target
SVC_EOF

  sudo systemctl daemon-reload
  sudo systemctl enable --now forgi
fi

sleep 2
sudo systemctl is-active "$SERVICE_NAME"
# 서비스가 실제 바인딩한 포트 확인 후 로컬 헬스체크
ACTUAL_PORT="$(sudo ss -tlnp | grep forgi | grep -oE ':[0-9]+' | head -n 1 | tr -d ':' || echo "$TARGET_PORT")"
echo " -> 서버 내부 헬스체크 (127.0.0.1:${ACTUAL_PORT}/healthz): $(curl -fsS "http://127.0.0.1:${ACTUAL_PORT}/healthz")"
REMOTE_EOF

echo "[6/6] 외부 도메인(${PUBLIC_URL}/healthz) 연결 확인 중..."
sleep 2
EXT_RES="$(curl -fsS "${PUBLIC_URL}/healthz" || true)"
if [[ "$EXT_RES" == "ok" ]]; then
  echo "=================================================================="
  echo " 배포 완료: ${PUBLIC_URL} 정상 가동 확인 (/healthz -> ok)"
  echo " 브라우저에서 ${PUBLIC_URL} 에 접속해 첫 오너 계정을 등록하세요."
  echo "=================================================================="
else
  echo "서버 내부 forgi 서비스는 정상 기동되었으나 외부 터널 응답 확인이 필요합니다: [${EXT_RES}]"
fi
