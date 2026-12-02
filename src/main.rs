//! 入口：解析参数、交给 [`cli::run`] 分发、把 [`Error`] 映射为退出码。

use std::process::ExitCode;

use crate::cli::Cli;

mod cli;
mod doctor;
mod error;
mod harness;
mod link;
mod status;
mod upgrade;

fn main() -> ExitCode {
    let cli: Cli = argh::from_env();
    match cli::run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rule-sync: {error}");
            ExitCode::FAILURE
        }
    }
}
