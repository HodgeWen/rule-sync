# 代码地图

## 树

```text
.
├── Cargo.toml         # 包名与二进制名 rule-sync，依赖 argh，dev 依赖 tempfile
├── src/
│   ├── main.rs        # 入口，解析参数并转发，错误映射为退出码
│   ├── cli.rs         # argh 参数结构、命令 enum、子命令分发
│   ├── harness.rs     # harness 注册表：标识、全局路径、重定向环境变量、home 与事实源路径
│   ├── link.rs        # 软链判定 / 建立 / 删除，link 与 unlink 的编排
│   ├── status.rs      # 只读汇总各 harness 状态，输出固定词表
│   └── error.rs       # 统一错误 enum 与 Result 别名
└── tests/
    ├── link.rs        # link / unlink 端到端测试（临时 HOME 内起子进程）
    └── status.rs      # status 端到端测试：四种状态前置 + 只读性快照
```

## 模块

| 模块 | 路径 | 职责 | 主要入口 |
| --- | --- | --- | --- |
| 入口 | `src/main.rs` | 解析参数、把错误映射为退出码，其余转交 `cli::run` | `main` |
| CLI | `src/cli.rs` | `argh` 的 `FromArgs`、命令 enum、flag 定义与子命令分发 | `Cli`、`Command`、`run` |
| Harness 注册表 | `src/harness.rs` | harness 标识、全局规则路径与重定向环境变量、home 与事实源路径解析 | `HARNESSES`、`Harness::target_path`、`source_path`、`home_dir` |
| 链接 | `src/link.rs` | 目标状态判定、建链 / 删链、逐项输出与失败汇总 | `Target`、`inspect`、`ensure`、`remove`、`create_all`、`remove_all` |
| 状态 | `src/status.rs` | 遍历注册表只读汇总，`Target` 映射到固定状态词表并逐项输出 | `State`、`State::word`、`run` |
| 错误 | `src/error.rs` | 全项目统一错误 enum，实现 `Display` + `std::error::Error` | `Error`、`Result` |

`doctor` 模块尚未建立，随其实现阶段加入本表。

## 依赖

```mermaid
graph TD
  main --> cli
  main --> error
  cli --> link
  cli --> status
  cli --> error
  link --> harness
  link --> error
  status --> link
  status --> harness
  status --> error
```

## 关键路径

`main`：`argh::from_env()` 解析出 `Cli` → `cli::run` 按 `Command` 分发 → `Err` 时把 `Error` 打成一行 stderr 并返回失败退出码。

`link`：`home_dir()` 定 home → `source_path(home)` 定事实源，事实源不是文件则立即 `SourceMissing`（不动任何目标）→ 遍历 `HARNESSES`：`Native` / `Unsupported` 只打印跳过原因，其余经 `Harness::target_path` 取路径后交给 `ensure` → `inspect` 用 `symlink_metadata` 判 `Missing` / `Linked` / `WrongTarget` / `RealFile` / `Other` → 缺失时 `create_dir_all` 父目录再 `symlink`，错指向软链直接替换，真实文件无 `--force` 报 `TargetOccupied` 并继续后续项 → 有失败项返回 `PartialFailure` 使退出码非 0。

`unlink`：同样定位 home 与事实源，逐项 `remove`，只删指向事实源的软链；真实文件、错指向软链、缺失位置计入跳过；无可删项仍成功。

`status`：`home_dir()` + `source_path(home)` 定位后遍历 `HARNESSES`；`Native` / `Unsupported` 直接映射 `原生读取` / `不支持` 且不碰文件系统；`Mode::Link` 经 `Harness::target_path` 取路径后交给 `link::inspect`，`Target` 映射为 `Linked` / `Missing` / `WrongTarget` / `RealFile`（目录等 `Other` 与 `RealFile` 一并归 `被真实文件占用`），由 `state.word()` 取词打印展示名、标识、目标路径与状态词；除 `HomeMissing` 与读取元数据失败外一律退出码 0。

目标路径解析：`Harness::target_path(home, env)` → 若该 harness 有重定向环境变量且取值非空，用该值（OpenCode 再拼 `opencode/`）→ 否则用 `<home>/<默认目录>` → 拼上规则文件名；`source_path(home)` 给出 `<home>/.agents/AGENTS.md`。

