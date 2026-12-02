#!/usr/bin/env bash
# rule-sync 发版脚本：检查 → 升版本 → 构建测试 → 提交 → 打 tag → 推送。
#
#   scripts/release.sh 0.1.0           发布 0.1.0
#   scripts/release.sh 0.1.0 --dry-run 演练，结束后工作区恢复原样
#
# 版本号不带 v 前缀。CI 收到 v<版本> tag 后交叉编译五个平台并创建 GitHub Release。
set -euo pipefail

REPO_ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$REPO_ROOT"

usage() {
	printf 'usage: %s <版本> [--dry-run]\n例如：%s 0.1.0\n' "$(basename "$0")" "$(basename "$0")" >&2
	exit 2
}

VERSION=""
DRY_RUN=0
for arg in "$@"; do
	case "$arg" in
	--dry-run) DRY_RUN=1 ;;
	-*) usage ;;
	*)
		[ -z "$VERSION" ] || usage
		VERSION="$arg"
		;;
	esac
done
[ -n "$VERSION" ] || usage

case "$VERSION" in
v*) VERSION="${VERSION#v}" ;;
esac
printf '%s\n' "$VERSION" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$' ||
	{ echo "版本号格式不合法：$VERSION" >&2; exit 1; }

TAG="v$VERSION"
say() { printf '==> %s\n' "$*"; }
die() { printf '错误：%s\n' "$*" >&2; exit 1; }

# ---------- 检查 ----------
say "检查工作区"
[ -z "$(git status --porcelain)" ] || die "工作区不干净，先提交或清理"
BRANCH=$(git rev-parse --abbrev-ref HEAD)
[ "$BRANCH" = "main" ] || die "请在 main 分支发版（当前 ${BRANCH}）"

if git rev-parse -q --verify "refs/tags/$TAG" >/dev/null; then
	die "tag $TAG 已存在；已发布的版本号不可复用，请换新版本号"
fi

say "同步远端"
git fetch --quiet origin main
if [ "$(git rev-list --count HEAD..origin/main)" != "0" ]; then
	die "落后于 origin/main，先 git pull --ff-only"
fi

CURRENT=$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"(.*)".*/\1/')
say "当前版本 $CURRENT → 目标 $TAG"

# ---------- 升版本 ----------
say "写入版本号"
sed -i.bak -E "s/^version = \"[^\"]*\"/version = \"$VERSION\"/" Cargo.toml
rm -f Cargo.toml.bak
cargo update --workspace --quiet 2>/dev/null || cargo metadata --format-version 1 >/dev/null

if [ "$DRY_RUN" = "1" ]; then
	say "确认 CHANGELOG 有 $TAG 一节"
else
	say "确认 CHANGELOG 有 $TAG 一节"
fi
grep -q "^## \[$VERSION\]" CHANGELOG.md ||
	die "CHANGELOG.md 缺少「## [$VERSION]」一节，先补写发版内容再跑"

say "确认 README 版本徽章与 $VERSION 一致"
grep -q "rule-sync@$VERSION\|badge/version-$VERSION" README.md ||
	printf '提示：README 未体现版本号，跳过\n'

# ---------- 构建测试 ----------
say "格式化与 lint"
cargo fmt --check
cargo clippy --all-targets --quiet -- -D warnings

say "测试"
cargo test --quiet

say "构建 release"
cargo build --release --quiet
./target/release/rule-sync --version

# ---------- 提交 ----------
if [ "$DRY_RUN" = "1" ]; then
	say "演练结束：回滚版本号改动"
	git checkout -- Cargo.toml Cargo.lock CHANGELOG.md README.md 2>/dev/null || true
	say "演练通过：$TAG 可以正式发布"
	exit 0
fi

say "提交发版改动"
git add Cargo.toml Cargo.lock CHANGELOG.md README.md
if git diff --cached --quiet; then
	# 首次发版时 Cargo.toml 已经是目标版本，没有可提交的改动。
	say "版本号已是 ${VERSION}，无需发版提交"
else
	git commit -m "chore(release): 发布 ${TAG}"
fi

say "打 tag $TAG"
git tag -a "$TAG" -m "$TAG"

say "推送提交与 tag"
git push origin "$BRANCH"
git push origin "$TAG"

say "已推送 ${TAG}，CI 正在构建五个平台的二进制并创建 Release"
say "跟踪：gh run watch \$(gh run list --workflow=release.yml --limit=1 --json databaseId --jq '.[0].databaseId')"
say "验证：gh release view $TAG"
