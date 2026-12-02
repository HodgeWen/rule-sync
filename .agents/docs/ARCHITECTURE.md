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
| Kimi Code | `~/.kimi-code/AGENTS.md` | 原生已读 `~/.agents/AGENTS.md`，不建链 |
| ZCode | `~/.zcode/AGENTS.md` | — |
| OpenCode | `~/.config/opencode/AGENTS.md` | XDG 布局，`XDG_CONFIG_HOME` 可重定向；Windows 同样是 `%USERPROFILE%\.config\opencode\`，不走 `%APPDATA%` |
| DeepSeek Harness | `~/.dsh/AGENTS.md` | 原生已读 `~/.agents/AGENTS.md`，不建链；`DSH_HOME` 可重定向 |

排除项：

- **Cursor** — 官方没有全局 `AGENTS.md` 位置（仅项目内 `AGENTS.md`、账户级 User Rules、版本相关的 `~/.cursor/rules/*.mdc`）。不建链，`doctor` 输出原因与替代方案。
- **Kimi Code / DeepSeek Harness** — 已原生读取 `~/.agents/AGENTS.md`，再建链属冗余，`status` 标为「原生读取」。

## 技术架构

单进程 CLI，无后台服务、无状态存储。事实源固定为 `~/.agents/AGENTS.md`，所有链接操作都是对该文件向外的软链接增删查。

网络访问只出现在 `upgrade`：下载 GitHub Release 资产更新自身。全部交给系统 `curl` 子进程，不引入 TLS 依赖，也不做常驻连接。

分层：

- `cli` — 参数解析（argh），分发到各命令
- `harness` — 静态注册表：harness 标识、目标路径模板、是否建链、重定向环境变量
- `link` — 软链接的建立、删除、判定（不存在 / 正确软链 / 错指向软链 / 真实文件）
- `status` / `doctor` — 只读汇总与诊断修复建议
- `upgrade` — Release 资产下载、可选加速源回退、原子替换自身

约束：

- 目标位置存在真实文件（非软链）时默认拒绝覆盖，需 `--force`
- Windows 用真 symlink，权限不足时报错并提示开发者模式 / 管理员权限，不静默降级为复制
- home 与重定向环境变量（`CODEX_HOME`、`KIMI_CODE_HOME`、`DSH_HOME`、`CLAUDE_CONFIG_DIR`、`XDG_CONFIG_HOME`）有值时优先用其值
- `upgrade` 先下到同目录临时文件再 `rename`，中断不留半截二进制；加速前缀只是 URL 前缀，可用 `RULE_SYNC_MIRROR` 覆盖或关闭

### 技术栈

| 层 | 选型 | 备注 |
| --- | --- | --- |
| 语言 / runtime | Rust（edition 2024） | 单二进制分发 |
| 框架 | 无（CLI 用 `argh`） | 错误处理只用 std + 自定义 enum，不引 anyhow/thiserror |
| 数据 | 文件系统软链接 | 无数据库 |
| 构建 / 包管理 | Cargo | — |
| 测试 | `cargo test`：单测（路径解析）+ 集成测试（tempdir 内真实建链） | 不触碰用户真实 home |
| 网络（仅 `upgrade`） | 系统 `curl` 子进程 | 不引入 TLS 依赖；不做 `cargo install` 式自举 |
| 部署 | GitHub Release 二进制 | tag 触发 CI 交叉编译五平台；`install.sh` 一键安装 |

## 未决

- 是否支持除 `~/.agents/AGENTS.md` 之外的用户自定义事实源路径，未定
- 是否提供 Homebrew / Scoop 等包管理器渠道，未定
