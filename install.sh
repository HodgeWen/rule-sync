#!/bin/sh
# rule-sync 一键安装脚本。
#
#   curl -fsSL https://raw.githubusercontent.com/HodgeWen/rule-sync/main/install.sh | sh
#
# 环境变量：
#   RULE_SYNC_VERSION  指定版本（默认取最新），可带或不带 v 前缀
#   RULE_SYNC_MIRROR   加速前缀，如 https://ghfast.top/；设为 off 只走直连
#   RULE_SYNC_BIN_DIR  安装目录（默认 ~/.local/bin，不可写时回落到 /usr/local/bin）
#   RULE_SYNC_NO_VERIFY=1  跳过 SHA256 校验（不建议）
set -eu

REPO="HodgeWen/rule-sync"
BINARY="rule-sync"
DEFAULT_MIRRORS="https://ghfast.top/ https://ghproxy.net/"

say() { printf '%s\n' "$*"; }
err() { printf '错误：%s\n' "$*" >&2; exit 1; }

# ---- 平台识别 ----
os=$(uname -s 2>/dev/null || echo unknown)
arch=$(uname -m 2>/dev/null || echo unknown)

case "$os" in
Darwin) os_part="apple-darwin" ;;
Linux) os_part="unknown-linux-gnu" ;;
MINGW* | MSYS* | CYGWIN*) os_part="pc-windows-msvc" ;;
*) err "不支持的系统：${os}（可选：macOS、Linux、Windows）" ;;
esac

case "$arch" in
arm64 | aarch64) arch_part="aarch64" ;;
x86_64 | amd64) arch_part="x86_64" ;;
*) err "不支持的架构：${arch}（可选：arm64、x86_64）" ;;
esac

# Windows 的 x86_64 用 msvc 后缀，aarch64 没有官方构建
if [ "$os_part" = "pc-windows-msvc" ] && [ "$arch_part" != "x86_64" ]; then
	err "Windows 仅提供 x86_64 构建"
fi

TARGET="${arch_part}-${os_part}"
EXT=""
[ "$os_part" = "pc-windows-msvc" ] && EXT=".exe"

# ---- 下载工具 ----
if command -v curl >/dev/null 2>&1; then
	fetch() { curl -fsSL --connect-timeout 10 --max-time 300 "$1"; }
	download() { curl -fsSL --connect-timeout 10 --max-time 300 -o "$2" "$1"; }
elif command -v wget >/dev/null 2>&1; then
	fetch() { wget -q -O - --timeout=30 "$1"; }
	download() { wget -q -O "$2" --timeout=30 "$1"; }
else
	err "需要 curl 或 wget 才能下载"
fi

# 依次尝试各源：先直连，失败再走加速前缀。
# 用法：try_sources <原始URL> <输出文件或 ->；成功返回 0
try_sources() {
	url=$1
	out=$2
	mirrors=${RULE_SYNC_MIRROR-$DEFAULT_MIRRORS}
	case "$mirrors" in
	off | none | direct) candidates="$url" ;;
	*) candidates="$url"; for prefix in $mirrors; do candidates="$candidates $prefix$url"; done ;;
	esac

	for candidate in $candidates; do
		if [ "$out" = "-" ]; then
			if result=$(fetch "$candidate" 2>/dev/null); then
				printf '%s' "$result"
				return 0
			fi
		else
			if download "$candidate" "$out" 2>/dev/null; then
				return 0
			fi
			rm -f "$out"
		fi
	done
	return 1
}

# ---- 版本 ----
# 从 /releases/latest 的重定向终点取 tag。必须读 URL 而不是响应体：
# 该地址返回的是整页 HTML，正文里不含可解析的版本号。
latest_tag() {
	url="https://github.com/$REPO/releases/latest"
	mirrors=${RULE_SYNC_MIRROR-$DEFAULT_MIRRORS}
	case "$mirrors" in
	off | none | direct) candidates="$url" ;;
	*) candidates="$url"; for prefix in $mirrors; do candidates="$candidates $prefix$url"; done ;;
	esac

	for candidate in $candidates; do
		if command -v curl >/dev/null 2>&1; then
			effective=$(curl -fsSL -o /dev/null -w '%{url_effective}' \
				--connect-timeout 10 --max-time 30 "$candidate" 2>/dev/null) || continue
		else
			effective=$(wget -q -S -O /dev/null --timeout=30 "$candidate" 2>&1 |
				sed -n 's/.*[Ll]ocation: *//p' | tail -1 | tr -d '\r') || continue
		fi
		tag=${effective##*/}
		case "$tag" in
		v[0-9]*)
			printf '%s' "$tag"
			return 0
			;;
		esac
	done
	return 1
}

version=${RULE_SYNC_VERSION:-}
if [ -z "$version" ]; then
	version=$(latest_tag) ||
		err "无法获取最新版本号：请设置 RULE_SYNC_VERSION 指定版本，或检查网络"
fi
version=${version#v}

asset="${BINARY}-${version}-${TARGET}${EXT}"
url="https://github.com/$REPO/releases/download/v${version}/${asset}"

say "即将安装 ${BINARY} v${version}（${TARGET}）"

# ---- 下载目录 ----
tmp=$(mktemp -d 2>/dev/null || mktemp -d -t rule-sync)
trap 'rm -rf "$tmp"' EXIT INT TERM

try_sources "$url" "$tmp/$asset" || err "下载失败：$url
国内网络可尝试：RULE_SYNC_MIRROR=https://ghfast.top/ sh install.sh"

# ---- 校验 ----
# Release 只发布合并的 SHA256SUMS，从中取本资产那一行。
if [ "${RULE_SYNC_NO_VERIFY:-0}" != "1" ]; then
	sums_url="https://github.com/$REPO/releases/download/v${version}/SHA256SUMS"
	if sums=$(try_sources "$sums_url" - 2>/dev/null); then
		expected=$(printf '%s\n' "$sums" | awk -v name="$asset" '$2 == name { print $1 }')
		if [ -z "$expected" ]; then
			say "提示：SHA256SUMS 里没有 ${asset}，跳过校验"
		else
			if command -v sha256sum >/dev/null 2>&1; then
				actual=$(sha256sum "$tmp/$asset" | cut -d' ' -f1)
			elif command -v shasum >/dev/null 2>&1; then
				actual=$(shasum -a 256 "$tmp/$asset" | cut -d' ' -f1)
			else
				actual=""
				say "提示：系统没有 shasum / sha256sum，跳过校验"
			fi
			if [ -n "$actual" ] && [ "$actual" != "$expected" ]; then
				err "SHA256 校验失败：期望 ${expected}，实际 ${actual}"
			fi
			[ -n "$actual" ] && say "校验通过"
		fi
	else
		say "提示：该版本没有 SHA256SUMS，跳过校验"
	fi
fi

chmod +x "$tmp/$asset"

# ---- 选择安装目录 ----
bin_dir=${RULE_SYNC_BIN_DIR:-}
if [ -z "$bin_dir" ]; then
	if [ -d "$HOME/.local/bin" ] && [ -w "$HOME/.local/bin" ]; then
		bin_dir="$HOME/.local/bin"
	elif mkdir -p "$HOME/.local/bin" 2>/dev/null && [ -w "$HOME/.local/bin" ]; then
		bin_dir="$HOME/.local/bin"
	elif [ -w /usr/local/bin ]; then
		bin_dir=/usr/local/bin
	else
		err "没有可写的安装目录：请设置 RULE_SYNC_BIN_DIR"
	fi
fi
mkdir -p "$bin_dir"

installed="$bin_dir/${BINARY}${EXT}"
# 覆盖正在运行的文件会失败（Windows 尤其如此），先移到旁边再落位。
[ -f "$installed" ] && mv -f "$installed" "$installed.old" 2>/dev/null || true
mv -f "$tmp/$asset" "$installed" || err "写入 $installed 失败"
rm -f "$installed.old"
chmod +x "$installed" 2>/dev/null || true

say "已安装：$installed"
"$installed" --version

case ":$PATH:" in
*":$bin_dir:"*) ;;
*) say "提示：$bin_dir 不在 PATH 中，请加入 shell 配置后重开终端" ;;
esac

say ""
say "下一步："
say "  1. rule-sync init      # 下载一份全局规则模板（可选择中文 / English）"
say "  2. rule-sync link      # 建立软链接"
say "  3. rule-sync status    # 查看状态"
