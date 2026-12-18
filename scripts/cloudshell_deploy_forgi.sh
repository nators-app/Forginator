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

# CloudShell 기본 리전이 시드니(ap-southeast-2)로 열려 있어도 서울(ap-northeast-2) 서버로 고정합니다.
REGION="${FORGI_REGION:-ap-northeast-2}"
REPO_URL="${FORGI_REPO_URL:-https://github.com/nators-app/Forginator.git}"
PUBLIC_URL="${FORGI_PUBLIC_ORIGIN:-https://forgi.nators.app}"

# 직전 실행에서 시드니 인스턴스에 임시 생성된 forgi.service 가 있다면 깔끔히 중지·정리합니다.
if [[ "${CLEAN_SYDNEY:-1}" == "1" ]]; then
  SYD_INST="$(aws lightsail get-instances --region ap-southeast-2 --query 'instances[?name==`ckn-db-sydney`]|[0].name' --output text 2>/dev/null || true)"
  if [[ "$SYD_INST" == "ckn-db-sydney" ]]; then
    SYD_DIR="$(mktemp -d /tmp/forgi-syd.XXXXXX)"
    if aws lightsail get-instance-access-details --region ap-southeast-2 --instance-name ckn-db-sydney --protocol ssh --output json > "$SYD_DIR/a.json" 2>/dev/null; then
      S_U="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["accessDetails"]["username"])' "$SYD_DIR/a.json")"
      S_IP="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["accessDetails"]["ipAddress"])' "$SYD_DIR/a.json")"
      python3 -c 'import json,sys; d=json.load(open(sys.argv[1]))["accessDetails"]; open(sys.argv[2],"w").write(d["privateKey"]); open(sys.argv[3],"w").write(d["certKey"])' "$SYD_DIR/a.json" "$SYD_DIR/k" "$SYD_DIR/c.pub"
      chmod 600 "$SYD_DIR/k" "$SYD_DIR/c.pub"
      ssh -i "$SYD_DIR/k" -o "CertificateFile=$SYD_DIR/c.pub" -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=8 "${S_U}@${S_IP}" \
        "if sudo test -f /etc/systemd/system/forgi.service; then sudo systemctl disable --now forgi >/dev/null 2>&1 || true; sudo rm -rf /etc/systemd/system/forgi.service /etc/systemd/system/forgi.service.d /usr/local/bin/forginator; sudo systemctl daemon-reload; fi" 2>/dev/null || true
    fi
    rm -rf "$SYD_DIR"
  fi
fi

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
if [[ -x "/tmp/forginator-cargo/bin/cargo" ]]; then
  export RUSTUP_HOME="/tmp/forginator-rustup"
  export CARGO_HOME="/tmp/forginator-cargo"
  export PATH="$CARGO_HOME/bin:$PATH"
elif [[ -x "$HOME/.cargo/bin/cargo" ]]; then
  export PATH="$HOME/.cargo/bin:$PATH"
fi

if [[ ! -f "$CARGO_TARGET_DIR/release/forginator" ]] && ! command -v cargo >/dev/null 2>&1; then
  export RUSTUP_HOME="/tmp/forginator-rustup"
  export CARGO_HOME="/tmp/forginator-cargo"
  export PATH="$CARGO_HOME/bin:$PATH"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
  rustup target add wasm32-unknown-unknown
fi

echo "[3/6] 최신 GitHub main 소스 확인 및 순정 Rust(WASM + 서버) 릴리스 바이너리 준비 중..."
SRC_DIR="/tmp/forginator-src"
BIN_PATH="$CARGO_TARGET_DIR/release/forginator"
STAMP_FILE="$CARGO_TARGET_DIR/.built_commit"
REMOTE_SHA="$(git ls-remote "$REPO_URL" refs/heads/main 2>/dev/null | awk '{print $1}' || true)"
BUILT_SHA="$(cat "$STAMP_FILE" 2>/dev/null || true)"

if [[ ! -f "$BIN_PATH" || "${FORCE_REBUILD:-0}" == "1" || ( -n "$REMOTE_SHA" && "$REMOTE_SHA" != "$BUILT_SHA" ) ]]; then
  rm -rf "$SRC_DIR"
  git clone --depth 1 "$REPO_URL" "$SRC_DIR"
  mkdir -p "$CARGO_TARGET_DIR"
  ln -sfn "$CARGO_TARGET_DIR" "$SRC_DIR/target"
  cd "$SRC_DIR"

  cargo build --release -p spec-wasm --target wasm32-unknown-unknown
  cargo build --release -p spec-server
  git rev-parse HEAD > "$STAMP_FILE"
else
  echo " -> 최신 커밋(${BUILT_SHA:0:7}) 바이너리를 재사용합니다: $BIN_PATH"
fi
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

echo "[5/6] 조립된 바이너리를 서버로 전송하고 Cloudflare 터널 포트와 forgi 서비스를 맞춥니다..."
# 터널 로그에 forgi.nators.app 의 목표 포트가 찍히도록 외부 요청을 1회 먼저 발생시킵니다.
curl -s -o /dev/null "${PUBLIC_URL}/healthz" || true
scp "${SSH_OPTS[@]}" "$BIN_PATH" "${SSH_USER}@${SSH_IP}:/tmp/forginator.new"

ssh "${SSH_OPTS[@]}" "${SSH_USER}@${SSH_IP}" "PUBLIC_URL='$PUBLIC_URL' bash -s" <<'REMOTE_EOF'
set -euo pipefail

# 0) 서버에 이미 만들어져 있던 forgi 관련 서비스·폴더·터널 포트 탐색 (비밀값은 절대 출력하지 않음)
echo " -> 실행 중인 관련 서비스 확인:"
sudo systemctl list-unit-files --type=service | grep -iE 'forgi|todo|cloudflared|caddy|nginx' || true

UNIT_FILE=""
for candidate in /etc/systemd/system/forgi.service /etc/systemd/system/forginator.service /lib/systemd/system/forgi.service; do
  if sudo test -f "$candidate"; then
    UNIT_FILE="$candidate"
    break
  fi
done

# 1) Cloudflare 터널(로컬 yml 또는 원격 관리형 journalctl 로그) / Nginx 에서 forgi.nators.app 이 가리키는 정확한 포트 추출
DETECTED_PORT="$(sudo grep -RhoE -A 4 'forgi\.nators\.app' /etc/cloudflared /root/.cloudflared /home/*/.cloudflared /etc/nginx /etc/caddy 2>/dev/null | grep -oE '(localhost|127\.0\.0\.1):[0-9]+' | head -n 1 | cut -d: -f2 || true)"

if [[ -z "$DETECTED_PORT" ]]; then
  # 원격 대시보드형 cloudflared 터널은 502 발생 시 journalctl 에 dial tcp 127.0.0.1:<PORT> 를 남깁니다.
  DETECTED_PORT="$(sudo journalctl -u 'cloudflared*' -n 50 --no-pager 2>/dev/null | grep -i 'forgi' | grep -oE '(localhost|127\.0\.0\.1):[0-9]+' | tail -n 1 | cut -d: -f2 || true)"
fi
if [[ -z "$DETECTED_PORT" ]]; then
  DETECTED_PORT="$(sudo journalctl -u 'cloudflared*' -n 30 --no-pager 2>/dev/null | grep 'connection refused' | grep -oE '(localhost|127\.0\.0\.1):[0-9]+' | tail -n 1 | cut -d: -f2 || true)"
fi

# 기존 서비스 파일이나 환경파일에 적힌 PORT 도 확인
UNIT_PORT=""
if [[ -n "$UNIT_FILE" ]]; then
  UNIT_PORT="$(sudo grep -oE 'PORT=[0-9]+' "$UNIT_FILE" | head -n 1 | cut -d= -f2 || true)"
  ENV_F="$(sudo grep -E '^EnvironmentFile=' "$UNIT_FILE" | head -n 1 | cut -d= -f2- | sed 's/^-//' || true)"
  if [[ -z "$UNIT_PORT" && -n "$ENV_F" ]] && sudo test -f "$ENV_F"; then
    UNIT_PORT="$(sudo grep -E '^PORT=' "$ENV_F" | head -n 1 | cut -d= -f2 | tr -d ' "\r' || true)"
  fi
fi

TARGET_PORT="${DETECTED_PORT:-${UNIT_PORT:-8097}}"
echo " -> 감지된 터널 포트: [${DETECTED_PORT:-없음}], 서비스 지정 포트: [${UNIT_PORT:-없음}] => 적용 포트: ${TARGET_PORT}"

if [[ -n "$UNIT_FILE" ]]; then
  SERVICE_NAME="$(basename "$UNIT_FILE" .service)"
  RAW_EXEC="$(sudo grep -E '^ExecStart=' "$UNIT_FILE" | head -n 1 | cut -d= -f2- | awk '{print $1}')"
  TARGET_BIN="${RAW_EXEC:-/usr/local/bin/forginator}"

  sudo mkdir -p "/etc/systemd/system/${SERVICE_NAME}.service.d"
  sudo tee "/etc/systemd/system/${SERVICE_NAME}.service.d/public-origin.conf" >/dev/null <<DROPIN_EOF
[Service]
Environment="PUBLIC_ORIGIN=${PUBLIC_URL}"
Environment="PORT=${TARGET_PORT}"
DROPIN_EOF

  sudo mkdir -p "$(dirname "$TARGET_BIN")"
  sudo install -m 0755 /tmp/forginator.new "$TARGET_BIN"
  rm -f /tmp/forginator.new

  sudo systemctl daemon-reload
  sudo systemctl enable "$SERVICE_NAME" >/dev/null 2>&1 || true
  sudo systemctl restart "$SERVICE_NAME"
else
  SERVICE_NAME="forgi"
  TARGET_BIN="/usr/local/bin/forginator"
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

  sudo mkdir -p "/etc/systemd/system/forgi.service.d"
  sudo tee "/etc/systemd/system/forgi.service.d/public-origin.conf" >/dev/null <<DROPIN_EOF
[Service]
Environment="PUBLIC_ORIGIN=${PUBLIC_URL}"
Environment="PORT=${TARGET_PORT}"
DROPIN_EOF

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
echo " -> 현재 열려 있는 로컬 리스닝 포트 목록:"
sudo ss -tlnp | grep -E 'forgi|todo|node|cloudflared|nginx' || true
echo " -> 서버 내부 헬스체크 (127.0.0.1:${TARGET_PORT}/healthz): $(curl -fsS "http://127.0.0.1:${TARGET_PORT}/healthz")"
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
