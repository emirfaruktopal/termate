use ratatui::style::Color;

/// 24-bit color theme for the board and chrome.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub name: &'static str,
    pub bg: Color,
    pub panel_bg: Color,
    pub border: Color,
    pub accent: Color,
    pub text: Color,
    pub muted: Color,
    pub light_sq: Color,
    pub dark_sq: Color,
    pub last_move_tint: Color,
    pub selected_tint: Color,
    pub cursor_border: Color,
    pub legal_dot: Color,
    pub capture_ring: Color,
    pub check_glow: Color,
    pub white_piece: Color,
    pub white_rim: Color,
    pub black_piece: Color,
    pub black_rim: Color,
    pub eval_white: Color,
    pub eval_black: Color,
}

pub const THEMES: &[Theme] = &[
    Theme {
        name: "Obsidian Neon",
        bg: Color::Rgb(13, 16, 23),
        panel_bg: Color::Rgb(19, 24, 34),
        border: Color::Rgb(56, 72, 98),
        accent: Color::Rgb(86, 211, 245),
        text: Color::Rgb(226, 232, 244),
        muted: Color::Rgb(124, 138, 166),
        light_sq: Color::Rgb(68, 82, 108),
        dark_sq: Color::Rgb(34, 42, 58),
        last_move_tint: Color::Rgb(84, 128, 148),
        selected_tint: Color::Rgb(58, 154, 168),
        cursor_border: Color::Rgb(255, 210, 90),
        legal_dot: Color::Rgb(110, 235, 190),
        capture_ring: Color::Rgb(255, 107, 129),
        check_glow: Color::Rgb(190, 42, 68),
        white_piece: Color::Rgb(248, 246, 238),
        white_rim: Color::Rgb(72, 92, 128),
        black_piece: Color::Rgb(14, 17, 24),
        black_rim: Color::Rgb(118, 210, 240),
        eval_white: Color::Rgb(235, 240, 248),
        eval_black: Color::Rgb(38, 44, 58),
    },
    Theme {
        name: "Classic Walnut",
        bg: Color::Rgb(24, 19, 15),
        panel_bg: Color::Rgb(34, 27, 21),
        border: Color::Rgb(118, 92, 66),
        accent: Color::Rgb(234, 186, 104),
        text: Color::Rgb(244, 235, 220),
        muted: Color::Rgb(166, 146, 122),
        light_sq: Color::Rgb(196, 164, 124),
        dark_sq: Color::Rgb(118, 80, 52),
        last_move_tint: Color::Rgb(176, 166, 82),
        selected_tint: Color::Rgb(120, 158, 94),
        cursor_border: Color::Rgb(255, 230, 110),
        legal_dot: Color::Rgb(64, 178, 112),
        capture_ring: Color::Rgb(218, 72, 68),
        check_glow: Color::Rgb(185, 42, 42),
        white_piece: Color::Rgb(254, 250, 240),
        white_rim: Color::Rgb(92, 66, 44),
        black_piece: Color::Rgb(22, 16, 12),
        black_rim: Color::Rgb(224, 184, 124),
        eval_white: Color::Rgb(246, 238, 224),
        eval_black: Color::Rgb(46, 36, 28),
    },
    Theme {
        name: "Nord Frost",
        bg: Color::Rgb(36, 41, 51),
        panel_bg: Color::Rgb(46, 52, 64),
        border: Color::Rgb(76, 86, 106),
        accent: Color::Rgb(136, 192, 208),
        text: Color::Rgb(236, 239, 244),
        muted: Color::Rgb(148, 161, 182),
        light_sq: Color::Rgb(129, 161, 193),
        dark_sq: Color::Rgb(67, 76, 94),
        last_move_tint: Color::Rgb(163, 190, 140),
        selected_tint: Color::Rgb(94, 129, 172),
        cursor_border: Color::Rgb(235, 203, 139),
        legal_dot: Color::Rgb(163, 190, 140),
        capture_ring: Color::Rgb(191, 97, 106),
        check_glow: Color::Rgb(180, 70, 82),
        white_piece: Color::Rgb(246, 249, 255),
        white_rim: Color::Rgb(76, 86, 106),
        black_piece: Color::Rgb(24, 28, 36),
        black_rim: Color::Rgb(136, 192, 208),
        eval_white: Color::Rgb(236, 239, 244),
        eval_black: Color::Rgb(46, 52, 64),
    },
];

/// Blends two RGB colors (`t` in `0.0..=1.0`).
pub fn blend_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    match (a, b) {
        (Color::Rgb(r1, g1, b1), Color::Rgb(r2, g2, b2)) => Color::Rgb(
            (r1 as f32 + (r2 as f32 - r1 as f32) * t).round() as u8,
            (g1 as f32 + (g2 as f32 - g1 as f32) * t).round() as u8,
            (b1 as f32 + (b2 as f32 - b1 as f32) * t).round() as u8,
        ),
        _ => b,
    }
}

/// Applies tactical control heatmap tint (`heat` = white_attackers - black_attackers).
pub fn apply_heat_tint(base: Color, heat: i8) -> Color {
    if heat == 0 {
        return base;
    }
    let intensity = ((heat.unsigned_abs() as f32) * 0.18).min(0.62);
    let target = if heat > 0 {
        // White control -> cool cyan/emerald
        Color::Rgb(48, 218, 176)
    } else {
        // Black control -> warm crimson/amber
        Color::Rgb(232, 74, 95)
    };
    blend_color(base, target, intensity)
}
