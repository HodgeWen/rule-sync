//! 软链接的判定、建立与删除，以及 `link` / `unlink` 两个命令的编排。
//!
//! 判定一律用 [`fs::symlink_metadata`]，不跟随软链：指向别处的软链、真实文件与目录必须区分开。
//! 任何失败都原样向上抛，绝不降级为复制。

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::harness::{self, HARNESSES, Harness, Mode};
use crate::output::{self, Cell, Line, Tone};
use crate::selection;

/// 原生读取的 harness 不建链。
const SKIP_NATIVE: &str = "跳过（原生读取，无需建链）";
/// 没有全局规则位置的 harness 不建链。
const SKIP_UNSUPPORTED: &str = "跳过（不支持：官方无全局规则位置）";
/// 被用户取消勾选的 harness 本次不处理。
const SKIP_UNSELECTED: &str = "跳过（未选择，可用 rule-sync link 重新勾选）";

/// 表格的列名。
const HEADERS: [&str; 3] = ["工具", "路径", "动作"];

/// 不建链的处理方式对应的跳过原因；`Mode::Link` 返回 `None`。
fn skip_reason(mode: Mode) -> Option<&'static str> {
    match mode {
        Mode::Link => None,
        Mode::Native => Some(SKIP_NATIVE),
        Mode::Unsupported => Some(SKIP_UNSUPPORTED),
    }
}

/// 目标位置当前状态。
///
/// 变体名按任务清单固定（`Missing` / `Linked` / `WrongTarget` / `RealFile` / `Other`），
/// 与状态词表一一对应，故不因 `WrongTarget` 与 enum 同名而改名。
#[allow(clippy::enum_variant_names)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// 目标不存在（含父目录不存在）
    Missing,
    /// 已是指向事实源的软链
    Linked,
    /// 是软链，但指向其它路径
    WrongTarget,
    /// 是真实文件
    RealFile,
    /// 目录或其它特殊文件
    Other,
}

/// [`ensure`] 的动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// 新建软链
    Created,
    /// 删掉旧软链或真实文件后重建
    Replaced,
    /// 已是正确软链，未改动
    Unchanged,
}

impl Action {
    /// 面向用户的一行描述。
    pub fn describe(self) -> &'static str {
        match self {
            Self::Created => "已建链",
            Self::Replaced => "已替换",
            Self::Unchanged => "跳过（已指向事实源）",
        }
    }

    /// 输出的语气：真正改动过为绿，未改动为灰。
    fn tone(self) -> Tone {
        match self {
            Self::Created | Self::Replaced => Tone::Good,
            Self::Unchanged => Tone::Muted,
        }
    }
}

/// [`remove`] 的结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removal {
    /// 删除了指向事实源的软链
    Removed,
    /// 未删除，附跳过原因
    Skipped(&'static str),
}

impl Removal {
    /// 面向用户的一行描述。
    pub fn describe(self) -> &'static str {
        match self {
            Self::Removed => "已删除",
            Self::Skipped(reason) => reason,
        }
    }

    /// 输出的语气：删除为绿，跳过为灰。
    fn tone(self) -> Tone {
        match self {
            Self::Removed => Tone::Good,
            Self::Skipped(_) => Tone::Muted,
        }
    }
}

/// `link` 命令：为选中的 harness 建软链。
///
/// 事实源缺失时在碰任何目标之前整体失败，一个链接都不建。
/// 交互选项（[`Scope`]）决定哪些 harness 参与，选择会写回 `~/.agents/rule-sync.toml`。
/// 单个目标失败不中断其余项，全部处理完后以 [`Error::PartialFailure`] 汇总。
pub fn create_all(force: bool, scope: Scope) -> Result<()> {
    let home = harness::home_dir().ok_or(Error::HomeMissing)?;
    let source = harness::source_path(&home);
    if !source.is_file() {
        return Err(Error::SourceMissing { path: source });
    }

    let Some(selection) = scope.resolve(&home)? else {
        println!("已取消，未做任何改动");
        return Ok(());
    };
    let env = |name: &str| std::env::var(name).ok();
    let mut rows = Vec::with_capacity(HARNESSES.len());
    let mut changed = 0;
    let mut failed = 0;
    for harness in &HARNESSES {
        let Some(target) = link_target(&home, harness, &env, &selection) else {
            rows.push(skipped_row(&home, harness, &selection));
            continue;
        };
        let line = match ensure(&source, &target, force) {
            Ok(action) => {
                if action != Action::Unchanged {
                    changed += 1;
                }
                output::row(
                    harness.name,
                    &home,
                    Some(&target),
                    Cell::toned(action.tone(), action.describe()),
                )
            }
            Err(error) => {
                failed += 1;
                failed_row(&home, harness, &target, &error)
            }
        };
        rows.push(line);
    }
    output::print_table(&HEADERS, &rows);
    if changed > 0 && failed == 0 {
        println!();
        println!("{changed} 项已更新");
    }
    finish(failed)
}

/// `unlink` 命令：删除本工具为选中项建立的软链，真实文件与错指向软链原样保留。
///
/// 无可删项也算成功。范围沿用 `link` 保存的选择，避免删掉已排除项的链接。
pub fn remove_all(scope: Scope) -> Result<()> {
    let home = harness::home_dir().ok_or(Error::HomeMissing)?;
    let source = harness::source_path(&home);

    let Some(selection) = scope.resolve(&home)? else {
        println!("已取消，未做任何改动");
        return Ok(());
    };
    let env = |name: &str| std::env::var(name).ok();
    let mut rows = Vec::with_capacity(HARNESSES.len());
    let mut removed = 0;
    let mut skipped = 0;
    let mut failed = 0;
    for harness in &HARNESSES {
        let Some(target) = link_target(&home, harness, &env, &selection) else {
            skipped += 1;
            rows.push(skipped_row(&home, harness, &selection));
            continue;
        };
        let line = match remove(&source, &target) {
            Ok(removal) => {
                match removal {
                    Removal::Removed => removed += 1,
                    Removal::Skipped(_) => skipped += 1,
                }
                output::row(
                    harness.name,
                    &home,
                    Some(&target),
                    Cell::toned(removal.tone(), removal.describe()),
                )
            }
            Err(error) => {
                failed += 1;
                failed_row(&home, harness, &target, &error)
            }
        };
        rows.push(line);
    }
    output::print_table(&HEADERS, &rows);
    println!();
    println!("已删除 {removed} 条链接，跳过 {skipped} 项");
    finish(failed)
}

/// 建链范围。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    /// 弹出多选，默认勾选上次保存的范围，确认后写回配置
    Ask,
    /// 全部 harness，不改保存的选择
    All,
    /// 只用命令行给定的标识
    Only(Vec<String>),
}

impl Scope {
    /// 由命令行开关决定范围；`--only` 优先于 `--all`。
    pub fn from_flags(all: bool, only: Option<String>) -> Self {
        match only {
            Some(ids) => Self::Only(
                ids.split(',')
                    .map(str::trim)
                    .filter(|id| !id.is_empty())
                    .map(str::to_owned)
                    .collect(),
            ),
            None if all => Self::All,
            None => Self::Ask,
        }
    }

    /// 解析出本次要用的选择；用户在交互里取消时返回 `None`，调用方应整体中止。
    ///
    /// `Ask` 在非终端（管道、CI）下不弹窗，沿用保存的选择，保证脚本行为稳定。
    fn resolve(&self, home: &Path) -> Result<Option<selection::Selection>> {
        match self {
            Self::Only(ids) => Ok(Some(selection::Selection::only(ids))),
            Self::All => Ok(Some(selection::Selection::all())),
            Self::Ask => {
                let saved = selection::Selection::load(home)?;
                let Some(chosen) = selection::choose(home, &saved)? else {
                    return Ok(None);
                };
                if chosen != saved {
                    chosen.save(home)?;
                    println!("{}", chosen.describe());
                    println!();
                }
                Ok(Some(chosen))
            }
        }
    }
}

/// 需要建链的项返回目标路径；未被选中、原生读取与不支持的项返回 `None`。
fn link_target(
    home: &Path,
    harness: &Harness,
    env: &impl Fn(&str) -> Option<String>,
    selection: &selection::Selection,
) -> Option<PathBuf> {
    if harness.mode != Mode::Link || !selection.includes(harness.id) {
        return None;
    }
    Some(
        harness
            .target_path(home, env)
            .expect("建链项应有全局规则路径"),
    )
}

/// 不建链的项：路径列为占位，结论列说明跳过原因（未选择 / 原生读取 / 不支持）。
fn skipped_row(home: &Path, harness: &Harness, selection: &selection::Selection) -> Line {
    let reason = if harness.mode == Mode::Link && !selection.includes(harness.id) {
        SKIP_UNSELECTED
    } else {
        skip_reason(harness.mode).expect("只有不建链的项才跳过")
    };
    output::row(harness.name, home, None, Cell::toned(Tone::Muted, reason))
}

/// 失败行：结论列写「失败」，下一行缩进给出具体原因。
fn failed_row(home: &Path, harness: &Harness, path: &Path, error: &Error) -> Line {
    let detail = output::abbreviate_text(home, &error.to_string());
    output::row(
        harness.name,
        home,
        Some(path),
        Cell::toned(Tone::Bad, "失败"),
    )
    .note(Cell::toned(Tone::Bad, detail))
}

/// 判定目标位置当前状态，不跟随软链。
pub fn inspect(path: &Path, source: &Path) -> Result<Target> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Target::Missing),
        Err(error) => {
            return Err(Error::Io {
                action: "读取目标元数据",
                path: path.to_path_buf(),
                source: error,
            });
        }
    };

    let file_type = metadata.file_type();
    if file_type.is_symlink() {
        let destination = fs::read_link(path).map_err(|error| Error::Io {
            action: "读取软链指向",
            path: path.to_path_buf(),
            source: error,
        })?;
        return Ok(if destination == source {
            Target::Linked
        } else {
            Target::WrongTarget
        });
    }

    Ok(if file_type.is_file() {
        Target::RealFile
    } else {
        Target::Other
    })
}

/// 确保 `path` 是指向 `source` 的软链。
///
/// - 缺失：先建父目录再建链
/// - 已是正确软链：不动，视为成功
/// - 错指向软链：直接替换，不需要 `force`
/// - 真实文件：`force` 为假时报 [`Error::TargetOccupied`]，为真时替换
/// - 目录等其它类型：始终报 [`Error::UnsupportedTarget`]
pub fn ensure(source: &Path, path: &Path, force: bool) -> Result<Action> {
    match inspect(path, source)? {
        Target::Missing => {
            create_parent(path)?;
            create_link(source, path)?;
            Ok(Action::Created)
        }
        Target::Linked => Ok(Action::Unchanged),
        Target::WrongTarget => {
            remove_entry(path)?;
            create_link(source, path)?;
            Ok(Action::Replaced)
        }
        Target::RealFile if force => {
            remove_entry(path)?;
            create_link(source, path)?;
            Ok(Action::Replaced)
        }
        Target::RealFile => Err(Error::TargetOccupied {
            path: path.to_path_buf(),
        }),
        Target::Other => Err(Error::UnsupportedTarget {
            path: path.to_path_buf(),
        }),
    }
}

/// 删除指向 `source` 的软链；真实文件、错指向软链、缺失位置一律跳过并给出原因。
pub fn remove(source: &Path, path: &Path) -> Result<Removal> {
    let removal = match inspect(path, source)? {
        Target::Linked => {
            remove_entry(path)?;
            Removal::Removed
        }
        Target::Missing => Removal::Skipped("跳过（目标不存在）"),
        Target::WrongTarget => Removal::Skipped("跳过（指向其它路径，不是本工具的链接）"),
        Target::RealFile => Removal::Skipped("跳过（真实文件）"),
        Target::Other => Removal::Skipped("跳过（目录或特殊文件）"),
    };
    Ok(removal)
}

/// 有失败项时返回汇总错误，让退出码非 0。
fn finish(failed: usize) -> Result<()> {
    if failed == 0 {
        Ok(())
    } else {
        Err(Error::PartialFailure { failed })
    }
}

/// 建父目录，`create_dir_all` 对已存在的目录是空操作。
fn create_parent(path: &Path) -> Result<()> {
    let Some(parent) = path.parent() else {
        return Ok(());
    };
    if parent.as_os_str().is_empty() {
        return Ok(());
    }
    fs::create_dir_all(parent).map_err(|error| Error::Io {
        action: "创建目标目录",
        path: parent.to_path_buf(),
        source: error,
    })
}

/// 删除目标位置的单个条目，软链只删链本身。
fn remove_entry(path: &Path) -> Result<()> {
    fs::remove_file(path).map_err(|error| Error::Io {
        action: "删除旧目标",
        path: path.to_path_buf(),
        source: error,
    })
}

#[cfg(unix)]
fn create_link(source: &Path, path: &Path) -> Result<()> {
    std::os::unix::fs::symlink(source, path).map_err(|error| Error::LinkFailed {
        path: path.to_path_buf(),
        source: error,
    })
}

#[cfg(windows)]
fn create_link(source: &Path, path: &Path) -> Result<()> {
    /// `ERROR_PRIVILEGE_NOT_HELD`。
    const PRIVILEGE_NOT_HELD: i32 = 1314;

    std::os::windows::fs::symlink_file(source, path).map_err(|error| {
        let error = if error.raw_os_error() == Some(PRIVILEGE_NOT_HELD) {
            // 不降级为复制：权限不足时提示开启开发者模式或以管理员身份运行。
            std::io::Error::new(
                error.kind(),
                format!("{error}；Windows 建立软链接需要开发者模式或管理员权限"),
            )
        } else {
            error
        };
        Error::LinkFailed {
            path: path.to_path_buf(),
            source: error,
        }
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use tempfile::TempDir;

    use super::*;

    /// 临时 home，事实源已就位。
    fn sandbox() -> (TempDir, PathBuf) {
        let dir = tempfile::tempdir().expect("应能创建临时目录");
        let source = dir.path().join(".agents").join("AGENTS.md");
        fs::create_dir_all(source.parent().expect("事实源应有父目录")).expect("应能创建事实源目录");
        fs::write(&source, "# rules\n").expect("应能写入事实源");
        (dir, source)
    }

    fn make_symlink(source: &Path, path: &Path) {
        #[cfg(unix)]
        std::os::unix::fs::symlink(source, path).expect("应能建立软链");
        #[cfg(windows)]
        std::os::windows::fs::symlink_file(source, path).expect("应能建立软链");
    }

    /// 缺失 / 正确软链 / 错指向软链 / 真实文件 / 目录五种状态判定正确。
    #[test]
    fn inspect_reports_each_state() {
        let (dir, source) = sandbox();
        let home = dir.path();

        let missing = home.join("nowhere").join("AGENTS.md");
        assert_eq!(
            inspect(&missing, &source).expect("判定应成功"),
            Target::Missing
        );

        let real = home.join("real.md");
        fs::write(&real, "手写").expect("应能写真实文件");
        assert_eq!(
            inspect(&real, &source).expect("判定应成功"),
            Target::RealFile
        );
        assert_eq!(inspect(home, &source).expect("判定应成功"), Target::Other);

        let linked = home.join("linked.md");
        make_symlink(&source, &linked);
        assert_eq!(
            inspect(&linked, &source).expect("判定应成功"),
            Target::Linked
        );

        let wrong = home.join("wrong.md");
        make_symlink(&real, &wrong);
        assert_eq!(
            inspect(&wrong, &source).expect("判定应成功"),
            Target::WrongTarget
        );
    }

    /// 缺失时建父目录并建链，重复执行不再改动，错指向直接替换。
    #[test]
    fn ensure_creates_parent_dirs_and_replaces_wrong_link() {
        let (dir, source) = sandbox();
        let target = dir.path().join("nested").join("deep").join("AGENTS.md");

        assert_eq!(
            ensure(&source, &target, false).expect("应能建链"),
            Action::Created
        );
        assert_eq!(fs::read_link(&target).expect("应是软链"), source);
        assert_eq!(
            ensure(&source, &target, false).expect("判定应成功"),
            Action::Unchanged
        );

        let other = dir.path().join("other.md");
        fs::write(&other, "other").expect("应能写文件");
        fs::remove_file(&target).expect("应能删除软链");
        make_symlink(&other, &target);
        assert_eq!(
            ensure(&source, &target, false).expect("错指向应直接替换"),
            Action::Replaced
        );
        assert_eq!(fs::read_link(&target).expect("应是软链"), source);
    }

    /// 真实文件无 `--force` 报占用且内容不变，带 `--force` 时替换为软链。
    #[test]
    fn ensure_refuses_real_file_without_force() {
        let (dir, source) = sandbox();
        let target = dir.path().join("AGENTS.md");
        fs::write(&target, "手写").expect("应能写文件");

        let error = ensure(&source, &target, false).expect_err("无 --force 应报错");
        assert!(matches!(error, Error::TargetOccupied { .. }));
        assert_eq!(fs::read_to_string(&target).expect("文件应仍在"), "手写");

        assert_eq!(
            ensure(&source, &target, true).expect("--force 应替换"),
            Action::Replaced
        );
        assert_eq!(fs::read_link(&target).expect("应是软链"), source);
    }

    /// 目录等其它类型始终报错，不随 `--force` 删除。
    #[test]
    fn ensure_refuses_directories_even_with_force() {
        let (dir, source) = sandbox();
        let target = dir.path().join("rules");
        fs::create_dir_all(&target).expect("应能建目录");

        let error = ensure(&source, &target, true).expect_err("目录不应被替换");
        assert!(matches!(error, Error::UnsupportedTarget { .. }));
        assert!(target.is_dir(), "目录应原样保留");
    }

    /// 删链只动指向事实源的软链，其它情况跳过且不改动。
    #[test]
    fn remove_only_deletes_links_to_source() {
        let (dir, source) = sandbox();
        let real = dir.path().join("real.md");
        fs::write(&real, "手写").expect("应能写文件");
        let linked = dir.path().join("linked.md");
        make_symlink(&source, &linked);
        let wrong = dir.path().join("wrong.md");
        make_symlink(&real, &wrong);

        assert_eq!(
            remove(&source, &linked).expect("应能删除"),
            Removal::Removed
        );
        assert!(
            fs::symlink_metadata(&linked).is_err(),
            "指向事实源的链接应被删除"
        );

        assert!(matches!(
            remove(&source, &wrong).expect("判定应成功"),
            Removal::Skipped(_)
        ));
        assert_eq!(
            fs::read_to_string(&wrong).expect("错指向链接应保留"),
            "手写"
        );

        assert!(matches!(
            remove(&source, &real).expect("判定应成功"),
            Removal::Skipped(_)
        ));
        assert_eq!(fs::read_to_string(&real).expect("真实文件应保留"), "手写");

        let missing = dir.path().join("missing.md");
        assert!(matches!(
            remove(&source, &missing).expect("判定应成功"),
            Removal::Skipped(_)
        ));
    }
}
