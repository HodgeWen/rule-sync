# rule-sync

把 `~/.agents/AGENTS.md` 软链接到各个 AI coding harness 的全局规则位置，全局规则写一份、处处生效。

同一个开发者常常同时用 Claude Code、Codex、OpenCode 等多个 harness，它们各自的全局规则路径互不相同。把它们都指向同一个文件，改一处即全部生效。

## 安装

```sh
curl -fsSL https://raw.githubusercontent.com/HodgeWen/rule-sync/main/install.sh | sh
```

脚本会识别平台、校验 SHA256、装到 `~/.local/bin`（不可写时回落 `/usr/local/bin`）。

**国内网络**：脚本默认先直连 GitHub，失败后自动依次尝试 `ghfast.top`、`ghproxy.net`。也可显式指定：

```sh
RULE_SYNC_MIRROR=https://ghfast.top/ sh install.sh
RULE_SYNC_MIRROR=off sh install.sh          # 只走直连
RULE_SYNC_VERSION=0.1.0 sh install.sh       # 指定版本
RULE_SYNC_BIN_DIR=/usr/local/bin sh install.sh
```

### 其它安装方式

```sh
# 从源码构建
cargo install --git https://github.com/HodgeWen/rule-sync

# 从 Release 手动下载
# https://github.com/HodgeWen/rule-sync/releases
```

支持的平台：macOS（arm64 / x86_64）、Linux（x86_64 / aarch64）、Windows（x86_64）。

## 使用

先创建事实源：

```sh
mkdir -p ~/.agents && $EDITOR ~/.agents/AGENTS.md
```

然后：

```sh
rule-sync link       # 建立软链接
rule-sync status     # 查看各 harness 状态
rule-sync doctor     # 诊断异常并给修复建议
rule-sync unlink     # 删除本工具建立的软链接
```

`status` 每个 harness 一行：

```text
Claude Code	claude-code	/Users/me/.claude/CLAUDE.md	已链接
Codex	codex	/Users/me/.codex/AGENTS.md	已链接
Kimi Code	kimi-code	-	原生读取
Cursor	cursor	-	不支持
```

状态词：已链接 / 未链接 / 指向错误 / 被真实文件占用 / 原生读取 / 不支持。

### 升级

```sh
rule-sync upgrade --check     # 只检查
rule-sync upgrade             # 更新到最新版
rule-sync upgrade --version 0.2.0
```

`upgrade` 调用系统 `curl` 下载，不额外引入 TLS 依赖。国内网络同样支持加速：

```sh
RULE_SYNC_MIRROR=https://ghfast.top/ rule-sync upgrade
```

## 支持的 harness

| harness | 全局规则路径 | 处理方式 |
| --- | --- | --- |
| Claude Code | `~/.claude/CLAUDE.md` | 建链（`CLAUDE_CONFIG_DIR` 可重定向） |
| Codex | `~/.codex/AGENTS.md` | 建链（`CODEX_HOME` 可重定向） |
| Antigravity | `~/.gemini/AGENTS.md` | 建链 |
| ZCode | `~/.zcode/AGENTS.md` | 建链 |
| OpenCode | `~/.config/opencode/AGENTS.md` | 建链（`XDG_CONFIG_HOME` 可重定向） |
| Kimi Code | — | 原生读取 `~/.agents/AGENTS.md`，不建链 |
| DeepSeek Harness | — | 原生读取 `~/.agents/AGENTS.md`，不建链（`DSH_HOME` 可重定向） |
| Cursor | — | 不支持：官方无全局规则位置 |

Cursor 的替代方案：项目内 `AGENTS.md`，或账户级 User Rules。

## 行为约定

- 目标位置是真实文件时**默认拒绝覆盖**，确认替换要加 `--force`
- 目标位置是目录或特殊文件时不处理，提示手动处理
- Windows 上使用真软链接，权限不足时报错并提示开发者模式 / 管理员权限，**不降级为复制**
- 重定向环境变量为空串时按未设置处理

## 开发

```sh
cargo build
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

## 发版

```sh
# 1. 在 CHANGELOG.md 顶部写好新版本一节
# 2. 演练
scripts/release.sh 0.1.0 --dry-run
# 3. 正式发布（升版本、检查、提交、打 tag、推送）
scripts/release.sh 0.1.0
```

推送 `v*` tag 后，GitHub Actions 交叉编译五个平台、生成 SHA256、创建 GitHub Release。

## 许可

MIT
