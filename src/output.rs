//! 终端输出的排版：home 路径缩写与按显示宽度对齐的表格。
//!
//! 面向用户的路径一律缩写成 `~/...`（Windows 上是 `~\...`），只有不在 home 之下的
//! 才保留原样。表格按终端显示宽度对齐，中文按 2 列计算，中英混排不会错位。
//! 颜色只在 stdout 是终端且未设 `NO_COLOR` 时输出，管道与重定向拿到的仍是纯文本。

use std::io::{self, IsTerminal};
use std::path::{MAIN_SEPARATOR, Path};

/// 该列没有取值时的占位。
const PLACEHOLDER: &str = "-";

/// 单元格之间的间隔。
const GAP: &str = "   ";

/// 补充说明行的缩进：略窄于列间隔，一眼看出从属于上一行。
const NOTE_INDENT: &str = "  ";

/// 一行的语气，决定是否着色。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// 不着色
    Plain,
    /// 绿色：正常、成功
    Good,
    /// 黄色：警告、待修复
    Warn,
    /// 红色：异常、失败
    Bad,
    /// 灰色：表头、跳过原因等次要信息
    Muted,
}

impl Tone {
    /// 对应的 ANSI 颜色码。
    fn ansi(self) -> Option<&'static str> {
        match self {
            Self::Plain => None,
            Self::Good => Some("32"),
            Self::Warn => Some("33"),
            Self::Bad => Some("31"),
            Self::Muted => Some("2"),
        }
    }
}

/// 表格里的一个单元格。
#[derive(Debug, Clone)]
pub struct Cell {
    /// 单元格文本，不含颜色转义
    text: String,
    /// 着色语气
    tone: Tone,
}

impl Cell {
    /// 普通单元格。
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            tone: Tone::Plain,
        }
    }

    /// 带语气的单元格。
    pub fn toned(tone: Tone, text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            tone,
        }
    }
}

/// 表格的一行：主行，外加可选的缩进补充行。
pub struct Line {
    cells: Vec<Cell>,
    note: Option<Cell>,
}

impl Line {
    /// 只有主行。
    pub fn new(cells: Vec<Cell>) -> Self {
        Self { cells, note: None }
    }

    /// 追加一行缩进的补充说明，如修复建议。
    pub fn note(mut self, note: Cell) -> Self {
        self.note = Some(note);
        self
    }
}

/// `工具 / 路径 / 结论` 三列的一行；路径位于 home 之下时缩写，缺失时用 [`PLACEHOLDER`]。
pub fn row(name: &str, home: &Path, path: Option<&Path>, verdict: Cell) -> Line {
    let path = path.map_or_else(|| PLACEHOLDER.to_owned(), |path| abbreviate(home, path));
    Line::new(vec![Cell::new(name), Cell::new(path), verdict])
}

/// 把 `home` 之下的路径缩写成 `~/...`；不在 `home` 之下的原样返回。
pub fn abbreviate(home: &Path, path: &Path) -> String {
    let Ok(rest) = path.strip_prefix(home) else {
        return path.display().to_string();
    };
    if rest.as_os_str().is_empty() {
        "~".to_owned()
    } else {
        format!("~{MAIN_SEPARATOR}{}", rest.display())
    }
}

/// 把一段文本里的 home 绝对路径前缀换成 `~`。
///
/// 只在 home 后紧跟分隔符或已到结尾时替换：`/Users/whj2` 不会被 `/Users/whj` 误伤。
pub fn abbreviate_text(home: &Path, text: &str) -> String {
    let prefix = home
        .display()
        .to_string()
        .trim_end_matches(MAIN_SEPARATOR)
        .to_owned();
    if prefix.is_empty() {
        return text.to_owned();
    }

    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(index) = rest.find(&prefix) {
        let after = &rest[index + prefix.len()..];
        out.push_str(&rest[..index]);
        if after.is_empty() || after.starts_with(MAIN_SEPARATOR) {
            out.push('~');
        } else {
            out.push_str(&prefix);
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// 打印表格：表头一行，其后每个数据行一行。列按显示宽度左对齐，末列不留尾随空格。
pub fn print_table(headers: &[&str], rows: &[Line]) {
    let header: Vec<Cell> = headers
        .iter()
        .map(|header| Cell::toned(Tone::Muted, *header))
        .collect();
    let widths = column_widths(&header, rows.iter().map(|row| row.cells.as_slice()));

    println!("{}", render(&header, &widths));
    for row in rows {
        println!("{}", render(&row.cells, &widths));
        if let Some(note) = &row.note {
            println!("{NOTE_INDENT}{}", paint(note));
        }
    }
}

/// 每列的显示宽度：表头与所有数据行里最宽的那个。
fn column_widths<'a>(header: &[Cell], rows: impl Iterator<Item = &'a [Cell]>) -> Vec<usize> {
    let mut widths: Vec<usize> = header.iter().map(|cell| width(&cell.text)).collect();
    for row in rows {
        for (index, cell) in row.iter().enumerate() {
            widths[index] = widths[index].max(width(&cell.text));
        }
    }
    widths
}

/// 把一行单元格按列宽补空格拼成文本。
fn render(cells: &[Cell], widths: &[usize]) -> String {
    let last = cells.len().saturating_sub(1);
    let mut line = String::new();
    for (index, cell) in cells.iter().enumerate() {
        if index > 0 {
            line.push_str(GAP);
        }
        line.push_str(&paint(cell));
        if index < last {
            line.push_str(&" ".repeat(widths[index] - width(&cell.text)));
        }
    }
    line
}

/// 按语气着色；不输出颜色时原样返回。
fn paint(cell: &Cell) -> String {
    match (use_color(), cell.tone.ansi()) {
        (true, Some(code)) => format!("\x1b[{code}m{}\x1b[0m", cell.text),
        _ => cell.text.clone(),
    }
}

/// 是否输出颜色：stdout 是终端且没有设 `NO_COLOR`。
fn use_color() -> bool {
    io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none()
}

/// 终端显示宽度：全角字符计 2 列，其余计 1 列。
pub fn width(text: &str) -> usize {
    text.chars().map(char_width).sum()
}

/// 单个字符的显示宽度。
fn char_width(ch: char) -> usize {
    match ch as u32 {
        0x1100..=0x115F
        | 0x2E80..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x1F300..=0x1F64F
        | 0x1F900..=0x1F9FF
        | 0x20000..=0x3FFFD => 2,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// home 之下的路径缩写为 `~`，兄弟目录与 home 之外的路径原样保留。
    #[test]
    fn abbreviate_only_rewrites_paths_under_home() {
        let home = Path::new("/home/tester");
        assert_eq!(
            abbreviate(home, Path::new("/home/tester/.claude/CLAUDE.md")),
            format!("~{MAIN_SEPARATOR}.claude{MAIN_SEPARATOR}CLAUDE.md")
        );
        assert_eq!(abbreviate(home, home), "~");
        assert_eq!(
            abbreviate(home, Path::new("/opt/claude/CLAUDE.md")),
            format!("/opt/claude{MAIN_SEPARATOR}CLAUDE.md")
        );
        assert_eq!(
            abbreviate(home, Path::new("/home/tester2/.codex/AGENTS.md")),
            format!("/home/tester2{MAIN_SEPARATOR}.codex{MAIN_SEPARATOR}AGENTS.md"),
            "同名前缀的兄弟目录不应被缩写"
        );
    }

    /// 文本里的 home 前缀替换成 `~`，兄弟目录不误伤。
    #[test]
    fn abbreviate_text_keeps_sibling_directories() {
        let home = Path::new("/home/tester");
        let text = "/home/tester/.agents/AGENTS.md 与 /home/tester2/x.md";
        assert_eq!(
            abbreviate_text(home, text),
            format!("~{MAIN_SEPARATOR}.agents{MAIN_SEPARATOR}AGENTS.md 与 /home/tester2/x.md")
        );
    }

    /// 中英混排时按显示宽度对齐：短名补足到同宽，第二列起点一致，行尾无空格。
    #[test]
    fn rows_align_by_display_width() {
        let rows = [
            vec![Cell::new("Claude Code"), Cell::new("已链接")],
            vec![Cell::new("Codex"), Cell::new("未链接")],
        ];
        let header = [Cell::new("工具"), Cell::new("状态")];
        let widths = column_widths(&header, rows.iter().map(|row| row.as_slice()));
        assert_eq!(widths, [11, 6], "列宽取该列最宽的单元格");

        assert_eq!(render(&rows[0], &widths), "Claude Code   已链接");
        assert_eq!(render(&rows[1], &widths), "Codex         未链接");
        assert_eq!(render(&header, &widths), "工具          状态");
    }

    /// 中文按 2 列算，避免与英文混排时错位。
    #[test]
    fn cjk_counts_as_two_columns() {
        assert_eq!(width("已链接"), 6);
        assert_eq!(width("Codex"), 5);
        assert_eq!(width("~/a/AGENTS.md"), 13);
    }

    /// 缺失路径用占位符，home 下的路径在行内被缩写。
    #[test]
    fn row_abbreviates_path_and_uses_placeholder() {
        let home = Path::new("/home/tester");
        let linked = row(
            "Codex",
            home,
            Some(Path::new("/home/tester/.codex/AGENTS.md")),
            Cell::new("已链接"),
        );
        assert_eq!(
            linked.cells[1].text,
            format!("~{MAIN_SEPARATOR}.codex{MAIN_SEPARATOR}AGENTS.md")
        );

        let native = row("Cursor", home, None, Cell::new("不支持"));
        assert_eq!(native.cells[1].text, PLACEHOLDER);
    }

    /// 表头与数据行的列数一致时才按列对齐；末列不补空格。
    #[test]
    fn table_rows_have_no_trailing_spaces() {
        let rows = [
            Line::new(vec![
                Cell::new("Codex"),
                Cell::new("-"),
                Cell::new("未链接"),
            ])
            .note(Cell::new("修复：rule-sync link")),
            Line::new(vec![
                Cell::new("DeepSeek Harness"),
                Cell::new("-"),
                Cell::new("原生读取"),
            ]),
        ];
        let widths = column_widths(
            &[Cell::new("工具"), Cell::new("路径"), Cell::new("状态")],
            rows.iter().map(|row| row.cells.as_slice()),
        );
        assert_eq!(widths, [16, 4, 8]);
        for row in &rows {
            let line = render(&row.cells, &widths);
            // 末列不补空格，整行宽度等于前两列列宽 + 两个间隔 + 末列自身宽度。
            let expected = widths[0] + widths[1] + width(&row.cells[2].text) + GAP.len() * 2;
            assert_eq!(width(&line), expected, "{line:?} 应按列宽对齐");
            assert!(!line.ends_with(' '), "{line:?} 不应有尾随空格");
        }
    }
}
