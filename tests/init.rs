//! `init` 的端到端测试：起子进程、注入临时 `HOME`、用本地 `file://` 目录当规则源。
//!
//! 不依赖网络：`RULE_SYNC_RULES_URL` 指向仓库里的 `rules/` 目录，`RULE_SYNC_MIRROR=off`
//! 保证不会拼加速前缀。这样测的仍是真实的下载、校验、落盘链路。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

/// 仓库里的规则目录，作为本地规则源。
fn rules_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("rules")
}

/// 临时 home。
struct Sandbox {
    dir: TempDir,
}

impl Sandbox {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().expect("应能创建临时目录"),
        }
    }

    fn home(&self) -> &Path {
        self.dir.path()
    }

    /// 事实源路径 `~/.agents/AGENTS.md`。
    fn source(&self) -> PathBuf {
        self.home().join(".agents").join("AGENTS.md")
    }

    /// 起子进程；规则源指向本地 `rules/` 目录，`RULE_SYNC_MIRROR=off` 关掉加速前缀。
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_rule-sync"))
            .env_clear()
            .env("HOME", self.home())
            .env("USERPROFILE", self.home())
            .env(
                "RULE_SYNC_RULES_URL",
                format!("file://{}", rules_dir().display()),
            )
            .env("RULE_SYNC_MIRROR", "off")
            .args(args)
            .current_dir(self.home())
            .output()
            .expect("应能启动 rule-sync 子进程")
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

/// `--lang zh` 把中文模板写到默认位置，并提示下一步执行 link。
#[test]
fn init_writes_chinese_rules_by_default_path() {
    let sandbox = Sandbox::new();

    let output = sandbox.run(&["init", "--lang", "zh"]);
    let text = combined(&output);
    assert!(output.status.success(), "init 应成功：{text}");

    let written = fs::read_to_string(sandbox.source()).expect("应写入事实源");
    let expected = fs::read_to_string(rules_dir().join("AGENTS.zh.md")).expect("仓库应有中文模板");
    assert_eq!(written, expected, "写入内容应与模板一致");
    assert!(text.contains("rule-sync link"), "应提示下一步：{text}");
}

/// `--lang en` 写英文模板，内容与中文模板不同。
#[test]
fn init_writes_english_rules() {
    let sandbox = Sandbox::new();

    let output = sandbox.run(&["init", "--lang", "en"]);
    assert!(
        output.status.success(),
        "init 应成功：{}",
        combined(&output)
    );

    let written = fs::read_to_string(sandbox.source()).expect("应写入事实源");
    let english = fs::read_to_string(rules_dir().join("AGENTS.en.md")).expect("仓库应有英文模板");
    let chinese = fs::read_to_string(rules_dir().join("AGENTS.zh.md")).expect("仓库应有中文模板");
    assert_eq!(written, english);
    assert_ne!(written, chinese);
}

/// 常见语言写法都能识别，不必记死 `zh` / `en`。
#[test]
fn init_accepts_common_language_spellings() {
    for value in ["cn", "chinese", "ZH"] {
        let sandbox = Sandbox::new();
        let output = sandbox.run(&["init", "--lang", value]);
        assert!(
            output.status.success(),
            "--lang {value} 应成功：{}",
            combined(&output)
        );
        assert!(sandbox.source().is_file());
    }
}

/// 未知语言直接失败且不写文件。
#[test]
fn init_rejects_unknown_language() {
    let sandbox = Sandbox::new();

    let output = sandbox.run(&["init", "--lang", "ja"]);
    let text = combined(&output);
    assert!(!output.status.success(), "未知语言应失败：{text}");
    assert!(text.contains("不支持的语言"), "{text}");
    assert!(!sandbox.source().exists(), "不应写入任何文件");
}

/// 非终端下没给 `--lang` 时报错，而不是挂住等输入。
#[test]
fn init_requires_language_when_not_interactive() {
    let sandbox = Sandbox::new();

    let output = sandbox.run(&["init"]);
    let text = combined(&output);
    assert!(!output.status.success(), "缺语言应失败：{text}");
    assert!(text.contains("--lang"), "应提示怎么指定：{text}");
    assert!(!sandbox.source().exists());
}

/// 已存在时默认拒绝覆盖，`--force` 才替换，且旧内容不被改动。
#[test]
fn init_refuses_existing_file_then_force_overwrites() {
    let sandbox = Sandbox::new();
    fs::create_dir_all(sandbox.home().join(".agents")).expect("应能建目录");
    fs::write(sandbox.source(), "# 我自己写的\n").expect("应能写入");

    let output = sandbox.run(&["init", "--lang", "zh"]);
    let text = combined(&output);
    assert!(!output.status.success(), "已存在应失败：{text}");
    assert!(text.contains("--force"), "应提示 --force：{text}");
    assert_eq!(
        fs::read_to_string(sandbox.source()).expect("应能读"),
        "# 我自己写的\n",
        "原文件不应被改动"
    );

    let forced = sandbox.run(&["init", "--lang", "zh", "--force"]);
    assert!(
        forced.status.success(),
        "--force 应成功：{}",
        combined(&forced)
    );
    assert!(
        fs::read_to_string(sandbox.source())
            .expect("应能读")
            .contains("核心原则"),
        "应替换为中文模板"
    );
}

/// `--to` 写到指定路径，默认位置保持空缺。
#[test]
fn init_can_write_to_custom_path() {
    let sandbox = Sandbox::new();
    let custom = sandbox.home().join("custom").join("rules.md");

    let output = sandbox.run(&[
        "init",
        "--lang",
        "zh",
        "--to",
        custom.to_str().expect("路径应为 UTF-8"),
    ]);
    assert!(
        output.status.success(),
        "init --to 应成功：{}",
        combined(&output)
    );
    assert!(custom.is_file(), "应写到指定路径");
    assert!(!sandbox.source().exists(), "不应同时写默认位置");
}

/// 规则源返回的不是规则正文（例如错误页）时失败，且不留下半截文件。
#[test]
fn init_rejects_non_rule_payload_and_writes_nothing() {
    let bad_dir = tempfile::tempdir().expect("应能创建临时目录");
    fs::write(
        bad_dir.path().join("AGENTS.zh.md"),
        "<html>404 not found</html>",
    )
    .expect("应能写入假模板");
    let sandbox = Sandbox::new();

    let output = Command::new(env!("CARGO_BIN_EXE_rule-sync"))
        .env_clear()
        .env("HOME", sandbox.home())
        .env("USERPROFILE", sandbox.home())
        .env(
            "RULE_SYNC_RULES_URL",
            format!("file://{}", bad_dir.path().display()),
        )
        .env("RULE_SYNC_MIRROR", "off")
        .args(["init", "--lang", "zh"])
        .current_dir(sandbox.home())
        .output()
        .expect("应能启动子进程");

    let text = combined(&output);
    assert!(!output.status.success(), "错误页应被拒绝：{text}");
    assert!(text.contains("不是可用的规则文件"), "{text}");
    assert!(!sandbox.source().exists(), "不应把错误页写成事实源");
    assert!(!sandbox.home().join(".agents").exists(), "连目录都不该创建");
}
