//! 入口：解析参数、分发子命令、把 [`Error`] 映射为退出码。

use std::process::ExitCode;

use crate::cli::{Cli, Command};
use crate::error::{Error, Result};

mod cli;
mod error;
mod harness;

fn main() -> ExitCode {
    let cli: Cli = argh::from_env();
    match run(cli.command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rule-sync: {error}");
            ExitCode::FAILURE
        }
    }
}

/// 分发到各子命令入口。
fn run(command: Command) -> Result<()> {
    match command {
        Command::Link(link) => link_entry(link.force),
        Command::Unlink(_) => unlink_entry(),
    }
}

/// `link` 入口，本阶段尚未接入建链行为。
fn link_entry(_force: bool) -> Result<()> {
    Err(Error::NotImplemented { command: "link" })
}

/// `unlink` 入口，本阶段尚未接入删链行为。
fn unlink_entry() -> Result<()> {
    Err(Error::NotImplemented { command: "unlink" })
}
