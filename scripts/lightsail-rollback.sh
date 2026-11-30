#!/usr/bin/env bash
#
# 逃生暗门：把生产退回上一次部署用的镜像。
#
# 为什么要先有这个东西，再谈「一键上线」：
# 出事的时候人最缺的是时间，而最贵的错误是「为了修它，先改一遍代码再发一次版」。
# 部署脚本每次上线前都会把当时在跑的镜像记进 `.previous_backend_image` /
# `.previous_web_image`（见 lightsail-deploy.sh），但那两条记录此前只能靠人
# `cat` 出来再手拼 docker 命令——等于有暗道没台阶。这个脚本就是那段台阶。
#
#   bash scripts/lightsail-rollback.sh --list
#   bash scripts/lightsail-rollback.sh --dry-run          # 只打印计划
#   bash scripts/lightsail-rollback.sh                    # 后端 + 前端都退
#   bash scripts/lightsail-rollback.sh --service backend  # 只退后端
#
# 它刻意不做什么：
#   * 不动数据库。回滚代码不等于回滚迁移，把这两个捆在一起是最容易丢数据的设计。
#   * 不猜镜像。记录为空就停下报错，绝不悄悄退到 `:latest`。
#   * 不静默改记录。健康检查通过之后才把 `.current_*` 翻回去；失败了记录原样留着，
#     免得下次部署拿到一个「以为在跑、其实没起来」的镜像。
set -euo pipefail

APP_DIR="${APP_DIR:-$HOME/roselet}"
ENV_FILE="${ENV_FILE:-.env.production}"
COMPOSE_FILE="${COMPOSE_FILE:-deploy/lightsail/docker-compose.backend.yml}"
COMPOSE_PROJECT_NAME="${COMPOSE_PROJECT_NAME:-roselet}"
HEALTH_URL="${HEALTH_URL:-http://127.0.0.1:3001/health}"
WEB_HEALTH_URL="${WEB_HEALTH_URL:-http://127.0.0.1:3000/}"

SERVICE="both"
DRY_RUN=0

usage() {
  sed -n '2,26p' "$0" | sed 's/^# \{0,1\}//'
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --service) SERVICE="${2:-}"; shift 2 ;;
    --dry-run) DRY_RUN=1; shift ;;
    --list) MODE=list; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "未知参数：$1" >&2; exit 2 ;;
  esac
done

case "$SERVICE" in
  both|backend|web) ;;
  *) echo "--service 只能是 backend / web / both" >&2; exit 2 ;;
esac

cd "$APP_DIR"

record_path() {
  case "$1" in
    backend) printf '.previous_backend_image' ;;
    web) printf '.previous_web_image' ;;
  esac
}

current_path() {
  case "$1" in
    backend) printf '.current_backend_image' ;;
    web) printf '.current_web_image' ;;
  esac
}

url_for() {
  case "$1" in
    backend) printf '%s' "$HEALTH_URL" ;;
    web) printf '%s' "$WEB_HEALTH_URL" ;;
  esac
}

# 每个服务各自判断「值不值得退」：
#   有记录、且记录与当前在跑的不是同一个镜像。
rollback_worthy() {
  local svc="$1" previous current
  previous="$(cat "$(record_path "$svc")" 2>/dev/null || true)"
  current="$(cat "$(current_path "$svc")" 2>/dev/null || true)"

  if [[ -z "$previous" ]]; then
    echo "  $svc: 没有 .previous_*_image 记录，跳过" >&2
    return 1
  fi
  if [[ "$previous" == "$current" ]]; then
    echo "  $svc: 上一个镜像就是当前镜像（$current），无需回退" >&2
    return 1
  fi
  return 0
}

if [[ "${MODE:-}" == "list" ]]; then
  printf '%-8s %-58s %s\n' "服务" "当前" "上一个"
  for svc in backend web; do
    current="$(cat "$(current_path "$svc")" 2>/dev/null || echo '-')"
    previous="$(cat "$(record_path "$svc")" 2>/dev/null || echo '-')"
    printf '%-8s %-58s %s\n' "$svc" "$current" "$previous"
  done
  exit 0
fi

if [[ ! -f "$ENV_FILE" ]]; then
  echo "缺少 $APP_DIR/$ENV_FILE" >&2
  exit 1
fi
if [[ ! -f "$COMPOSE_FILE" ]]; then
  echo "缺少 $APP_DIR/$COMPOSE_FILE" >&2
  exit 1
fi

TARGETS=()
if [[ "$SERVICE" == "both" ]]; then
  for svc in backend web; do
    if rollback_worthy "$svc"; then TARGETS+=("$svc"); fi
  done
else
  if rollback_worthy "$SERVICE"; then TARGETS+=("$SERVICE"); fi
fi

if [[ ${#TARGETS[@]} -eq 0 ]]; then
  echo "没有可回退的服务。" >&2
  exit 1
fi

echo "回退计划：${TARGETS[*]}"
for svc in "${TARGETS[@]}"; do
  echo "  $svc: $(cat "$(current_path "$svc")" 2>/dev/null || echo '-')  →  $(cat "$(record_path "$svc")")"
done
echo "  （数据库迁移不回退；需要的话另行处理）"

if [[ "$DRY_RUN" == "1" ]]; then
  echo "dry-run：什么都没改。"
  exit 0
fi

# 回退前先确认那个镜像真的在本机（或能拉下来）。
# 这一条是整套东西的要点：**在需要它之前，先证明它存在。**
# 等到出事才发现 compose 指向一个从没拉过的 tag，等于没有逃生通道。
for svc in "${TARGETS[@]}"; do
  image="$(cat "$(record_path "$svc")")"
  if sudo docker image inspect "$image" >/dev/null 2>&1; then
    echo "$svc: 镜像已在本机 —— $image"
  else
    echo "$svc: 本机没有 $image，尝试拉取……"
    if ! sudo docker pull "$image"; then
      echo "$svc: 拉取失败，放弃回退（记录未改动）" >&2
      exit 1
    fi
  fi
done

declare -a ROLLED_BACK=()
declare -a FAILED=()

for svc in "${TARGETS[@]}"; do
  previous="$(cat "$(record_path "$svc")")"
  replaced="$(cat "$(current_path "$svc")" 2>/dev/null || true)"

  echo "── 回退 $svc → $previous"

  # 只换要回退的那个服务；另一个沿用记录里的当前镜像。
  # 传空字符串会让 compose 校验整个 project 失败（deploy 脚本里同一个坑）。
  backend_image="$(cat .current_backend_image 2>/dev/null || true)"
  web_image="$(cat .current_web_image 2>/dev/null || true)"
  case "$svc" in
    backend) backend_image="$previous" ;;
    web) web_image="$previous" ;;
  esac

  if ! sudo env BACKEND_IMAGE="$backend_image" WEB_IMAGE="$web_image" \
       COMPOSE_PROJECT_NAME="$COMPOSE_PROJECT_NAME" \
       docker compose --env-file "$ENV_FILE" -f "$COMPOSE_FILE" up -d "$svc"; then
    echo "$svc: docker compose up 失败，记录未改动" >&2
    FAILED+=("$svc")
    continue
  fi

  ok=false
  for _ in {1..30}; do
    if curl -fsS "$(url_for "$svc")" >/dev/null 2>&1; then
      ok=true
      break
    fi
    sleep 2
  done

  if [[ "$ok" != "true" ]]; then
    echo "$svc: 健康检查未通过（$(url_for "$svc")），记录未改动" >&2
    sudo env COMPOSE_PROJECT_NAME="$COMPOSE_PROJECT_NAME" \
      docker compose --env-file "$ENV_FILE" -f "$COMPOSE_FILE" logs --tail=80 "$svc" >&2 || true
    FAILED+=("$svc")
    continue
  fi

  # 记两笔账：当前镜像翻回去；上一个镜像记成刚被换下的那个，
  # 这样「退过头了」还能再退回来一次，而不是只能重新部署。
  echo "$previous" > "$(current_path "$svc")"
  if [[ -n "$replaced" ]]; then
    echo "$replaced" > "$(record_path "$svc")"
  fi
  ROLLED_BACK+=("$svc")
  echo "$svc: 已回退并通过健康检查"
done

echo
if [[ ${#ROLLED_BACK[@]} -gt 0 ]]; then
  echo "已回退：${ROLLED_BACK[*]}"
fi
if [[ ${#FAILED[@]} -gt 0 ]]; then
  echo "回退失败：${FAILED[*]}（可重跑本脚本，或改用 docker compose up 指定具体镜像）" >&2
  exit 1
fi

echo "当前状态："
for svc in backend web; do
  printf '  %-8s %s\n' "$svc" "$(cat "$(current_path "$svc")" 2>/dev/null || echo '-')"
done
