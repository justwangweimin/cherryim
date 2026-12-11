#!/usr/bin/env bash
# =============================================================================
# CherryIM macOS 构建脚本
# 在 Mac 上直接构建 .dmg / .app（Tauri 2 的 macOS 包必须在 macOS 本机打包，
# 无法从 Windows/Linux 交叉产出 dmg；但在 Mac 上可一次产出多架构 universal 包）
#
# 用法见：./build-macos.sh --help
# =============================================================================

set -euo pipefail

# ---------- 颜色输出 ----------
if [ -t 1 ]; then
  C_RESET=$'\033[0m'; C_RED=$'\033[31m'; C_GREEN=$'\033[32m'
  C_YELLOW=$'\033[33m'; C_BLUE=$'\033[34m'; C_BOLD=$'\033[1m'
else
  C_RESET=''; C_RED=''; C_GREEN=''; C_YELLOW=''; C_BLUE=''; C_BOLD=''
fi
info()  { printf '%s[*]%s %b\n' "$C_BLUE" "$C_RESET" "$*"; }
ok()    { printf '%s[✓]%s %b\n' "$C_GREEN" "$C_RESET" "$*"; }
warn()  { printf '%s[!]%s %b\n' "$C_YELLOW" "$C_RESET" "$*"; }
die()   { printf '%s[✗]%s %b\n' "$C_RED" "$C_RESET" "$*" >&2; exit 1; }
step()  { printf '\n%s=== %s ===%s\n' "$C_BOLD" "$*" "$C_RESET"; }

# ---------- 定位项目根目录（脚本所在目录），允许从任意目录调用 ----------
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT"

CONFIG_DIR="$ROOT/src-tauri/configuration"
LOCAL_YAML="$CONFIG_DIR/local.yaml"
OUT_DIR="$ROOT/dist-macos"

# ---------- 默认值 ----------
ARCH="auto"          # auto | arm64 | x86_64 | universal
API_URL=""           # 可选：覆盖打包进客户端的后端 HTTP 地址
WS_URL=""            # 可选：覆盖 WebSocket 地址
SKIP_INSTALL=0
DEBUG_BUILD=0
CONFIG_BACKUP=""
TARGET=""
PROFILE="release"

usage() {
  cat <<'EOF'
CherryIM macOS 构建脚本

用法:
  ./build-macos.sh [选项]

选项:
  -a, --arch <arch>      目标架构: arm64 | x86_64 | universal | auto
                         arm64     Apple Silicon (M1/M2/M3...)
                         x86_64    Intel 芯片
                         universal 同时支持两种芯片（体积更大）
                         auto      按当前机器芯片自动选择（默认）
      --api-url <url>    覆盖打包进客户端的后端地址，如 http://122.192.110.215:18760
      --ws-url <url>     覆盖 WebSocket 地址，如 ws://122.192.110.215:18760/ws/ws
      --skip-install     跳过 pnpm install（依赖已装好时用）
      --debug            构建调试版（默认正式版）
  -h, --help             显示帮助

示例:
  # 本机芯片，默认配置（连 localhost:18760）
  ./build-macos.sh

  # 打包成通用版，并让客户端连外部服务器
  ./build-macos.sh --arch universal \
    --api-url http://122.192.110.215:18760 \
    --ws-url  ws://122.192.110.215:18760/ws/ws

产物位置:
  dist-macos/  下会存放构建出的 .dmg 与 .app

前置依赖（脚本会自动检查并给出安装提示）:
  Xcode Command Line Tools、Node.js >=20.19 (或 >=22.12)、pnpm >=10、Rust/rustup
EOF
}

# ---------- 参数解析 ----------
while [ "$#" -gt 0 ]; do
  case "$1" in
    -a|--arch)      ARCH="${2:?--arch 需要一个值}"; shift 2 ;;
    --api-url)      API_URL="${2:?--api-url 需要一个值}"; shift 2 ;;
    --ws-url)       WS_URL="${2:?--ws-url 需要一个值}"; shift 2 ;;
    --skip-install) SKIP_INSTALL=1; shift ;;
    --debug)        DEBUG_BUILD=1; shift ;;
    -h|--help)      usage; exit 0 ;;
    *)              die "未知参数: $1 （用 --help 查看用法）" ;;
  esac
done

# =============================================================================
# 1. 环境与前置依赖检查
# =============================================================================
step "1/6 环境检查"

[ "$(uname -s)" = "Darwin" ] || die "此脚本必须在 macOS 上运行（当前: $(uname -s)）。\n.dmg 无法从 Windows/Linux 产出，请在 Mac 上执行。"

# Xcode Command Line Tools（提供 clang / SDK / git）
if ! xcode-select -p >/dev/null 2>&1; then
  warn "未检测到 Xcode Command Line Tools，尝试安装…"
  xcode-select --install || true
  die "请先完成 Xcode Command Line Tools 安装后重新运行脚本。"
fi
ok "Xcode Command Line Tools: $(xcode-select -p)"

# Node.js 版本 ^20.19.0 || >=22.12.0
command -v node >/dev/null 2>&1 || die "未安装 Node.js，请先安装 Node 20.19+ 或 22.12+（推荐 nvm）。"
NODE_VER="$(node -p 'process.versions.node')"
if ! node -e 'const [a,b]=process.versions.node.split(".").map(Number); process.exit(((a===20&&b>=19)||(a===22&&b>=12)||a>22)?0:1)'; then
  die "Node.js 版本 $NODE_VER 过低，需要 ^20.19.0 或 >=22.12.0。"
fi
ok "Node.js: v$NODE_VER"

# pnpm >= 10
if ! command -v pnpm >/dev/null 2>&1; then
  warn "未检测到 pnpm，尝试通过 corepack 启用…"
  corepack enable 2>/dev/null || true
  corepack prepare pnpm@latest --activate 2>/dev/null || true
  command -v pnpm >/dev/null 2>&1 || die "请安装 pnpm >=10：npm i -g pnpm@latest"
fi
PNPM_VER="$(pnpm -v)"
[ "${PNPM_VER%%.*}" -ge 10 ] 2>/dev/null || die "pnpm 版本 $PNPM_VER 过低，需要 >=10：npm i -g pnpm@latest"
ok "pnpm: $PNPM_VER"

# Rust / rustup
command -v rustup >/dev/null 2>&1 || die "未安装 Rust，请执行：\n  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh\n然后重新打开终端运行本脚本。"
ok "Rust: $(rustc --version) / rustup: $(rustup --version 2>/dev/null | head -1)"

# 打包资源完整性
for f in src-tauri/tauri.macos.conf.json src-tauri/configuration/base.yaml src-tauri/icons/macos/light/icon.icns; do
  [ -f "$ROOT/$f" ] || die "缺少构建资源: $f"
done
[ -f "$LOCAL_YAML" ] || die "缺少配置文件: $LOCAL_YAML"
ok "项目文件与打包资源完整"

# ---------- 架构解析 ----------
case "$ARCH" in
  auto)
    HOST_ARCH="$(uname -m)"
    case "$HOST_ARCH" in
      arm64|aarch64) ARCH="arm64" ;;
      x86_64|amd64)  ARCH="x86_64" ;;
      *)             warn "无法识别架构 $HOST_ARCH，默认使用 universal"; ARCH="universal" ;;
    esac
    info "auto → $ARCH（当前机器: $HOST_ARCH）"
    ;;
  arm64|aarch64) ARCH="arm64" ;;
  x86_64|amd64)  ARCH="x86_64" ;;
  universal|uni) ARCH="universal" ;;
  *) die "无效架构: $ARCH （可选 arm64 / x86_64 / universal / auto）" ;;
esac

case "$ARCH" in
  arm64)     TARGET="aarch64-apple-darwin" ;;
  x86_64)    TARGET="x86_64-apple-darwin" ;;
  universal) TARGET="universal-apple-darwin" ;;
esac
[ "$DEBUG_BUILD" -eq 1 ] && PROFILE="debug"
ok "目标架构: $ARCH  (Rust target: $TARGET)  配置: $PROFILE"

# =============================================================================
# 2. 安装 Rust 编译目标
# =============================================================================
step "2/6 安装 Rust target"
if [ "$ARCH" = "universal" ]; then
  info "universal 需要同时安装两套 target…"
  rustup target add aarch64-apple-darwin x86_64-apple-darwin
else
  rustup target add "$TARGET"
fi
ok "Rust targets 就绪"

# =============================================================================
# 3. 注入服务器地址（可选）
# =============================================================================
if [ -n "$API_URL" ] || [ -n "$WS_URL" ]; then
  step "3/6 临时覆盖打包配置"
  CONFIG_BACKUP="$(mktemp "${TMPDIR:-/tmp}/cherryim-local-yaml.XXXXXX")"
  cp "$LOCAL_YAML" "$CONFIG_BACKUP"

  restore_config() {
    if [ -n "$CONFIG_BACKUP" ] && [ -f "$CONFIG_BACKUP" ]; then
      cp "$CONFIG_BACKUP" "$LOCAL_YAML" && rm -f "$CONFIG_BACKUP"
      info "已还原原始 local.yaml"
    fi
  }
  trap restore_config EXIT

  esc() { printf '%s' "$1" | sed -e 's/[\\|&]/\\&/g'; }
  if [ -n "$API_URL" ]; then
    sed -i '' "s|^  base_url:.*|  base_url: $(esc "$API_URL")|" "$LOCAL_YAML"
    info "base_url → $API_URL"
  fi
  if [ -n "$WS_URL" ]; then
    sed -i '' "s|^  ws_url:.*|  ws_url: $(esc "$WS_URL")|" "$LOCAL_YAML"
    info "ws_url → $WS_URL"
  fi
  ok "配置已临时写入（构建后自动还原）"
else
  step "3/6 使用现有打包配置（未覆盖服务器地址）"
  info "客户端将连接: $(grep -E 'base_url|ws_url' "$LOCAL_YAML" | tr '\n' ' ')"
fi

# =============================================================================
# 4. 安装前端依赖 + 构建
# =============================================================================
step "4/6 安装前端依赖"
if [ "$SKIP_INSTALL" -eq 1 ]; then
  info "已跳过 pnpm install（--skip-install）"
else
  pnpm install --frozen-lockfile
  ok "依赖安装完成"
fi

# =============================================================================
# 5. 执行 Tauri 打包
# =============================================================================
step "5/6 构建 .dmg（$ARCH）"
info "命令: pnpm tauri build --target $TARGET [--debug? $DEBUG_BUILD]"
info "首次构建 Rust 依赖较慢（约 5–15 分钟），请耐心等待…"

BUILD_ARGS=(tauri build --target "$TARGET")
[ "$DEBUG_BUILD" -eq 1 ] && BUILD_ARGS+=(--debug)

pnpm "${BUILD_ARGS[@]}"
ok "Tauri 构建完成"

# =============================================================================
# 6. 归集产物
# =============================================================================
step "6/6 归集产物"
BUNDLE_DIR="$ROOT/src-tauri/target/$TARGET/$PROFILE/bundle"
mkdir -p "$OUT_DIR"

DMG="$(find "$BUNDLE_DIR/dmg" -maxdepth 1 -type f -name '*.dmg' 2>/dev/null | head -1 || true)"
APP="$(find "$BUNDLE_DIR/macos" -maxdepth 1 -type d -name '*.app' 2>/dev/null | head -1 || true)"

[ -n "$DMG" ] || die "未找到 .dmg 产物，请检查构建日志。期望目录: $BUNDLE_DIR/dmg"
[ -n "$APP" ] || warn "未找到 .app 产物（dmg 已生成，一般不影响使用）"

cp -f "$DMG" "$OUT_DIR/"
if [ -n "$APP" ]; then
  rm -rf "$OUT_DIR/$(basename "$APP")"
  cp -R "$APP" "$OUT_DIR/"
fi

# 还原配置（若已覆盖）
restore_config 2>/dev/null || true
CONFIG_BACKUP=""

# ---------- 结果 ----------
step "构建完成"
printf '%s\n' "架构    : $ARCH ($TARGET)"
printf '%s\n' "配置    : $PROFILE"
printf '%s\n' "后端地址: $(grep -E 'base_url' "$LOCAL_YAML" | head -1 | sed 's/^ *//')"
printf '%s\n' "DMG     : $OUT_DIR/$(basename "$DMG")"
[ -n "$APP" ] && printf '%s\n' "APP     : $OUT_DIR/$(basename "$APP")"
printf '\n%s\n' "DMG 大小: $(du -h "$OUT_DIR/$(basename "$DMG")" | cut -f1)"

cat <<'EOF'

------------------------------------------------------------------
说明:
  1) 未配置 Apple Developer 签名证书时，Tauri 使用 ad-hoc 签名，
     本机可正常安装使用；发给别人时可能被 Gatekeeper 拦截。
     解决办法（用户本机执行）:
       xattr -cr /Applications/CherryIM.app
     或右键 → 打开 → 仍要打开。
  2) 如需正式分发（免拦截/公证），需在 tauri.macos.conf.json 的
     bundle.macOS 中配置 signingIdentity，并在构建时提供证书:
       export APPLE_SIGNING_IDENTITY="Developer ID Application: xxx"
  3) 若客户端要连外部服务器，推荐构建时用 --api-url / --ws-url
     注入；配置已打包进 app，构建后改外部文件不生效（除非放到
     Contents/MacOS/configuration 覆盖）。
------------------------------------------------------------------
EOF
