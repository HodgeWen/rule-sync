//! `argh` 参数结构（[`Cli`]、[`Command`]）与子命令分发（[`run`]）。

use argh::FromArgs;

use crate::doctor;
use crate::error::Result;
use crate::link::{self, Scope};
use crate::status;

/// 当前版本号。
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// 把 ~/.agents/AGENTS.md 软链接到各 AI harness 的全局规则位置。
#[derive(Debug, FromArgs)]
pub struct Cli {
    /// 显示版本号
    #[argh(switch, short = 'V')]
    pub version: bool,

    /// 子命令
    #[argh(subcommand)]
    pub command: Option<Command>,
}

/// 全部子命令。
#[derive(Debug, FromArgs)]
#[argh(subcommand)]
pub enum Command {
    Init(Init),
    Link(Link),
    Unlink(Unlink),
    Status(Status),
    Doctor(Doctor),
    Upgrade(Upgrade),
}

/// 把全局规则模板下载到 `~/.agents/AGENTS.md`。
#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "init")]
pub struct Init {
    /// 规则语言：zh 或 en；缺省时在终端里选择
    #[argh(option)]
    pub lang: Option<String>,

    /// 已存在时覆盖
    #[argh(switch)]
    pub force: bool,

    /// 写到指定路径，缺省为 ~/.agents/AGENTS.md
    #[argh(option)]
    pub to: Option<std::path::PathBuf>,
}

/// 为需要建链的 harness 建软链接。
#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "link")]
pub struct Link {
    /// 目标已是真实文件时强制替换为软链接
    #[argh(switch)]
    pub force: bool,

    /// 不弹出选择界面，直接处理全部 harness
    #[argh(switch)]
    pub all: bool,

    /// 只处理指定 harness（逗号分隔，如 claude-code,codex）
    #[argh(option)]
    pub only: Option<String>,
}

/// 删除由本工具建立的软链接。
#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "unlink")]
pub struct Unlink {
    /// 不弹出选择界面，直接处理全部 harness
    #[argh(switch)]
    pub all: bool,

    /// 只处理指定 harness（逗号分隔，如 claude-code,codex）
    #[argh(option)]
    pub only: Option<String>,
}

/// 只读汇总各 harness 的链接状态。
#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "status")]
pub struct Status {}

/// 诊断异常并给出修复建议。
#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "doctor")]
pub struct Doctor {}

/// 从 GitHub Release 更新自身到最新版本。
#[derive(Debug, FromArgs)]
#[argh(subcommand, name = "upgrade")]
pub struct Upgrade {
    /// 指定版本，缺省取最新
    #[argh(option)]
    pub version: Option<String>,

    /// 只检查是否有新版本，不下载
    #[argh(switch)]
    pub check: bool,

    /// 已是同版本时仍然重新下载
    #[argh(switch)]
    pub force: bool,

    /// 写到指定路径，缺省覆盖当前可执行文件
    #[argh(option)]
    pub to: Option<std::path::PathBuf>,
}

/// 按子命令分发；`main` 只负责解析参数与映射退出码。
pub fn run(cli: Cli) -> Result<()> {
    if cli.version {
        println!("rule-sync {VERSION}");
        return Ok(());
    }
    let Some(command) = cli.command else {
        // 没有子命令也没有 --version：打印帮助后按错误退出，避免静默成功。
        return Err(crate::error::Error::NoCommand);
    };
    match command {
        Command::Init(init) => crate::init::run(init),
        Command::Link(link) => link::create_all(link.force, Scope::from_flags(link.all, link.only)),
        Command::Unlink(unlink) => link::remove_all(Scope::from_flags(unlink.all, unlink.only)),
        Command::Status(_) => status::run(),
        Command::Doctor(_) => doctor::run(),
        Command::Upgrade(upgrade) => crate::upgrade::run(upgrade),
    }
}
