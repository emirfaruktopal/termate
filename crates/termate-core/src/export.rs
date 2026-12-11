use crate::types::{GameMode, GameOutcome, PlayedMove};
use shakmaty::fen::Fen;
use shakmaty::{CastlingMode, Chess, Color, Position, Role};
use std::fmt::Write;

/// Exports move history as standard PGN text.
pub fn export_pgn(history: &[PlayedMove], outcome: GameOutcome, mode: GameMode) -> String {
    let mut out = String::new();
    let result = match outcome {
        GameOutcome::Checkmate(crate::types::Side::White)
        | GameOutcome::Resigned(crate::types::Side::White) => "1-0",
        GameOutcome::Checkmate(crate::types::Side::Black)
        | GameOutcome::Resigned(crate::types::Side::Black) => "0-1",
        GameOutcome::Stalemate
        | GameOutcome::DrawInsufficientMaterial
        | GameOutcome::DrawRepetition
        | GameOutcome::DrawFiftyMove => "1/2-1/2",
        GameOutcome::Ongoing => "*",
    };

    let _ = writeln!(out, "[Event \"termate Terminal Chess\"]");
    let _ = writeln!(out, "[Variant \"{}\"]", mode.label());
    let _ = writeln!(out, "[Result \"{result}\"]");
    out.push('\n');

    for (idx, mv) in history.iter().enumerate() {
        if idx % 2 == 0 {
            let _ = write!(out, "{}. ", idx / 2 + 1);
        }
        let _ = write!(out, "{} ", mv.san);
    }
    out.push_str(result);
    out.push('\n');
    out
}

/// Exports the match as a self-contained animated SVG chessboard cycling through every ply.
pub fn export_animated_svg(history: &[PlayedMove], mode: GameMode) -> String {
    let mut fens: Vec<String> = Vec::with_capacity(history.len() + 1);
    fens.push("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string());
    for mv in history {
        fens.push(mv.fen_after.clone());
    }

    let total_frames = fens.len().max(1);
    let step_secs = 0.9f32;
    let total_dur = total_frames as f32 * step_secs;

    let mut svg = String::new();
    let _ = writeln!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 400 430\" width=\"400\" height=\"430\">"
    );
    let _ = writeln!(
        svg,
        "<rect width=\"400\" height=\"430\" fill=\"#0d1017\"/>"
    );
    let _ = writeln!(
        svg,
        "<text x=\"200\" y=\"22\" fill=\"#56d3f5\" font-family=\"monospace\" font-size=\"13\" text-anchor=\"middle\">termate • {} ({} hamle)</text>",
        mode.label(),
        history.len()
    );

    // Draw 8x8 board
    for rank in 0..8 {
        for file in 0..8 {
            let x = 20 + file * 45;
            let y = 36 + (7 - rank) * 45;
            let fill = if (file + rank) % 2 == 1 {
                "#c4a47c"
            } else {
                "#765034"
            };
            let _ = writeln!(
                svg,
                "<rect x=\"{x}\" y=\"{y}\" width=\"45\" height=\"45\" fill=\"{fill}\"/>"
            );
        }
    }

    // CSS animations for each frame
    let _ = writeln!(svg, "<style>");
    for idx in 0..total_frames {
        let p_start = (idx as f32 / total_frames as f32) * 100.0;
        let p_end = ((idx + 1) as f32 / total_frames as f32) * 100.0;
        let _ = writeln!(
            svg,
            "@keyframes f{idx} {{ 0%,{p_start:.2}% {{ opacity: 0; }} {p_start:.2}%,{p_end:.2}% {{ opacity: 1; }} {p_end:.2}%,100% {{ opacity: 0; }} }}"
        );
        let _ = writeln!(
            svg,
            ".frame{idx} {{ opacity: 0; animation: f{idx} {total_dur:.2}s infinite; }}"
        );
    }
    let _ = writeln!(svg, "</style>");

    for (idx, fen_str) in fens.iter().enumerate() {
        let _ = writeln!(svg, "<g class=\"frame{idx}\">");
        if let Ok(fen) = fen_str.parse::<Fen>() {
            if let Ok(pos) = fen.into_position::<Chess>(CastlingMode::Chess960) {
                let board = pos.board();
                for sq in board.occupied() {
                    if let Some(p) = board.piece_at(sq) {
                        let x = 20 + (sq.file() as u32) * 45 + 22;
                        let y = 36 + (7 - sq.rank() as u32) * 45 + 32;
                        let glyph = svg_glyph(p.color, p.role);
                        let fill = match p.color {
                            Color::White => "#faf6ee",
                            Color::Black => "#161922",
                        };
                        let stroke = match p.color {
                            Color::White => "#161922",
                            Color::Black => "#d8dee9",
                        };
                        let _ = writeln!(
                            svg,
                            "<text x=\"{x}\" y=\"{y}\" font-size=\"30\" text-anchor=\"middle\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"0.8\">{glyph}</text>"
                        );
                    }
                }
            }
        }
        let _ = writeln!(svg, "</g>");
    }

    let _ = writeln!(svg, "</svg>");
    svg
}

fn svg_glyph(color: Color, role: Role) -> &'static str {
    match (color, role) {
        (Color::White, Role::King) => "♔",
        (Color::White, Role::Queen) => "♕",
        (Color::White, Role::Rook) => "♖",
        (Color::White, Role::Bishop) => "♗",
        (Color::White, Role::Knight) => "♘",
        (Color::White, Role::Pawn) => "♙",
        (Color::Black, Role::King) => "♚",
        (Color::Black, Role::Queen) => "♛",
        (Color::Black, Role::Rook) => "♜",
        (Color::Black, Role::Bishop) => "♝",
        (Color::Black, Role::Knight) => "♞",
        (Color::Black, Role::Pawn) => "♟",
    }
}

/// Exports the match as an asciinema v2 `.cast` terminal replay recording.
pub fn export_asciinema_cast(history: &[PlayedMove], mode: GameMode) -> String {
    let mut out = String::new();
    let header = serde_json::json!({
        "version": 2,
        "width": 44,
        "height": 14,
        "title": format!("termate — {}", mode.label()),
    });
    out.push_str(&header.to_string());
    out.push('\n');

    let mut fens: Vec<(String, String)> = Vec::with_capacity(history.len() + 1);
    fens.push((
        "Başlangıç".to_string(),
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string(),
    ));
    for mv in history {
        fens.push((format!("{}. {}", mv.ply, mv.san), mv.fen_after.clone()));
    }

    for (idx, (label, fen_str)) in fens.iter().enumerate() {
        let ts = idx as f64 * 0.85;
        let mut frame = String::from("\x1b[2J\x1b[H");
        let _ = writeln!(frame, "\x1b[1;36mtermate\x1b[0m • {} • {label}\r", mode.label());
        if let Ok(fen) = fen_str.parse::<Fen>() {
            if let Ok(pos) = fen.into_position::<Chess>(CastlingMode::Chess960) {
                let board = pos.board();
                for rank in (0..8).rev() {
                    let _ = write!(frame, "{} ", rank + 1);
                    for file in 0..8 {
                        let sq = shakmaty::Square::from_coords(
                            shakmaty::File::new(file),
                            shakmaty::Rank::new(rank),
                        );
                        let bg = if (file + rank) % 2 == 1 {
                            "\x1b[48;5;180m"
                        } else {
                            "\x1b[48;5;95m"
                        };
                        let ch = match board.piece_at(sq) {
                            Some(p) => {
                                let fg = if p.color == Color::White {
                                    "\x1b[97m"
                                } else {
                                    "\x1b[30m"
                                };
                                format!("{bg}{fg} {} ", svg_glyph(p.color, p.role))
                            }
                            None => format!("{bg}   "),
                        };
                        frame.push_str(&ch);
                    }
                    frame.push_str("\x1b[0m\r\n");
                }
                frame.push_str("   a  b  c  d  e  f  g  h\r\n");
            }
        }

        let event = serde_json::json!([ts, "o", frame]);
        out.push_str(&event.to_string());
        out.push('\n');
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruleset::RuleSet;
    use crate::standard::StandardRuleSet;

    #[test]
    fn exports_pgn_animated_svg_and_asciinema_cast() {
        let mut game = StandardRuleSet::new_classic();
        for san in ["e4", "e5", "Nf3", "Nc6"] {
            game.apply_san_or_uci(san).unwrap();
        }
        let pgn = export_pgn(game.history(), game.outcome(), GameMode::Classic);
        assert!(pgn.contains("1. e4 e5 2. Nf3 Nc6 *"));

        let svg = export_animated_svg(game.history(), GameMode::Classic);
        assert!(svg.contains("<svg") && svg.contains("@keyframes f4"));

        let cast = export_asciinema_cast(game.history(), GameMode::Classic);
        let first_line = cast.lines().next().unwrap();
        let header: serde_json::Value = serde_json::from_str(first_line).unwrap();
        assert_eq!(header["version"], 2);
        assert_eq!(cast.lines().count(), 6);
    }
}
