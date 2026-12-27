//! render：CpuRenderer 合成快照像素断言（任务 3：颜色/样式/光标）。
//! 系统无可用字体时明确跳过并说明原因。

use render::{
    Antialiasing, CpuRenderer, Error, FontSettings, FontSpec, Palette, RenderOptions, Renderer,
    SCROLLBAR_WIDTH, Subpixel,
};
use vt::{Cell, Cursor, CursorStyle, FrameSnapshot, Rgb, Underline};

const FRAME_W: u32 = 3 * 16 + SCROLLBAR_WIDTH;

fn settings() -> FontSettings {
    let spec = |style: &str| FontSpec {
        family: "DejaVu Sans Mono".to_string(),
        style: style.to_string(),
    };
    FontSettings {
        size: 14.0,
        normal: spec("Regular"),
        bold: spec("Bold"),
        italic: spec("Italic"),
        bold_italic: spec("Bold Italic"),
        fallback: Vec::new(),
        synthetic_bold: true,
    }
}

fn opts(draw_bold_with_bright: bool) -> RenderOptions {
    RenderOptions {
        antialiasing: Antialiasing::Grayscale,
        subpixel: Subpixel::None,
        hinting: false,
        text_gamma: 1.0,
        draw_bold_with_bright,
    }
}

fn palette() -> Palette {
    Palette::default()
}

fn cell(ch: &str, fg: Option<Rgb>, bg: Option<Rgb>, bold: bool, underline: Underline) -> Cell {
    Cell {
        chars: ch.to_string(),
        fg,
        bg,
        bold,
        underline,
        ..Default::default()
    }
}

/// 3 列 x 1 行：反显格 / 粗体红字格 / 下划线格。
fn synth_snapshot() -> FrameSnapshot {
    let red = Rgb { r: 205, g: 0, b: 0 };
    let blue = Rgb { r: 0, g: 0, b: 238 };
    FrameSnapshot {
        cols: 3,
        rows: 1,
        cells: vec![vec![
            Cell {
                chars: "A".to_string(),
                fg: Some(red),
                bg: Some(blue),
                inverse: true,
                ..Default::default()
            },
            cell("B", Some(red), None, true, Underline::None),
            cell("C", None, None, false, Underline::Single),
        ]],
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
fn scrollbar_slot_is_reserved_from_cell_grid() {
    let mut renderer = match CpuRenderer::new(&settings(), opts(false), palette()) {
        Ok(r) => r,
        Err(Error::Font(msg)) => {
            println!("skip: 系统无可用字体（{}）", msg);
            return;
        }
        Err(e) => panic!("CpuRenderer::new 失败: {}", e),
    };
    let (cell_w, cell_h) = renderer.cell_metrics(1.0);
    let cell_bg = Rgb { r: 1, g: 2, b: 3 };

    // 覆盖窄窗口到大网格：格子背景不得进入右侧 12px 滚动条预留槽。
    for cols in [1u16, 2, 5, 11, 12, 17, 40] {
        let width = u32::from(cols) * cell_w + SCROLLBAR_WIDTH;
        let cells = vec![vec![
            Cell {
                bg: Some(cell_bg),
                ..Default::default()
            };
            cols as usize
        ]];
        let snap = FrameSnapshot {
            cols,
            rows: 1,
            cells,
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
        };
        renderer.render(&snap, width, cell_h).expect("render");
        let fb = renderer.framebuffer();
        let default_bg = fb[(width - 1) as usize];
        let slot_start = (width - SCROLLBAR_WIDTH) as usize;
        assert!(
            fb[..slot_start].iter().any(|&p| p != default_bg),
            "cols={cols}: 文本区应绘制格子背景"
        );
        for y in 0..cell_h as usize {
            let row = &fb[y * width as usize..(y + 1) * width as usize];
            assert!(
                row[slot_start..].iter().all(|&p| p == default_bg),
                "cols={cols} row={y}: 右侧 {SCROLLBAR_WIDTH}px 应保留给滚动条，不得被格子覆盖"
            );
        }
    }
}

#[test]
fn render_char_cell_differs_from_bg() {
    let mut renderer = match CpuRenderer::new(&settings(), opts(false), palette()) {
        Ok(r) => r,
        Err(Error::Font(msg)) => {
            println!("skip: 系统无可用字体（{}）", msg);
            return;
        }
        Err(e) => panic!("CpuRenderer::new 失败: {}", e),
    };
    let snap = synth_snapshot();
    renderer.render(&snap, FRAME_W, 24).expect("render");
    let fb = renderer.framebuffer();
    assert_eq!(fb.len(), FRAME_W as usize * 24, "帧缓冲像素数应等于尺寸");

    // 每格 16 像素宽（FRAME_W/3）。反显格：前景红与背景蓝交换 → 字形像素应为蓝。
    let w = 16u32;
    let inverse_has_blue = (0..w).any(|x| {
        (0..24u32).any(|y| {
            let p = fb[(y * FRAME_W + x) as usize];
            (p & 0xFF) == 238 && (p >> 16 & 0xFF) == 0
        })
    });
    assert!(inverse_has_blue, "反显格字形像素应为原背景色蓝");

    // 粗体格（draw_bold_with_bright=false）：字形像素为 normal 红。
    let bold_has_red = (w..2 * w).any(|x| {
        (0..24u32).any(|y| {
            let p = fb[(y * FRAME_W + x) as usize];
            (p >> 16 & 0xFF) == 205 && (p & 0xFF) == 0
        })
    });
    assert!(bold_has_red, "粗体格应为 normal 红色（未开 bright 映射）");

    // 下划线格：格底附近（cell_h=24 的下半部分）应有一条贯穿的前景线。
    // 线宽/基线按 alacritty 口径（`max(h/16,1)`、`h-(线宽+max(h/12,1))`），
    // 不再固定 h-2，因此这里扫描整行而不是固定 y。
    let underline_line = (18u32..24u32)
        .any(|y| (2 * w..3 * w).all(|x| fb[(y * FRAME_W + x) as usize] != 0xFF00_0000));
    assert!(underline_line, "下划线格底线附近应有贯穿的前景线");
}

#[test]
fn render_bold_maps_to_bright_color() {
    let mut r_on = match CpuRenderer::new(&settings(), opts(true), palette()) {
        Ok(r) => r,
        Err(Error::Font(msg)) => {
            println!("skip: 系统无可用字体（{}）", msg);
            return;
        }
        Err(e) => panic!("CpuRenderer::new 失败: {}", e),
    };
    let mut r_off = match CpuRenderer::new(&settings(), opts(false), palette()) {
        Ok(r) => r,
        Err(e) => panic!("CpuRenderer::new 失败: {}", e),
    };
    let red = Rgb { r: 205, g: 0, b: 0 };
    let snap = FrameSnapshot {
        cols: 1,
        rows: 1,
        cells: vec![vec![cell("B", Some(red), None, true, Underline::None)]],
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
    };
    r_on.render(&snap, 16 + SCROLLBAR_WIDTH, 24)
        .expect("render on");
    r_off
        .render(&snap, 16 + SCROLLBAR_WIDTH, 24)
        .expect("render off");
    let on = r_on.framebuffer();
    let off = r_off.framebuffer();
    assert_ne!(
        on, off,
        "draw_bold_with_bright 开/关像素应不同（bright 映射）"
    );
    // 开：字形像素应为 bright 红 (255,0,0)（alpha=255 处）
    let has_bright_red = on
        .iter()
        .any(|&p| (p >> 16 & 0xFF) == 255 && (p & 0xFF) == 0 && (p >> 8 & 0xFF) == 0);
    assert!(has_bright_red, "粗体应使用 bright 红");
}

#[test]
fn render_cursor_styles_draw() {
    for style in [
        CursorStyle::Block,
        CursorStyle::HollowBlock,
        CursorStyle::Underline,
        CursorStyle::Bar,
    ] {
        let mut renderer = match CpuRenderer::new(&settings(), opts(false), palette()) {
            Ok(r) => r,
            Err(Error::Font(msg)) => {
                println!("skip: 系统无可用字体（{}）", msg);
                return;
            }
            Err(e) => panic!("CpuRenderer::new 失败: {}", e),
        };
        let snap = FrameSnapshot {
            cols: 1,
            rows: 1,
            cells: vec![vec![Cell::default()]],
            cursor: Cursor {
                x: 0,
                y: 0,
                visible: true,
                style,
            },
            scrollback_rows: 0,
            alternate_screen: false,
            wrapped: Vec::new(),
            dirty_rows: vec![true; 1],
            full_redraw: true,
        };
        renderer
            .render(&snap, 16 + SCROLLBAR_WIDTH, 24)
            .expect("render");
        // 光标色（默认黑）在黑色背景格上不可见——改用 cursor 色非 bg 的 palette 断言太绕；
        // 这里断言渲染不 panic 且帧缓冲已填充（背景格默认黑 = 光标色黑，逐像素无差异可断言）。
        // 改用 cursor 色为蓝的 palette 断言光标像素存在：
        let pal = Palette {
            cursor: Rgb { r: 0, g: 0, b: 255 },
            cursor_text: Rgb {
                r: 255,
                g: 255,
                b: 255,
            },
            ..Palette::default()
        };
        let mut r2 = CpuRenderer::new(&settings(), opts(false), pal).expect("renderer2");
        r2.render(&snap, 16 + SCROLLBAR_WIDTH, 24).expect("render2");
        let has_blue = r2.framebuffer().iter().any(|&p| (p & 0xFF) == 255);
        assert!(has_blue, "光标样式 {:?} 应绘制光标色（蓝）像素", style);
    }
}

#[test]
fn render_options_change_pixels() {
    let snap = synth_snapshot();
    let mut r_gray = match CpuRenderer::new(&settings(), opts(false), palette()) {
        Ok(r) => r,
        Err(Error::Font(msg)) => {
            println!("skip: 系统无可用字体（{}）", msg);
            return;
        }
        Err(e) => panic!("CpuRenderer::new 失败: {}", e),
    };
    r_gray.render(&snap, FRAME_W, 24).expect("render gray");

    // 抗锯齿 none：二值化与灰度像素不同
    let mut o_none = opts(false);
    o_none.antialiasing = Antialiasing::None;
    let mut r_none = CpuRenderer::new(&settings(), o_none, palette()).expect("r_none");
    r_none.render(&snap, FRAME_W, 24).expect("render none");
    assert_ne!(
        r_gray.framebuffer(),
        r_none.framebuffer(),
        "grayscale 与 none 抗锯齿像素应不同"
    );

    // text_gamma 改变覆盖率 → alpha 映射
    let mut o_gamma = opts(false);
    o_gamma.text_gamma = 2.5;
    let mut r_gamma = CpuRenderer::new(&settings(), o_gamma, palette()).expect("r_gamma");
    r_gamma.render(&snap, FRAME_W, 24).expect("render gamma");
    assert_ne!(
        r_gray.framebuffer(),
        r_gamma.framebuffer(),
        "text_gamma 1.0 与 2.5 像素应不同"
    );

    // subpixel Rgb：3x 水平采样路径功能可用（渲染成功、字形像素存在）；与 grayscale
    // 的像素差异不作强制断言（字体边缘对齐时三通道 coverage 相同，评估结论见 DECISIONS）。
    let mut o_sub = opts(false);
    o_sub.subpixel = Subpixel::Rgb;
    let mut r_sub = CpuRenderer::new(&settings(), o_sub, palette()).expect("r_sub");
    r_sub.render(&snap, FRAME_W, 24).expect("render subpixel");
    let bg = r_sub.framebuffer()[0];
    assert!(
        r_sub.framebuffer().iter().any(|&p| p != bg),
        "subpixel 渲染应产生前景像素"
    );
}

/// 选区高亮（任务 2B）：选中格背景=字色、字形=原背景（反色）；未选格不受影响。
#[test]
fn render_selection_inverts_selected_cell() {
    let mut renderer = match CpuRenderer::new(&settings(), opts(false), palette()) {
        Ok(r) => r,
        Err(Error::Font(msg)) => {
            println!("skip: 系统无可用字体（{}）", msg);
            return;
        }
        Err(e) => panic!("CpuRenderer::new 失败: {}", e),
    };
    let snap = synth_snapshot();
    renderer.set_selection(Some((1, 0, 1, 0, false))); // 仅 B 格（红字、默认黑底）
    renderer.render(&snap, FRAME_W, 24).expect("render");
    let fb = renderer.framebuffer();
    let w = 16u32;
    let red = 0xFFCD_0000u32; // rgb_to_u32(Rgb{205,0,0})
    let black = 0xFF00_0000u32;

    // B 格：背景=字色红（整格填充），字形像素=原背景黑。
    let b_bg_red = (w..2 * w).any(|x| (0..24u32).any(|y| fb[(y * FRAME_W + x) as usize] == red));
    if !b_bg_red {
        let mut sample = std::collections::HashMap::new();
        for x in w..2 * w {
            for y in 0..24u32 {
                *sample
                    .entry(fb[(y * FRAME_W + x) as usize])
                    .or_insert(0usize) += 1;
            }
        }
        eprintln!("B 格像素分布: {sample:x?}");
    }
    assert!(b_bg_red, "选区格背景应为字色红");
    let b_glyph_black =
        (w..2 * w).any(|x| (0..24u32).any(|y| fb[(y * FRAME_W + x) as usize] == black));
    assert!(b_glyph_black, "选区格字形应为原背景黑");

    // A 格（未选、反显）：阶段 4C t4 起，反显格的**底色也用原前景色**（红），
    // 字形用原背景色（蓝）——此前是"黑底红字 + 底色不变"，属于 P1 反色缺陷。
    let a_bg_red = (0..w).any(|x| (0..24u32).any(|y| fb[(y * FRAME_W + x) as usize] == red));
    assert!(a_bg_red, "反显格底色应为原前景色（红）");
    let a_glyph_blue =
        (0..w).any(|x| (0..24u32).any(|y| fb[(y * FRAME_W + x) as usize] == 0xFF00_00EE));
    assert!(a_glyph_blue, "反显格字形应为原背景色（蓝）");

    // 清除选区后恢复原背景（B 格 bg=默认黑；字形本身是红色，断言背景黑像素
    // 存在而非"全格无红"，避免把字形红像素误判为选区残留）。
    renderer.set_selection(None);
    renderer.render(&snap, FRAME_W, 24).expect("render");
    let fb = renderer.framebuffer();
    let b_bg_black =
        (w..2 * w).any(|x| (0..24u32).any(|y| fb[(y * FRAME_W + x) as usize] == black));
    assert!(b_bg_black, "清除选区后 B 格背景应恢复默认黑");
}
