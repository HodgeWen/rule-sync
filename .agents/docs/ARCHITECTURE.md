# 架构

## 业务架构

面向同时使用多个 AI coding harness 的开发者。核心问题：每个 harness 有各自的全局规则文件路径（`~/.codex/AGENTS.md`、`~/.claude/CLAUDE.md`……），全局规则要在一个地方写、处处生效。

本工具以 `~/.agents/AGENTS.md` 为唯一事实源，把它软链接到各 harness 的全局规则位置，并提供状态检查与诊断修复。

已确认的 harness 与全局规则路径（均取自官方文档，见下表「备注」）：

| harness | 全局规则路径 | 说明 |
| --- | --- | --- |
| Claude Code | `~/.claude/CLAUDE.md` | 文件名必须是 `CLAUDE.md`；`CLAUDE_CONFIG_DIR` 可重定向 |
| Codex | `~/.codex/AGENTS.md` | `CODEX_HOME` 可重定向 |
| Antigravity | `~/.gemini/AGENTS.md` | 另有 `~/.gemini/config/AGENTS.md` 等价 |
| ZCode | `~/.zcode/AGENTS.md` | — |
| OpenCode | `~/.config/opencode/AGENTS.md` | XDG 布局，`XDG_CONFIG_HOME` 可重定向；Windows 同样是 `%USERPROFILE%\.config\opencode\`，不走 `%APPDATA%` |
| Trae (CN) | `~/.trae-cn/user_rules/AGENTS.md` | 全局规则目录内的 `.md` 全量加载；Windows 是 `%userprofile%\.trae-cn\user_rules\`。国内版是 `.trae-cn`，国际版才是 `.trae`，两者不要混 |
| WorkBuddy | `~/.workbuddy/rules/AGENTS.md` | 桌面版把 CodeBuddy 引擎的用户规则目录设为 `<数据根>/rules/`，递归加载所有 `.md`；**不读** `~/.workbuddy/AGENTS.md`。`WORKBUDDY_CONFIG_DIR` 可重定向数据根，`rules/` 子目录仍要拼 |
| Kimi Code | `~/.kimi-code/AGENTS.md` | 原生已读 `~/.agents/AGENTS.md`，不建链；`KIMI_CODE_HOME` 可重定向 |
| DeepSeek Harness | `~/.dsh/AGENTS.md` | 原生已读 `~/.agents/AGENTS.md`，不建链；`DSH_HOME` 可重定向 |

排除项：

- **Cursor** — 官方没有文档化的全局 `AGENTS.md` 位置（仅项目内 `AGENTS.md`、账户级 User Rules、版本相关的 `~/.cursor/rules/*.mdc`）。不建链，`doctor` 输出原因与替代方案。实测（Cursor 3.32 的 agent）：从工作目录向上遍历祖先 `AGENTS.md`，因此 `$HOME/AGENTS.md` 对 `$HOME` 下的项目生效，但不覆盖 `$HOME` 之外的工作目录，且 `~/.cursor/rules/` 只认带 frontmatter 的 `.mdc`，`~/.cursor/plugins/local/<name>/rules/` 当前不加载规则——所以这不是可建链的「全局位置」，只作为 README 里的手动方案。
- **Kimi Code / DeepSeek Harness** — 已原生读取 `~/.agents/AGENTS.md`，再建链属冗余，`status` 标为「原生读取」。

用户可以在 `link` 的交互界面里取消勾选某些 harness（空格切换、回车确认、Esc 中止），选择存在 `~/.agents/rule-sync.toml` 的 `[skip]` 节，`unlink` 沿用同一范围。命令行绕开交互：`--all` 处理全部，`--only a,b` 只处理指定项。

## 技术架构

单进程 CLI，无后台服务。事实源固定为 `~/.agents/AGENTS.md`，所有链接操作都是对该文件向外的软链接增删查；建链范围记在 `~/.agents/rule-sync.toml`。

网络访问出现在两处：`init` 下载规则模板，`upgrade` 下载 Release 资产更新自身。两者共用 `net` 模块，全部交给系统 `curl` 子进程，不引入 TLS 依赖，也不做常驻连接。

分层：

- `cli` — 参数解析（argh），分发到各命令
- `harness` — 静态注册表：harness 标识、目标路径模板、是否建链、重定向环境变量
- `selection` — 建链范围：交互多选、`~/.agents/rule-sync.toml` 里的排除项
- `link` — 软链接的建立、删除、判定（不存在 / 正确软链 / 错指向软链 / 真实文件）
- `status` / `doctor` — 只读汇总与诊断修复建议
- `init` — 下载规则模板并原子落盘到事实源
- `net` — 加速策略与 `curl` 下载，供 `init` 与 `upgrade` 共用
- `output` — 输出排版：home 路径缩写成 `~`、按显示宽度对齐的表格、终端着色
- `upgrade` — Release 资产下载、可选加速源回退、原子替换自身

约束：

- 目标位置存在真实文件（非软链）时默认拒绝覆盖，需 `--force`
- Windows 用真 symlink，权限不足时报错并提示开发者模式 / 管理员权限，不静默降级为复制
- home 与重定向环境变量（`CODEX_HOME`、`KIMI_CODE_HOME`、`DSH_HOME`、`CLAUDE_CONFIG_DIR`、`XDG_CONFIG_HOME`、`WORKBUDDY_CONFIG_DIR`）有值时优先用其值
- 面向用户的路径一律缩写成 `~/...`（Windows 上 `~\...`），只有 home 之外的才显示绝对路径；表格按显示宽度对齐（CJK 计 2 列），颜色仅在 TTY 且未设 `NO_COLOR` 时输出
- 建链范围只影响 `link` / `unlink`；`status` / `doctor` 始终展示全部 harness，被排除项标注「未选择」。非终端下不做交互，沿用已保存的选择
- 规则模板不内置在二进制里，`init` 从仓库 `rules/AGENTS.<lang>.md` 下载；仓库内 `rules/` 是唯一真相，改规则正文不必重新发版。下载内容先校验再落盘，错误页不会被写成事实源
- `upgrade` 先下到同目录临时文件再 `rename`，中断不留半截二进制；加速前缀只是 URL 前缀，可用 `RULE_SYNC_MIRROR` 覆盖或关闭

### 技术栈

| 层 | 选型 | 备注 |
| --- | --- | --- |
| 语言 / runtime | Rust（edition 2024） | 单二进制分发 |
| 框架 | 无（CLI 用 `argh`；多选交互用 `dialoguer`） | 错误处理只用 std + 自定义 enum，不引 anyhow/thiserror |
| 数据 | 文件系统软链接 + `~/.agents/rule-sync.toml` 选择配置 | 无数据库 || 构建 / 包管理 | Cargo | — |
| 测试 | `cargo test`：单测（路径解析）+ 集成测试（tempdir 内真实建链） | 不触碰用户真实 home |
| 网络（`init` / `upgrade`） | 系统 `curl` 子进程 | 不引入 TLS 依赖；不做 `cargo install` 式自举 |
| 部署 | GitHub Release 二进制 | tag 触发 CI 交叉编译五平台；`install.sh` 一键安装 |

## 未决

- 是否支持除 `~/.agents/AGENTS.md` 之外的用户自定义事实源路径，未定
- 是否提供 Homebrew / Scoop 等包管理器渠道，未定
