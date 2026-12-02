# rule-sync

把 `~/.agents/AGENTS.md` 软链接到各个 AI coding harness 的全局规则位置，全局规则写一份、处处生效。

同一个开发者常常同时用 Claude Code、Codex、OpenCode 等多个 harness，它们各自的全局规则路径互不相同。把它们都指向同一个文件，改一处即全部生效。

`rule-sync init` 还能下载一份开箱可用的全局规则模板（中文 / English），省得从空白开始写。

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

先创建事实源。可以用 `init` 下载一份现成的全局规则模板（中文 / English 各一份，随仓库 `rules/` 分发）：

```sh
rule-sync init                # 交互选择语言
rule-sync init --lang zh      # 直接指定语言
rule-sync init --lang en --force   # 已存在时覆盖
```

模板不内置在二进制里，而是从仓库 `rules/AGENTS.<lang>.md` 下载，所以规则正文的修订不必重新发版。中文模板是作者本人 `~/.agents/AGENTS.md` 的原文，英文模板按同一份内容逐条翻译，两份结构一致。也可以自己手写：

```sh
mkdir -p ~/.agents && $EDITOR ~/.agents/AGENTS.md
```

然后：

```sh
rule-sync link       # 建立软链接（弹交互选择，空格切换、回车确认、Esc 取消）
rule-sync status     # 查看各 harness 状态
rule-sync doctor     # 诊断异常并给修复建议
rule-sync unlink     # 删除本工具建立的软链接
```

`init` 的规则源默认是仓库 `rules/` 目录；自建镜像或离线调试可用 `RULE_SYNC_RULES_URL` 指向别的目录，`RULE_SYNC_REF` 可换分支。下载内容会做基本校验，加速站返回 HTML 错误页时直接失败，不会写坏事实源。

`link` 默认打开多选界面，列出所有可建链的 harness 及其目标路径，默认全部勾选；取消勾选的项会被记住（存在 `~/.agents/rule-sync.toml`），下次直接沿用。绕开交互：

```sh
rule-sync link --all                # 处理全部，不弹窗也不改已保存的选择
rule-sync link --only codex,trae-cn # 只处理指定项，同样不改保存的选择
```

管道与 CI 等非终端环境下不会弹窗，直接沿用已保存的选择。`unlink` 沿用同一范围。

`status` 按表格对齐输出，路径统一缩写成 `~/...`：

```text
工具               路径                              状态
Claude Code        ~/.claude/CLAUDE.md               已链接
Codex              ~/.codex/AGENTS.md                已链接
Antigravity        ~/.gemini/AGENTS.md               已链接
ZCode              ~/.zcode/AGENTS.md                已链接
OpenCode           ~/.config/opencode/AGENTS.md      已链接
Trae (CN)          ~/.trae-cn/user_rules/AGENTS.md   已链接
WorkBuddy          ~/.workbuddy/rules/AGENTS.md      已链接
Kimi Code          -                                 原生读取
DeepSeek Harness   -                                 原生读取
Cursor             -                                 不支持
```

状态词：已链接 / 未链接 / 指向错误 / 被真实文件占用 / 原生读取 / 不支持 / 未选择。

`link` / `unlink` 用同样的表格，第三列是动作；`doctor` 的第三列是诊断，修复建议以缩进行跟在所属行下面：

```text
工具               路径                           诊断
Claude Code        ~/.claude/CLAUDE.md            异常：被真实文件占用
  修复：rule-sync link --force（替换该文件，建议先备份）
```

输出只在终端里着色（状态词绿 / 黄 / 红 / 灰），管道与重定向拿到纯文本；设 `NO_COLOR=1` 可强制关闭颜色。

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
| Trae (CN) | `~/.trae-cn/user_rules/AGENTS.md` | 建链（全局规则目录内 `.md` 全量加载） |
| WorkBuddy | `~/.workbuddy/rules/AGENTS.md` | 建链（`WORKBUDDY_CONFIG_DIR` 可重定向数据根） |
| Kimi Code | — | 原生读取 `~/.agents/AGENTS.md`，不建链 |
| DeepSeek Harness | — | 原生读取 `~/.agents/AGENTS.md`，不建链（`DSH_HOME` 可重定向） |
| Cursor | — | 不支持：官方无全局规则位置 |

Cursor 没有官方文档化的全局规则文件，账户级 User Rules 存在服务端，无法建链。手动方案有两种：

- **祖先 `AGENTS.md`**：`ln -sfn ~/.agents/AGENTS.md ~/AGENTS.md`。Cursor 会从工作目录逐级向上找 `AGENTS.md`，因此 `$HOME` 下的项目都会读到，且不需要 frontmatter。代价是工作目录在 `$HOME` 之外（如 `/Volumes/...`、`/tmp`）时不生效。
- **项目内 `AGENTS.md`**：按项目自行放置。

`~/.cursor/rules/` 只认带 frontmatter 的 `.mdc`，把 `AGENTS.md` 放进去（或软链成 `.md`）不会被加载；`~/.cursor/plugins/local/<name>/rules/` 当前也不加载规则。

注意 Trae 国内版与 WorkBuddy 都不是「拿 `AGENTS.md` 当全局文件」的 harness，而是各自的规则目录，本工具把事实源软链成该目录下的 `AGENTS.md`：

- Trae (CN) 读 `~/.trae-cn/user_rules/` 下所有 `.md`，官方文档把 `AGENTS.md` 明确列在规则文件之内。国际版路径是 `~/.trae/`，本工具只处理国内版。
- WorkBuddy 桌面版把用户规则放在 `<数据根>/rules/`（默认 `~/.workbuddy/rules/`）递归加载 `.md`，并**不读** `~/.workbuddy/AGENTS.md`；`WORKBUDDY_CONFIG_DIR` 改的是数据根，`rules/` 子目录仍要拼上。

## 行为约定

- 目标位置是真实文件时**默认拒绝覆盖**，确认替换要加 `--force`
- 目标位置是目录或特殊文件时不处理，提示手动处理
- Windows 上使用真软链接，权限不足时报错并提示开发者模式 / 管理员权限，**不降级为复制**
- 重定向环境变量为空串时按未设置处理
- 建链范围保存在 `~/.agents/rule-sync.toml`；删掉该文件即恢复「全部建链」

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
