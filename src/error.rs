//! 全项目统一错误类型。
//!
//! 只用 std + 自定义 enum，错误类型全部集中在本模块。

use std::error::Error as StdError;
use std::fmt;
use std::io;
use std::path::PathBuf;

/// 统一 `Result` 别名。
pub type Result<T> = std::result::Result<T, Error>;

/// 全部可恢复错误的集合。
#[derive(Debug)]
#[allow(dead_code)] // Io / SourceMissing / TargetOccupied / LinkFailed 由 P2 起的链接操作构造
pub enum Error {
    /// 文件系统操作失败
    Io {
        /// 正在执行的动作
        action: &'static str,
        /// 出错路径
        path: PathBuf,
        /// 底层错误
        source: io::Error,
    },
    /// 事实源不存在
    SourceMissing {
        /// 期望的事实源路径
        path: PathBuf,
    },
    /// 目标位置被真实文件占用，需要 `--force`
    TargetOccupied {
        /// 被占用的目标路径
        path: PathBuf,
    },
    /// 建立软链接失败
    LinkFailed {
        /// 目标路径
        path: PathBuf,
        /// 底层错误
        source: io::Error,
    },
    /// 子命令尚未实现
    NotImplemented {
        /// 子命令名
        command: &'static str,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io {
                action,
                path,
                source,
            } => write!(f, "{action} 失败：{}（{source}）", path.display()),
            Error::SourceMissing { path } => {
                write!(f, "事实源不存在：{}，请先创建该文件", path.display())
            }
            Error::TargetOccupied { path } => write!(
                f,
                "目标位置是真实文件：{}，确认替换请加 --force",
                path.display()
            ),
            Error::LinkFailed { path, source } => {
                write!(f, "建立软链接失败：{}（{source}）", path.display())
            }
            Error::NotImplemented { command } => {
                write!(f, "{command} 子命令尚未实现")
            }
        }
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Error::Io { source, .. } | Error::LinkFailed { source, .. } => Some(source),
            Error::SourceMissing { .. }
            | Error::TargetOccupied { .. }
            | Error::NotImplemented { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// `Display` 输出含路径与子命令名。
    #[test]
    fn display_includes_path_and_command() {
        let occupied = Error::TargetOccupied {
            path: Path::new("/tmp/home/.config/app/notes.md").to_path_buf(),
        };
        assert!(
            occupied
                .to_string()
                .contains("/tmp/home/.config/app/notes.md")
        );
        assert!(occupied.to_string().contains("--force"));

        let unimplemented = Error::NotImplemented { command: "link" };
        assert_eq!(unimplemented.to_string(), "link 子命令尚未实现");
    }

    /// `Io` 变体保留底层错误来源。
    #[test]
    fn io_error_keeps_source() {
        let err = Error::Io {
            action: "读取目标元数据",
            path: Path::new("/tmp/x").to_path_buf(),
            source: io::Error::other("boom"),
        };
        let source = err.source().expect("Io 应暴露底层错误");
        assert!(source.to_string().contains("boom"));
        assert!(err.to_string().contains("读取目标元数据"));
    }

    /// 事实源缺失与建链失败的提示可读。
    #[test]
    fn missing_source_and_link_failure_messages() {
        let missing = Error::SourceMissing {
            path: Path::new("/tmp/home/source/notes.md").to_path_buf(),
        };
        assert!(missing.to_string().contains("事实源不存在"));
        assert!(missing.to_string().contains("/tmp/home/source/notes.md"));
        assert!(missing.source().is_none());

        let failed = Error::LinkFailed {
            path: Path::new("/tmp/home/.config/app/notes.md").to_path_buf(),
            source: io::Error::other("permission denied"),
        };
        assert!(failed.to_string().contains("建立软链接失败"));
        assert!(failed.to_string().contains("permission denied"));
        assert!(failed.source().is_some());
    }
}
