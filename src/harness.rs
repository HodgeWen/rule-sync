//! harness 静态注册表：标识、展示名、全局规则路径、重定向环境变量。
//!
//! 全局规则的路径字面量只允许出现在本模块，其它模块一律经 [`Harness::target_path`] 取路径。

use std::env;
use std::path::{Path, PathBuf};

/// 事实源相对 home 的位置。
const SOURCE_RELATIVE_PATH: &str = ".agents/AGENTS.md";

/// harness 读取全局规则的方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// 需要把事实源软链接到目标路径
    Link,
    /// 已原生读取事实源，无需建链
    Native,
    /// 没有全局规则位置，不支持
    Unsupported,
}

/// 可覆盖 home 前缀的重定向环境变量。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Redirect {
    /// 环境变量名
    pub env: &'static str,
    /// 拼在环境变量值之后的子目录，空串表示直接用环境变量值
    pub subdir: &'static str,
}

impl Redirect {
    /// 变量有非空值时返回它指向的目录（已拼上子目录），空串或缺失视为未设置。
    fn dir(&self, env: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
        let value = env(self.env).filter(|value| !value.is_empty())?;
        let base = PathBuf::from(value);
        Some(if self.subdir.is_empty() {
            base
        } else {
            base.join(self.subdir)
        })
    }
}

/// 单个 harness 的静态描述。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Harness {
    /// 稳定标识，用于输出与测试
    pub id: &'static str,
    /// 展示名
    pub name: &'static str,
    /// 处理方式
    pub mode: Mode,
    /// 相对 home 的默认规则目录，`Unsupported` 为 `None`
    pub default_dir: Option<&'static str>,
    /// 规则文件名，`Unsupported` 为 `None`
    pub file_name: Option<&'static str>,
    /// 可覆盖 home 前缀的重定向环境变量
    pub redirect: Option<Redirect>,
}

impl Harness {
    /// 解析全局规则目标路径。
    ///
    /// `home` 是用户主目录，`env` 是按名取环境变量的闭包（重定向变量为空串时按未设置处理）。
    /// `Unsupported` 的 harness 没有全局位置，返回 `None`。
    pub fn target_path(
        &self,
        home: &Path,
        env: impl Fn(&str) -> Option<String>,
    ) -> Option<PathBuf> {
        let default_dir = self.default_dir?;
        let file_name = self.file_name?;
        let dir = match self.redirect.and_then(|redirect| redirect.dir(&env)) {
            Some(dir) => dir,
            None => home.join(default_dir),
        };
        Some(dir.join(file_name))
    }
}

/// 事实源路径：`<home>/.agents/AGENTS.md`。
pub fn source_path(home: &Path) -> PathBuf {
    home.join(SOURCE_RELATIVE_PATH)
}

/// 用户主目录：`HOME`，Windows 上回落到 `USERPROFILE`。
///
/// 两者都缺失或为空时返回 `None`，由调用方报错，不做猜测式回落。
pub fn home_dir() -> Option<PathBuf> {
    home_dir_from(|name| env::var(name).ok())
}

/// [`home_dir`] 的实现，环境变量由调用方注入，便于单测。
fn home_dir_from(env: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let candidates = ["HOME", "USERPROFILE"];
    candidates
        .iter()
        .find_map(|name| env(name).filter(|value| !value.is_empty()))
        .map(PathBuf::from)
}

/// 注册表，顺序与 `ARCHITECTURE.md` 的 harness 表一致。
pub const HARNESSES: [Harness; 10] = [
    Harness {
        id: "claude-code",
        name: "Claude Code",
        mode: Mode::Link,
        default_dir: Some(".claude"),
        file_name: Some("CLAUDE.md"),
        redirect: Some(Redirect {
            env: "CLAUDE_CONFIG_DIR",
            subdir: "",
        }),
    },
    Harness {
        id: "codex",
        name: "Codex",
        mode: Mode::Link,
        default_dir: Some(".codex"),
        file_name: Some("AGENTS.md"),
        redirect: Some(Redirect {
            env: "CODEX_HOME",
            subdir: "",
        }),
    },
    Harness {
        id: "antigravity",
        name: "Antigravity",
        mode: Mode::Link,
        default_dir: Some(".gemini"),
        file_name: Some("AGENTS.md"),
        redirect: None,
    },
    Harness {
        id: "zcode",
        name: "ZCode",
        mode: Mode::Link,
        default_dir: Some(".zcode"),
        file_name: Some("AGENTS.md"),
        redirect: None,
    },
    Harness {
        id: "opencode",
        name: "OpenCode",
        mode: Mode::Link,
        default_dir: Some(".config/opencode"),
        file_name: Some("AGENTS.md"),
        redirect: Some(Redirect {
            env: "XDG_CONFIG_HOME",
            subdir: "opencode",
        }),
    },
    Harness {
        id: "trae-cn",
        name: "Trae (CN)",
        mode: Mode::Link,
        default_dir: Some(".trae-cn/user_rules"),
        file_name: Some("AGENTS.md"),
        redirect: None,
    },
    Harness {
        id: "workbuddy",
        name: "WorkBuddy",
        mode: Mode::Link,
        default_dir: Some(".workbuddy/rules"),
        file_name: Some("AGENTS.md"),
        redirect: Some(Redirect {
            env: "WORKBUDDY_CONFIG_DIR",
            subdir: "rules",
        }),
    },
    Harness {
        id: "kimi-code",
        name: "Kimi Code",
        mode: Mode::Native,
        default_dir: Some(".kimi-code"),
        file_name: Some("AGENTS.md"),
        redirect: Some(Redirect {
            env: "KIMI_CODE_HOME",
            subdir: "",
        }),
    },
    Harness {
        id: "deepseek-harness",
        name: "DeepSeek Harness",
        mode: Mode::Native,
        default_dir: Some(".dsh"),
        file_name: Some("AGENTS.md"),
        redirect: Some(Redirect {
            env: "DSH_HOME",
            subdir: "",
        }),
    },
    Harness {
        id: "cursor",
        name: "Cursor",
        // Cursor 只支持项目内 AGENTS.md 与账户级 User Rules，没有全局文件位置。
        mode: Mode::Unsupported,
        default_dir: None,
        file_name: None,
        redirect: None,
    },
];

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn home() -> PathBuf {
        PathBuf::from("/home/tester")
    }

    /// 用固定表模拟环境变量，未列出的变量视为未设置。
    fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
        let table: HashMap<String, String> = pairs
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        move |name| table.get(name).cloned()
    }

    fn harness(id: &str) -> &'static Harness {
        HARNESSES
            .iter()
            .find(|harness| harness.id == id)
            .expect("注册表应包含该 harness")
    }

    fn target(id: &str, env: &impl Fn(&str) -> Option<String>) -> PathBuf {
        harness(id)
            .target_path(&home(), env)
            .expect("该 harness 应有全局规则路径")
    }

    /// 注册表含架构文档列出的十项，顺序一致。
    #[test]
    fn registry_lists_all_ten_harnesses() {
        let ids: Vec<&str> = HARNESSES.iter().map(|harness| harness.id).collect();
        assert_eq!(
            ids,
            [
                "claude-code",
                "codex",
                "antigravity",
                "zcode",
                "opencode",
                "trae-cn",
                "workbuddy",
                "kimi-code",
                "deepseek-harness",
                "cursor",
            ]
        );
    }

    /// 处理方式与架构一致：Kimi Code / DeepSeek Harness 原生读取，Cursor 不支持。
    #[test]
    fn mode_matches_architecture() {
        let native: Vec<&str> = HARNESSES
            .iter()
            .filter(|harness| harness.mode == Mode::Native)
            .map(|harness| harness.id)
            .collect();
        assert_eq!(native, ["kimi-code", "deepseek-harness"]);

        let unsupported: Vec<&str> = HARNESSES
            .iter()
            .filter(|harness| harness.mode == Mode::Unsupported)
            .map(|harness| harness.id)
            .collect();
        assert_eq!(unsupported, ["cursor"]);
    }

    /// 六个重定向变量未设置时回落到默认 home 路径。
    #[test]
    fn redirect_unset_falls_back_to_home() {
        let no_env = env_of(&[]);
        assert_eq!(
            target("claude-code", &no_env),
            home().join(".claude").join("CLAUDE.md")
        );
        assert_eq!(
            target("codex", &no_env),
            home().join(".codex").join("AGENTS.md")
        );
        assert_eq!(
            target("opencode", &no_env),
            home().join(".config").join("opencode").join("AGENTS.md")
        );
        assert_eq!(
            target("kimi-code", &no_env),
            home().join(".kimi-code").join("AGENTS.md")
        );
        assert_eq!(
            target("deepseek-harness", &no_env),
            home().join(".dsh").join("AGENTS.md")
        );
    }

    /// 无重定向变量的 Antigravity、ZCode、Trae (CN) 走默认路径。
    #[test]
    fn default_paths_without_redirect() {
        let no_env = env_of(&[]);
        assert_eq!(
            target("antigravity", &no_env),
            home().join(".gemini").join("AGENTS.md")
        );
        assert_eq!(
            target("zcode", &no_env),
            home().join(".zcode").join("AGENTS.md")
        );
        assert_eq!(
            target("trae-cn", &no_env),
            home().join(".trae-cn").join("user_rules").join("AGENTS.md")
        );
    }

    /// WorkBuddy 的用户规则在数据根下的 `rules/` 里，默认 `~/.workbuddy/rules/AGENTS.md`。
    #[test]
    fn workbuddy_reads_rules_subdirectory() {
        let no_env = env_of(&[]);
        assert_eq!(
            target("workbuddy", &no_env),
            home().join(".workbuddy").join("rules").join("AGENTS.md")
        );
        assert_eq!(
            target(
                "workbuddy",
                &env_of(&[("WORKBUDDY_CONFIG_DIR", "/opt/workbuddy")])
            ),
            Path::new("/opt/workbuddy").join("rules").join("AGENTS.md"),
            "重定向只换数据根，rules/ 子目录仍然要拼"
        );
    }

    /// 六个重定向变量命中时覆盖默认 home。
    #[test]
    fn redirect_set_overrides_home() {
        let cases = [
            (
                "claude-code",
                "CLAUDE_CONFIG_DIR",
                "/opt/claude",
                "/opt/claude/CLAUDE.md",
            ),
            ("codex", "CODEX_HOME", "/opt/codex", "/opt/codex/AGENTS.md"),
            (
                "opencode",
                "XDG_CONFIG_HOME",
                "/opt/xdg",
                "/opt/xdg/opencode/AGENTS.md",
            ),
            (
                "kimi-code",
                "KIMI_CODE_HOME",
                "/opt/kimi",
                "/opt/kimi/AGENTS.md",
            ),
            (
                "deepseek-harness",
                "DSH_HOME",
                "/opt/dsh",
                "/opt/dsh/AGENTS.md",
            ),
        ];
        for (id, env_name, value, expected) in cases {
            let env = env_of(&[(env_name, value)]);
            assert_eq!(
                target(id, &env),
                Path::new(expected).to_path_buf(),
                "{env_name} 命中时应覆盖 home"
            );
        }
    }

    /// `CLAUDE_CONFIG_DIR` 只换目录，文件名仍是 `CLAUDE.md`。
    #[test]
    fn claude_config_dir_keeps_claude_md_name() {
        assert_eq!(
            target(
                "claude-code",
                &env_of(&[("CLAUDE_CONFIG_DIR", "/opt/claude")])
            ),
            Path::new("/opt/claude").join("CLAUDE.md")
        );
    }

    /// `XDG_CONFIG_HOME` 下拼出 `opencode/AGENTS.md`。
    #[test]
    fn xdg_config_home_appends_opencode_dir() {
        assert_eq!(
            target("opencode", &env_of(&[("XDG_CONFIG_HOME", "/opt/xdg")])),
            Path::new("/opt/xdg").join("opencode").join("AGENTS.md")
        );
    }

    /// `CODEX_HOME` 下文件名是 `AGENTS.md`。
    #[test]
    fn codex_home_uses_agents_md() {
        assert_eq!(
            target("codex", &env_of(&[("CODEX_HOME", "/opt/codex")])),
            Path::new("/opt/codex").join("AGENTS.md")
        );
    }

    /// 重定向变量为空串时按未设置处理。
    #[test]
    fn empty_redirect_equals_unset() {
        let cases = [
            ("claude-code", "CLAUDE_CONFIG_DIR"),
            ("codex", "CODEX_HOME"),
            ("opencode", "XDG_CONFIG_HOME"),
            ("kimi-code", "KIMI_CODE_HOME"),
            ("deepseek-harness", "DSH_HOME"),
            ("workbuddy", "WORKBUDDY_CONFIG_DIR"),
        ];
        let no_env = env_of(&[]);
        for (id, env_name) in cases {
            assert_eq!(
                target(id, &env_of(&[(env_name, "")])),
                target(id, &no_env),
                "{env_name} 为空串时应回落到默认 home 路径"
            );
        }
    }

    /// 注册表里每个需要建链的项都有路径，Cursor 没有。
    #[test]
    fn every_linkable_harness_has_path() {
        let no_env = env_of(&[]);
        for harness in &HARNESSES {
            let path = harness.target_path(&home(), &no_env);
            if harness.mode == Mode::Unsupported {
                assert!(path.is_none(), "{} 不应有全局路径", harness.id);
            } else {
                assert!(path.is_some(), "{} 应有全局路径", harness.id);
            }
        }
    }

    /// 事实源路径是 `<home>/.agents/AGENTS.md`。
    #[test]
    fn source_path_lives_under_agents_dir() {
        assert_eq!(
            source_path(&home()),
            home().join(".agents").join("AGENTS.md")
        );
    }

    /// home 取 `HOME`，缺失时回落 `USERPROFILE`，空串与两者皆缺视为没有 home。
    #[test]
    fn home_dir_prefers_home_then_userprofile() {
        let both = env_of(&[("HOME", "/home/tester"), ("USERPROFILE", "/Users/tester")]);
        assert_eq!(home_dir_from(both).as_deref(), Some(home().as_path()));

        let only_profile = env_of(&[("USERPROFILE", "/Users/tester")]);
        assert_eq!(
            home_dir_from(only_profile),
            Some(PathBuf::from("/Users/tester"))
        );

        let empty_home = env_of(&[("HOME", ""), ("USERPROFILE", "/Users/tester")]);
        assert_eq!(
            home_dir_from(empty_home),
            Some(PathBuf::from("/Users/tester")),
            "空串应按未设置处理"
        );

        assert_eq!(home_dir_from(env_of(&[])), None);
    }
}
