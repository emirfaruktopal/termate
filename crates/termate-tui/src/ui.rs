use crate::app::{format_eval_label, App, OpponentKind, Screen, PROMO_CHOICES};
use crate::boss::render_boss_screen;
use crate::pieces::{render_duck, render_piece, unicode_glyph};
use crate::theme::{apply_heat_tint, blend_color, Theme, THEMES};
use termate_ai::AiEngineKind;
use termate_core::{Coord, GameMode, Piece, Side, TileEffect, Visibility};
use ratatui::buffer::Buffer;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};
use ratatui::Frame;

const BANNER: &[&str] = &[
    "████████╗███████╗██████╗ ███╗   ███╗ █████╗ ████████╗███████╗",
    "╚══██╔══╝██╔════╝██╔══██╗████╗ ████║██╔══██╗╚══██╔══╝██╔════╝",
    "   ██║   █████╗  ██████╔╝██╔████╔██║███████║   ██║   █████╗  ",
    "   ██║   ██╔══╝  ██╔══██╗██║╚██╔╝██║██╔══██║   ██║   ██╔══╝  ",
    "   ██║   ███████╗██║  ██║██║ ╚═╝ ██║██║  ██║   ██║   ███████╗",
    "   ╚═╝   ╚══════╝╚═╝  ╚═╝╚═╝     ╚═╝╚═╝  ╚═╝   ╚═╝   ╚══════╝",
];

pub fn render(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    app.last_area = area;

    if app.screen == Screen::BossKey {
        render_boss_screen(frame, area, app.tick_count);
        return;
    }

    let theme = app.theme();
    fill_bg(frame.buffer_mut(), area, theme.bg);

    match app.screen {
        Screen::Menu => render_menu(frame, area, app, &theme),
        Screen::Playing
        | Screen::PromotionModal
        | Screen::ProtocolDraftModal
        | Screen::DnaModal => {
            render_playing(frame, area, app, &theme);
            if app.screen == Screen::PromotionModal {
                render_promotion_modal(frame, area, app, &theme);
            } else if app.screen == Screen::ProtocolDraftModal {
                render_protocol_modal(frame, area, app, &theme);
            } else if app.screen == Screen::DnaModal {
                render_dna_modal(frame, area, app, &theme);
            }
        }
        Screen::GuessGm => render_guess_gm(frame, area, app, &theme),
        Screen::PuzzleRush => render_puzzle_rush(frame, area, app, &theme),
        Screen::BossKey => {}
    }

    app.effects.process(frame.buffer_mut(), area);
}

fn fill_bg(buf: &mut Buffer, area: Rect, bg: Color) {
    for y in area.y..area.y + area.height {
        for x in area.x..area.x + area.width {
            buf[(x, y)].set_style(Style::default().bg(bg));
        }
    }
}

fn render_menu(frame: &mut Frame, area: Rect, app: &mut App, theme: &Theme) {
    app.hit.menu_rows.clear();

    let has_update_banner = app.update_notice.is_some() || app.available_update.is_some();
    let outer = centered_rect(area, 76.min(area.width), 28.min(area.height));
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(if has_update_banner { 9 } else { 8 }),
            Constraint::Min(14),
            Constraint::Length(3),
        ])
        .split(outer);

    let mut banner_lines: Vec<Line> = BANNER
        .iter()
        .map(|l| {
            Line::from(Span::styled(
                *l,
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            ))
        })
        .collect();
    banner_lines.push(Line::from(Span::styled(
        "Living Terminal Chess • Shader TUI • Built-in Personality AI",
        Style::default().fg(theme.muted),
    )));
    if let Some(notice) = &app.update_notice {
        banner_lines.push(Line::from(Span::styled(
            notice.clone(),
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )));
    } else if let Some(ver) = &app.available_update {
        banner_lines.push(Line::from(Span::styled(
            format!(
                "Yeni sürüm mevcut: {ver} (mevcut: v{}) — [U] ile güncelle",
                crate::manage::CURRENT_VERSION
            ),
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )));
    }
    let banner = Paragraph::new(banner_lines).alignment(Alignment::Center);
    frame.render_widget(banner, chunks[0]);

    let card = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.panel_bg))
        .title(Span::styled(
            " Maç Ayarları ",
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ));
    let inner = card.inner(chunks[1]);
    frame.render_widget(card, chunks[1]);

    let rows: [(&str, String); 8] = [
        ("Oyun Modu", app.menu.mode.label().to_string()),
        (
            "Rakip",
            match app.menu.opponent {
                OpponentKind::Ai => match app.menu.engine_kind {
                    AiEngineKind::Builtin => "Yapay Zeka (Dahili Rust AI)".to_string(),
                    AiEngineKind::Stockfish => {
                        if app.stockfish_detected.is_some() {
                            "Stockfish (UCI • Hazır)".to_string()
                        } else {
                            "Stockfish (UCI • Kurulu değil)".to_string()
                        }
                    }
                },
                OpponentKind::LocalTwoPlayer => "Yerel 2 Oyuncu (Pass & Play)".to_string(),
                OpponentKind::P2pPlayer => "P2P Rakip".to_string(),
                OpponentKind::P2pSpectator => "P2P İzleyici".to_string(),
            },
        ),
        ("Tarafın", format!("{}", app.menu.player_side)),
        (
            "AI Kişiliği",
            if app.menu.opponent == OpponentKind::Ai
                && app.menu.engine_kind == AiEngineKind::Stockfish
                && matches!(
                    app.menu.mode,
                    GameMode::Classic | GameMode::Chess960 | GameMode::Blindfold
                )
            {
                "Stockfish UCI (Elo/Skill)".to_string()
            } else {
                app.menu.personality.label().to_string()
            },
        ),
        (
            "AI Zorluk",
            if app.menu.opponent == OpponentKind::Ai
                && app.menu.engine_kind == AiEngineKind::Stockfish
            {
                app.menu.difficulty.stockfish_label().to_string()
            } else {
                app.menu.difficulty.label().to_string()
            },
        ),
        ("Taş Görünümü", app.menu.piece_style.label().to_string()),
        ("Renk Teması", THEMES[app.menu.theme_idx].name.to_string()),
        ("▶ OYUNU BAŞLAT", "[Enter / S / Tıkla]".to_string()),
    ];

    for (idx, (label, val)) in rows.iter().enumerate() {
        let y = inner.y + 1 + idx as u16;
        if y >= inner.y + inner.height {
            break;
        }
        let row_rect = Rect::new(inner.x + 1, y, inner.width.saturating_sub(2), 1);
        app.hit.menu_rows.push((idx, row_rect));

        let selected = app.menu.selected_row == idx;
        let style = if idx == 7 {
            if selected {
                Style::default()
                    .fg(theme.bg)
                    .bg(theme.accent)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD)
            }
        } else if selected {
            Style::default()
                .fg(theme.text)
                .bg(blend_color(theme.panel_bg, theme.accent, 0.25))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.text).bg(theme.panel_bg)
        };

        let prefix = if selected { "▸ " } else { "  " };
        let line = if idx == 7 {
            Line::from(Span::styled(format!("  {label}  {val}"), style))
        } else {
            Line::from(vec![
                Span::styled(format!("{prefix}{label:<16} "), style),
                Span::styled(
                    format!("◀ {val} ▶"),
                    if selected {
                        style.fg(theme.accent)
                    } else {
                        Style::default().fg(theme.muted).bg(theme.panel_bg)
                    },
                ),
            ])
        };
        frame.render_widget(Paragraph::new(line).style(style), row_rect);
    }

    let roadmap_y = inner.y + 10;
    if roadmap_y + 1 < inner.y + inner.height {
        let note = Paragraph::new(Line::from(vec![
            Span::styled("Ekstralar: ", Style::default().fg(theme.muted)),
            Span::styled(
                "[P] Bulmaca  •  [G] GM Hamlesi Tahmin  •  [D] Oyun DNA'n",
                Style::default().fg(theme.accent),
            ),
        ]))
        .alignment(Alignment::Center);
        frame.render_widget(
            note,
            Rect::new(inner.x + 1, roadmap_y, inner.width.saturating_sub(2), 1),
        );
    }

    let footer = Paragraph::new(Line::from(vec![
        Span::styled("↑↓/jk", Style::default().fg(theme.accent)),
        Span::styled(" Seç  •  ", Style::default().fg(theme.muted)),
        Span::styled("←→/hl", Style::default().fg(theme.accent)),
        Span::styled(" Değiştir  •  ", Style::default().fg(theme.muted)),
        Span::styled("Enter/S", Style::default().fg(theme.accent)),
        Span::styled(" Başlat  •  ", Style::default().fg(theme.muted)),
        Span::styled("Ctrl+B", Style::default().fg(theme.accent)),
        Span::styled(" Boss Key  •  ", Style::default().fg(theme.muted)),
        Span::styled("U", Style::default().fg(theme.accent)),
        Span::styled(" Güncelle  •  ", Style::default().fg(theme.muted)),
        Span::styled("q", Style::default().fg(theme.accent)),
        Span::styled(" Çık", Style::default().fg(theme.muted)),
    ]))
    .alignment(Alignment::Center);
    frame.render_widget(footer, chunks[2]);
}

fn render_playing(frame: &mut Frame, area: Rect, app: &mut App, theme: &Theme) {
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(10), Constraint::Length(3)])
        .split(area);

    let main_area = root[0];
    let bottom_area = root[1];

    let sidebar_w = if main_area.width >= 108 {
        34
    } else {
        28.min(main_area.width / 3)
    };
    let show_eval = app.eval_bar_visible();
    let mut constraints = Vec::with_capacity(3);
    if show_eval {
        constraints.push(Constraint::Length(6));
    }
    constraints.push(Constraint::Min(28));
    constraints.push(Constraint::Length(sidebar_w));

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(constraints)
        .split(main_area);

    let (eval_area, board_panel_area, sidebar_area) = if show_eval {
        (Some(cols[0]), cols[1], cols[2])
    } else {
        (None, cols[0], cols[1])
    };

    let view = match app.game.review_ply {
        Some(ply) => app
            .game
            .rules
            .view_at_ply(ply, app.game.viewer_side())
            .unwrap_or_else(|| app.game.rules.view_for(app.game.viewer_side())),
        None => app.game.rules.view_for(app.game.viewer_side()),
    };

    if let Some(eval_area) = eval_area {
        render_eval_bar(
            frame,
            eval_area,
            app.game.eval_cp,
            view.outcome,
            app.game.flipped,
            theme,
        );
    }
    render_board(frame, board_panel_area, app, &view, theme);
    render_sidebar(frame, sidebar_area, app, &view, theme);
    render_bottom_bar(frame, bottom_area, app, theme);
}

fn render_eval_bar(
    frame: &mut Frame,
    area: Rect,
    eval_cp: i32,
    outcome: termate_core::GameOutcome,
    flipped: bool,
    theme: &Theme,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.panel_bg))
        .title(Span::styled("Eval", Style::default().fg(theme.muted)));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 3 || inner.width == 0 {
        return;
    }

    let label = format_eval_label(eval_cp, outcome);
    let label_rect = Rect::new(inner.x, inner.y, inner.width, 1);
    frame.render_widget(
        Paragraph::new(label)
            .alignment(Alignment::Center)
            .style(Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)),
        label_rect,
    );

    let bar_h = inner.height.saturating_sub(1);
    let bar_y = inner.y + 1;
    // Map cp in [-1000, +1000] smoothly into [0.08, 0.92]
    let clamped = (eval_cp as f32).clamp(-1000.0, 1000.0);
    let white_ratio = 0.5 + (clamped / 2000.0) * 0.84;
    let white_rows = ((bar_h as f32) * white_ratio).round() as u16;
    let buf = frame.buffer_mut();

    for dy in 0..bar_h {
        let is_white = if flipped {
            dy < white_rows
        } else {
            dy >= bar_h.saturating_sub(white_rows)
        };
        let color = if is_white {
            theme.eval_white
        } else {
            theme.eval_black
        };
        for dx in 0..inner.width {
            buf[(inner.x + dx, bar_y + dy)]
                .set_char(' ')
                .set_style(Style::default().bg(color));
        }
    }
}

struct BoardDrawOpts<'a> {
    title: String,
    view: &'a termate_core::BoardView,
    cursor: Coord,
    selected: Option<Coord>,
    legal_targets: &'a [Coord],
    planned_marks: &'a [Coord],
    flipped: bool,
    show_heatmap: bool,
}

fn render_board(
    frame: &mut Frame,
    area: Rect,
    app: &mut App,
    view: &termate_core::BoardView,
    theme: &Theme,
) {
    let title = if let Some(ply) = app.game.review_ply {
        format!(
            " Tahta • ZAMAN YOLCULUĞU ({ply}/{}) ",
            app.game.rules.history().len()
        )
    } else if app.game.show_heatmap {
        format!(" Tahta • {} • ISI HARİTASI ", app.game.rules.mode().label())
    } else {
        format!(" Tahta • {} ", app.game.rules.mode().label())
    };

    let targets = app.game.legal_targets.clone();
    let marks = app.game.planned_marks.clone();
    render_board_with_opts(
        frame,
        area,
        app,
        theme,
        BoardDrawOpts {
            title,
            view,
            cursor: app.game.cursor,
            selected: app.game.selected,
            legal_targets: &targets,
            planned_marks: &marks,
            flipped: app.game.flipped,
            show_heatmap: app.game.show_heatmap,
        },
    );
}

fn render_board_with_opts(
    frame: &mut Frame,
    area: Rect,
    app: &mut App,
    theme: &Theme,
    opts: BoardDrawOpts<'_>,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.panel_bg))
        .title(Span::styled(
            opts.title,
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width < 12 || inner.height < 10 {
        return;
    }

    let avail_w = inner.width.saturating_sub(3);
    let avail_h = inner.height.saturating_sub(1);

    let mut cell_h = (avail_h / 8).clamp(1, 6);
    let mut cell_w = (avail_w / 8).clamp(2, cell_h * 2 + 3);
    if cell_w >= 9 && cell_h >= 4 {
        cell_w = cell_w.min(cell_h * 3);
    } else if cell_w < 9 {
        cell_h = (avail_h / 8).clamp(1, 3);
    }

    let grid_w = cell_w * 8;
    let grid_h = cell_h * 8;
    let x0 = inner.x + 2 + (avail_w.saturating_sub(grid_w)) / 2;
    let y0 = inner.y + (avail_h.saturating_sub(grid_h)) / 2;

    app.hit.board_grid = Rect::new(x0, y0, grid_w, grid_h);
    app.hit.cell_w = cell_w;
    app.hit.cell_h = cell_h;

    let buf = frame.buffer_mut();
    let flipped = opts.flipped;
    let view = opts.view;

    for vy in 0..8u16 {
        let rank = if flipped { vy as u8 } else { 7 - vy as u8 };
        let rank_ch = (b'1' + rank) as char;
        let label_y = y0 + vy * cell_h + cell_h / 2;
        if x0 >= inner.x + 2 {
            buf[(x0 - 2, label_y)]
                .set_char(rank_ch)
                .set_style(Style::default().fg(theme.muted).bg(theme.panel_bg));
        }

        for vx in 0..8u16 {
            let file = if flipped { 7 - vx as u8 } else { vx as u8 };
            let coord = Coord::new(file, rank).unwrap();
            let sq = view.at(coord);
            let sq_rect = Rect::new(x0 + vx * cell_w, y0 + vy * cell_h, cell_w, cell_h);

            let is_light = (file + rank) % 2 == 1;
            let mut bg = if is_light {
                theme.light_sq
            } else {
                theme.dark_sq
            };

            if sq.visibility == Visibility::Fog {
                bg = if is_light {
                    Color::Rgb(26, 30, 42)
                } else {
                    Color::Rgb(16, 19, 28)
                };
            } else if sq.visibility == Visibility::RadarPing {
                bg = Color::Rgb(74, 34, 68);
            }

            if opts.show_heatmap && sq.visibility == Visibility::Visible {
                bg = apply_heat_tint(bg, sq.heat);
            }
            if sq.is_blast_zone {
                bg = blend_color(bg, Color::Rgb(245, 96, 36), 0.38);
            }
            if sq.is_last_from || sq.is_last_to {
                bg = blend_color(bg, theme.last_move_tint, 0.45);
            }
            if opts.planned_marks.contains(&coord) {
                bg = blend_color(bg, Color::Rgb(255, 196, 54), 0.58);
            }
            if opts.selected == Some(coord) {
                bg = blend_color(bg, theme.selected_tint, 0.65);
            }
            if sq.is_check_king {
                bg = blend_color(bg, theme.check_glow, 0.72);
            }

            for sy in sq_rect.y..sq_rect.y + sq_rect.height {
                for sx in sq_rect.x..sq_rect.x + sq_rect.width {
                    buf[(sx, sy)]
                        .set_char(' ')
                        .set_style(Style::default().bg(bg));
                }
            }

            let is_legal = opts.legal_targets.contains(&coord);

            if sq.visibility == Visibility::Fog {
                let cx = sq_rect.x + sq_rect.width / 2;
                let cy = sq_rect.y + sq_rect.height / 2;
                buf[(cx, cy)]
                    .set_char('░')
                    .set_style(Style::default().fg(Color::Rgb(54, 62, 82)).bg(bg));
            } else if sq.visibility == Visibility::RadarPing {
                let cx = sq_rect.x + sq_rect.width / 2;
                let cy = sq_rect.y + sq_rect.height / 2;
                let pulse = if (app.tick_count / 12).is_multiple_of(2) {
                    "~?~"
                } else {
                    "?!?"
                };
                let start_x = cx.saturating_sub(1);
                for (i, ch) in pulse.chars().enumerate() {
                    if start_x + (i as u16) < sq_rect.x + sq_rect.width {
                        buf[(start_x + i as u16, cy)].set_char(ch).set_style(
                            Style::default()
                                .fg(Color::Rgb(255, 130, 215))
                                .bg(bg)
                                .add_modifier(Modifier::BOLD),
                        );
                    }
                }
            } else if sq.has_duck {
                render_duck(buf, sq_rect, app.piece_style, bg);
            } else if let Some(piece) = sq.piece {
                render_piece(buf, sq_rect, piece, app.piece_style, bg, theme);
                if is_legal {
                    let mark_style = Style::default()
                        .fg(theme.capture_ring)
                        .bg(bg)
                        .add_modifier(Modifier::BOLD);
                    buf[(sq_rect.x, sq_rect.y)]
                        .set_char('▛')
                        .set_style(mark_style);
                    buf[(sq_rect.x + sq_rect.width - 1, sq_rect.y)]
                        .set_char('▜')
                        .set_style(mark_style);
                    buf[(sq_rect.x, sq_rect.y + sq_rect.height - 1)]
                        .set_char('▙')
                        .set_style(mark_style);
                    buf[(sq_rect.x + sq_rect.width - 1, sq_rect.y + sq_rect.height - 1)]
                        .set_char('▟')
                        .set_style(mark_style);
                }
            } else if is_legal {
                let cx = sq_rect.x + sq_rect.width / 2;
                let cy = sq_rect.y + sq_rect.height / 2;
                buf[(cx, cy)]
                    .set_char('●')
                    .set_style(Style::default().fg(theme.legal_dot).bg(bg));
            }

            for eff in &sq.effects {
                match eff {
                    TileEffect::Frozen(_) if sq_rect.width >= 3 => {
                        buf[(sq_rect.x + 1, sq_rect.y)].set_symbol("❄").set_style(
                            Style::default()
                                .fg(Color::Rgb(120, 225, 255))
                                .bg(bg)
                                .add_modifier(Modifier::BOLD),
                        );
                    }
                    TileEffect::Shielded if sq_rect.width >= 3 => {
                        buf[(sq_rect.x + 1, sq_rect.y)].set_symbol("🛡").set_style(
                            Style::default()
                                .fg(Color::Rgb(255, 220, 95))
                                .bg(bg)
                                .add_modifier(Modifier::BOLD),
                        );
                    }
                    _ => {}
                }
            }

            if let Some(pct) = sq.cooldown_pct {
                let bar_y = sq_rect.y + sq_rect.height - 1;
                let filled = ((sq_rect.width * pct as u16) / 100).max(1);
                for dx in 0..filled {
                    buf[(sq_rect.x + dx, bar_y)].set_char('▁').set_style(
                        Style::default()
                            .fg(Color::Rgb(255, 165, 64))
                            .bg(bg)
                            .add_modifier(Modifier::BOLD),
                    );
                }
            }

            if opts.show_heatmap && sq.heat != 0 && sq_rect.width >= 3 {
                let badge = if sq.heat > 0 {
                    format!("+{}", sq.heat)
                } else {
                    format!("{}", sq.heat)
                };
                let fg = if sq.heat > 0 {
                    Color::Rgb(120, 255, 210)
                } else {
                    Color::Rgb(255, 130, 145)
                };
                let bx = sq_rect.x + sq_rect.width - badge.len() as u16;
                for (i, ch) in badge.chars().enumerate() {
                    buf[(bx + i as u16, sq_rect.y)]
                        .set_char(ch)
                        .set_style(Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD));
                }
            }

            if opts.cursor == coord {
                let c_style = Style::default()
                    .fg(theme.cursor_border)
                    .bg(bg)
                    .add_modifier(Modifier::BOLD);
                buf[(sq_rect.x, sq_rect.y)]
                    .set_char('┌')
                    .set_style(c_style);
                buf[(sq_rect.x + sq_rect.width - 1, sq_rect.y)]
                    .set_char('┐')
                    .set_style(c_style);
                buf[(sq_rect.x, sq_rect.y + sq_rect.height - 1)]
                    .set_char('└')
                    .set_style(c_style);
                buf[(sq_rect.x + sq_rect.width - 1, sq_rect.y + sq_rect.height - 1)]
                    .set_char('┘')
                    .set_style(c_style);
            }
        }
    }

    let file_y = y0 + grid_h;
    if file_y < inner.y + inner.height {
        for vx in 0..8u16 {
            let file = if flipped { 7 - vx as u8 } else { vx as u8 };
            let f_ch = (b'a' + file) as char;
            let fx = x0 + vx * cell_w + cell_w / 2;
            buf[(fx, file_y)]
                .set_char(f_ch)
                .set_style(Style::default().fg(theme.muted).bg(theme.panel_bg));
        }
    }
}

fn render_sidebar(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    view: &termate_core::BoardView,
    theme: &Theme,
) {
    let roast_h = if app.commentator.enabled { 4 } else { 0 };
    let hide_info = app.game.hides_private_info();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(7),
            Constraint::Length(roast_h),
            Constraint::Length(4),
            Constraint::Min(5),
            Constraint::Length(7),
        ])
        .split(area);

    // 1. Match Info & Opening
    let turn_str = if view.outcome.is_over() {
        view.outcome.summary()
    } else if app.game.ai_thinking {
        let dots = match (app.tick_count / 10) % 4 {
            0 => "",
            1 => ".",
            2 => "..",
            _ => "...",
        };
        format!("{} düşünüyor{dots}", app.game.active_ai_label())
    } else {
        format!("Sıra: {}", view.turn)
    };
    let opp_line = match app.game.opponent {
        OpponentKind::Ai => {
            if app.game.uses_stockfish() {
                format!("AI: Stockfish ({})", app.game.difficulty.stockfish_label())
            } else {
                format!(
                    "AI: {} ({})",
                    app.game.personality.short_label(),
                    app.game.difficulty.label()
                )
            }
        }
        OpponentKind::LocalTwoPlayer => "Mod: Yerel 2 Oyuncu".to_string(),
        OpponentKind::P2pPlayer => format!(
            "P2P Rakip • İzleyici: {}",
            app.game.p2p_spectators
        ),
        OpponentKind::P2pSpectator => format!(
            "P2P Canlı İzleyici ({} izleyici)",
            app.game.p2p_spectators
        ),
    };
    let opening = view
        .opening_name
        .as_deref()
        .unwrap_or("Açılış bekleniyor...");
    let ai_stat = if let Some(chat) = &app.game.p2p_last_chat {
        format!("💬 {chat}")
    } else if !view.active_protocols.is_empty() {
        format!("Kartlar: {}", view.active_protocols.join(", "))
    } else if let Some((d, n)) = app.game.last_ai_nodes {
        format!(
            "Derinlik {d} • {n} düğüm • Ses: {}",
            if app.audio.muted { "Kapalı" } else { "Açık" }
        )
    } else {
        format!(
            "Stil: {} • Ses: {}",
            app.piece_style.label(),
            if app.audio.muted { "Kapalı" } else { "Açık" }
        )
    };

    let info = Paragraph::new(vec![
        Line::from(Span::styled(
            turn_str,
            Style::default()
                .fg(if view.in_check {
                    theme.capture_ring
                } else {
                    theme.accent
                })
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(opp_line, Style::default().fg(theme.text))),
        Line::from(Span::styled(
            opening,
            Style::default()
                .fg(Color::Rgb(165, 225, 165))
                .add_modifier(Modifier::ITALIC),
        )),
        Line::from(Span::styled(ai_stat, Style::default().fg(theme.muted))),
    ])
    .wrap(Wrap { trim: true })
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border))
            .style(Style::default().bg(theme.panel_bg))
            .title(" Durum "),
    );
    frame.render_widget(info, chunks[0]);

    // 1.5 Live Commentator ("Spiker / Roast")
    if app.commentator.enabled {
        let spiker_text = if hide_info {
            "Sis/körlük modu: spiker tahta bilgisi vermiyor."
        } else {
            app.commentator.last_line.as_str()
        };
        let spiker = Paragraph::new(Line::from(Span::styled(
            spiker_text,
            Style::default().fg(Color::Rgb(255, 214, 120)),
        )))
        .wrap(Wrap { trim: true })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme.border))
                .style(Style::default().bg(theme.panel_bg))
                .title(" Spiker (c) "),
        );
        frame.render_widget(spiker, chunks[1]);
    }

    // 2. Captured pieces & material balance
    let w_caps: String = view
        .captured_by_white
        .iter()
        .map(|k| unicode_glyph(Piece::new(Side::Black, *k)))
        .collect();
    let b_caps: String = view
        .captured_by_black
        .iter()
        .map(|k| unicode_glyph(Piece::new(Side::White, *k)))
        .collect();
    let diff = view.material_balance / 100;
    let w_diff = if diff > 0 {
        format!(" +{diff}")
    } else {
        String::new()
    };
    let b_diff = if diff < 0 {
        format!(" +{}", -diff)
    } else {
        String::new()
    };

    let cap_lines = if hide_info {
        vec![
            Line::from(Span::styled("Gizli", Style::default().fg(theme.text))),
            Line::from(Span::styled(
                "Sis/körlük: alınan taşlar gizli",
                Style::default().fg(theme.muted),
            )),
        ]
    } else {
        vec![
            Line::from(vec![
                Span::styled("W: ", Style::default().fg(theme.muted)),
                Span::styled(format!("{w_caps}{w_diff}"), Style::default().fg(theme.text)),
            ]),
            Line::from(vec![
                Span::styled("B: ", Style::default().fg(theme.muted)),
                Span::styled(format!("{b_caps}{b_diff}"), Style::default().fg(theme.text)),
            ]),
        ]
    };

    let cap_block = Paragraph::new(cap_lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme.border))
                .style(Style::default().bg(theme.panel_bg))
                .title(" Alınan Taşlar "),
        );
    frame.render_widget(cap_block, chunks[2]);

    // 3. Move history
    let history = app.game.rules.history();
    let active_ply = app.game.review_ply.unwrap_or(history.len());
    let mut move_lines: Vec<Line> = Vec::new();
    for pair_idx in 0..history.len().div_ceil(2) {
        let num = pair_idx + 1;
        let w_ply = pair_idx * 2 + 1;
        let b_ply = pair_idx * 2 + 2;
        let w_san = history.get(w_ply - 1).map(|m| m.san.as_str()).unwrap_or("");
        let b_san = history.get(b_ply - 1).map(|m| m.san.as_str()).unwrap_or("");

        let w_style = if active_ply == w_ply {
            Style::default()
                .fg(theme.bg)
                .bg(theme.accent)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.text)
        };
        let b_style = if active_ply == b_ply {
            Style::default()
                .fg(theme.bg)
                .bg(theme.accent)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.text)
        };

        move_lines.push(Line::from(vec![
            Span::styled(format!("{num:>2}. "), Style::default().fg(theme.muted)),
            Span::styled(format!("{w_san:<7}"), w_style),
            Span::styled(" ", Style::default()),
            Span::styled(format!("{b_san:<7}"), b_style),
        ]));
    }
    if hide_info {
        move_lines = vec![Line::from(Span::styled(
            "Hamle geçmişi gizli — hafızana güven",
            Style::default().fg(theme.muted),
        ))];
    }
    let max_visible = chunks[3].height.saturating_sub(2) as usize;
    let scroll = move_lines.len().saturating_sub(max_visible) as u16;
    let hist_widget = Paragraph::new(move_lines)
        .scroll((scroll, 0))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme.border))
                .style(Style::default().bg(theme.panel_bg))
                .title(" Hamleler "),
        );
    frame.render_widget(hist_widget, chunks[3]);

    // 4. Keybindings legend
    let keys = Paragraph::new(vec![
        Line::from(Span::styled(
            "hjkl/Tıkla: Oyna  SağTık: İşaret",
            Style::default().fg(theme.muted),
        )),
        Line::from(Span::styled(
            "a: Asist  c: Spiker  e: Eval",
            Style::default().fg(theme.muted),
        )),
        Line::from(Span::styled(
            "D: DNA  H: Isı  f: Çevir",
            Style::default().fg(theme.muted),
        )),
        Line::from(Span::styled(
            "[ ]: İncele  u: Geri  p/t: Stil",
            Style::default().fg(theme.muted),
        )),
        Line::from(Span::styled(
            "s: Ses  v: Peek  Ctrl+B: Boss",
            Style::default().fg(theme.muted),
        )),
    ])
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border))
            .style(Style::default().bg(theme.panel_bg))
            .title(" Kısayollar "),
    );
    frame.render_widget(keys, chunks[4]);
}

fn render_bottom_bar(frame: &mut Frame, area: Rect, app: &App, theme: &Theme) {
    let text = if app.game.command_mode {
        Line::from(vec![
            Span::styled(
                ":",
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(&app.game.command_buf, Style::default().fg(theme.text)),
            Span::styled("█", Style::default().fg(theme.accent)),
            Span::styled(
                "  (SAN: Nf3, O-O | komut: engine stockfish, delay <ms>, export svg/cast/pgn, update, quit)",
                Style::default().fg(theme.muted),
            ),
        ])
    } else {
        Line::from(Span::styled(
            &app.game.status_msg,
            Style::default().fg(theme.text),
        ))
    };

    let mut block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if app.game.command_mode {
            theme.accent
        } else {
            theme.border
        }))
        .style(Style::default().bg(theme.panel_bg));

    if app.update_in_progress {
        block = block.title_top(
            Line::from(Span::styled(
                " Güncelleniyor... ",
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            ))
            .right_aligned(),
        );
    } else if let Some(ver) = &app.available_update {
        block = block.title_top(
            Line::from(Span::styled(
                format!(" Yeni sürüm: {ver} (:update) "),
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            ))
            .right_aligned(),
        );
    }

    let bar = Paragraph::new(text).block(block);
    frame.render_widget(bar, area);
}

fn render_promotion_modal(frame: &mut Frame, area: Rect, app: &mut App, theme: &Theme) {
    app.hit.promo_buttons.clear();
    let Some(promo) = app.game.pending_promo else {
        return;
    };

    let modal = centered_rect(area, 42.min(area.width), 7);
    frame.render_widget(Clear, modal);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent))
        .style(Style::default().bg(theme.panel_bg))
        .title(Span::styled(
            " Terfi Seç (Q / R / B / N) ",
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(25),
            Constraint::Percentage(25),
            Constraint::Percentage(25),
            Constraint::Percentage(25),
        ])
        .split(inner);

    let turn = app.game.rules.turn();
    for (idx, &kind) in PROMO_CHOICES.iter().enumerate() {
        app.hit.promo_buttons.push((kind, cols[idx]));
        let selected = promo.selected_idx == idx;
        let bg = if selected {
            blend_color(theme.panel_bg, theme.accent, 0.35)
        } else {
            theme.panel_bg
        };
        let glyph = unicode_glyph(Piece::new(turn, kind));
        let label = format!("{glyph} {}", kind.letter());
        let p = Paragraph::new(Line::from(Span::styled(
            label,
            Style::default()
                .fg(if selected { theme.accent } else { theme.text })
                .bg(bg)
                .add_modifier(Modifier::BOLD),
        )))
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(if selected {
                    theme.accent
                } else {
                    theme.border
                }))
                .style(Style::default().bg(bg)),
        );
        frame.render_widget(p, cols[idx]);
    }
}

fn render_protocol_modal(frame: &mut Frame, area: Rect, app: &mut App, theme: &Theme) {
    app.hit.protocol_cards.clear();
    let view = app.game.rules.view_for(app.game.viewer_side());
    if view.protocol_choices.is_empty() {
        return;
    }

    let modal = centered_rect(area, 82.min(area.width), 13.min(area.height));
    frame.render_widget(Clear, modal);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent))
        .style(Style::default().bg(theme.panel_bg))
        .title(Span::styled(
            " PROTOCOL DRAFT — Bir Kural Kırıcı Kart Seç (1 / 2 / 3 veya Tıkla) ",
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(33),
            Constraint::Percentage(34),
            Constraint::Percentage(33),
        ])
        .split(inner);

    for (idx, card) in view.protocol_choices.iter().enumerate().take(3) {
        app.hit.protocol_cards.push((idx, cols[idx]));
        let card_widget = Paragraph::new(vec![
            Line::from(Span::styled(
                format!("[{}] {}", idx + 1, card.title()),
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from(Span::styled(
                card.description(),
                Style::default().fg(theme.text),
            )),
        ])
        .wrap(Wrap { trim: true })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme.border))
                .style(Style::default().bg(blend_color(theme.panel_bg, theme.accent, 0.12))),
        );
        frame.render_widget(card_widget, cols[idx]);
    }
}

fn render_dna_modal(frame: &mut Frame, area: Rect, app: &App, theme: &Theme) {
    let report = app.stats.gm_twin_report();
    let modal = centered_rect(area, 64.min(area.width), 16.min(area.height));
    frame.render_widget(Clear, modal);

    let mut lines = vec![
        Line::from(Span::styled(
            report.summary,
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
    ];
    for entry in &report.entries {
        let filled = ((entry.percent as usize) / 5).min(20);
        let bar = format!("{}{}", "█".repeat(filled), "░".repeat(20 - filled));
        lines.push(Line::from(vec![
            Span::styled(
                format!("{:<22} ", entry.name),
                Style::default().fg(theme.text).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("{bar} {:>2}% ", entry.percent), Style::default().fg(theme.accent)),
            Span::styled(entry.trait_desc, Style::default().fg(theme.muted)),
        ]));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Kapatmak için Esc / Enter / Tıkla",
        Style::default().fg(theme.muted),
    )));

    let widget = Paragraph::new(lines).wrap(Wrap { trim: true }).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.accent))
            .style(Style::default().bg(theme.panel_bg))
            .title(" Büyükusta İkizi (Oyun Tarzı DNA'sı) "),
    );
    frame.render_widget(widget, modal);
}

fn render_guess_gm(frame: &mut Frame, area: Rect, app: &mut App, theme: &Theme) {
    use termate_core::RuleSet;
    let Some(g) = app.guess.as_ref() else {
        return;
    };
    let view = g.rules.view_for(g.winner_side);
    let title = format!(" Büyükusta Hamlesini Tahmin Et • {} ", g.title);
    let info_lines = vec![
        Line::from(Span::styled(
            g.players.clone(),
            Style::default().fg(theme.accent).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            format!("Tahmin Edilecek Taraf: {}", g.winner_side),
            Style::default().fg(theme.text),
        )),
        Line::from(Span::styled(
            format!(
                "Puan: {}  •  Tam İsabet: {}/{}",
                g.score, g.exact_matches, g.total_guesses
            ),
            Style::default().fg(Color::Rgb(165, 225, 165)),
        )),
        Line::from(""),
        Line::from(Span::styled(
            g.last_feedback.clone(),
            Style::default().fg(Color::Rgb(255, 214, 120)),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "hjkl/Tıkla: Hamle Dene",
            Style::default().fg(theme.muted),
        )),
        Line::from(Span::styled(
            "Tab: Hamleyi Atla  •  N: Sonraki Maç",
            Style::default().fg(theme.muted),
        )),
        Line::from(Span::styled(
            "Esc / m: Menüye Dön",
            Style::default().fg(theme.muted),
        )),
    ];

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(32), Constraint::Length(36)])
        .split(area);

    let cursor = app.guess_cursor;
    let selected = app.guess_selected;
    let targets = app.guess_targets.clone();
    render_board_with_opts(
        frame,
        cols[0],
        app,
        theme,
        BoardDrawOpts {
            title,
            view: &view,
            cursor,
            selected,
            legal_targets: &targets,
            planned_marks: &[],
            flipped: false,
            show_heatmap: false,
        },
    );

    let side_panel = Paragraph::new(info_lines).wrap(Wrap { trim: true }).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border))
            .style(Style::default().bg(theme.panel_bg))
            .title(" GM Analiz "),
    );
    frame.render_widget(side_panel, cols[1]);
}

fn render_puzzle_rush(frame: &mut Frame, area: Rect, app: &mut App, theme: &Theme) {
    use termate_core::RuleSet;

    let wrap_h = if app.wrap.is_some() { 3 } else { 0 };
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(wrap_h), Constraint::Min(10)])
        .split(area);

    if let Some(w) = &app.wrap {
        let (badge, border_col) = match w.finished_code {
            None => {
                let secs = w.started_at.elapsed().as_secs();
                (
                    format!("⏳ ÇALIŞIYOR ({secs}s): {}  |  {}", w.cmd_label, w.last_line),
                    theme.accent,
                )
            }
            Some(0) => (
                format!(
                    "✅ TAMAMLANDI (exit 0, {}s): {}  — q ile çıkıp devam edebilirsin",
                    w.finished_secs.unwrap_or(0),
                    w.cmd_label
                ),
                Color::Rgb(80, 230, 145),
            ),
            Some(code) => (
                format!(
                    "❌ HATA (exit {code}, {}s): {}  |  {}",
                    w.finished_secs.unwrap_or(0),
                    w.cmd_label,
                    w.last_line
                ),
                Color::Rgb(240, 82, 98),
            ),
        };
        let banner = Paragraph::new(Line::from(Span::styled(
            badge,
            Style::default().fg(border_col).add_modifier(Modifier::BOLD),
        )))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(border_col))
                .style(Style::default().bg(theme.panel_bg))
                .title(" termate wrap — Derleme / Komut Takibi "),
        );
        frame.render_widget(banner, root[0]);
    }

    let puz = app.puzzle.current().clone();
    let flipped = app.puzzle.rules.turn() == Side::Black;
    let view = app.puzzle.rules.view_for(app.puzzle.rules.turn());
    let title = format!(" Taktik Bulmaca #{} • {} (Elo {}) ", puz.id, puz.theme, puz.rating);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(32), Constraint::Length(36)])
        .split(root[1]);

    let cursor = app.puzzle_cursor;
    let selected = app.puzzle_selected;
    let targets = app.puzzle_targets.clone();
    render_board_with_opts(
        frame,
        cols[0],
        app,
        theme,
        BoardDrawOpts {
            title,
            view: &view,
            cursor,
            selected,
            legal_targets: &targets,
            planned_marks: &[],
            flipped,
            show_heatmap: false,
        },
    );

    let mut info_lines = vec![
        Line::from(Span::styled(
            format!("Sıra: {}", app.puzzle.rules.turn()),
            Style::default().fg(theme.accent).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            format!(
                "Seri: {} (Rekor: {})  •  Çözülen: {}",
                app.puzzle.streak, app.puzzle.best_streak, app.puzzle.solved_count
            ),
            Style::default().fg(Color::Rgb(165, 225, 165)),
        )),
        Line::from(""),
        Line::from(Span::styled(
            app.puzzle.feedback.clone(),
            Style::default().fg(Color::Rgb(255, 214, 120)),
        )),
    ];
    if app.puzzle.show_hint {
        info_lines.push(Line::from(""));
        info_lines.push(Line::from(Span::styled(
            format!("İpucu: {}", puz.hint),
            Style::default().fg(theme.accent),
        )));
    }
    info_lines.extend([
        Line::from(""),
        Line::from(Span::styled("hjkl/Tıkla: Hamle Yap", Style::default().fg(theme.muted))),
        Line::from(Span::styled("i: İpucu  •  n: Sonraki Bulmaca", Style::default().fg(theme.muted))),
        Line::from(Span::styled("m/Esc: Menü  •  q: Çık", Style::default().fg(theme.muted))),
    ]);

    let panel = Paragraph::new(info_lines).wrap(Wrap { trim: true }).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border))
            .style(Style::default().bg(theme.panel_bg))
            .title(" Puzzle Rush "),
    );
    frame.render_widget(panel, cols[1]);
}

fn centered_rect(area: Rect, w: u16, h: u16) -> Rect {
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    Rect::new(x, y, w.min(area.width), h.min(area.height))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Action;
    use crate::pieces::PieceStyle;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    fn render_to_string(app: &mut App, w: u16, h: u16) -> String {
        let backend = TestBackend::new(w, h);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, app)).unwrap();
        let buf = terminal.backend().buffer();
        let mut out = String::new();
        for y in 0..h {
            for x in 0..w {
                out.push_str(buf[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn eval_bar_is_hidden_in_non_standard_modes() {
        let mut app = App::new(None);
        app.menu.mode = termate_core::GameMode::Classic;
        app.menu.opponent = OpponentKind::Ai;
        app.start_new_game();
        assert!(app.eval_bar_visible());
        let classic = render_to_string(&mut app, 120, 36);
        assert!(classic.contains("Eval"));

        app.menu.mode = termate_core::GameMode::EclipseFog;
        app.start_new_game();
        assert!(!app.eval_bar_visible());
        let eclipse = render_to_string(&mut app, 120, 36);
        // The keybinding legend still mentions "Eval"; the bar panel itself must be gone.
        assert_eq!(eclipse.matches("Eval").count() + 1, classic.matches("Eval").count());
    }

    #[test]
    fn hidden_info_mode_redacts_move_list_and_captures() {
        let mut app = App::new(None);
        app.menu.mode = termate_core::GameMode::Blindfold;
        app.menu.opponent = OpponentKind::LocalTwoPlayer;
        app.start_new_game();
        for mv in ["e4", "d5", "exd5", "Qxd5"] {
            app.game.rules.apply_san_or_uci(mv).unwrap();
        }
        let txt = render_to_string(&mut app, 120, 36);
        assert!(txt.contains("Hamle geçmişi"));
        assert!(txt.contains("alınan taşlar"));
        assert!(!txt.contains("exd5"));
        assert!(!txt.contains("Qxd5"));
    }

    #[test]
    fn renders_menu_playing_styles_heatmap_promo_and_boss_without_panic() {
        let mut app = App::new(None);
        let menu_txt = render_to_string(&mut app, 120, 36);
        assert!(menu_txt.contains("OYUNU BAŞLAT"));

        // Start Local 2P game directly
        app.menu.opponent = OpponentKind::LocalTwoPlayer;
        app.start_new_game();

        for style in PieceStyle::all() {
            app.piece_style = style;
            let large_txt = render_to_string(&mut app, 140, 46);
            assert!(large_txt.contains("Hamleler"));
            let compact_txt = render_to_string(&mut app, 90, 28);
            assert!(compact_txt.contains("Hamleler"));
        }

        // Toggle heatmap & play e4
        app.handle_action(Action::Key(KeyEvent::new(
            KeyCode::Char('H'),
            KeyModifiers::NONE,
        )));
        app.handle_action(Action::Key(KeyEvent::new(
            KeyCode::Char(':'),
            KeyModifiers::NONE,
        )));
        for ch in "e4".chars() {
            app.handle_action(Action::Key(KeyEvent::new(
                KeyCode::Char(ch),
                KeyModifiers::NONE,
            )));
        }
        app.handle_action(Action::Key(KeyEvent::new(
            KeyCode::Enter,
            KeyModifiers::NONE,
        )));
        let heat_txt = render_to_string(&mut app, 120, 36);
        assert!(heat_txt.contains("ISI HARİTASI"));
        assert!(heat_txt.contains("e4"));

        // Promotion modal
        app.game.pending_promo = Some(crate::app::PendingPromotion {
            from: Coord::from_algebraic("a7").unwrap(),
            to: Coord::from_algebraic("a8").unwrap(),
            selected_idx: 0,
        });
        app.screen = Screen::PromotionModal;
        let promo_txt = render_to_string(&mut app, 120, 36);
        assert!(promo_txt.contains("Terfi Seç"));

        // Boss Key
        app.handle_action(Action::Key(KeyEvent::new(
            KeyCode::Char('b'),
            KeyModifiers::CONTROL,
        )));
        let boss_txt = render_to_string(&mut app, 120, 36);
        assert!(boss_txt.contains("cargo build --release"));

        // Verify all Phase 2 custom modes render cleanly without panic
        for mode in [
            termate_core::GameMode::EclipseFog,
            termate_core::GameMode::Atomic,
            termate_core::GameMode::DuckChess,
            termate_core::GameMode::KungFu,
            termate_core::GameMode::ProtocolRun,
            termate_core::GameMode::Blindfold,
        ] {
            app.menu.mode = mode;
            app.start_new_game();
            let txt = render_to_string(&mut app, 120, 36);
            assert!(txt.contains("Hamleler"));
        }

        // DNA Modal & Guess the GM Move screens
        app.handle_action(Action::Key(KeyEvent::new(
            KeyCode::Char('D'),
            KeyModifiers::NONE,
        )));
        let dna_txt = render_to_string(&mut app, 120, 36);
        assert!(dna_txt.contains("Büyükusta İkizi"));

        app.open_guess_gm(None);
        let gm_txt = render_to_string(&mut app, 120, 36);
        assert!(gm_txt.contains("Büyükusta Hamlesini Tahmin Et"));

        // Puzzle Rush + Wrap banner (running & finished)
        app.open_puzzle_rush(Some("cargo build --release".to_string()));
        let wrap_running = render_to_string(&mut app, 120, 36);
        assert!(wrap_running.contains("ÇALIŞIYOR"));
        assert!(wrap_running.contains("Puzzle Rush"));

        app.handle_action(Action::WrapFinished(0));
        let wrap_done = render_to_string(&mut app, 120, 36);
        assert!(wrap_done.contains("TAMAMLANDI"));
    }
}
