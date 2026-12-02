# 开发规范

## 命名

- crate 名与二进制名均为 `rule-sync`
- 模块文件用 snake_case（`harness.rs`、`link.rs`）
- 类型 `UpperCamelCase`，函数/变量 `snake_case`，常量 `SCREAMING_SNAKE_CASE`
- 集成测试文件放 `tests/`，按命令命名（`tests/link.rs`）

## 目录与代码结构

按职责分模块，一个模块一个理由变：

- `src/main.rs` — 入口，只做分发
- `src/cli.rs` — `argh` 的 `FromArgs` 结构体与命令 enum
- `src/harness.rs` — harness 静态注册表（标识、路径模板、重定向环境变量、是否建链）
- `src/selection.rs` — 建链范围：交互多选与 `~/.agents/rule-sync.toml` 排除项
- `src/init.rs` — 下载规则模板到事实源
- `src/net.rs` — 加速策略与 `curl` 下载，`init` / `upgrade` 共用
- `src/link.rs` — 软链接建/删/判定
- `src/status.rs` — 只读状态汇总
- `src/doctor.rs` — 诊断与修复建议
- `src/output.rs` — 输出排版：路径缩写、表格对齐、着色
- `src/upgrade.rs` — 从 GitHub Release 自更新（查版本、多源下载、原子替换）
- `src/error.rs` — 全项目统一错误 enum

新增 harness 只改 `harness.rs` 注册表，不在别处散落路径常量。面向用户的输出统一走 `output.rs`，不在各命令里手拼 `println!` 表格。

## 代码风格

- 缩进 4 空格，格式化用 `cargo fmt`（默认 rustfmt 配置，不另加 `rustfmt.toml`）
- lint 用 `cargo clippy`，默认规则集
- 注释与文档用中文，标识符英文
- 不引入 `anyhow` / `thiserror`，错误用 std 的自定义 enum 实现 `Display` + `std::error::Error`
- 面向用户的路径缩写成 `~/...`，表格按显示宽度对齐，不手拼 `println!` 表格

## 测试

- 单测放模块内 `#[cfg(test)]`，覆盖纯逻辑（路径解析、环境变量优先级）
- 集成测试放 `tests/`，用临时目录建真实软链接，**禁止触碰真实 `$HOME`**
- 需要网络的能力（`init` 下载模板）在集成测试里用 `RULE_SYNC_RULES_URL=file://...` 指向仓库 `rules/`，**不得真的联网**

- 局部验证：`cargo test <file>` 或 `cargo test <module>::`
- 全量：`cargo test`，默认只在 CI / 收口阶段跑

## 接口

CLI 子命令：`init` / `link` / `unlink` / `status` / `doctor` / `upgrade`。

- `init [--lang zh|en] [--force] [--to <路径>]` — 下载规则模板到 `~/.agents/AGENTS.md`；缺省在终端里选语言，非终端必须给 `--lang`
- `link [--force] [--all | --only <ids>]` — 建立软链接；默认弹交互选择（空格切换、回车确认、Esc 中止），目标为真实文件时默认失败
- `unlink [--all | --only <ids>]` — 删除由本工具建立的软链接，沿用 `link` 保存的范围
- `status` — 列出各 harness 的链接状态，被排除项显示「未选择」
- `doctor` — 诊断异常并给出修复建议，被排除项不诊断
- `upgrade [--version <x.y.z>] [--check] [--force] [--to <路径>]` — 从 GitHub Release 更新自身；版本号缺省取最新
- `--version` — 输出当前版本号

交互只在 stdin 是终端时发生；管道 / CI 下 `link` 沿用已保存的选择，不阻塞。

## 明确禁止

- 静默降级：Windows 上 symlink 失败时不得自动改为复制
- 覆盖用户的真实规则文件（除非显式 `--force`）
- 在测试中读写真实用户 home 目录
