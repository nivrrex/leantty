//! 选区模型（任务 2.1，自有：libghostty-vt 无 Selection API，DECISIONS 登记）。
//!
//! 选区以内容绝对坐标存储（行号相对 scrollback 顶部，与视口偏移解耦）；
//! 渲染时按当前 offset_from_top 转换到视口坐标（abs_to_viewport），
//! 上滚/下滚/新输出推动历史时选区稳定附着在内容上（任务 2C.2）。
//! 宽字符整格选中，不选中 SpacerTail 半格。

use vt::{Cell, CellWide, FrameSnapshot};

/// 网格坐标（列，行）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellPos {
    pub col: u16,
    pub row: u16,
}

/// 选区（anchor 按下点，focus 当前点；Shift+点击扩展时 anchor 不动）。
/// 行号为内容绝对坐标（相对 scrollback 顶部，0=scrollback 顶；
/// 视口行=绝对行-offset_from_top，渲染时转换）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub anchor: CellPos,
    pub focus: CellPos,
    /// 矩形块选（Ctrl+左键拖拽）；持久到选区结束，复制也必须按矩形提取。
    pub rect: bool,
}

/// 视口行→内容绝对行（offset_from_top=scrollback 顶起视口偏移）。
pub fn viewport_to_abs(viewport_row: u16, offset_from_top: usize) -> usize {
    offset_from_top + viewport_row as usize
}

/// 内容绝对行→视口行；越界（视口外）返 None（渲染层不绘制）。
pub fn abs_to_viewport(abs_row: usize, offset_from_top: usize, viewport_rows: u16) -> Option<u16> {
    let rel = abs_row as isize - offset_from_top as isize;
    if rel < 0 || rel >= viewport_rows as isize {
        None
    } else {
        Some(rel as u16)
    }
}

/// 选区矩形 clamp 到视口（渲染用）；完全在视口外返 None。
pub fn selection_viewport_region(
    region: (u16, u16, u16, u16),
    offset_from_top: usize,
    viewport_rows: u16,
) -> Option<(u16, u16, u16, u16)> {
    let (c0, r0, c1, r1) = region;
    let v0 = abs_to_viewport(r0 as usize, offset_from_top, viewport_rows)?;
    let v1 = abs_to_viewport(r1 as usize, offset_from_top, viewport_rows)?;
    Some((c0, v0, c1, v1))
}

impl Selection {
    pub fn new(pos: CellPos) -> Self {
        Self {
            anchor: pos,
            focus: pos,
            rect: false,
        }
    }

    pub fn new_rect(pos: CellPos, rect: bool) -> Self {
        Self {
            anchor: pos,
            focus: pos,
            rect,
        }
    }

    /// 扩展/移动 focus（Shift+点击与拖动共用）。
    pub fn set_focus(&mut self, pos: CellPos) {
        self.focus = pos;
    }

    /// 归一化选区矩形 (min_col, min_row, max_col, max_row)（含端点）。
    pub fn region(&self) -> (u16, u16, u16, u16) {
        let min_col = self.anchor.col.min(self.focus.col);
        let max_col = self.anchor.col.max(self.focus.col);
        let min_row = self.anchor.row.min(self.focus.row);
        let max_row = self.anchor.row.max(self.focus.row);
        (min_col, min_row, max_col, max_row)
    }

    pub fn contains(&self, col: u16, row: u16) -> bool {
        let (c0, r0, c1, r1) = self.region();
        col >= c0 && col <= c1 && row >= r0 && row <= r1
    }
}

/// 流式（阅读顺序）选区在某一行的列范围（含端点）；行不在选区内返回 None。
///
/// 规则与 alacritty 一致：起始行从 anchor 列到行尾（向下拖）或从 0 到 anchor 列（向上拖），
/// 结束行对称；中间行取整行。
pub fn stream_row_range(
    anchor: CellPos,
    focus: CellPos,
    row: u16,
    cols: u16,
) -> Option<(u16, u16)> {
    if cols == 0 {
        return None;
    }
    let last = cols - 1;
    // 方向：向下拖（anchor 在上）时首行取 anchor.col..行尾、末行取 0..focus.col；
    // 向上拖时相反。中间行恒为整行（流式/阅读顺序）。
    let downward = anchor.row <= focus.row;
    let (top, bottom) = if downward {
        (anchor, focus)
    } else {
        (focus, anchor)
    };
    if row < top.row || row > bottom.row {
        return None;
    }
    let (c0, c1) = if top.row == bottom.row {
        (anchor.col.min(focus.col), anchor.col.max(focus.col))
    } else if row == top.row {
        if downward {
            (top.col, last)
        } else {
            (0, top.col)
        }
    } else if row == bottom.row {
        if downward {
            (0, bottom.col)
        } else {
            (bottom.col, last)
        }
    } else {
        (0, last)
    };
    Some((c0.min(last), c1.min(last)))
}

/// 双击选词边界（**按格子列**计算，宽字符安全）。
///
/// 与 [`word_region`] 的区别（0.2.14 修复的缺陷）：`word_region` 把"格子列"当成"字符下标"
/// 去查一行的字符串，一旦这行含宽字符（CJK/emoji），两者就不再相等 —— 双击中文会把选区
/// 算到旁边的字上，双击宽字符右侧的英文会因为列偏移少选/多选一个字符。
///
/// 这里直接在格子上走：跳过 `SpacerTail`/`SpacerHead`（宽字符的续格），以"该格文本的首字符"
/// 判定分隔符，返回**头格列**范围（含端点）。宽字符被选中时高亮会自动覆盖它的续格
/// （`decide()` 里 `span=2`），文本提取则跳过续格，两者因此一致。
///
/// 点在宽字符的续格上时，先归位到它的头格再判定。
pub fn word_region_cells(cells: &[Cell], focus_col: u16, escape_chars: &str) -> (u16, u16) {
    let is_spacer = |c: &Cell| matches!(c.wide, CellWide::SpacerTail | CellWide::SpacerHead);
    let len = cells.len() as u16;
    if cells.is_empty() {
        return (focus_col, focus_col);
    }
    // 续格 → 归位到头格。
    let mut col = focus_col.min(len - 1);
    while col > 0 && is_spacer(&cells[col as usize]) {
        col -= 1;
    }
    let first_char = |c: &Cell| c.chars.chars().next();
    let is_sep = |c: &Cell| first_char(c).is_some_and(|ch| escape_chars.contains(ch));
    // 点在分隔符或空格上：只选这一格（与 alacritty 的语义一致）。
    if is_sep(&cells[col as usize]) {
        return (col, col);
    }
    let mut start = col;
    while start > 0 {
        let prev = &cells[(start - 1) as usize];
        // 宽字符的续格属于它左边的头格：跳过去继续看头格，不能当成边界。
        if matches!(prev.wide, CellWide::SpacerTail) {
            start -= 1;
            continue;
        }
        if is_spacer(prev) || is_sep(prev) || prev.chars.is_empty() {
            break;
        }
        start -= 1;
    }
    // 起点落在续格上时归位到头格（否则高亮会从字符中间开始）。
    while start > 0 && matches!(cells[start as usize].wide, CellWide::SpacerTail) {
        start -= 1;
    }
    let mut end = col;
    while end + 1 < len {
        let next = &cells[(end + 1) as usize];
        // 宽字符的续格属于当前字符，跳过继续找下一个头格。
        if matches!(next.wide, CellWide::SpacerTail) {
            end += 1;
            continue;
        }
        if is_spacer(next) || is_sep(next) || next.chars.is_empty() {
            break;
        }
        end += 1;
    }
    // 结尾落在续格上时回退到头格：选区端点用头格列表达，高亮/提取才能对称。
    while end > start && is_spacer(&cells[end as usize]) {
        end -= 1;
    }
    (start, end)
}

/// 复制文本：流式用阅读顺序，矩形用逐行同列范围（每行之间保留硬换行）。
pub fn extract_text_for_selection(
    rows: &[(&[Cell], bool)],
    spans: &[(u16, u16)],
    cols: u16,
    rect: bool,
) -> String {
    if rect {
        return extract_text_stream_rect(rows, spans, cols);
    }
    extract_text_stream(rows, spans, cols)
}

/// 矩形选区逐行同列范围；每一物理行之间保留换行（软折行也保留）。
pub fn stream_spans_rect(anchor: CellPos, focus: CellPos, rows: u16, cols: u16) -> Vec<(u16, u16)> {
    if rows == 0 || cols == 0 {
        return Vec::new();
    }
    let c0 = anchor.col.min(focus.col);
    let c1 = anchor.col.max(focus.col).min(cols.saturating_sub(1));
    (0..rows).map(|_| (c0, c1)).collect()
}

/// 矩形选区文本提取：逐行同列范围，每行之间保留硬换行。
pub fn extract_text_stream_rect(
    rows: &[(&[Cell], bool)],
    spans: &[(u16, u16)],
    cols: u16,
) -> String {
    let mut out = String::new();
    for (idx, (cells, _)) in rows.iter().enumerate() {
        let Some(&(c0, c1)) = spans.get(idx) else {
            continue;
        };
        if idx > 0 {
            out.push('\n');
        }
        let seg = extract_rows(&[(cells, false)], c0, c1.min(cols.saturating_sub(1)));
        out.push_str(&seg);
    }
    out
}

/// 流式选区文本提取：逐行按各自列范围取内容，软折行处不插换行（与 `extract_text` 同规则）。
pub fn extract_text_stream(rows: &[(&[Cell], bool)], spans: &[(u16, u16)], cols: u16) -> String {
    let mut out = String::new();
    let mut pending_wrap = false;
    for (idx, (cells, wrapped)) in rows.iter().enumerate() {
        let Some(&(c0, c1)) = spans.get(idx) else {
            continue;
        };
        let seg = extract_rows(&[(cells, *wrapped)], c0, c1.min(cols.saturating_sub(1)));
        if idx > 0 && !pending_wrap {
            out.push('\n');
        }
        out.push_str(&seg);
        pending_wrap = *wrapped;
    }
    out
}

/// 选区文本提取（任务 2C.1）：软折行处拼接不插分隔（snap.wrapped 标记）；
/// 硬换行（上行非 wrapped）插 \n；行尾空白去除只作用于每个逻辑行末尾；
/// 宽字符续格（SpacerTail/SpacerHead）不重复；空行保留。
pub fn extract_text(snap: &FrameSnapshot, region: (u16, u16, u16, u16)) -> String {
    let (min_col, min_row, max_col, max_row) = region;
    let rows: Vec<(&[Cell], bool)> = (min_row..=max_row)
        .filter_map(|row| {
            let cells = snap.cells.get(row as usize)?;
            let wrapped = snap.wrapped.get(row as usize).copied().unwrap_or(false);
            Some((cells.as_slice(), wrapped))
        })
        .collect();
    extract_rows(&rows, min_col, max_col)
}

/// 格级行源统一提取（视口 snapshot 与历史 rows_text 同语义）：
/// 软折行拼接无分隔、硬换行插 \n、行尾空白只作用于逻辑行末尾、
/// 宽字符续格不重复、空行保留。
pub fn extract_rows(rows: &[(&[Cell], bool)], min_col: u16, max_col: u16) -> String {
    let mut out = String::new();
    let mut logical = String::new();
    for (cells, wrapped) in rows {
        let mut seg = String::new();
        for col in min_col..=max_col {
            let Some(cell) = cells.get(col as usize) else {
                continue;
            };
            if cell.wide == CellWide::SpacerTail || cell.wide == CellWide::SpacerHead {
                continue;
            }
            seg.push_str(&cell.chars);
        }
        logical.push_str(&seg);
        // 上行非软折行→逻辑行结束（硬换行边界）。
        if !wrapped {
            let trimmed = logical.trim_end();
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(trimmed);
            logical.clear();
        }
    }
    // 选区截断在软折行中：末段无硬边界，直接拼接输出（不补 \n）。
    if !logical.is_empty() {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(logical.trim_end());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use vt::{Cell, Cursor, CursorStyle, Rgb, Underline};

    fn cell(ch: &str, wide: CellWide) -> Cell {
        Cell {
            chars: ch.to_string(),
            wide,
            ..Default::default()
        }
    }

    fn snap_row(cells: Vec<Cell>) -> FrameSnapshot {
        FrameSnapshot {
            cols: cells.len() as u16,
            rows: 1,
            cells: vec![cells],
            cursor: Cursor {
                x: 0,
                y: 0,
                visible: false,
                style: CursorStyle::Block,
            },
            scrollback_rows: 0,
            alternate_screen: false,
            wrapped: Vec::new(),
            dirty_rows: vec![true; 1],
            full_redraw: true,
        }
    }

    #[test]
    fn region_normalizes_and_contains() {
        let mut sel = Selection::new(CellPos { col: 5, row: 3 });
        assert_eq!(sel.region(), (5, 3, 5, 3));
        sel.set_focus(CellPos { col: 1, row: 1 });
        assert_eq!(sel.region(), (1, 1, 5, 3));
        assert!(sel.contains(3, 2));
        assert!(!sel.contains(6, 3));
    }

    #[test]
    fn word_region_cells_handles_wide_chars() {
        use vt::CellWide;
        let cell = |ch: &str, wide: CellWide| Cell {
            chars: ch.to_string(),
            wide,
            ..Default::default()
        };
        // "中文 word"：0=中(head) 1=tail 2=文(head) 3=tail 4=空格 5..8=word
        let mut cells = vec![cell("", CellWide::Narrow); 12];
        cells[0] = cell("中", CellWide::Wide);
        cells[1] = cell("", CellWide::SpacerTail);
        cells[2] = cell("文", CellWide::Wide);
        cells[3] = cell("", CellWide::SpacerTail);
        cells[4] = cell(" ", CellWide::Narrow);
        for (i, ch) in "word".chars().enumerate() {
            cells[5 + i] = cell(&ch.to_string(), CellWide::Narrow);
        }
        let esc = ",│`|:\"' ()[]{}<>";
        // 点在第 2 个汉字（列 2）：整段连写的中文都算一个词，端点用头格列
        assert_eq!(
            word_region_cells(&cells, 2, esc),
            (0, 2),
            "中文连写应整段选中"
        );
        // 点在宽字符的续格（列 3）→ 归位到头格（列 2），结果同上
        assert_eq!(
            word_region_cells(&cells, 3, esc),
            (0, 2),
            "续格应归位到头格"
        );
        // 点在 'r'（列 7）→ 只选 word，不能因为前面有宽字符就错位
        assert_eq!(
            word_region_cells(&cells, 7, esc),
            (5, 8),
            "宽字符之后的英文词应精确命中"
        );
        // 点在空格（列 4）→ 只选这一格
        assert_eq!(word_region_cells(&cells, 4, esc), (4, 4), "分隔符只选自身");
        // 空行/越界列不应 panic
        assert_eq!(word_region_cells(&[], 5, esc), (5, 5));
    }

    #[test]
    fn word_region_cells_matches_char_region_on_ascii() {
        use vt::CellWide;
        let cells: Vec<Cell> = "hello_world foo"
            .chars()
            .map(|c| Cell {
                chars: c.to_string(),
                wide: CellWide::Narrow,
                ..Default::default()
            })
            .collect();
        let esc = ",│`|:\"' ()[]{}<>";
        assert_eq!(
            word_region_cells(&cells, 3, esc),
            (0, 10),
            "下划线不是分隔符，整词命中"
        );
        assert_eq!(word_region_cells(&cells, 12, esc), (12, 14), "foo 命中");
        assert_eq!(word_region_cells(&cells, 11, esc), (11, 11), "空格只选自身");
    }

    #[test]
    fn extract_text_skips_spacer_tail_and_trims() {
        let snap = snap_row(vec![
            cell("你", CellWide::Wide),
            cell("", CellWide::SpacerTail),
            cell("A", CellWide::Narrow),
        ]);
        let text = extract_text(&snap, (0, 0, 2, 0));
        assert_eq!(text, "你A", "宽字符续格不重复、SpacerTail 跳过");
    }

    #[test]
    fn extract_text_trailing_whitespace_trimmed() {
        let snap = snap_row(vec![
            cell("a", CellWide::Narrow),
            cell(" ", CellWide::Narrow),
            cell("b", CellWide::Narrow),
        ]);
        let text = extract_text(&snap, (0, 0, 2, 0));
        assert_eq!(text, "a b", "行尾空白应去除、中间空白保留");
    }

    /// 防 unused 告警：Rgb/Underline 仅构造占位（保持 Cell 字段完整）。
    #[test]
    fn color_fields_compile() {
        let _ = Rgb { r: 0, g: 0, b: 0 };
        let _ = Underline::Single;
    }
    /// 多行合成快照（含每行软折行标记）。
    fn snap_multi(rows: Vec<(Vec<Cell>, bool)>) -> FrameSnapshot {
        let rows_n = rows.len() as u16;
        let cols = rows.iter().map(|(c, _)| c.len()).max().unwrap_or(0) as u16;
        let mut cells = Vec::with_capacity(rows_n as usize);
        let mut wrapped = Vec::with_capacity(rows_n as usize);
        for (c, w) in rows {
            cells.push(c);
            wrapped.push(w);
        }
        FrameSnapshot {
            cols,
            rows: rows_n,
            cells,
            cursor: Cursor {
                x: 0,
                y: 0,
                visible: false,
                style: CursorStyle::Block,
            },
            scrollback_rows: 0,
            alternate_screen: false,
            wrapped,
            dirty_rows: vec![true; rows_n as usize],
            full_redraw: true,
        }
    }

    #[test]
    fn rect_selection_keeps_same_columns_and_hard_lines() {
        let snap = snap_multi(vec![
            (vec![cell("AB", CellWide::Narrow)], true),
            (vec![cell("CD", CellWide::Narrow)], false),
        ]);
        assert_eq!(extract_text(&snap, (0, 0, 0, 1)), "ABCD");
        let rows: Vec<(&[Cell], bool)> = snap
            .cells
            .iter()
            .enumerate()
            .map(|(i, c)| (c.as_slice(), snap.wrapped[i]))
            .collect();
        let spans = stream_spans_rect(CellPos { col: 0, row: 0 }, CellPos { col: 1, row: 1 }, 2, 2);
        assert_eq!(
            extract_text_stream_rect(&rows, &spans, 2),
            "AB\nCD",
            "矩形选区保留每一物理行"
        );
    }

    #[test]
    fn extract_text_soft_wrap_joins_without_separator() {
        // 行 0 软折行（wrapped=true）→与行 1 拼接无分隔。
        let snap = snap_multi(vec![
            (vec![cell("AB", CellWide::Narrow)], true),
            (vec![cell("CD", CellWide::Narrow)], false),
        ]);
        assert_eq!(
            extract_text(&snap, (0, 0, 0, 1)),
            "ABCD",
            "软折行处不插分隔"
        );
    }

    #[test]
    fn extract_text_hard_wrap_inserts_newline() {
        // 行 0 非 wrapped→逻辑行结束，行 1 间插 \n。
        let snap = snap_multi(vec![
            (vec![cell("AB", CellWide::Narrow)], false),
            (vec![cell("CD", CellWide::Narrow)], false),
        ]);
        assert_eq!(extract_text(&snap, (0, 0, 0, 1)), "AB\nCD", "硬换行插 \\n");
    }

    #[test]
    fn extract_text_mixed_soft_and_hard_wrap() {
        // 软折（A→B）+硬换行（B|C）+硬换行（C|D）混合。
        let snap = snap_multi(vec![
            (vec![cell("A", CellWide::Narrow)], true),
            (vec![cell("B", CellWide::Narrow)], false),
            (vec![cell("C", CellWide::Narrow)], false),
            (vec![cell("D", CellWide::Narrow)], false),
        ]);
        assert_eq!(
            extract_text(&snap, (0, 0, 0, 3)),
            "AB\nC\nD",
            "软折拼接+硬换行分隔"
        );
    }

    #[test]
    fn extract_text_wide_char_across_wrap_boundary() {
        // 宽字符跨软折行边界：Wide+SpacerTail 不重复，拼接无分隔。
        let snap = snap_multi(vec![
            (
                vec![cell("你", CellWide::Wide), cell("", CellWide::SpacerTail)],
                true,
            ),
            (vec![cell("好", CellWide::Narrow)], false),
        ]);
        assert_eq!(
            extract_text(&snap, (0, 0, 1, 1)),
            "你好",
            "宽字符续格不重复+软折拼接"
        );
    }

    #[test]
    fn extract_text_empty_line_preserved() {
        // 空逻辑行保留（输出中占一行）。
        let snap = snap_multi(vec![
            (vec![cell("A", CellWide::Narrow)], false),
            (vec![], false),
            (vec![cell("B", CellWide::Narrow)], false),
        ]);
        assert_eq!(
            extract_text(&snap, (0, 0, 0, 2)),
            "A\n\nB",
            "空行保留为连续 \\n"
        );
    }
}

#[cfg(test)]
mod offset_tests {
    use super::*;

    #[test]
    fn viewport_abs_roundtrip() {
        // offset=40（上滚 40 行）：视口行 0=绝对行 40。
        assert_eq!(viewport_to_abs(0, 40), 40);
        assert_eq!(viewport_to_abs(5, 40), 45);
        assert_eq!(
            abs_to_viewport(40, 40, 24),
            Some(0),
            "绝对行=offset→视口行 0"
        );
        assert_eq!(abs_to_viewport(45, 40, 24), Some(5));
        assert_eq!(
            abs_to_viewport(39, 40, 24),
            None,
            "视口上方（历史区外）返 None"
        );
        assert_eq!(
            abs_to_viewport(64, 40, 24),
            None,
            "视口下方返 None（24 行视口：40..63）"
        );
    }

    #[test]
    fn selection_region_clamps_to_viewport() {
        // 选区绝对行 42..47，offset=40，视口 24 行 → 视口行 2..7。
        let r = selection_viewport_region((3, 42, 10, 47), 40, 24);
        assert_eq!(r, Some((3, 2, 10, 7)), "绝对坐标按 offset 转换到视口");
        // 选区完全在视口上方（绝对行 30..35 < offset 40）→ None。
        assert_eq!(selection_viewport_region((0, 30, 5, 35), 40, 24), None);
        // 选区跨越视口上下边界→上端 None（clamp 语义：完全在外才 None；
        // 跨边界场景由调用方按可见段拆分，本函数保持矩形语义）。
        assert_eq!(selection_viewport_region((0, 35, 5, 50), 40, 24), None);
    }
}

#[cfg(test)]
mod auto_scroll_tests {
    use super::*;

    #[test]
    fn auto_scroll_step_direction_and_clamp() {
        // offset=40 sb=100 viewport=24：下沿方向→offset+1=41，focus=视口底绝对行
        let (o, f) = auto_scroll_step(40, 1, 100, 24);
        assert_eq!(o, 41, "下沿方向 offset+1");
        assert_eq!(
            f,
            41 + 23,
            "focus=新视口最后可见行（offset+viewport-1，行号合法）"
        );
        // 上沿方向→offset-1，focus=视口顶行
        let (o, f) = auto_scroll_step(40, -1, 100, 24);
        assert_eq!(o, 39);
        assert_eq!(f, 39, "上沿 focus=视口顶行");
        // 方向 0=停止（offset 不变）
        assert_eq!(auto_scroll_step(40, 0, 100, 24), (40, 40));
        // clamp：offset=0 上沿方向不欠溢出；offset=sb 下沿方向不越界
        assert_eq!(auto_scroll_step(0, -1, 100, 24).0, 0);
        let (o, _) = auto_scroll_step(100, 1, 100, 24);
        assert_eq!(o, 100, "下沿 clamp 到 sb_rows");
    }
}

/// 自动滚动步进（任务 2C.3）：拖选到窗口上/下沿时每帧推进 offset 并返回
/// 新 focus 绝对行（下沿=视口底行、上沿=视口顶行）；方向 0=停止。
/// clamp 到 [0, sb_rows]（越界回落边界，外部输入防御）。
pub fn auto_scroll_step(
    offset: usize,
    dir: i8,
    sb_rows: usize,
    viewport_rows: u16,
) -> (usize, usize) {
    if dir == 0 {
        return (offset, offset);
    }
    let new_offset = if dir > 0 {
        offset.saturating_add(1).min(sb_rows)
    } else {
        offset.saturating_sub(1)
    };
    // focus 目标绝对行：向下滚=视口最后可见行（offset+rows-1），向上滚=视口顶行。
    let last_visible = sb_rows + viewport_rows.saturating_sub(1) as usize;
    let focus_abs = if dir > 0 {
        new_offset + viewport_rows.saturating_sub(1) as usize
    } else {
        new_offset
    };
    (new_offset, focus_abs.min(last_visible))
}

#[cfg(test)]
mod stream_tests {
    use super::*;

    fn pos(col: u16, row: u16) -> CellPos {
        CellPos { col, row }
    }

    #[test]
    fn three_row_drag_is_streaming() {
        // 从 (col 5, row 0) 拖到 (col 3, row 2)，列数 10：
        // 首行 5..9、中间行整行 0..9、末行 0..3（矩形会是 3..5 三段）
        let a = pos(5, 0);
        let f = pos(3, 2);
        assert_eq!(stream_row_range(a, f, 0, 10), Some((5, 9)));
        assert_eq!(
            stream_row_range(a, f, 1, 10),
            Some((0, 9)),
            "中间行必须整行"
        );
        assert_eq!(stream_row_range(a, f, 2, 10), Some((0, 3)));
        assert_eq!(stream_row_range(a, f, 3, 10), None, "选区外无范围");
    }

    #[test]
    fn upward_drag_is_streaming() {
        // 反向拖：从 (col 3, row 2) 到 (col 5, row 0)
        let a = pos(3, 2);
        let f = pos(5, 0);
        assert_eq!(stream_row_range(a, f, 0, 10), Some((0, 5)));
        assert_eq!(stream_row_range(a, f, 1, 10), Some((0, 9)));
        assert_eq!(stream_row_range(a, f, 2, 10), Some((3, 9)));
    }

    #[test]
    fn single_row_and_zero_length() {
        let a = pos(2, 1);
        assert_eq!(stream_row_range(a, pos(6, 1), 1, 10), Some((2, 6)));
        assert_eq!(stream_row_range(a, pos(6, 1), 0, 10), None);
    }
}
