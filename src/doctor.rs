//! `doctor` 命令：诊断四类异常并给出可直接执行的修复命令。
//!
//! 判定复用 [`link::inspect`] 与 [`harness`] 注册表；本模块只读，不建目录、不改软链、不写文件。
//! 事实源缺失时只报这一条根因，建链项跳过诊断，避免同一根因被重复计数。

use std::path::Path;

use crate::error::{Error, Result};
use crate::harness::{self, HARNESSES, Mode};
use crate::link::{self, Target};
use crate::output::{self, Cell, Line, Tone};
use crate::selection;

/// 事实源那一行没有 harness 展示名，用固定标签。
const SOURCE_LABEL: &str = "事实源";

/// 表格的列名。
const HEADERS: [&str; 3] = ["工具", "路径", "诊断"];

/// 一条诊断结论：表格里的结论格，外加可选的缩进补充行。
struct Diagnosis {
    /// 结论单元格，已带语气
    verdict: Cell,
    /// 缩进补充行（修复建议、替代方案）
    note: Option<Cell>,
    /// 是否计入异常
    problem: bool,
}

impl Diagnosis {
    /// 正常结论。
    fn healthy(verdict: impl Into<String>) -> Self {
        Self {
            verdict: Cell::toned(Tone::Good, verdict),
            note: None,
            problem: false,
        }
    }

    /// 无需处理的项：灰字，可带一条灰色说明。
    fn ignored(verdict: impl Into<String>, note: Option<&str>) -> Self {
        Self {
            verdict: Cell::toned(Tone::Muted, verdict),
            note: note.map(|note| Cell::toned(Tone::Muted, note)),
            problem: false,
        }
    }

    /// 异常结论，附带修复建议。
    fn problem(verdict: impl Into<String>, fix: &str) -> Self {
        Self {
            verdict: Cell::toned(Tone::Bad, verdict),
            note: Some(Cell::toned(Tone::Bad, fix)),
            problem: true,
        }
    }

    /// 落成表格行；补充行以两空格缩进跟在所属行下方。
    fn into_line(self, name: &str, home: &Path, path: Option<&Path>) -> Line {
        let line = output::row(name, home, path, self.verdict);
        match self.note {
            Some(note) => line.note(note),
            None => line,
        }
    }
}

/// `doctor` 命令：逐项列出诊断结论，存在任一异常时返回 [`Error::Abnormal`] 使退出码为 1。
///
/// 诊断对象是事实源与各建链项的目标状态；原生读取项只说明无需处理，
/// 不支持的项（Cursor）给出替代方案。
pub fn run() -> Result<()> {
    let home = harness::home_dir().ok_or(Error::HomeMissing)?;
    let source = harness::source_path(&home);
    let selection = selection::Selection::load(&home)?;
    let env = |name: &str| std::env::var(name).ok();
    let source_ready = source.is_file();

    let mut rows = Vec::with_capacity(HARNESSES.len() + 1);
    let mut problems = 0;
    let mut linked = 0;
    let mut native = 0;
    let mut unsupported = 0;

    if !source_ready {
        problems += 1;
        rows.push(
            Diagnosis::problem(
                "异常：事实源缺失",
                "修复：rule-sync init --lang zh 下载一份模板",
            )
            .into_line(SOURCE_LABEL, &home, Some(&source)),
        );
    }

    for harness in &HARNESSES {
        let (diagnosis, path) = match harness.mode {
            Mode::Native => {
                native += 1;
                (Diagnosis::ignored("正常：原生读取，无需处理", None), None)
            }
            Mode::Unsupported => {
                unsupported += 1;
                (
                    Diagnosis::ignored(
                        "不支持：官方没有全局规则位置",
                        Some("替代方案：在项目内放 AGENTS.md，或使用账户级 User Rules"),
                    ),
                    None,
                )
            }
            Mode::Link => {
                let path = harness
                    .target_path(&home, env)
                    .expect("建链项应有全局规则路径");
                let diagnosis = if !selection.includes(harness.id) {
                    // 取消勾选的项不诊断，避免把「不想建」报成异常。
                    Diagnosis::ignored("未选择：不参与建链", Some("改回选：rule-sync link"))
                } else if source_ready {
                    // 事实源缺失时链接状态无从判断，根因已单独报过一次。
                    let diagnosis = diagnose(&path, &source)?;
                    if diagnosis.problem {
                        problems += 1;
                    } else {
                        linked += 1;
                    }
                    diagnosis
                } else {
                    Diagnosis::ignored("跳过：等待事实源就绪", None)
                };
                (diagnosis, Some(path))
            }
        };
        rows.push(diagnosis.into_line(harness.name, &home, path.as_deref()));
    }

    output::print_table(&HEADERS, &rows);
    if problems == 0 {
        println!();
        println!("未发现异常：{linked} 项已链接，{native} 项原生读取，{unsupported} 项不支持");
        Ok(())
    } else {
        Err(Error::Abnormal { count: problems })
    }
}

/// 诊断一个建链项。
fn diagnose(path: &Path, source: &Path) -> Result<Diagnosis> {
    Ok(match link::inspect(path, source)? {
        Target::Linked => Diagnosis::healthy("正常：已指向事实源"),
        Target::Missing => Diagnosis::problem("异常：未链接", "修复：rule-sync link"),
        Target::WrongTarget => {
            Diagnosis::problem("异常：指向错误，软链未指向事实源", "修复：rule-sync link")
        }
        Target::RealFile => Diagnosis::problem(
            "异常：被真实文件占用",
            "修复：rule-sync link --force（替换该文件，建议先备份）",
        ),
        Target::Other => Diagnosis::problem(
            "异常：目标位置被目录或特殊文件占用",
            "修复：先手动移走该目录，再运行 rule-sync link",
        ),
    })
}
