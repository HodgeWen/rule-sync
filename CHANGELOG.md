# 更新日志

本文件记录每个版本的对外变化。发版时在顶部新增一节，格式：

```text
## [版本] - YYYY-MM-DD

### 新增 / 变更 / 修复

- 面向用户的描述
```

## [0.1.0] - 2026-12-02

首个版本。把 `~/.agents/AGENTS.md` 作为唯一事实源，软链接到各 AI harness 的全局规则位置。

### 新增

- `link` — 为需要建链的 harness 建立软链接；目标已是真实文件时默认拒绝，`--force` 才替换
- `unlink` — 删除本工具建立的软链接，真实文件与指向别处的软链接原样保留
- `status` — 只读汇总每个 harness 的状态：已链接 / 未链接 / 指向错误 / 被真实文件占用 / 原生读取 / 不支持
- `doctor` — 诊断异常并逐行给出可执行的修复命令，有异常时以非零退出码返回
- `upgrade` — 从 GitHub Release 更新自身，支持 `--check` 只检查、`--version` 指定版本、`--to` 指定安装路径
- `--version` — 输出当前版本号
- 一键安装脚本 `install.sh`，内置 `ghfast.top`、`ghproxy.net` 两个加速前缀，直连失败时自动回退

### 支持的 harness

建链：Claude Code、Codex、Antigravity、ZCode、OpenCode。
原生读取（无需建链）：Kimi Code、DeepSeek Harness。
不支持：Cursor（官方无全局规则位置）。

### 已知限制

- 中国大陆网络下 `upgrade` 与 `install.sh` 依赖第三方加速站，加速站失效时需用 `RULE_SYNC_MIRROR` 指定其它前缀
- Windows 上建立软链接需要开发者模式或管理员权限，权限不足时报错而不是降级为复制
