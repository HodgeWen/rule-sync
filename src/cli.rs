//! `argh` 参数结构（[`Cli`]、[`Command`]）与子命令分发（[`run`]）。

use argh::FromArgs;

use crate::doctor;
use crate::error::Result;
use crate::link;
use crate::status;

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
    Status(Status),
    Doctor(Doctor),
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

/// 只读汇总各 harness 的链接状态。
#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "status")]
pub struct Status {}

/// 诊断异常并给出修复建议。
#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "doctor")]
pub struct Doctor {}

/// 按子命令分发；`main` 只负责解析参数与映射退出码。
pub fn run(cli: Cli) -> Result<()> {
    match cli.command {
        Command::Link(link) => link::create_all(link.force),
        Command::Unlink(_) => link::remove_all(),
        Command::Status(_) => status::run(),
        Command::Doctor(_) => doctor::run(),
    }
}
