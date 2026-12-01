//! `status` 的端到端测试：起子进程、注入临时 `HOME`、只读不写。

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

/// 原生读取的两个 harness 及其不应存在的目标目录。
const NATIVE: [(&str, &str); 2] = [("Kimi Code", ".kimi-code"), ("DeepSeek Harness", ".dsh")];

/// 全部重定向变量，测试里一律清空，避免读到真实环境。
const REDIRECTS: [&str; 5] = [
    "CLAUDE_CONFIG_DIR",
    "CODEX_HOME",
    "XDG_CONFIG_HOME",
    "KIMI_CODE_HOME",
    "DSH_HOME",
];

/// 固定词表：输出里每行的状态词只允许来自这里。
const VOCABULARY: [&str; 6] = [
    "已链接",
    "未链接",
    "指向错误",
    "被真实文件占用",
    "原生读取",
    "不支持",
];

/// 注册表项数，等于 `status` 输出的行数。
const HARNESS_COUNT: usize = 8;

/// 临时 home，事实源已就位。
struct Sandbox {
    dir: TempDir,
}

impl Sandbox {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("应能创建临时目录");
        let source = dir.path().join(".agents").join("AGENTS.md");
        fs::create_dir_all(source.parent().expect("事实源应有父目录")).expect("应能创建事实源目录");
        fs::write(&source, "# 全局规则\n").expect("应能写入事实源");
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
            .find(|line| line.split('\t').next() == Some(name))
            .unwrap_or_else(|| panic!("输出应有 {name} 一行：{stdout}"))
            .to_owned()
    }

    /// 断言某展示名的行以给定状态词结尾。
    fn assert_state(&self, stdout: &str, name: &str, word: &str) {
        let line = self.line_of(stdout, name);
        let state = line.rsplit('\t').next().expect("行应有状态词");
        assert_eq!(state, word, "{name} 行状态词应正确：{line}");
    }

    /// 建链：直接写软链，不依赖 `link` 命令，保持本测试只读被测子命令。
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

    /// 临时 home 的目录项与软链指向快照，用于比对只读性。
    fn snapshot(&self) -> Vec<String> {
        let mut entries = Vec::new();
        collect(self.home(), "", &mut entries);
        entries.sort();
        entries
    }
}

/// 递归收集目录项与软链指向，路径统一成相对 home 的字符串。
fn collect(root: &Path, relative: &str, entries: &mut Vec<String>) {
    let dir = if relative.is_empty() {
        root.to_path_buf()
    } else {
        root.join(relative)
    };
    let reader = match fs::read_dir(&dir) {
        Ok(reader) => reader,
        Err(error) => panic!("应能读取 {}：{error}", dir.display()),
    };
    for entry in reader {
        let entry = entry.expect("应能读取目录项");
        let name = entry.file_name().to_string_lossy().to_string();
        let child = if relative.is_empty() {
            name.clone()
        } else {
            format!("{relative}/{name}")
        };
        let metadata = fs::symlink_metadata(entry.path()).expect("应能读取条目元数据");
        if metadata.file_type().is_symlink() {
            let destination = fs::read_link(entry.path()).expect("应能读取软链指向");
            entries.push(format!("{child} -> {}", destination.display()));
        } else {
            entries.push(child.clone());
            if metadata.is_dir() {
                collect(root, &child, entries);
            }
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

/// 空白临时 home：八行全部输出，五项未链接，两个原生读取，Cursor 不支持，退出码 0。
#[test]
fn status_on_empty_home_reports_all_eight() {
    let sandbox = Sandbox::new();

    let output = sandbox.run(&["status"]);
    let text = combined(&output);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    assert!(output.status.success(), "空白 home 下应成功：{text}");
    assert_eq!(
        stdout.lines().count(),
        HARNESS_COUNT,
        "每个 harness 一行：{stdout}"
    );

    for (name, relative) in LINKED {
        sandbox.assert_state(&stdout, name, "未链接");
        let line = sandbox.line_of(&stdout, name);
        assert!(
            line.contains(&sandbox.target(relative).display().to_string()),
            "建链项应打印目标路径：{line}"
        );
    }
    for (name, _) in NATIVE {
        sandbox.assert_state(&stdout, name, "原生读取");
        let line = sandbox.line_of(&stdout, name);
        assert!(
            !line.contains(sandbox.home().to_string_lossy().as_ref()),
            "不建链的项不应打印目标路径：{line}"
        );
    }
    sandbox.assert_state(&stdout, "Cursor", "不支持");

    for line in stdout.lines() {
        let state = line.rsplit('\t').next().expect("行应有状态词");
        assert!(
            VOCABULARY.contains(&state),
            "状态词只应来自固定词表：{line}"
        );
    }
}

/// 已链接：五项指向事实源时显示「已链接」，原生读取与不支持保持不变。
#[test]
fn status_reports_linked_harnesses() {
    let sandbox = Sandbox::new();
    for (_, relative) in LINKED {
        sandbox.make_symlink(&sandbox.source(), relative);
    }

    let output = sandbox.run(&["status"]);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    assert!(output.status.success(), "已建链时应成功：{stdout}");

    for (name, _) in LINKED {
        sandbox.assert_state(&stdout, name, "已链接");
    }
    for (name, _) in NATIVE {
        sandbox.assert_state(&stdout, name, "原生读取");
    }
    sandbox.assert_state(&stdout, "Cursor", "不支持");
}

/// 错指向软链显示「指向错误」，真实文件显示「被真实文件占用」。
#[test]
fn status_reports_wrong_symlink_and_occupied_path() {
    let sandbox = Sandbox::new();

    let stray = sandbox.home().join("stray.md");
    fs::write(&stray, "别处\n").expect("应能写文件");
    let (wrong_name, wrong_relative) = LINKED[0];
    sandbox.make_symlink(&stray, wrong_relative);

    let (occupied_name, occupied_relative) = LINKED[1];
    let occupied = sandbox.target(occupied_relative);
    fs::create_dir_all(occupied.parent().expect("应有父目录")).expect("应能建目录");
    fs::write(&occupied, "手写规则\n").expect("应能写文件");

    let output = sandbox.run(&["status"]);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    assert!(output.status.success(), "异常项也应退出码 0：{stdout}");

    sandbox.assert_state(&stdout, wrong_name, "指向错误");
    sandbox.assert_state(&stdout, occupied_name, "被真实文件占用");
    for (name, _) in &LINKED[2..] {
        sandbox.assert_state(&stdout, name, "未链接");
    }
}

/// `status` 前后临时 home 快照一致；三个不建链的目标目录始终不存在。
#[test]
fn status_is_read_only() {
    let sandbox = Sandbox::new();
    sandbox.make_symlink(&sandbox.source(), LINKED[0].1);

    let before = sandbox.snapshot();
    let output = sandbox.run(&["status"]);
    let after = sandbox.snapshot();
    assert!(
        output.status.success(),
        "status 应成功：{}",
        combined(&output)
    );
    assert_eq!(before, after, "status 不应改动临时 home 的任何条目");

    for relative in [".kimi-code", ".dsh", ".cursor"] {
        assert!(
            !sandbox.home().join(relative).exists(),
            "{relative} 不应存在"
        );
    }
}
