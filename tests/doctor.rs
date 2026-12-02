//! `doctor` 的端到端测试：起子进程、注入临时 `HOME`、构造四类异常前置。

use std::fs;
use std::path::{MAIN_SEPARATOR_STR, Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

/// 七个需要建链的 harness 及其相对临时 home 的目标路径。
const LINKED: [(&str, &str); 7] = [
    ("Claude Code", ".claude/CLAUDE.md"),
    ("Codex", ".codex/AGENTS.md"),
    ("Antigravity", ".gemini/AGENTS.md"),
    ("ZCode", ".zcode/AGENTS.md"),
    ("OpenCode", ".config/opencode/AGENTS.md"),
    ("Trae (CN)", ".trae-cn/user_rules/AGENTS.md"),
    ("WorkBuddy", ".workbuddy/rules/AGENTS.md"),
];

/// 原生读取的两个 harness，不属于异常。
const NATIVE: [(&str, &str); 2] = [("Kimi Code", ".kimi-code"), ("DeepSeek Harness", ".dsh")];

/// 全部重定向变量，测试里一律清空，避免读到真实环境。
const REDIRECTS: [&str; 6] = [
    "CLAUDE_CONFIG_DIR",
    "CODEX_HOME",
    "XDG_CONFIG_HOME",
    "WORKBUDDY_CONFIG_DIR",
    "KIMI_CODE_HOME",
    "DSH_HOME",
];

/// 临时 home。
struct Sandbox {
    dir: TempDir,
}

impl Sandbox {
    /// 事实源已就位。
    fn new() -> Self {
        Self::with_source(true)
    }

    /// `with_source` 为假时不创建事实源，用于验证缺失诊断。
    fn with_source(with_source: bool) -> Self {
        let dir = tempfile::tempdir().expect("应能创建临时目录");
        let sandbox = Self { dir };
        if with_source {
            let source = sandbox.source();
            fs::create_dir_all(source.parent().expect("事实源应有父目录"))
                .expect("应能创建事实源目录");
            fs::write(&source, "# 全局规则\n").expect("应能写入事实源");
        }
        sandbox
    }

    fn home(&self) -> &Path {
        self.dir.path()
    }

    fn source(&self) -> PathBuf {
        self.home().join(".agents").join("AGENTS.md")
    }

    fn target(&self, relative: &str) -> PathBuf {
        self.home().join(relative)
    }

    /// 起子进程跑子命令，`env_clear` 隔离真实环境。
    fn run(&self, args: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rule-sync"));
        command
            .env_clear()
            .env("HOME", self.home())
            .env("USERPROFILE", self.home())
            .args(args)
            .current_dir(self.home());
        // 重定向变量显式置空，确保真实环境不渗入子进程。
        for name in REDIRECTS {
            command.env(name, "");
        }
        command.output().expect("应能启动 rule-sync 子进程")
    }

    /// 取 stdout 里某个展示名对应的那一行。
    fn line_of(&self, stdout: &str, name: &str) -> String {
        stdout
            .lines()
            .find(|line| {
                line.strip_prefix(name)
                    .is_some_and(|rest| rest.starts_with(' '))
            })
            .unwrap_or_else(|| panic!("输出应有 {name} 一行：{stdout}"))
            .to_owned()
    }

    /// 取某个展示名那一行及其缩进的补充说明行（修复建议等）。
    fn block_of(&self, stdout: &str, name: &str) -> String {
        let mut lines = stdout.lines().skip_while(|line| {
            !line
                .strip_prefix(name)
                .is_some_and(|rest| rest.starts_with(' '))
        });
        let mut block = vec![lines.next().unwrap_or_default().to_owned()];
        block.extend(
            lines
                .take_while(|line| line.starts_with(' '))
                .map(str::to_owned),
        );
        block.join("\n")
    }

    /// 该目标路径在输出里的缩写形式：`~/...`。
    fn shown_path(&self, relative: &str) -> String {
        format!(
            "~{MAIN_SEPARATOR_STR}{}",
            relative.replace('/', MAIN_SEPARATOR_STR)
        )
    }

    /// 建软链，不依赖 `link` 命令，保持本测试只构造前置。
    fn make_symlink(&self, source: &Path, relative: &str) {
        let path = self.target(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("应能创建父目录");
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(source, &path).expect("应能建立软链");
        #[cfg(windows)]
        std::os::windows::fs::symlink_file(source, &path).expect("应能建立软链");
    }

    /// 七个目标全部指向事实源，其余项保持正常。
    fn link_all(&self) {
        for (_, relative) in LINKED {
            self.make_symlink(&self.source(), relative);
        }
    }
}

/// 子进程输出转成便于断言的单串（stdout + stderr）。
fn combined(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// 七个建链项全部就绪：无异常结论、退出码 0，原生读取与 Cursor 仍各有一行。
#[test]
fn doctor_reports_healthy_home() {
    let sandbox = Sandbox::new();
    sandbox.link_all();

    let output = sandbox.run(&["doctor"]);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    assert!(output.status.success(), "全部正常时应退出码 0：{stdout}");
    assert!(stdout.contains("未发现异常"), "应输出正常结论：{stdout}");
    assert!(
        !stdout.contains("异常：事实源")
            && !stdout.contains("异常：未链接")
            && !stdout.contains("修复："),
        "正常场景不应出现异常行：{stdout}"
    );

    for (name, relative) in LINKED {
        let line = sandbox.line_of(&stdout, name);
        assert!(line.contains("已指向事实源"), "{line}");
        assert!(
            line.contains(&sandbox.shown_path(relative)),
            "应打印缩写后的目标路径：{line}"
        );
        assert!(
            !line.contains(sandbox.home().to_string_lossy().as_ref()),
            "不应出现绝对路径：{line}"
        );
    }
    for (name, _) in NATIVE {
        let line = sandbox.line_of(&stdout, name);
        assert!(line.contains("原生读取，无需处理"), "{line}");
    }
    let cursor = sandbox.block_of(&stdout, "Cursor");
    assert!(
        cursor.contains("AGENTS.md"),
        "Cursor 行应给替代方案：{cursor}"
    );
    assert!(
        cursor.contains("User Rules"),
        "Cursor 行应给替代方案：{cursor}"
    );
}

/// 事实源缺失：单独一行说明缺失并给出创建命令，退出码 1，建链项不误报未链接。
#[test]
fn doctor_flags_missing_source() {
    let sandbox = Sandbox::with_source(false);
    sandbox.link_all();

    let output = sandbox.run(&["doctor"]);
    let text = combined(&output);
    assert!(!output.status.success(), "事实源缺失应退出码 1：{text}");

    let block = sandbox.block_of(&text, "事实源");
    assert!(block.contains("事实源缺失"), "应说明事实源缺失：{block}");
    assert!(
        block.contains("~/.agents"),
        "应给出缩写后的事实源路径：{block}"
    );
    assert!(
        !block.contains(sandbox.home().to_string_lossy().as_ref()),
        "不应出现绝对路径：{block}"
    );
    assert!(
        block.contains("rule-sync init"),
        "应给出可执行的创建方式：{block}"
    );

    assert!(
        !text.contains("未链接"),
        "根因只报一次，建链项不应重复报未链接：{text}"
    );

    for (name, _) in NATIVE {
        assert!(sandbox.line_of(&text, name).contains("原生读取"));
    }
}

/// 未链接：每个建链项各自报原因，修复命令是 `rule-sync link`，退出码 1。
#[test]
fn doctor_flags_unlinked_harnesses() {
    let sandbox = Sandbox::new();

    let output = sandbox.run(&["doctor"]);
    let text = combined(&output);
    assert!(!output.status.success(), "未链接应退出码 1：{text}");

    for (name, relative) in LINKED {
        let block = sandbox.block_of(&text, name);
        assert!(block.contains("未链接"), "{block}");
        assert!(block.contains("修复：rule-sync link"), "{block}");
        assert!(block.contains(&sandbox.shown_path(relative)), "{block}");
        assert!(
            !block.contains(sandbox.home().to_string_lossy().as_ref()),
            "不应出现绝对路径：{block}"
        );
    }
    assert!(
        !text.contains("link --force"),
        "未链接不应建议 --force：{text}"
    );
}

/// 指向错误：报错指向并建议 `rule-sync link`（无需 `--force`），退出码 1。
#[test]
fn doctor_flags_wrong_symlink() {
    let sandbox = Sandbox::new();
    let stray = sandbox.home().join("stray.md");
    fs::write(&stray, "别处\n").expect("应能写文件");
    let (wrong_name, wrong_relative) = LINKED[2];
    sandbox.make_symlink(&stray, wrong_relative);
    for (_, relative) in LINKED.iter().filter(|(_, rel)| *rel != wrong_relative) {
        sandbox.make_symlink(&sandbox.source(), relative);
    }

    let output = sandbox.run(&["doctor"]);
    let text = combined(&output);
    assert!(!output.status.success(), "指向错误应退出码 1：{text}");

    let block = sandbox.block_of(&text, wrong_name);
    assert!(block.contains("指向错误"), "{block}");
    assert!(block.contains("修复：rule-sync link"), "{block}");
    assert!(!block.contains("--force"), "错指向无需 --force：{block}");
}

/// 被真实文件占用：报占用并建议 `rule-sync link --force`，退出码 1，文件内容不动。
#[test]
fn doctor_flags_real_file_occupying_target() {
    let sandbox = Sandbox::new();
    let (occupied_name, occupied_relative) = LINKED[3];
    let occupied = sandbox.target(occupied_relative);
    fs::create_dir_all(occupied.parent().expect("应有父目录")).expect("应能建目录");
    fs::write(&occupied, "手写规则\n").expect("应能写文件");
    for (_, relative) in LINKED.iter().filter(|(_, rel)| *rel != occupied_relative) {
        sandbox.make_symlink(&sandbox.source(), relative);
    }

    let output = sandbox.run(&["doctor"]);
    let text = combined(&output);
    assert!(!output.status.success(), "文件占用应退出码 1：{text}");

    let block = sandbox.block_of(&text, occupied_name);
    assert!(block.contains("被真实文件占用"), "{block}");
    assert!(block.contains("修复：rule-sync link --force"), "{block}");
    assert_eq!(
        fs::read_to_string(&occupied).expect("真实文件应保留"),
        "手写规则\n",
        "doctor 不应改动真实文件"
    );
}

/// 原生读取与 Cursor 不算异常：只剩它们时退出码 0。
#[test]
fn doctor_treats_native_and_unsupported_as_non_issues() {
    let sandbox = Sandbox::new();
    sandbox.link_all();

    let output = sandbox.run(&["doctor"]);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    assert!(
        output.status.success(),
        "不应因原生读取或不支持而失败：{stdout}"
    );
    // 表头 + 八行诊断 + 一行 Cursor 替代方案 + 空行 + 结论行。
    let summary: Vec<&str> = stdout
        .lines()
        .filter(|line| line.starts_with("未发现异常"))
        .collect();
    assert_eq!(
        summary,
        ["未发现异常：7 项已链接，2 项原生读取，1 项不支持"]
    );
    assert!(
        !sandbox.home().join(".cursor").exists(),
        "doctor 不应创建 Cursor 目录"
    );
}
