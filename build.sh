#!/usr/bin/env bash
# =============================================================================
# 一条命令产出 Android HAL 单二进制 —— 无需 NDK / AOSP / cargo-ndk / 手工配置
#
#   ./build.sh                 # arm64（真机 / 模拟器默认）
#   ./build.sh armv7           # 32 位 ARM
#   ./build.sh x86_64          # x86_64 模拟器
#   ./build.sh x86             # 32 位 x86 模拟器
#   ./build.sh arm64 --features foo    # 额外 cargo 参数透传
#
# 产物：完全静态链接的单个 ELF（自带 CRT + libc），推到设备即可运行。
# Binder 是纯内核 ABI（/dev/binderfs ioctl），不依赖 bionic，
# 因此静态 musl 产物与 Android 内核天然兼容。
# =============================================================================
set -euo pipefail
cd "$(dirname "$0")"

usage() {
  echo "usage: ./build.sh [arm64|armv7|x86_64|x86] [extra cargo args...]"
}

ARCH="${1:-arm64}"
if [ $# -gt 0 ]; then shift; fi
case "$ARCH" in
  arm64|aarch64|aarch64-linux-android) TARGET="aarch64-unknown-linux-musl" ;;
  armv7|arm|armv7-linux-androideabi)   TARGET="armv7-unknown-linux-musleabihf" ;;
  x86_64|amd64|x86_64-linux-android)   TARGET="x86_64-unknown-linux-musl" ;;
  x86|i686|i386|i686-linux-android)    TARGET="i686-unknown-linux-musl" ;;
  -h|--help|help) usage; exit 0 ;;
  *) echo "error: 不支持的架构: $ARCH"; usage; exit 1 ;;
esac

export PATH="$HOME/.cargo/bin:$PATH"
command -v cargo   >/dev/null 2>&1 || { echo "error: 未找到 cargo，先装 Rust: curl https://sh.rustup.rs | sh"; exit 1; }
command -v readelf >/dev/null 2>&1 || { echo "error: 未找到 readelf (binutils)"; exit 1; }

echo "==> [1/3] 安装目标 std: $TARGET"
rustup target add "$TARGET" >/dev/null

# 交叉链接用 Rust 自带 rust-lld —— 不需要 NDK 的 clang/lld
export RUSTFLAGS="-C linker=rust-lld -C linker-flavor=ld.lld"

echo "==> [2/3] 编译 HAL 二进制"
cargo build --release --target "$TARGET" "$@"

BIN="target/$TARGET/release/example-hal-server"
CLIENT="target/$TARGET/release/example-hal-client"

echo "==> [3/3] 校验产物"
ENTRY="$(readelf -h "$BIN" | sed -n 's/.*Entry point address:\s*//p')"
INTERP="$(readelf -l "$BIN" | sed -n 's/.*Requesting program interpreter: \(.*\)\]/\1/p')"
SIZE="$(du -h "$BIN" | cut -f1)"
echo "    ELF       : $(readelf -h "$BIN" | sed -n 's/^\s*Class:\s*//p') / $(readelf -h "$BIN" | sed -n 's/^\s*Machine:\s*//p')"
echo "    Entry     : $ENTRY"
echo "    链接方式  : $([ -z "$INTERP" ] && echo '静态（自包含，无解释器依赖）' || echo "$INTERP")"
echo "    大小      : $SIZE"
[ "$ENTRY" != "0x0" ] || { echo "error: 入口点为 0，产物不可运行"; exit 1; }

echo
echo "==> 完成。产物："
echo "    $BIN    # HAL 服务（单二进制）"
echo "    $CLIENT    # 调试客户端"
echo
echo "部署： adb push $BIN /data/local/tmp/example-hal-server"
echo "       adb shell /data/local/tmp/example-hal-server"
