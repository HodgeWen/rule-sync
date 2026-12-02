//! `init` 命令：把全局规则模板下载到 `~/.agents/AGENTS.md`。
//!
//! 模板不内置在二进制里，而是随 Release 发布到仓库的 `rules/` 目录，避免规则正文
//! 变更就要重新编译发版。语言用 `--lang` 指定，缺省时在终端里询问。

use std::env;
use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use crate::cli::Init;
use crate::error::{Error, Result};
use crate::harness;
use crate::net::{self, MirrorPolicy};
use crate::output;

/// 发布仓库，`{owner}/{name}` 形式。
const REPO: &str = "HodgeWen/rule-sync";

/// 规则模板在仓库里的目录。
const RULES_DIR: &str = "rules";

/// 覆盖规则源目录的环境变量（自建镜像、离线目录或本地调试）。
const RULES_URL_ENV: &str = "RULE_SYNC_RULES_URL";

/// 覆盖规则源分支的环境变量。
const REF_ENV: &str = "RULE_SYNC_REF";

/// 可选语言：(标识, 展示名)。
pub const LANGS: [(&str, &str); 2] = [("zh", "中文"), ("en", "English")];

/// 解析语言标识，支持 `zh` / `cn` / `chinese` 等常见写法。
pub fn parse_lang(value: &str) -> Option<&'static str> {
    let normalized = value.trim().to_ascii_lowercase();
    LANGS.iter().map(|(id, _)| *id).find(|id| {
        normalized == *id
            || matches!(
                (normalized.as_str(), *id),
                ("cn" | "zh-cn" | "chinese" | "中文", "zh") | ("eng" | "english" | "英文", "en")
            )
    })
}

/// 规则源目录：默认取仓库默认分支的 `rules/`，可用 [`RULES_URL_ENV`] 整体覆盖。
pub fn rules_base(git_ref: &str, override_base: Option<String>) -> String {
    if let Some(base) = override_base {
        let trimmed = base.trim().trim_end_matches('/');
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    format!("https://raw.githubusercontent.com/{REPO}/{git_ref}/{RULES_DIR}")
}

/// 某种语言模板的下载地址。
///
/// 模板是纯文本，直接取仓库文件，不受发版节奏影响；`RULE_SYNC_REF` 可指向分支，
/// 便于改模板时先在分支上验证。
pub fn rules_url(lang: &str, git_ref: &str, override_base: Option<String>) -> String {
    format!("{}/AGENTS.{lang}.md", rules_base(git_ref, override_base))
}

/// 模板内容的基本校验：非空、是 Markdown 标题开头的正文。
///
/// 加速站故障时会返回 HTML 错误页，必须挡在写盘之前，否则事实源会被写坏。
fn validate(content: &str, url: &str) -> Result<()> {
    let trimmed = content.trim_start();
    let looks_like_rules = trimmed.starts_with('#') && content.contains("AGENTS.md");
    if !looks_like_rules {
        return Err(Error::TemplateInvalid {
            url: url.to_owned(),
        });
    }
    Ok(())
}

/// 目标事实源路径 `<home>/.agents/AGENTS.md`。
fn target_path(home: &Path) -> PathBuf {
    harness::source_path(home)
}

/// `init` 命令入口。
pub fn run(args: Init) -> Result<()> {
    let home = harness::home_dir().ok_or(Error::HomeMissing)?;
    let dest = match args.to {
        Some(path) => path,
        None => target_path(&home),
    };

    let lang = match args.lang.as_deref() {
        Some(value) => parse_lang(value).ok_or_else(|| Error::UnsupportedLang {
            value: value.to_owned(),
        })?,
        None => ask_lang()?,
    };

    if dest.exists() && !args.force {
        return Err(Error::TargetOccupied { path: dest });
    }

    let git_ref = env::var(REF_ENV).unwrap_or_else(|_| "main".to_owned());
    let url = rules_url(lang, git_ref.trim(), env::var(RULES_URL_ENV).ok());
    let policy = MirrorPolicy::from_current_env();
    let content = net::fetch(&url, &policy)?;
    validate(&content, &url)?;

    write(&dest, &content)?;
    println!(
        "已写入 {}（{}）",
        output::abbreviate(&home, &dest),
        lang_name(lang)
    );
    println!();
    println!("下一步：rule-sync link 建立软链接");
    Ok(())
}

/// 语言展示名；`id` 来自 [`LANGS`] 或 CLI 校验，未知时原样回显标识。
fn lang_name(id: &str) -> &'static str {
    LANGS
        .iter()
        .find(|(lang, _)| *lang == id)
        .map(|(_, name)| *name)
        .unwrap_or("未知语言")
}

/// 无 `--lang` 时询问语言；非终端下报错，避免脚本里挂住。
fn ask_lang() -> Result<&'static str> {
    if !std::io::stdin().is_terminal() {
        return Err(Error::LangRequired);
    }
    let items: Vec<&str> = LANGS.iter().map(|(_, name)| *name).collect();
    let index = dialoguer::Select::new()
        .with_prompt("选择全局规则语言")
        .items(&items)
        .default(0)
        .interact()
        .map_err(|error| Error::Interactive {
            reason: error.to_string(),
        })?;
    Ok(LANGS[index].0)
}

/// 写文件：先写同目录临时文件再 `rename`，中断不留半截事实源。
fn write(dest: &Path, content: &str) -> Result<()> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|source| Error::Io {
            action: "创建目录",
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let temp = dest.with_file_name(format!(
        ".{}.{}.tmp",
        dest.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "AGENTS.md".to_owned()),
        std::process::id()
    ));
    fs::write(&temp, content).map_err(|source| Error::Io {
        action: "写入规则文件",
        path: temp.clone(),
        source,
    })?;
    fs::rename(&temp, dest).map_err(|source| {
        let _ = fs::remove_file(&temp);
        Error::Io {
            action: "替换规则文件",
            path: dest.to_path_buf(),
            source,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 常见语言写法都能归一，未知写法返回 `None`。
    #[test]
    fn parse_lang_accepts_common_spellings() {
        for value in ["zh", "ZH", "cn", "zh-CN", "chinese", "中文"] {
            assert_eq!(parse_lang(value), Some("zh"), "{value}");
        }
        for value in ["en", "EN", "eng", "english", "英文"] {
            assert_eq!(parse_lang(value), Some("en"), "{value}");
        }
        assert_eq!(parse_lang("ja"), None);
        assert_eq!(parse_lang(""), None);
    }

    /// 模板地址指向仓库 `rules/` 下的对应语言文件，可整体覆盖规则源。
    #[test]
    fn rules_url_points_at_rules_dir() {
        assert_eq!(
            rules_url("zh", "main", None),
            "https://raw.githubusercontent.com/HodgeWen/rule-sync/main/rules/AGENTS.zh.md"
        );
        assert_eq!(
            rules_url("en", "feat/init", None),
            "https://raw.githubusercontent.com/HodgeWen/rule-sync/feat/init/rules/AGENTS.en.md"
        );
        assert_eq!(
            rules_url(
                "en",
                "main",
                Some("https://mirror.example/rules/".to_owned())
            ),
            "https://mirror.example/rules/AGENTS.en.md",
            "自建镜像覆盖整个目录，末尾斜杠不多留"
        );
        assert_eq!(
            rules_url("zh", "main", Some("  ".to_owned())),
            "https://raw.githubusercontent.com/HodgeWen/rule-sync/main/rules/AGENTS.zh.md",
            "空值按未覆盖处理"
        );
    }

    /// 模板校验挡掉 HTML 错误页与空响应。
    #[test]
    fn validate_rejects_non_markdown_payloads() {
        let url = "https://example.com/AGENTS.zh.md";
        assert!(validate("# AGENTS.md\n内容", url).is_ok());
        assert!(validate("<html><body>404</body></html>", url).is_err());
        assert!(validate("", url).is_err());
        assert!(
            validate("# 别的文件\n", url).is_err(),
            "应要求提到 AGENTS.md"
        );
    }

    /// 写文件会建父目录，重复写覆盖内容。
    #[test]
    fn write_creates_parent_and_overwrites() {
        let dir = tempfile::tempdir().expect("应能创建临时目录");
        let dest = dir.path().join("nested").join("AGENTS.md");

        write(&dest, "# AGENTS.md\n第一版\n").expect("应能写入");
        assert_eq!(
            fs::read_to_string(&dest).expect("应能读取"),
            "# AGENTS.md\n第一版\n"
        );

        write(&dest, "# AGENTS.md\n第二版\n").expect("应能覆盖");
        assert_eq!(
            fs::read_to_string(&dest).expect("应能读取"),
            "# AGENTS.md\n第二版\n"
        );
        assert!(
            fs::read_dir(dest.parent().expect("应有父目录"))
                .expect("应能列目录")
                .all(|entry| !entry
                    .expect("应能读条目")
                    .file_name()
                    .to_string_lossy()
                    .ends_with(".tmp")),
            "不应残留临时文件"
        );
    }

    /// 本仓库的两份模板都通过校验，避免改模板时把内容改坏。
    #[test]
    fn bundled_templates_pass_validation() {
        for (lang, _) in LANGS {
            let path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(RULES_DIR)
                .join(format!("AGENTS.{lang}.md"));
            let content = fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("{} 应存在：{error}", path.display()));
            validate(&content, &path.display().to_string())
                .unwrap_or_else(|error| panic!("{} 应通过校验：{error}", path.display()));
        }
    }
}
