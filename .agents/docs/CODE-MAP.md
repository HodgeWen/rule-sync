# 代码地图

## 树

```text
.
├── Cargo.toml         # 包名与二进制名 rule-sync，依赖 argh / dialoguer，dev 依赖 tempfile
├── src/
│   ├── main.rs        # 入口，解析参数并转发，错误映射为退出码
│   ├── cli.rs         # argh 参数结构、命令 enum、子命令分发
│   ├── harness.rs     # harness 注册表：标识、全局路径、重定向环境变量、home 与事实源路径
│   ├── selection.rs   # 建链范围：交互多选与 ~/.agents/rule-sync.toml 排除项
│   ├── init.rs        # 下载规则模板到事实源，语言缺省交互选择
│   ├── net.rs         # 加速策略与 curl 下载，init 与 upgrade 共用
│   ├── link.rs        # 软链判定 / 建立 / 删除，link 与 unlink 的编排
│   ├── status.rs      # 只读汇总各 harness 状态，输出固定词表
│   ├── doctor.rs      # 诊断四类异常并给修复命令，Cursor 给替代方案
│   ├── output.rs      # 输出排版：home 路径缩写、按显示宽度对齐的表格与着色
│   ├── upgrade.rs     # 从 GitHub Release 自更新：查版本、下载、原子替换
│   └── error.rs       # 统一错误 enum 与 Result 别名
├── rules/
│   ├── AGENTS.zh.md   # 全局规则模板（中文），init 按语言下载
│   └── AGENTS.en.md   # 全局规则模板（English）
├── tests/
│   ├── init.rs        # init 端到端测试：本地 file:// 规则源，不走网络
│   ├── link.rs        # link / unlink 端到端测试（临时 HOME 内起子进程）
│   ├── status.rs      # status 端到端测试：四种状态前置 + 只读性快照
│   └── doctor.rs      # doctor 端到端测试：四类异常 + 全正常前置
├── install.sh         # 一键安装脚本，内置加速前缀与 SHA256 校验
└── scripts/release.sh # 发版：检查、升版本、测试、打 tag、推送
```

## 模块

| 模块 | 路径 | 职责 | 主要入口 |
| --- | --- | --- | --- |
| 入口 | `src/main.rs` | 解析参数、把错误映射为退出码，其余转交 `cli::run` | `main` |
| CLI | `src/cli.rs` | `argh` 的 `FromArgs`、命令 enum、flag 定义与子命令分发 | `Cli`、`Command`、`run` |
| Harness 注册表 | `src/harness.rs` | harness 标识、全局规则路径与重定向环境变量、home 与事实源路径解析 | `HARNESSES`、`Harness::target_path`、`source_path`、`home_dir` |
| 建链范围 | `src/selection.rs` | 交互多选、`[skip]` 排除项的读写与摘要 | `Selection`、`selection_path`、`choose` |
| 链接 | `src/link.rs` | 目标状态判定、建链 / 删链、逐项输出与失败汇总 | `Target`、`Scope`、`inspect`、`ensure`、`remove`、`create_all`、`remove_all` |
| 状态 | `src/status.rs` | 遍历注册表只读汇总，`Target` 映射到固定状态词表并逐项输出 | `State`、`State::word`、`run` |
| 诊断 | `src/doctor.rs` | 只读诊断事实源与各建链项，输出原因 + 一行修复命令，Cursor 给替代方案，有异常时退出码 1 | `run` |
| 输出 | `src/output.rs` | home 路径缩写成 `~`、按显示宽度对齐的表格、终端着色 | `abbreviate`、`abbreviate_text`、`Cell`、`Line`、`row`、`print_table` |
| 初始化 | `src/init.rs` | 解析语言、下载规则模板、校验后原子写入事实源 | `LANGS`、`parse_lang`、`rules_url`、`run` |
| 网络 | `src/net.rs` | 加速策略、`curl` 下载与重定向查询，`init` / `upgrade` 共用 | `MirrorPolicy`、`fetch`、`download`、`latest_redirect` |
| 自更新 | `src/upgrade.rs` | 解析平台与目标版本、拼资产地址、原子替换自身 | `platform_suffix`、`asset_name`、`download_url`、`fetch_latest_version`、`install`、`run` |
| 错误 | `src/error.rs` | 全项目统一错误 enum，实现 `Display` + `std::error::Error` | `Error`、`Result` |

## 依赖

```mermaid
graph TD
  main --> cli
  main --> error
  main --> output
  cli --> init
  cli --> link
  cli --> status
  cli --> doctor
  cli --> upgrade
  cli --> error
  init --> harness
  init --> net
  init --> error
  link --> harness
  link --> selection
  link --> error
  link --> output
  status --> link
  status --> harness
  status --> selection
  status --> error
  status --> output
  doctor --> link
  doctor --> harness
  doctor --> selection
  doctor --> error
  doctor --> output
  upgrade --> net
  upgrade --> error
```

## 关键路径

`main`：`argh::from_env()` 解析出 `Cli` → `cli::run` 按 `Command` 分发 → `Err` 时把 `Error` 打成一行 stderr 并返回失败退出码；`PartialFailure` / `Abnormal` 已由表格逐行报过，`already_reported()` 为真时不再重复打一行。

排版：`link` / `unlink` / `status` / `doctor` 都先收集 `output::Line` 再交给 `output::print_table` 一次打印。`output::row` 负责把目标路径缩写成 `~/...`（`abbreviate`，home 之外原样保留），`Cell::toned` 决定该格语气（绿 / 黄 / 红 / 灰），列宽按终端显示宽度算（CJK 计 2 列），末列不补空格；补充说明（修复建议、失败原因）作为 `Line::note` 缩进两空格跟在所属行下面。颜色只在 stdout 是终端且未设 `NO_COLOR` 时输出，因此管道与重定向拿到的是纯文本，`tests/` 里的断言也按纯文本写。

`link`：`home_dir()` 定 home → `source_path(home)` 定事实源，事实源不是文件则立即 `SourceMissing`（不动任何目标）→ `Scope::resolve` 得出范围：默认弹 `dialoguer::MultiSelect`（默认勾选上次保存的范围，空格切换、回车确认、Esc 中止），只在 TTY 下弹，非 TTY 沿用 `Selection::load`；选择变化时写回 `~/.agents/rule-sync.toml` 的 `[skip]` 节。`--all` / `--only` 跳过交互且不改配置 → 遍历 `HARNESSES`：`Native` / `Unsupported` / 未选中项只输出跳过原因，其余经 `Harness::target_path` 取路径后交给 `ensure` → `inspect` 用 `symlink_metadata` 判 `Missing` / `Linked` / `WrongTarget` / `RealFile` / `Other` → 缺失时 `create_dir_all` 父目录再 `symlink`，错指向软链直接替换，真实文件无 `--force` 报 `TargetOccupied` 并在该行下补一行原因、继续后续项 → 有失败项返回 `PartialFailure` 使退出码非 0。

`unlink`：同样定位 home 与事实源，按同一范围逐项 `remove`，只删指向事实源的软链；真实文件、错指向软链、缺失位置计入跳过；无可删项仍成功。

`status`：`home_dir()` + `source_path(home)` 定位后遍历 `HARNESSES`；`Native` / `Unsupported` 直接映射 `原生读取` / `不支持` 且不碰文件系统；`Mode::Link` 经 `Harness::target_path` 取路径后交给 `link::inspect`，`Target` 映射为 `Linked` / `Missing` / `WrongTarget` / `RealFile`（目录等 `Other` 与 `RealFile` 一并归 `被真实文件占用`），由 `state.word()` 取词、`state.tone()` 取色，按「工具 / 路径 / 状态」三列打印；除 `HomeMissing` 与读取元数据失败外一律退出码 0。

`doctor`：`home_dir()` + `source_path(home)` 定位后先用 `is_file()` 判事实源是否存在——缺失时单独一行「事实源缺失」并在下方给出 `rule-sync init --lang zh` 修复命令，计 1 项异常，建链项只打「跳过：等待事实源就绪」，避免根因重复计数；事实源就绪时遍历 `HARNESSES`：`Native` 打「原生读取，无需处理」，`Unsupported`（Cursor）打「不支持」并给项目内 `AGENTS.md` / 账户级 User Rules 替代方案且不碰文件系统，`Mode::Link` 先看是否被 `Selection` 排除（排除项打「未选择：不参与建链」且不计异常），否则经 `diagnose` 判 `Missing` / `WrongTarget` / `RealFile` / `Other`，分别给 `rule-sync link`、`rule-sync link`、`rule-sync link --force`、手动移走后 `rule-sync link` 的修复命令；无异常时表格后空一行打印结论并退出码 0，有异常返回 `Abnormal { count }` 使退出码为 1。

目标路径解析：`Harness::target_path(home, env)` → 若该 harness 有重定向环境变量且取值非空，用该值（OpenCode 再拼 `opencode/`）→ 否则用 `<home>/<默认目录>` → 拼上规则文件名；`source_path(home)` 给出 `<home>/.agents/AGENTS.md`。

`init`：`home_dir()` 定 home（缺省目标是 `source_path(home)`，`--to` 可改）→ 用 `--lang` 经 `parse_lang` 归一（`zh`/`cn`/`chinese`、`en`/`eng`/`english`），没有 `--lang` 时在 TTY 下弹 `dialoguer::Select`，非 TTY 报 `LangRequired` → 目标已存在且无 `--force` 时报 `TargetOccupied` → 由 `rules_url(lang, RULE_SYNC_REF, RULE_SYNC_RULES_URL)` 拼出仓库 `rules/AGENTS.<lang>.md`（或自建镜像）→ `net::fetch` 按加速策略下载 → `validate` 挡掉错误页与空响应 → `write` 先写同目录临时文件再 `rename`，中断不留半截事实源。

`upgrade`：`MirrorPolicy::from_current_env()` 决定候选源顺序（默认直连 → `ghfast.top` → `ghproxy.net`，`off` 只直连，其它值当前缀）→ `platform_suffix()` 由 `env::consts` 映射到五个 target triple，其它平台报 `UnsupportedPlatform` → 无 `--version` 时 `fetch_latest_version` 经 `net::latest_redirect` 读 `/releases/latest` 的重定向终点，逐源尝试直到解析出带点的版本号 → `--check` 只打印比较结果 → 否则 `asset_name` / `download_url` 拼出资产地址，`net::download` 写同目录临时文件（各源依次重试，最后一次失败原因上报，原始地址而非镜像地址），`install` 补 0o755 后 `rename` 覆盖目标，默认目标是 `env::current_exe()`。
