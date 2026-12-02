//! 入口：解析参数、交给 [`cli::run`] 分发、把 [`Error`] 映射为退出码。

use std::process::ExitCode;

use crate::cli::Cli;

mod cli;
mod doctor;
mod error;
mod harness;
mod init;
mod link;
mod net;
mod output;
mod selection;
mod status;
mod upgrade;

fn main() -> ExitCode {
    let cli: Cli = argh::from_env();
    match cli::run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if !error.already_reported() {
                // 错误里的 home 路径同样缩写，避免整行被绝对路径撑开。
                let message = error.to_string();
                let message = match harness::home_dir() {
                    Some(home) => output::abbreviate_text(&home, &message),
                    None => message,
                };
                eprintln!("rule-sync: {message}");
            }
            ExitCode::FAILURE
        }
    }
}
