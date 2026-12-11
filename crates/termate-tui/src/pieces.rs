use crate::theme::Theme;
use termate_core::{Piece, PieceKind, Side};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

/// Rendering mode for chess pieces on the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceStyle {
    HalfBlock,
    HalfBlockLabeled,
    Unicode,
    Minimal,
}

impl PieceStyle {
    pub const fn all() -> [PieceStyle; 4] {
        [
            PieceStyle::HalfBlock,
            PieceStyle::HalfBlockLabeled,
            PieceStyle::Unicode,
            PieceStyle::Minimal,
        ]
    }

    pub const fn next(self) -> Self {
        match self {
            PieceStyle::HalfBlock => PieceStyle::HalfBlockLabeled,
            PieceStyle::HalfBlockLabeled => PieceStyle::Unicode,
            PieceStyle::Unicode => PieceStyle::Minimal,
            PieceStyle::Minimal => PieceStyle::HalfBlock,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            PieceStyle::HalfBlock => "Half-Block Pixel",
            PieceStyle::HalfBlockLabeled => "Pixel + Harf (K/Q/R)",
            PieceStyle::Unicode => "Unicode",
            PieceStyle::Minimal => "Minimal ASCII",
        }
    }
}

// 11x10 high-resolution Staunton silhouettes (11 cols x 5 terminal rows):
// 0 = transparent square background, 1 = solid body, 2 = high-contrast internal detail
const LG_W: u16 = 11;
const LG_ROWS: u16 = 5;

#[rustfmt::skip]
const PAWN_LG: [[u8; 11]; 10] = [
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 1, 1, 1, 0, 0, 0, 0],
    [0, 0, 0, 1, 1, 1, 1, 1, 0, 0, 0],
    [0, 0, 0, 0, 1, 1, 1, 0, 0, 0, 0],
    [0, 0, 0, 1, 1, 2, 1, 1, 0, 0, 0],
    [0, 0, 0, 0, 1, 1, 1, 0, 0, 0, 0],
    [0, 0, 0, 1, 1, 1, 1, 1, 0, 0, 0],
    [0, 0, 1, 1, 1, 1, 1, 1, 1, 0, 0],
    [0, 0, 1, 1, 1, 1, 1, 1, 1, 0, 0],
];

#[rustfmt::skip]
const KNIGHT_LG: [[u8; 11]; 10] = [
    [0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0],
    [0, 0, 0, 1, 1, 1, 1, 1, 0, 0, 0],
    [0, 0, 1, 1, 2, 1, 1, 1, 1, 0, 0],
    [0, 1, 1, 1, 1, 1, 1, 1, 2, 1, 0],
    [0, 1, 1, 1, 0, 0, 1, 1, 1, 1, 0],
    [0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 0],
    [0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 0],
    [0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 0],
    [0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 0],
    [0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0],
];

#[rustfmt::skip]
const BISHOP_LG: [[u8; 11]; 10] = [
    [0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 1, 1, 1, 0, 0, 0, 0],
    [0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 0],
    [0, 0, 1, 1, 1, 1, 0, 1, 0, 0, 0],
    [0, 0, 1, 1, 1, 0, 1, 1, 0, 0, 0],
    [0, 0, 0, 1, 1, 1, 1, 1, 0, 0, 0],
    [0, 0, 0, 1, 2, 2, 2, 1, 0, 0, 0],
    [0, 0, 0, 1, 1, 1, 1, 1, 0, 0, 0],
    [0, 0, 1, 1, 1, 1, 1, 1, 1, 0, 0],
    [0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0],
];

#[rustfmt::skip]
const ROOK_LG: [[u8; 11]; 10] = [
    [0, 1, 1, 0, 1, 1, 1, 0, 1, 1, 0],
    [0, 1, 1, 0, 1, 1, 1, 0, 1, 1, 0],
    [0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0],
    [0, 0, 1, 1, 1, 1, 1, 1, 1, 0, 0],
    [0, 0, 0, 1, 1, 2, 1, 1, 0, 0, 0],
    [0, 0, 0, 1, 1, 2, 1, 1, 0, 0, 0],
    [0, 0, 0, 1, 1, 1, 1, 1, 0, 0, 0],
    [0, 0, 1, 1, 1, 1, 1, 1, 1, 0, 0],
    [0, 0, 1, 1, 1, 1, 1, 1, 1, 0, 0],
    [0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0],
];

#[rustfmt::skip]
const QUEEN_LG: [[u8; 11]; 10] = [
    [0, 2, 0, 0, 0, 2, 0, 0, 0, 2, 0],
    [0, 1, 0, 0, 1, 1, 1, 0, 0, 1, 0],
    [0, 1, 1, 0, 1, 1, 1, 0, 1, 1, 0],
    [0, 0, 1, 1, 1, 1, 1, 1, 1, 0, 0],
    [0, 0, 1, 2, 2, 1, 2, 2, 1, 0, 0],
    [0, 0, 0, 1, 1, 1, 1, 1, 0, 0, 0],
    [0, 0, 0, 1, 1, 1, 1, 1, 0, 0, 0],
    [0, 0, 1, 1, 1, 1, 1, 1, 1, 0, 0],
    [0, 0, 1, 1, 1, 1, 1, 1, 1, 0, 0],
    [0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0],
];

#[rustfmt::skip]
const KING_LG: [[u8; 11]; 10] = [
    [0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0],
    [0, 0, 0, 1, 1, 1, 1, 1, 0, 0, 0],
    [0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0],
    [0, 0, 1, 1, 1, 2, 1, 1, 1, 0, 0],
    [0, 1, 1, 1, 1, 2, 1, 1, 1, 1, 0],
    [0, 0, 1, 1, 1, 1, 1, 1, 1, 0, 0],
    [0, 0, 0, 1, 2, 2, 2, 1, 0, 0, 0],
    [0, 0, 0, 1, 1, 1, 1, 1, 0, 0, 0],
    [0, 0, 1, 1, 1, 1, 1, 1, 1, 0, 0],
    [0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0],
];

// 9x8 medium Staunton silhouettes (9 cols x 4 terminal rows) for compact screens
const MD_W: u16 = 9;
const MD_ROWS: u16 = 4;

#[rustfmt::skip]
const PAWN_MD: [[u8; 9]; 8] = [
    [0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 1, 1, 1, 0, 0, 0],
    [0, 0, 0, 1, 1, 1, 0, 0, 0],
    [0, 0, 0, 1, 2, 1, 0, 0, 0],
    [0, 0, 0, 1, 1, 1, 0, 0, 0],
    [0, 0, 0, 1, 1, 1, 0, 0, 0],
    [0, 0, 1, 1, 1, 1, 1, 0, 0],
    [0, 0, 1, 1, 1, 1, 1, 0, 0],
];

#[rustfmt::skip]
const KNIGHT_MD: [[u8; 9]; 8] = [
    [0, 0, 0, 1, 1, 0, 0, 0, 0],
    [0, 0, 1, 1, 2, 1, 1, 0, 0],
    [0, 1, 1, 1, 1, 1, 1, 1, 0],
    [0, 1, 1, 0, 0, 1, 1, 1, 0],
    [0, 0, 0, 0, 1, 1, 1, 1, 0],
    [0, 0, 0, 1, 1, 1, 1, 1, 0],
    [0, 0, 1, 1, 1, 1, 1, 1, 0],
    [0, 1, 1, 1, 1, 1, 1, 1, 0],
];

#[rustfmt::skip]
const BISHOP_MD: [[u8; 9]; 8] = [
    [0, 0, 0, 0, 2, 0, 0, 0, 0],
    [0, 0, 0, 1, 1, 1, 0, 0, 0],
    [0, 0, 1, 1, 1, 0, 1, 0, 0],
    [0, 0, 1, 1, 0, 1, 1, 0, 0],
    [0, 0, 0, 1, 2, 1, 0, 0, 0],
    [0, 0, 0, 1, 1, 1, 0, 0, 0],
    [0, 0, 1, 1, 1, 1, 1, 0, 0],
    [0, 1, 1, 1, 1, 1, 1, 1, 0],
];

#[rustfmt::skip]
const ROOK_MD: [[u8; 9]; 8] = [
    [0, 1, 1, 0, 1, 0, 1, 1, 0],
    [0, 1, 1, 1, 1, 1, 1, 1, 0],
    [0, 0, 1, 1, 1, 1, 1, 0, 0],
    [0, 0, 0, 1, 2, 1, 0, 0, 0],
    [0, 0, 0, 1, 1, 1, 0, 0, 0],
    [0, 0, 0, 1, 1, 1, 0, 0, 0],
    [0, 0, 1, 1, 1, 1, 1, 0, 0],
    [0, 1, 1, 1, 1, 1, 1, 1, 0],
];

#[rustfmt::skip]
const QUEEN_MD: [[u8; 9]; 8] = [
    [0, 2, 0, 0, 2, 0, 0, 2, 0],
    [0, 1, 0, 1, 1, 1, 0, 1, 0],
    [0, 1, 1, 1, 1, 1, 1, 1, 0],
    [0, 0, 1, 2, 1, 2, 1, 0, 0],
    [0, 0, 0, 1, 1, 1, 0, 0, 0],
    [0, 0, 1, 1, 1, 1, 1, 0, 0],
    [0, 0, 1, 1, 1, 1, 1, 0, 0],
    [0, 1, 1, 1, 1, 1, 1, 1, 0],
];

#[rustfmt::skip]
const KING_MD: [[u8; 9]; 8] = [
    [0, 0, 0, 0, 1, 0, 0, 0, 0],
    [0, 0, 1, 1, 1, 1, 1, 0, 0],
    [0, 0, 0, 0, 1, 0, 0, 0, 0],
    [0, 1, 1, 1, 2, 1, 1, 1, 0],
    [0, 0, 1, 2, 2, 2, 1, 0, 0],
    [0, 0, 0, 1, 1, 1, 0, 0, 0],
    [0, 0, 1, 1, 1, 1, 1, 0, 0],
    [0, 1, 1, 1, 1, 1, 1, 1, 0],
];

fn pixels_lg(kind: PieceKind) -> &'static [[u8; 11]; 10] {
    match kind {
        PieceKind::Pawn => &PAWN_LG,
        PieceKind::Knight => &KNIGHT_LG,
        PieceKind::Bishop => &BISHOP_LG,
        PieceKind::Rook => &ROOK_LG,
        PieceKind::Queen => &QUEEN_LG,
        PieceKind::King => &KING_LG,
    }
}

fn pixels_md(kind: PieceKind) -> &'static [[u8; 9]; 8] {
    match kind {
        PieceKind::Pawn => &PAWN_MD,
        PieceKind::Knight => &KNIGHT_MD,
        PieceKind::Bishop => &BISHOP_MD,
        PieceKind::Rook => &ROOK_MD,
        PieceKind::Queen => &QUEEN_MD,
        PieceKind::King => &KING_MD,
    }
}

pub fn unicode_glyph(piece: Piece) -> &'static str {
    match (piece.side, piece.kind) {
        (Side::White, PieceKind::King) => "♔",
        (Side::White, PieceKind::Queen) => "♕",
        (Side::White, PieceKind::Rook) => "♖",
        (Side::White, PieceKind::Bishop) => "♗",
        (Side::White, PieceKind::Knight) => "♘",
        (Side::White, PieceKind::Pawn) => "♙",
        (Side::Black, PieceKind::King) => "♚",
        (Side::Black, PieceKind::Queen) => "♛",
        (Side::Black, PieceKind::Rook) => "♜",
        (Side::Black, PieceKind::Bishop) => "♝",
        (Side::Black, PieceKind::Knight) => "♞",
        (Side::Black, PieceKind::Pawn) => "♟",
    }
}

/// Solid filled glyphs render far cleaner in terminal fonts when paired with theme colors.
fn solid_unicode_glyph(kind: PieceKind) -> &'static str {
    match kind {
        PieceKind::King => "♚",
        PieceKind::Queen => "♛",
        PieceKind::Rook => "♜",
        PieceKind::Bishop => "♝",
        PieceKind::Knight => "♞",
        PieceKind::Pawn => "♟",
    }
}

pub fn minimal_glyph(piece: Piece) -> char {
    let ch = piece.kind.letter();
    match piece.side {
        Side::White => ch,
        Side::Black => ch.to_ascii_lowercase(),
    }
}

struct SpriteColors {
    sq_bg: Color,
    body: Color,
    detail: Color,
}

fn render_bitmap_rows(
    buf: &mut Buffer,
    sprite_rect: Rect,
    colors: SpriteColors,
    at: impl Fn(usize, usize) -> u8,
) {
    let pixel_color = |p: u8| -> Color {
        match p {
            1 => colors.body,
            2 => colors.detail,
            _ => colors.sq_bg,
        }
    };

    for row in 0..sprite_rect.height as usize {
        let top_r = row * 2;
        let bot_r = top_r + 1;
        for col in 0..sprite_rect.width as usize {
            let top = at(top_r, col);
            let bot = at(bot_r, col);
            if top == 0 && bot == 0 {
                continue;
            }
            let cell = &mut buf[(sprite_rect.x + col as u16, sprite_rect.y + row as u16)];
            match (top, bot) {
                (t, b) if t == b => {
                    cell.set_char('█')
                        .set_style(Style::default().fg(pixel_color(t)).bg(colors.sq_bg));
                }
                (t, 0) => {
                    cell.set_char('▀')
                        .set_style(Style::default().fg(pixel_color(t)).bg(colors.sq_bg));
                }
                (0, b) => {
                    cell.set_char('▄')
                        .set_style(Style::default().fg(pixel_color(b)).bg(colors.sq_bg));
                }
                (t, b) => {
                    cell.set_char('▀').set_style(
                        Style::default()
                            .fg(pixel_color(t))
                            .bg(pixel_color(b)),
                    );
                }
            }
        }
    }
}

/// Renders a piece centered inside `rect` on top of `sq_bg`.
pub fn render_piece(
    buf: &mut Buffer,
    rect: Rect,
    piece: Piece,
    style_mode: PieceStyle,
    sq_bg: Color,
    theme: &Theme,
) {
    if rect.width == 0 || rect.height == 0 {
        return;
    }

    let show_label = style_mode == PieceStyle::HalfBlockLabeled;
    let is_pixel_mode = matches!(
        style_mode,
        PieceStyle::HalfBlock | PieceStyle::HalfBlockLabeled
    );

    if is_pixel_mode {
        let (body, detail) = match piece.side {
            Side::White => (theme.white_piece, theme.white_rim),
            Side::Black => (theme.black_piece, theme.black_rim),
        };

        let colors = SpriteColors {
            sq_bg,
            body,
            detail,
        };

        if rect.width >= LG_W && rect.height >= LG_ROWS {
            let x0 = rect.x + (rect.width - LG_W) / 2;
            let y0 = rect.y + (rect.height - LG_ROWS) / 2;
            let grid = pixels_lg(piece.kind);
            render_bitmap_rows(
                buf,
                Rect::new(x0, y0, LG_W, LG_ROWS),
                colors,
                |r, c| grid[r][c],
            );
            if show_label && rect.height >= 2 {
                draw_corner_badge(buf, rect, piece, sq_bg, theme);
            }
            return;
        }

        if rect.width >= MD_W && rect.height >= MD_ROWS {
            let x0 = rect.x + (rect.width - MD_W) / 2;
            let y0 = rect.y + (rect.height - MD_ROWS) / 2;
            let grid = pixels_md(piece.kind);
            render_bitmap_rows(
                buf,
                Rect::new(x0, y0, MD_W, MD_ROWS),
                colors,
                |r, c| grid[r][c],
            );
            if show_label && rect.height >= 2 {
                draw_corner_badge(buf, rect, piece, sq_bg, theme);
            }
            return;
        }
    }

    match style_mode {
        PieceStyle::Minimal => {
            let fg = match piece.side {
                Side::White => theme.white_piece,
                Side::Black => theme.black_rim,
            };
            let ch = minimal_glyph(piece);
            let cx = rect.x + rect.width / 2;
            let cy = rect.y + rect.height / 2;
            buf[(cx, cy)]
                .set_char(ch)
                .set_style(Style::default().fg(fg).bg(sq_bg).add_modifier(Modifier::BOLD));
        }
        PieceStyle::Unicode | PieceStyle::HalfBlock | PieceStyle::HalfBlockLabeled => {
            let fg = match piece.side {
                Side::White => theme.white_piece,
                Side::Black => theme.black_piece,
            };
            let glyph = solid_unicode_glyph(piece.kind);
            let cx = rect.x + rect.width / 2;
            let cy = rect.y + rect.height / 2;
            buf[(cx, cy)]
                .set_symbol(glyph)
                .set_style(Style::default().fg(fg).bg(sq_bg).add_modifier(Modifier::BOLD));
        }
    }
}

fn draw_corner_badge(buf: &mut Buffer, rect: Rect, piece: Piece, sq_bg: Color, theme: &Theme) {
    let fg = match piece.side {
        Side::White => theme.white_piece,
        Side::Black => theme.black_rim,
    };
    let ch = piece.kind.letter();
    buf[(rect.x, rect.y + 1)]
        .set_char(ch)
        .set_style(Style::default().fg(fg).bg(sq_bg).add_modifier(Modifier::BOLD));
}

#[rustfmt::skip]
const DUCK_LG: [[u8; 11]; 10] = [
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 1, 1, 1, 0, 0, 0, 0],
    [0, 0, 2, 2, 1, 2, 1, 1, 0, 0, 0],
    [0, 0, 0, 0, 1, 1, 1, 0, 0, 0, 0],
    [0, 0, 0, 0, 1, 1, 1, 1, 1, 0, 0],
    [0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 0],
    [0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 0],
    [0, 0, 0, 1, 1, 1, 1, 1, 1, 0, 0],
    [0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
];

/// Renders the neutral Duck Chess blocker piece inside `rect`.
pub fn render_duck(buf: &mut Buffer, rect: Rect, style_mode: PieceStyle, sq_bg: Color) {
    if rect.width == 0 || rect.height == 0 {
        return;
    }
    let duck_yellow = Color::Rgb(250, 212, 58);
    let duck_beak = Color::Rgb(245, 118, 36);

    if matches!(style_mode, PieceStyle::HalfBlock | PieceStyle::HalfBlockLabeled)
        && rect.width >= LG_W
        && rect.height >= LG_ROWS
    {
        let x0 = rect.x + (rect.width - LG_W) / 2;
        let y0 = rect.y + (rect.height - LG_ROWS) / 2;
        render_bitmap_rows(
            buf,
            Rect::new(x0, y0, LG_W, LG_ROWS),
            SpriteColors {
                sq_bg,
                body: duck_yellow,
                detail: duck_beak,
            },
            |r, c| DUCK_LG[r][c],
        );
        return;
    }

    let cx = rect.x + rect.width / 2;
    let cy = rect.y + rect.height / 2;
    let sym = match style_mode {
        PieceStyle::Minimal => "D",
        _ => "🦆",
    };
    buf[(cx, cy)]
        .set_symbol(sym)
        .set_style(Style::default().fg(duck_yellow).bg(sq_bg).add_modifier(Modifier::BOLD));
}
