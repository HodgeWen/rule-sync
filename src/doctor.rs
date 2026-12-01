//! `doctor` 命令：诊断四类异常并给出可直接执行的修复命令。
//!
//! 判定复用 [`link::inspect`] 与 [`harness`] 注册表；本模块只读，不建目录、不改软链、不写文件。
//! 事实源缺失时只报这一条根因，建链项跳过诊断，避免同一根因被重复计数。

use std::path::Path;

use crate::error::{Error, Result};
use crate::harness::{self, HARNESSES, Harness, Mode};
use crate::link::{self, Target};

/// 事实源那一行没有 harness 标识与展示名，用固定标签。
const SOURCE_LABEL: &str = "事实源";
/// 正常项与不需要路径的项，第二、三列打印的占位。
const PLACEHOLDER: &str = "-";

/// `doctor` 命令：逐项列出诊断结论，存在任一异常时返回 [`Error::Abnormal`] 使退出码为 1。
///
/// 诊断对象是事实源与五个建链项的目标状态；原生读取项只说明无需处理，
/// 不支持的项（Cursor）给出替代方案。
pub fn run() -> Result<()> {
    let home = harness::home_dir().ok_or(Error::HomeMissing)?;
    let source = harness::source_path(&home);
    let env = |name: &str| std::env::var(name).ok();
    let source_ready = source.is_file();

    let mut problems = 0;
    let mut linked = 0;
    let mut native = 0;
    let mut unsupported = 0;
    if !source_ready {
        problems += 1;
        print_row(
            SOURCE_LABEL,
            PLACEHOLDER,
            Some(&source),
            "异常：事实源缺失",
            &format!("修复：先创建 {} 并写入全局规则", source.display()),
        );
    }

    for harness in &HARNESSES {
        match harness.mode {
            Mode::Native => {
                native += 1;
                report(harness, None, "正常：原生读取，无需处理", PLACEHOLDER);
            }
            Mode::Unsupported => {
                unsupported += 1;
                report(
                    harness,
                    None,
                    "不支持：官方没有全局规则位置",
                    "替代方案：在项目内放 AGENTS.md，或使用账户级 User Rules",
                );
            }
            Mode::Link => {
                let path = harness
                    .target_path(&home, env)
                    .expect("建链项应有全局规则路径");
                // 事实源缺失时链接状态无从判断，根因已单独报过一次。
                let (diagnosis, action) = if source_ready {
                    match link::inspect(&path, &source)? {
                        Target::Linked => {
                            linked += 1;
                            ("正常：已指向事实源", PLACEHOLDER)
                        }
                        Target::Missing => {
                            problems += 1;
                            ("异常：未链接", "修复：rule-sync link")
                        }
                        Target::WrongTarget => {
                            problems += 1;
                            ("异常：指向错误，软链未指向事实源", "修复：rule-sync link")
                        }
                        Target::RealFile => {
                            problems += 1;
                            (
                                "异常：被真实文件占用",
                                "修复：rule-sync link --force（替换该文件，建议先备份）",
                            )
                        }
                        Target::Other => {
                            problems += 1;
                            (
                                "异常：目标位置被目录或特殊文件占用",
                                "修复：先手动移走该目录，再运行 rule-sync link",
                            )
                        }
                    }
                } else {
                    ("跳过：等待事实源就绪", PLACEHOLDER)
                };
                report(harness, Some(&path), diagnosis, action);
            }
        }
    }

    if problems == 0 {
        println!("未发现异常：{linked} 项已链接，{native} 项原生读取，{unsupported} 项不支持");
        Ok(())
    } else {
        Err(Error::Abnormal { count: problems })
    }
}

/// 打印一行 harness 诊断：展示名、标识、目标路径（不需要路径时为 `-`）、原因、修复建议。
fn report(harness: &Harness, path: Option<&Path>, diagnosis: &str, action: &str) {
    print_row(harness.name, harness.id, path, diagnosis, action);
}

/// [`report`] 的底层打印；事实源那一行没有 harness，直接给标签与占位标识。
fn print_row(name: &str, id: &str, path: Option<&Path>, diagnosis: &str, action: &str) {
    let path = path.map_or_else(|| PLACEHOLDER.to_owned(), |path| path.display().to_string());
    println!("{name}\t{id}\t{path}\t{diagnosis}\t{action}");
}
