//! `link` / `unlink` 的端到端测试：起子进程、注入临时 `HOME`、只操作 tempdir。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

/// 五个需要建链的 harness 及其相对临时 home 的目标路径。
const LINKED: [(&str, &str); 5] = [
    ("Claude Code", ".claude/CLAUDE.md"),
    ("Codex", ".codex/AGENTS.md"),
    ("Antigravity", ".gemini/AGENTS.md"),
    ("ZCode", ".zcode/AGENTS.md"),
    ("OpenCode", ".config/opencode/AGENTS.md"),
];

/// 全部重定向变量，测试里一律清空，避免读到真实环境。
const REDIRECTS: [&str; 5] = [
    "CLAUDE_CONFIG_DIR",
    "CODEX_HOME",
    "XDG_CONFIG_HOME",
    "KIMI_CODE_HOME",
    "DSH_HOME",
];

/// 临时 home，事实源已就位。
struct Sandbox {
    dir: TempDir,
}

impl Sandbox {
    fn new() -> Self {
        Self::with_source(true)
    }

    /// `with_source` 为假时不创建事实源，用于验证缺失时整体失败。
    fn with_source(with_source: bool) -> Self {
        let dir = tempfile::tempdir().expect("应能创建临时目录");
        if with_source {
            let source = dir.path().join(".agents").join("AGENTS.md");
            fs::create_dir_all(source.parent().expect("事实源应有父目录"))
                .expect("应能创建事实源目录");
            fs::write(&source, "# 全局规则\n").expect("应能写入事实源");
        }
        Self { dir }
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
        // 重定向变量显式置空：既证明空值按未设置处理，也确保真实环境不渗入子进程。
        for name in REDIRECTS {
            command.env(name, "");
        }
        command.output().expect("应能启动 rule-sync 子进程")
    }

    /// 断言该位置是指向事实源的软链。
    fn assert_linked(&self, relative: &str) {
        let path = self.target(relative);
        let destination = fs::read_link(&path)
            .unwrap_or_else(|error| panic!("{} 应是软链：{error}", path.display()));
        assert_eq!(
            destination,
            self.source(),
            "{} 应指向事实源",
            path.display()
        );
    }

    /// 断言该位置不存在任何条目（含软链）。
    fn assert_absent(&self, relative: &str) {
        let path = self.target(relative);
        assert!(
            fs::symlink_metadata(&path).is_err(),
            "{} 不应存在",
            path.display()
        );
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

fn make_symlink(source: &Path, path: &Path) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("应能创建父目录");
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(source, path).expect("应能建立软链");
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(source, path).expect("应能建立软链");
}

/// 五项建链成功、父目录自动创建，原生读取与不支持的项不建目录。
#[test]
fn link_creates_five_links_and_skips_three() {
    let sandbox = Sandbox::new();

    let output = sandbox.run(&["link"]);
    let text = combined(&output);
    assert!(output.status.success(), "link 应成功：{text}");

    for (_, relative) in LINKED {
        sandbox.assert_linked(relative);
    }

    for relative in [".kimi-code", ".dsh", ".cursor"] {
        assert!(
            !sandbox.home().join(relative).exists(),
            "{relative} 不应被创建"
        );
    }
    assert!(text.contains("Kimi Code"), "输出应含 Kimi Code：{text}");
    assert!(text.contains("DeepSeek Harness"));
    assert!(text.contains("Cursor"));
    assert!(text.contains("原生读取"), "应说明原生读取：{text}");
    assert!(text.contains("不支持"), "应说明不支持：{text}");
}

/// 已指向事实源的链接重复执行不报错。
#[test]
fn link_is_idempotent() {
    let sandbox = Sandbox::new();

    assert!(sandbox.run(&["link"]).status.success());
    let output = sandbox.run(&["link"]);
    assert!(output.status.success(), "重复 link 应成功");
    for (_, relative) in LINKED {
        sandbox.assert_linked(relative);
    }
}

/// 真实文件冲突时无 `--force` 失败、内容不变、其余四项仍建成；`--force` 后变软链。
#[test]
fn link_refuses_real_file_without_force_then_replaces() {
    let sandbox = Sandbox::new();
    let (_, occupied_relative) = LINKED[0];
    let occupied = sandbox.target(occupied_relative);
    fs::create_dir_all(occupied.parent().expect("应有父目录")).expect("应能建目录");
    fs::write(&occupied, "手写规则\n").expect("应能写文件");

    let output = sandbox.run(&["link"]);
    let text = combined(&output);
    assert!(!output.status.success(), "冲突应导致非 0 退出：{text}");
    assert_eq!(
        fs::read_to_string(&occupied).expect("文件应仍在"),
        "手写规则\n",
        "真实文件内容不应被改动"
    );
    for (_, relative) in &LINKED[1..] {
        sandbox.assert_linked(relative);
    }

    let forced = sandbox.run(&["link", "--force"]);
    let text = combined(&forced);
    assert!(forced.status.success(), "--force 应成功：{text}");
    sandbox.assert_linked(occupied_relative);
}

/// 错指向软链无需 `--force` 即被替换。
#[test]
fn link_replaces_wrong_symlink_without_force() {
    let sandbox = Sandbox::new();
    let (_, relative) = LINKED[1];
    let target = sandbox.target(relative);
    let stray = sandbox.home().join("stray.md");
    fs::write(&stray, "别处\n").expect("应能写文件");
    make_symlink(&stray, &target);

    let output = sandbox.run(&["link"]);
    let text = combined(&output);
    assert!(output.status.success(), "错指向应直接替换：{text}");
    sandbox.assert_linked(relative);
    assert_eq!(
        fs::read_to_string(&stray).expect("被指向的文件应仍在"),
        "别处\n"
    );
}

/// 事实源缺失时非 0 退出且临时 home 内无新建。
#[test]
fn link_fails_without_source_and_creates_nothing() {
    let sandbox = Sandbox::with_source(false);

    let output = sandbox.run(&["link"]);
    let text = combined(&output);
    assert!(!output.status.success(), "事实源缺失应失败：{text}");
    assert!(text.contains("事实源"), "应提示事实源缺失：{text}");

    for (_, relative) in LINKED {
        sandbox.assert_absent(relative);
    }
    for relative in [
        ".claude", ".codex", ".gemini", ".zcode", ".config", ".agents",
    ] {
        assert!(
            !sandbox.home().join(relative).exists(),
            "{relative} 不应被创建"
        );
    }
}

/// `unlink` 只删指向事实源的链接，保留真实文件与错指向软链；再跑一次仍成功。
#[test]
fn unlink_removes_only_tool_links() {
    let sandbox = Sandbox::new();
    assert!(sandbox.run(&["link"]).status.success());

    let (_, real_relative) = LINKED[0];
    let real = sandbox.target(real_relative);
    fs::remove_file(&real).expect("应能删除软链");
    fs::write(&real, "手写规则\n").expect("应能写真实文件");

    let (_, wrong_relative) = LINKED[1];
    let wrong = sandbox.target(wrong_relative);
    fs::remove_file(&wrong).expect("应能删除软链");
    let stray = sandbox.home().join("stray.md");
    fs::write(&stray, "别处\n").expect("应能写文件");
    make_symlink(&stray, &wrong);

    let output = sandbox.run(&["unlink"]);
    let text = combined(&output);
    assert!(output.status.success(), "unlink 应成功：{text}");

    for (_, relative) in &LINKED[2..] {
        sandbox.assert_absent(relative);
    }
    assert_eq!(
        fs::read_to_string(&real).expect("真实文件应保留"),
        "手写规则\n"
    );
    assert_eq!(
        fs::read_link(&wrong).expect("错指向软链应保留"),
        stray,
        "错指向软链不应被删除"
    );

    let again = sandbox.run(&["unlink"]);
    assert!(
        again.status.success(),
        "无可删项时也应成功：{}",
        combined(&again)
    );
}

/// 输出逐项带展示名、目标路径与动作。
#[test]
fn link_prints_one_line_per_harness() {
    let sandbox = Sandbox::new();

    let output = sandbox.run(&["link"]);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();

    for (name, relative) in LINKED {
        let path = sandbox.target(relative);
        let line = stdout
            .lines()
            .find(|line| line.starts_with(name))
            .unwrap_or_else(|| panic!("输出应有 {name} 一行：{stdout}"));
        assert!(line.contains(&path.display().to_string()), "{line}");
        assert!(line.contains("已建链"), "{line}");
    }
}
