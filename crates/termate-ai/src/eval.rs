use crate::personality::AiPersonality;
use termate_core::GameMode;
use shakmaty::fen::Fen;
use shakmaty::{CastlingMode, Chess, Color, Position, Role, Square};

pub const PIECE_VALUES: [i32; 6] = [100, 320, 330, 500, 900, 20000];

// Piece-square tables are indexed from White's perspective with rank 8 at top (index 0..8)
// and rank 1 at bottom (index 56..64).
#[rustfmt::skip]
const PAWN_MG: [i32; 64] = [
     0,   0,   0,   0,   0,   0,   0,   0,
    50,  50,  50,  50,  50,  50,  50,  50,
    10,  10,  20,  30,  30,  20,  10,  10,
     5,   5,  10,  27,  27,  10,   5,   5,
     0,   0,   0,  24,  24,   0,   0,   0,
     5,  -5, -10,   0,   0, -10,  -5,   5,
     5,  10,  10, -22, -22,  10,  10,   5,
     0,   0,   0,   0,   0,   0,   0,   0,
];

#[rustfmt::skip]
const KNIGHT_PST: [i32; 64] = [
   -50, -40, -30, -30, -30, -30, -40, -50,
   -40, -20,   0,   5,   5,   0, -20, -40,
   -30,   5,  12,  18,  18,  12,   5, -30,
   -30,   0,  16,  22,  22,  16,   0, -30,
   -30,   5,  16,  22,  22,  16,   5, -30,
   -30,   0,  12,  15,  15,  12,   0, -30,
   -40, -20,   0,   5,   5,   0, -20, -40,
   -50, -40, -30, -30, -30, -30, -40, -50,
];

#[rustfmt::skip]
const BISHOP_PST: [i32; 64] = [
   -20, -10, -10, -10, -10, -10, -10, -20,
   -10,   0,   0,   0,   0,   0,   0, -10,
   -10,   0,   8,  12,  12,   8,   0, -10,
   -10,   6,   6,  12,  12,   6,   6, -10,
   -10,   0,  12,  12,  12,  12,   0, -10,
   -10,  10,  10,  10,  10,  10,  10, -10,
   -10,   6,   0,   0,   0,   0,   6, -10,
   -20, -10, -10, -10, -10, -10, -10, -20,
];

#[rustfmt::skip]
const ROOK_PST: [i32; 64] = [
     0,   0,   0,   0,   0,   0,   0,   0,
     8,  14,  14,  14,  14,  14,  14,   8,
    -5,   0,   0,   0,   0,   0,   0,  -5,
    -5,   0,   0,   0,   0,   0,   0,  -5,
    -5,   0,   0,   0,   0,   0,   0,  -5,
    -5,   0,   0,   0,   0,   0,   0,  -5,
    -5,   0,   0,   0,   0,   0,   0,  -5,
     0,   0,   0,   6,   6,   0,   0,   0,
];

#[rustfmt::skip]
const QUEEN_PST: [i32; 64] = [
   -20, -10, -10,  -5,  -5, -10, -10, -20,
   -10,   0,   0,   0,   0,   0,   0, -10,
   -10,   0,   6,   6,   6,   6,   0, -10,
    -5,   0,   6,   6,   6,   6,   0,  -5,
     0,   0,   6,   6,   6,   6,   0,  -5,
   -10,   5,   6,   6,   6,   6,   0, -10,
   -10,   0,   5,   0,   0,   0,   0, -10,
   -20, -10, -10,  -5,  -5, -10, -10, -20,
];

#[rustfmt::skip]
const KING_MG: [i32; 64] = [
   -30, -40, -40, -50, -50, -40, -40, -30,
   -30, -40, -40, -50, -50, -40, -40, -30,
   -30, -40, -40, -50, -50, -40, -40, -30,
   -30, -40, -40, -50, -50, -40, -40, -30,
   -20, -30, -30, -40, -40, -30, -30, -20,
   -10, -20, -20, -20, -20, -20, -20, -10,
    20,  20,   0,   0,   0,   0,  20,  20,
    20,  30,  10,   0,   0,  10,  30,  20,
];

#[rustfmt::skip]
const KING_EG: [i32; 64] = [
   -50, -40, -30, -20, -20, -30, -40, -50,
   -30, -20, -10,   0,   0, -10, -20, -30,
   -30, -10,  20,  30,  30,  20, -10, -30,
   -30, -10,  30,  40,  40,  30, -10, -30,
   -30, -10,  30,  40,  40,  30, -10, -30,
   -30, -10,  20,  30,  30,  20, -10, -30,
   -30, -30,   0,   0,   0,   0, -30, -30,
   -50, -30, -30, -30, -30, -30, -30, -50,
];

pub const fn role_index(role: Role) -> usize {
    match role {
        Role::Pawn => 0,
        Role::Knight => 1,
        Role::Bishop => 2,
        Role::Rook => 3,
        Role::Queen => 4,
        Role::King => 5,
    }
}

fn pst_index(sq: Square, color: Color) -> usize {
    let file = sq.file() as usize;
    let rank = sq.rank() as usize;
    let row = match color {
        Color::White => 7 - rank,
        Color::Black => rank,
    };
    row * 8 + file
}

/// Evaluates the position in centipawns from **White's** perspective.
pub fn evaluate(pos: &Chess, personality: AiPersonality) -> i32 {
    let board = pos.board();

    // Non-pawn material sum to blend midgame / endgame king table.
    let mut non_pawn_material = 0i32;
    let mut score = 0i32;

    let white_king = board.king_of(Color::White);
    let black_king = board.king_of(Color::Black);

    for color in [Color::White, Color::Black] {
        let sign = if color == Color::White { 1 } else { -1 };
        let color_bb = board.by_color(color);

        for role in [
            Role::Pawn,
            Role::Knight,
            Role::Bishop,
            Role::Rook,
            Role::Queen,
        ] {
            let bb = color_bb & board.by_role(role);
            let val = PIECE_VALUES[role_index(role)];
            for sq in bb {
                if role != Role::Pawn {
                    non_pawn_material += val;
                }
                let idx = pst_index(sq, color);
                let pst = match role {
                    Role::Pawn => PAWN_MG[idx],
                    Role::Knight => KNIGHT_PST[idx],
                    Role::Bishop => BISHOP_PST[idx],
                    Role::Rook => ROOK_PST[idx],
                    Role::Queen => QUEEN_PST[idx],
                    Role::King => 0,
                };

                let mut term = val + pst;

                // Personality adjustments
                match personality {
                    AiPersonality::Aggressive => {
                        let advancement = match color {
                            Color::White => sq.rank() as i32,
                            Color::Black => 7 - sq.rank() as i32,
                        };
                        if role != Role::Pawn {
                            term += advancement * 3;
                        }
                        if let Some(ek) = if color == Color::White {
                            black_king
                        } else {
                            white_king
                        } {
                            let df = (sq.file() as i32 - ek.file() as i32).abs();
                            let dr = (sq.rank() as i32 - ek.rank() as i32).abs();
                            if df + dr <= 3 && role != Role::Pawn {
                                term += 16;
                            }
                        }
                    }
                    AiPersonality::Solid => {
                        if role == Role::Pawn && (sq.file() as u8 == 3 || sq.file() as u8 == 4) {
                            term += 8;
                        }
                    }
                    AiPersonality::Chaotic => {
                        if role == Role::Knight || role == Role::Bishop {
                            let center_dist = (sq.file() as i32 * 2 - 7).abs()
                                + (sq.rank() as i32 * 2 - 7).abs();
                            term += (14 - center_dist) * 2;
                        }
                    }
                }

                score += sign * term;
            }
        }

        // Bishop pair bonus
        let bishop_count = (color_bb & board.by_role(Role::Bishop)).count();
        if bishop_count >= 2 {
            let bonus = match personality {
                AiPersonality::Solid => 35,
                _ => 25,
            };
            score += sign * bonus;
        }
    }

    // Endgame phase: 0 (opening) .. 256 (pure endgame)
    let phase = ((6200 - non_pawn_material.min(6200)) * 256) / 6200;

    for color in [Color::White, Color::Black] {
        let sign = if color == Color::White { 1 } else { -1 };
        if let Some(ksq) = board.king_of(color) {
            let idx = pst_index(ksq, color);
            let mg = KING_MG[idx];
            let eg = KING_EG[idx];
            let blended = (mg * (256 - phase) + eg * phase) / 256;
            let safety_mult = match personality {
                AiPersonality::Solid => 125,
                AiPersonality::Aggressive => 85,
                AiPersonality::Chaotic => 95,
            };
            score += sign * (blended * safety_mult / 100);
        }
    }

    if pos.is_check() {
        let bonus = match personality {
            AiPersonality::Aggressive => 25,
            _ => 15,
        };
        let checked_sign = if pos.turn() == Color::White { -1 } else { 1 };
        score += checked_sign * bonus;
    }

    score
}

/// Evaluates a FEN string from White's perspective (used for the live Eval Bar).
pub fn evaluate_fen(fen_str: &str, mode: GameMode) -> i32 {
    let Ok(fen) = fen_str.parse::<Fen>() else {
        return 0;
    };
    let cm = match mode {
        GameMode::Chess960 => CastlingMode::Chess960,
        _ => CastlingMode::Standard,
    };
    let Ok(pos) = fen.into_position::<Chess>(cm) else {
        return 0;
    };
    if pos.is_checkmate() {
        return if pos.turn() == Color::White {
            -30_000
        } else {
            30_000
        };
    }
    if pos.is_stalemate() || pos.is_insufficient_material() {
        return 0;
    }
    evaluate(&pos, AiPersonality::Solid)
}
