//! `argh` 参数结构：顶层 [`Cli`] 与子命令 enum [`Command`]。

use argh::FromArgs;

/// 把 ~/.agents/AGENTS.md 软链接到各 AI harness 的全局规则位置。
#[derive(Debug, FromArgs)]
pub struct Cli {
    /// 子命令
    #[argh(subcommand)]
    pub command: Command,
}

/// 全部子命令。
#[derive(Debug, FromArgs)]
#[argh(subcommand)]
pub enum Command {
    Link(Link),
    Unlink(Unlink),
}

/// 为需要建链的 harness 建软链接。
#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "link")]
pub struct Link {
    /// 目标已是真实文件时强制替换为软链接
    #[argh(switch)]
    pub force: bool,
}

/// 删除由本工具建立的软链接。
#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "unlink")]
pub struct Unlink {}
