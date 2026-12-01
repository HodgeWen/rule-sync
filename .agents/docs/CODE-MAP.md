# 代码地图

## 树

```text
.
├── Cargo.toml         # 包名与二进制名 rule-sync，依赖 argh，dev 依赖 tempfile
└── src/
    ├── main.rs        # 入口，分发到子命令，错误映射为退出码
    ├── cli.rs         # argh 参数结构与命令 enum
    ├── harness.rs     # harness 注册表：标识、全局路径、重定向环境变量
    └── error.rs       # 统一错误 enum 与 Result 别名
```

## 模块

| 模块 | 路径 | 职责 | 主要入口 |
| --- | --- | --- | --- |
| 入口 | `src/main.rs` | 解析参数、分发到子命令、把错误映射为退出码 | `main`、`run` |
| CLI | `src/cli.rs` | `argh` 的 `FromArgs`、命令 enum、flag 定义 | `Cli`、`Command` |
| Harness 注册表 | `src/harness.rs` | harness 标识、全局规则路径与重定向环境变量、事实源路径解析 | `HARNESSES`、`Harness::target_path`、`source_path` |
| 错误 | `src/error.rs` | 全项目统一错误 enum，实现 `Display` + `std::error::Error` | `Error`、`Result` |

`link` / `status` / `doctor` 模块尚未建立，随各自实现阶段加入本表。

## 依赖

```mermaid
graph TD
  main --> cli
  main --> error
```

`harness` 在 P1 还没有运行时调用方（只有自身单测消费，故带模块级 `allow(dead_code)`），因此图上无连边；P2 接入 `link` 后补 `link --> harness` 等边。

## 关键路径

`main`：`argh::from_env()` 解析出 `Cli` → `run` 按 `Command` 分发到 `link` / `unlink` 入口 → `Err` 时把 `Error` 打成一行 stderr 并返回失败退出码。

目标路径解析：`Harness::target_path(home, env)` → 若该 harness 有重定向环境变量且取值非空，用该值（OpenCode 再拼 `opencode/`）→ 否则用 `<home>/<默认目录>` → 拼上规则文件名；`source_path(home)` 给出 `<home>/.agents/AGENTS.md`。
