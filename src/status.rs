//! `status` 命令：只读汇总每个 harness 的链接状态。
//!
//! 判定全部复用 [`link::inspect`]，本模块不建目录、不删条目、不写任何文件。

use std::path::Path;

use crate::error::{Error, Result};
use crate::harness::{self, HARNESSES, Harness, Mode};
use crate::link::{self, Target};

/// 状态词：已是指向事实源的软链。
pub const LINKED: &str = "已链接";
/// 状态词：目标位置不存在。
pub const MISSING: &str = "未链接";
/// 状态词：是软链，但指向其它路径。
pub const WRONG_TARGET: &str = "指向错误";
/// 状态词：目标位置被真实文件（或目录等非软链条目）占用。
pub const OCCUPIED: &str = "被真实文件占用";
/// 状态词：harness 已原生读取事实源，无需建链。
pub const NATIVE: &str = "原生读取";
/// 状态词：harness 官方没有全局规则位置。
pub const UNSUPPORTED: &str = "不支持";

/// `status` 输出的状态，取值限定在固定词表内。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// 对应 [`LINKED`]
    Linked,
    /// 对应 [`MISSING`]
    Missing,
    /// 对应 [`WRONG_TARGET`]
    WrongTarget,
    /// 对应 [`OCCUPIED`]
    Occupied,
    /// 对应 [`NATIVE`]
    Native,
    /// 对应 [`UNSUPPORTED`]
    Unsupported,
}

impl From<Target> for State {
    /// 目录、特殊文件等非软链条目和真实文件一样占住了目标位置，一并归入 [`State::Occupied`]：
    /// 词表只有六个词，`status` 不为此另造新词。
    fn from(target: Target) -> Self {
        match target {
            Target::Linked => Self::Linked,
            Target::Missing => Self::Missing,
            Target::WrongTarget => Self::WrongTarget,
            Target::RealFile | Target::Other => Self::Occupied,
        }
    }
}

impl State {
    /// 该状态在固定词表里的词。
    pub fn word(self) -> &'static str {
        match self {
            Self::Linked => LINKED,
            Self::Missing => MISSING,
            Self::WrongTarget => WRONG_TARGET,
            Self::Occupied => OCCUPIED,
            Self::Native => NATIVE,
            Self::Unsupported => UNSUPPORTED,
        }
    }
}

/// `status` 命令：每个 harness 输出一行，正常路径（含全部未链接）退出码 0。
///
/// 事实源缺失不算异常：此时建链项一律显示「未链接」，`link` 会因此失败，`status` 只做汇总。
pub fn run() -> Result<()> {
    let home = harness::home_dir().ok_or(Error::HomeMissing)?;
    let source = harness::source_path(&home);
    let env = |name: &str| std::env::var(name).ok();

    for harness in &HARNESSES {
        match harness.mode {
            // 原生读取与不支持的项没有目标路径，不碰文件系统。
            Mode::Native => report(harness, None, State::Native),
            Mode::Unsupported => report(harness, None, State::Unsupported),
            Mode::Link => {
                let path = harness
                    .target_path(&home, env)
                    .expect("建链项应有全局规则路径");
                let state = State::from(link::inspect(&path, &source)?);
                report(harness, Some(&path), state);
            }
        }
    }
    Ok(())
}

/// 打印一行：展示名、标识、解析后的目标路径（不建链的项为 `-`）、状态词。
fn report(harness: &Harness, path: Option<&Path>, state: State) {
    let path = path.map_or_else(|| "-".to_owned(), |path| path.display().to_string());
    println!(
        "{}\t{}\t{}\t{}",
        harness.name,
        harness.id,
        path,
        state.word()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 四种链接状态按 `Target` 变体映射，目录等非软链条目并入占用。
    #[test]
    fn target_maps_to_state_word() {
        let cases = [
            (Target::Missing, State::Missing, "未链接"),
            (Target::Linked, State::Linked, "已链接"),
            (Target::WrongTarget, State::WrongTarget, "指向错误"),
            (Target::RealFile, State::Occupied, "被真实文件占用"),
            (Target::Other, State::Occupied, "被真实文件占用"),
        ];
        for (target, state, word) in cases {
            assert_eq!(State::from(target), state);
            assert_eq!(state.word(), word);
        }
    }

    /// 词表固定为六项，顺序与架构一致。
    #[test]
    fn vocabulary_is_fixed() {
        let words = [
            State::Linked.word(),
            State::Missing.word(),
            State::WrongTarget.word(),
            State::Occupied.word(),
            State::Native.word(),
            State::Unsupported.word(),
        ];
        assert_eq!(
            words,
            [
                "已链接",
                "未链接",
                "指向错误",
                "被真实文件占用",
                "原生读取",
                "不支持",
            ]
        );
    }
}
