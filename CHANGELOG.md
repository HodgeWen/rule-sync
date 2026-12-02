# 更新日志

本文件记录每个版本的对外变化。发版时在顶部新增一节，格式：

```text
## [版本] - YYYY-MM-DD

### 新增 / 变更 / 修复

- 面向用户的描述
```

## [0.2.0] - 2026-12-02

### 破坏性变更

- `status` / `link` / `unlink` / `doctor` 的输出格式改为对齐表格，移除了原来的制表符分隔行与其中的 harness 标识列。脚本若在解析输出，需按新格式改写，或改用退出码判断
- `link` / `unlink` 在终端里默认弹出交互选择。脚本与非交互环境不受影响（沿用已保存的选择，默认全选），需要显式跳过交互时可加 `--all` 或 `--only a,b`

### 新增

- `init` 命令：下载全局规则模板到 `~/.agents/AGENTS.md`。缺省在终端里选语言，也可用 `--lang zh|en` 直接指定，`--force` 覆盖，`--to` 换路径
- 全局规则模板：仓库 `rules/AGENTS.zh.md` 与 `rules/AGENTS.en.md`，中文 / English 各一份
- 规则模板不内置在二进制里，`init` 运行时下载；`RULE_SYNC_RULES_URL` 可指向自建镜像或本地目录，`RULE_SYNC_REF` 可换分支
- 支持 Trae (CN)：建链到 `~/.trae-cn/user_rules/AGENTS.md`（全局规则目录内的 `.md` 全量加载）
- 支持 WorkBuddy：建链到 `~/.workbuddy/rules/AGENTS.md`，`WORKBUDDY_CONFIG_DIR` 可重定向数据根
- `link` 默认打开多选界面，默认全部勾选，空格切换、回车确认、Esc 取消；只有可建链的 harness 进列表
- 取消勾选的项记在 `~/.agents/rule-sync.toml` 的 `[skip]` 节，`unlink` 沿用同一范围
- `--all` 处理全部、`--only a,b` 只处理指定项，两者都不弹窗也不改已保存的选择
- `status` / `doctor` 新增「未选择」：被排除项不报状态、不诊断，避免把「不想建」算成异常

### 变更

- 输出改为按显示宽度对齐的三列表格（工具 / 路径 / 结论），中文按 2 列计算，不再用制表符分割而错位
- 所有命令打印的路径统一缩写成 `~/...`（Windows 上 `~\...`），只有 home 之外的路径保留绝对路径；`--force` 提示与错误信息里的路径同样缩写
- 修复建议、失败原因作为缩进行跟在所属行下方，不再挤在同一行
- 终端里按语义着色（正常绿、待修复黄、异常红、跳过灰），管道与重定向仍是纯文本，`NO_COLOR=1` 可关闭
- `link` / `unlink` 结束时给出汇总行；`PartialFailure` / `Abnormal` 不再在 stderr 重复打印已有结论
- `upgrade` 里的网络层抽到 `net` 模块，与 `init` 共用加速策略与 `curl` 调用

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
