use crate::eval::{evaluate, role_index, PIECE_VALUES};
use crate::personality::{AiDifficulty, AiPersonality};
use termate_core::{king_castle_dest, Coord, GameMode, PieceKind};
use rand::Rng;
use shakmaty::fen::Fen;
use shakmaty::{CastlingMode, Chess, Color, Move, Position, Role};
use std::time::{Duration, Instant};

const INF: i32 = 100_000;
const MATE_SCORE: i32 = 50_000;

/// Engine configuration for an AI move search.
#[derive(Debug, Clone, Copy)]
pub struct EngineConfig {
    pub personality: AiPersonality,
    pub difficulty: AiDifficulty,
    pub mode: GameMode,
}

/// Best move output returned by `AiEngine`.
#[derive(Debug, Clone)]
pub struct SearchResult {
    pub from: Coord,
    pub to: Coord,
    pub promotion: Option<PieceKind>,
    pub score_cp: i32,
    pub depth: u8,
    pub nodes: u64,
}

struct SearchCtx {
    personality: AiPersonality,
    deadline: Instant,
    nodes: u64,
    stopped: bool,
}

impl SearchCtx {
    fn check_time(&mut self) -> bool {
        if self.nodes & 1023 == 0 && Instant::now() >= self.deadline {
            self.stopped = true;
        }
        self.stopped
    }
}

/// Built-in zero-dependency Rust chess engine.
pub struct AiEngine;

impl AiEngine {
    /// Finds a move for the side to move in `fen_str`.
    pub fn find_best_move(fen_str: &str, cfg: EngineConfig) -> Result<SearchResult, String> {
        let fen: Fen = fen_str
            .parse()
            .map_err(|e| format!("Invalid FEN '{fen_str}': {e}"))?;
        let cm = match cfg.mode {
            GameMode::Chess960 => CastlingMode::Chess960,
            _ => CastlingMode::Standard,
        };
        let pos: Chess = fen
            .into_position(cm)
            .map_err(|e| format!("Illegal position: {e}"))?;

        let legal = pos.legal_moves();
        if legal.is_empty() {
            return Err("No legal moves available".to_string());
        }

        let max_depth = cfg.difficulty.max_depth().max(1);
        let deadline = Instant::now() + Duration::from_millis(cfg.difficulty.time_budget_ms());

        let mut ctx = SearchCtx {
            personality: cfg.personality,
            deadline,
            nodes: 0,
            stopped: false,
        };

        let noise = match cfg.personality {
            AiPersonality::Chaotic => cfg.difficulty.noise_cp().max(25),
            _ => cfg.difficulty.noise_cp(),
        };

        let mut best_moves: Vec<(Move, i32)> = Vec::new();
        let mut completed_depth = 1u8;

        // Iterative deepening within time budget.
        for depth in 1..=max_depth {
            let mut scored: Vec<(Move, i32)> = Vec::with_capacity(legal.len());
            let mut ordered = legal.clone();
            order_moves(&pos, &mut ordered);

            let mut alpha = -INF;
            let beta = INF;

            for mv in ordered {
                let next = match pos.clone().play(&mv) {
                    Ok(p) => p,
                    Err(_) => continue,
                };
                // Keep window wide enough to distinguish candidates within `noise` without
                // letting fail-low clamped scores tie the best move.
                let window_lo = if alpha == -INF {
                    -INF
                } else if noise == 0 {
                    alpha
                } else {
                    (alpha - noise - 1).max(-INF)
                };
                let score = -negamax(&next, depth - 1, -beta, -window_lo, 1, &mut ctx);
                if ctx.stopped && depth > 1 {
                    break;
                }
                if score > window_lo {
                    scored.push((mv, score));
                    if score > alpha {
                        alpha = score;
                    }
                }
            }

            if ctx.stopped && depth > 1 {
                break;
            }
            if !scored.is_empty() {
                scored.sort_by_key(|a| std::cmp::Reverse(a.1));
                best_moves = scored;
                completed_depth = depth;
            }

            // Stop early if forced mate is found.
            if best_moves
                .first()
                .is_some_and(|(_, s)| *s >= MATE_SCORE - 100)
            {
                break;
            }
        }

        let top_score = best_moves[0].1;

        // Pick randomly among moves within `noise` centipawns of the best move,
        // unless we found a forced mate (always play the mate!).
        let chosen = if top_score >= MATE_SCORE - 200 || noise == 0 {
            best_moves[0].clone()
        } else {
            let candidates: Vec<&(Move, i32)> = best_moves
                .iter()
                .filter(|(_, s)| *s >= top_score - noise)
                .collect();
            let idx = rand::thread_rng().gen_range(0..candidates.len());
            candidates[idx].clone()
        };

        let mv = chosen.0;
        let from = Coord::from_shakmaty(mv.from().ok_or("Unexpected drop move")?);
        let to = match mv {
            Move::Castle { king, rook } => match cfg.mode {
                GameMode::Chess960 => Coord::from_shakmaty(rook),
                _ => Coord::from_shakmaty(king_castle_dest(king, rook)),
            },
            _ => Coord::from_shakmaty(mv.to()),
        };
        let promotion = mv.promotion().map(PieceKind::from_shakmaty);

        // Convert side-to-move score to White's perspective for display.
        let white_score = if pos.turn() == Color::White {
            chosen.1
        } else {
            -chosen.1
        };

        Ok(SearchResult {
            from,
            to,
            promotion,
            score_cp: white_score,
            depth: completed_depth,
            nodes: ctx.nodes,
        })
    }
}

fn negamax(
    pos: &Chess,
    depth: u8,
    mut alpha: i32,
    beta: i32,
    ply: i32,
    ctx: &mut SearchCtx,
) -> i32 {
    ctx.nodes += 1;
    if ctx.check_time() {
        return 0;
    }

    if pos.is_checkmate() {
        return -MATE_SCORE + ply;
    }
    if pos.is_stalemate() || pos.is_insufficient_material() || pos.halfmoves() >= 100 {
        return match ctx.personality {
            AiPersonality::Aggressive => -35,
            _ => 0,
        };
    }

    if depth == 0 {
        return quiescence(pos, alpha, beta, 0, ctx);
    }

    let mut moves = pos.legal_moves();
    order_moves(pos, &mut moves);

    let mut best = -INF;
    for mv in moves {
        let Ok(next) = pos.clone().play(&mv) else {
            continue;
        };
        let score = -negamax(&next, depth - 1, -beta, -alpha, ply + 1, ctx);
        if ctx.stopped {
            return 0;
        }
        if score > best {
            best = score;
        }
        if score > alpha {
            alpha = score;
        }
        if alpha >= beta {
            break;
        }
    }

    best
}

fn quiescence(
    pos: &Chess,
    mut alpha: i32,
    beta: i32,
    qply: u8,
    ctx: &mut SearchCtx,
) -> i32 {
    ctx.nodes += 1;
    if ctx.check_time() {
        return 0;
    }

    if pos.is_checkmate() {
        return -MATE_SCORE + 20 + qply as i32;
    }

    let raw = evaluate(pos, ctx.personality);
    let stand_pat = if pos.turn() == Color::White {
        raw
    } else {
        -raw
    };

    if qply >= 4 {
        return stand_pat;
    }

    if stand_pat >= beta {
        return beta;
    }
    if stand_pat > alpha {
        alpha = stand_pat;
    }

    let mut noisy: Vec<Move> = pos
        .legal_moves()
        .into_iter()
        .filter(|m| m.is_capture() || m.promotion().is_some())
        .collect();
    order_slice(pos, &mut noisy);

    for mv in noisy {
        let Ok(next) = pos.clone().play(&mv) else {
            continue;
        };
        let score = -quiescence(&next, -beta, -alpha, qply + 1, ctx);
        if ctx.stopped {
            return 0;
        }
        if score >= beta {
            return beta;
        }
        if score > alpha {
            alpha = score;
        }
    }

    alpha
}

fn order_moves(pos: &Chess, moves: &mut shakmaty::MoveList) {
    order_slice(pos, moves.as_mut_slice());
}

fn order_slice(_pos: &Chess, moves: &mut [Move]) {
    moves.sort_by_cached_key(|m| -move_guess_score(m));
}

fn move_guess_score(mv: &Move) -> i32 {
    let mut score = 0i32;
    if let Some(victim) = mv.capture() {
        let v = PIECE_VALUES[role_index(victim)];
        let a = PIECE_VALUES[role_index(mv.role())];
        score += 10_000 + v * 10 - a;
    }
    if let Some(promo) = mv.promotion() {
        score += 9_000 + PIECE_VALUES[role_index(promo)];
    }
    if mv.is_castle() {
        score += 200;
    }
    if mv.role() == Role::Knight || mv.role() == Role::Bishop {
        score += 30;
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;
    use termate_core::{GameOutcome, RuleSet, StandardRuleSet};

    #[test]
    fn finds_mate_in_one_for_white_and_black() {
        // White Qa5 -> a8# or Qa5 -> b6? Let's use classic back rank: White Ra1 to a8#
        let mut game =
            StandardRuleSet::from_fen("6k1/5ppp/8/8/8/8/8/R6K w - - 0 1", GameMode::Classic)
                .unwrap();
        let res = AiEngine::find_best_move(
            &game.current_fen(),
            EngineConfig {
                personality: AiPersonality::Solid,
                difficulty: AiDifficulty::Level3,
                mode: GameMode::Classic,
            },
        )
        .unwrap();
        game.apply_move(res.from, res.to, res.promotion).unwrap();
        assert_eq!(game.outcome(), GameOutcome::Checkmate(termate_core::Side::White));

        // Black mate in 1: Qh4#
        let mut b_game = StandardRuleSet::from_fen(
            "rnbqkbnr/pppp1ppp/8/4p3/6P1/5P2/PPPPP2P/RNBQKBNR b KQkq - 0 2",
            GameMode::Classic,
        )
        .unwrap();
        let res_b = AiEngine::find_best_move(
            &b_game.current_fen(),
            EngineConfig {
                personality: AiPersonality::Aggressive,
                difficulty: AiDifficulty::Level2,
                mode: GameMode::Classic,
            },
        )
        .unwrap();
        b_game
            .apply_move(res_b.from, res_b.to, res_b.promotion)
            .unwrap();
        assert_eq!(
            b_game.outcome(),
            GameOutcome::Checkmate(termate_core::Side::Black)
        );
    }

    #[test]
    fn captures_undefended_queen() {
        // Black queen on d5 is undefended; White knight on c3 or bishop on c4 can take it, or rook d1xd5
        let game = StandardRuleSet::from_fen(
            "4k3/8/8/3q4/8/8/8/3R2K1 w - - 0 1",
            GameMode::Classic,
        )
        .unwrap();
        let res = AiEngine::find_best_move(
            &game.current_fen(),
            EngineConfig {
                personality: AiPersonality::Solid,
                difficulty: AiDifficulty::Level2,
                mode: GameMode::Classic,
            },
        )
        .unwrap();
        assert_eq!(res.from, Coord::from_algebraic("d1").unwrap());
        assert_eq!(res.to, Coord::from_algebraic("d5").unwrap());
    }

    #[test]
    fn all_personalities_and_chess960_produce_legal_moves() {
        let mut game = StandardRuleSet::new_chess960(Some(123));
        for personality in AiPersonality::all() {
            let res = AiEngine::find_best_move(
                &game.current_fen(),
                EngineConfig {
                    personality,
                    difficulty: AiDifficulty::Level2,
                    mode: GameMode::Chess960,
                },
            )
            .unwrap();
            game.apply_move(res.from, res.to, res.promotion).unwrap();
        }
        assert_eq!(game.history().len(), 3);
    }
}
