//! 建链范围的选择：默认全部 harness，交互里取消勾选的项记在 `~/.agents/rule-sync.toml`。
//!
//! 选择只影响 `link` / `unlink` 的处理范围，不改事实源，也不影响 `status` / `doctor`
//! 的只读汇总——它们照旧展示全部 harness，被排除项标注为「未选择」。

use std::collections::BTreeSet;
use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::harness::{HARNESSES, Harness, Mode};
use crate::output;

/// 选择文件相对 home 的位置，与事实源同在一个 `.agents` 目录。
const SELECTION_FILE: &str = ".agents/rule-sync.toml";

/// 选择文件里的节名。
const SECTION: &str = "[skip]";

/// 选择文件的存放路径。
pub fn selection_path(home: &Path) -> PathBuf {
    home.join(SELECTION_FILE)
}

/// 建链范围：哪些 harness 被排除。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Selection {
    /// 被取消勾选的 harness 标识
    skipped: BTreeSet<String>,
}

impl Selection {
    /// 全部 harness 都参与建链。
    pub fn all() -> Self {
        Self::default()
    }

    /// 只保留给定标识；不认识或没给出的都不参与。
    pub fn only(ids: &[String]) -> Self {
        let kept = ids.iter().map(String::as_str).collect::<BTreeSet<_>>();
        let skipped = HARNESSES
            .iter()
            .map(|harness| harness.id)
            .filter(|id| !kept.contains(id))
            .map(str::to_owned)
            .collect();
        Self { skipped }
    }

    /// 从选择文件读取；文件不存在视为全部选中。
    ///
    /// 只认得注册表里的标识，其余（已下线的 harness、手写垃圾）读时丢弃，
    /// 下次保存时自然清理掉。
    pub fn load(home: &Path) -> Result<Self> {
        let path = selection_path(home);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Self::all()),
            Err(source) => {
                return Err(Error::Io {
                    action: "读取选择配置",
                    path,
                    source,
                });
            }
        };
        Ok(Self::parse(&text))
    }

    /// 解析选择文件内容，只保留注册表里的标识。
    fn parse(text: &str) -> Self {
        let known: BTreeSet<&str> = HARNESSES.iter().map(|harness| harness.id).collect();
        let mut skipped = BTreeSet::new();
        let mut in_section = false;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') {
                in_section = line == SECTION;
                continue;
            }
            if !in_section {
                continue;
            }
            let id = line.split('=').next().map(str::trim).unwrap_or_default();
            if known.contains(id) {
                skipped.insert(id.to_owned());
            }
        }
        Self { skipped }
    }

    /// 是否参与建链。
    pub fn includes(&self, id: &str) -> bool {
        !self.skipped.contains(id)
    }

    /// 切换某项的选择状态，返回切换后的状态。
    pub fn toggle(&mut self, id: &str) -> bool {
        if self.skipped.remove(id) {
            true
        } else {
            self.skipped.insert(id.to_owned());
            false
        }
    }

    /// 写回选择文件。
    ///
    /// 全部选中时删掉文件，避免留下一个空配置；否则写明排除项，附一段说明。
    pub fn save(&self, home: &Path) -> Result<()> {
        let path = selection_path(home);
        if self.skipped.is_empty() {
            return match fs::remove_file(&path) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(source) => Err(Error::Io {
                    action: "删除选择配置",
                    path,
                    source,
                }),
            };
        }

        let mut text = String::from(
            "# rule-sync 建链范围：列在这里的 harness 不参与 link / unlink。\n\
             # 由 `rule-sync link` 的交互选择写入，也可以手改后删掉对应行恢复。\n\n\
             [skip]\n",
        );
        for id in &self.skipped {
            text.push_str(id);
            text.push_str(" = false\n");
        }

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|source| Error::Io {
                action: "创建配置目录",
                path: parent.to_path_buf(),
                source,
            })?;
        }
        fs::write(&path, text).map_err(|source| Error::Io {
            action: "写入选择配置",
            path,
            source,
        })
    }

    /// 面向用户的一行摘要，如「已选 5 / 7 项，跳过 OpenCode、Trae (CN)」。
    ///
    /// 分母只算可建链的 harness：原生读取与不支持的项本来就不在选择范围里。
    pub fn describe(&self) -> String {
        let total = HARNESSES
            .iter()
            .filter(|harness| harness.mode == Mode::Link)
            .count();
        let skipped = self.skipped_names();
        if skipped.is_empty() {
            return format!("全部 {total} 项都参与建链");
        }
        let names = skipped.join("、");
        format!(
            "已选 {} / {total} 项，跳过 {names}",
            total - self.skipped.len()
        )
    }

    /// 排除项的展示名（只列可建链的项）。
    pub fn skipped_names(&self) -> Vec<&'static str> {
        HARNESSES
            .iter()
            .filter(|harness| harness.mode == Mode::Link)
            .filter(|harness| !self.includes(harness.id))
            .map(|harness| harness.name)
            .collect()
    }
}

/// 交互式选择建链范围。
///
/// 默认勾选上次保存的范围，空格切换、回车确认。只有需要建链的 harness 才进列表——
/// 原生读取与不支持的项勾了也没有意义。
///
/// 返回 `None` 表示用户在界面里取消（Esc / q）：调用方应整体中止，不建也不删。
pub fn choose(home: &Path, selection: &Selection) -> Result<Option<Selection>> {
    if !std::io::stdin().is_terminal() {
        // 非终端（管道、CI）没有界面可用，沿用已保存的选择。
        return Ok(Some(selection.clone()));
    }

    let env = |name: &str| std::env::var(name).ok();
    let candidates: Vec<&Harness> = HARNESSES
        .iter()
        .filter(|harness| harness.mode == Mode::Link)
        .collect();
    let items: Vec<String> = candidates
        .iter()
        .map(|harness| {
            let path = harness
                .target_path(home, env)
                .map(|path| output::abbreviate(home, &path))
                .expect("建链项应有全局规则路径");
            format!("{:<18} {path}", harness.name)
        })
        .collect();
    let defaults: Vec<bool> = candidates
        .iter()
        .map(|harness| selection.includes(harness.id))
        .collect();

    let Some(picked) = dialoguer::MultiSelect::new()
        .with_prompt("选择要建链的 harness（空格切换，回车确认，Esc 取消）")
        .items(&items)
        .defaults(&defaults)
        .report(false)
        .interact_opt()
        .map_err(|error| Error::Interactive {
            reason: error.to_string(),
        })?
    else {
        return Ok(None);
    };

    let mut chosen = Selection::all();
    for (index, harness) in candidates.iter().enumerate() {
        if !picked.contains(&index) {
            chosen.toggle(harness.id);
        }
    }
    Ok(Some(chosen))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// 全部选中时写不进文件，读取也回到全部选中。
    #[test]
    fn all_selected_removes_file() {
        let dir = tempfile::tempdir().expect("应能创建临时目录");
        let home = dir.path();

        assert_eq!(
            Selection::all(),
            Selection::load(home).expect("缺失应视为全选")
        );
        Selection::all().save(home).expect("保存应成功");
        assert!(!selection_path(home).exists(), "全选不应留下配置文件");
    }

    /// 取消勾选后能往返读写，只影响对应项。
    #[test]
    fn toggle_round_trips_through_file() {
        let dir = tempfile::tempdir().expect("应能创建临时目录");
        let home = dir.path();

        let mut selection = Selection::all();
        assert!(!selection.toggle("zcode"), "首次切换应为取消选择");
        assert!(!selection.includes("zcode"));
        assert!(selection.includes("codex"));
        assert!(selection.toggle("zcode"), "再次切换应为恢复选择");
        assert!(selection.includes("zcode"));

        selection.toggle("zcode");
        selection.save(home).expect("保存应成功");
        let text = fs::read_to_string(selection_path(home)).expect("应写入文件");
        assert!(text.contains("[skip]"), "{text}");
        assert!(text.contains("zcode = false"), "{text}");

        let loaded = Selection::load(home).expect("读取应成功");
        assert_eq!(loaded, selection);
        assert!(!loaded.includes("zcode"));
    }

    /// 未知标识与其它节一律忽略，避免手误把项永久藏起来。
    #[test]
    fn parse_ignores_unknown_ids_and_other_sections() {
        let text = "[other]\nzcode = false\n[skip]\nnope = false\ncodex = false\n";
        let selection = Selection::parse(text);
        assert!(!selection.includes("codex"));
        assert!(selection.includes("zcode"), "其它节里的项不应生效");
        assert!(selection.includes("claude-code"));
    }

    /// 摘要只统计可建链的 harness，跳过项按展示名列全。
    #[test]
    fn describe_counts_linkable_harnesses() {
        let linkable = HARNESSES
            .iter()
            .filter(|harness| harness.mode == Mode::Link)
            .count();
        let mut selection = Selection::all();
        assert!(
            selection
                .describe()
                .contains(&format!("全部 {linkable} 项"))
        );

        selection.toggle("trae-cn");
        let text = selection.describe();
        assert!(text.contains("Trae (CN)"), "{text}");
        assert!(
            text.contains(&format!("已选 {} / {linkable} 项", linkable - 1)),
            "{text}"
        );
        assert_eq!(selection.skipped_names(), ["Trae (CN)"]);
    }
}
