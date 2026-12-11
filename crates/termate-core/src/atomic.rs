use crate::custom_board::{
    compute_custom_captures, needs_pawn_promo, parse_uci_like, step_coord, CustomBoard, MoveOpts,
};
use crate::ruleset::RuleSet;
use crate::types::{Coord, GameMode, GameOutcome, Piece, PieceKind, PlayedMove, Side};
use crate::view::{BoardView, SquareView, Visibility};

#[derive(Clone)]
struct AtomicState {
    board: CustomBoard,
    turn: Side,
    outcome: GameOutcome,
    blast_center: Option<Coord>,
}

/// Atomic Chess: every capture detonates a 3x3 blast (pawns survive adjacent explosions).
pub struct AtomicRuleSet {
    start_board: CustomBoard,
    states: Vec<AtomicState>,
    history: Vec<PlayedMove>,
}

impl Default for AtomicRuleSet {
    fn default() -> Self {
        Self::new()
    }
}

impl AtomicRuleSet {
    pub fn new() -> Self {
        let start = CustomBoard::standard_initial();
        Self {
            start_board: start.clone(),
            states: vec![AtomicState {
                board: start,
                turn: Side::White,
                outcome: GameOutcome::Ongoing,
                blast_center: None,
            }],
            history: Vec::new(),
        }
    }

    fn current(&self) -> &AtomicState {
        self.states.last().expect("Atomic always has initial state")
    }

    fn opts() -> MoveOpts {
        MoveOpts {
            duck: None,
            allow_king_capture: false, // Kings can never capture in Atomic
            phantom_pawn_side: None,
            sniper_bishop_side: None,
        }
    }

    /// Applies move + 3x3 atomic blast. Returns `Err` if the mover blows up their own king.
    fn simulate_atomic(
        board: &CustomBoard,
        mover: Side,
        from: Coord,
        to: Coord,
        promotion: Option<PieceKind>,
    ) -> Result<(CustomBoard, Option<Piece>, bool, GameOutcome), String> {
        let piece = board
            .at(from)
            .filter(|p| p.side == mover)
            .ok_or_else(|| "Geçerli taş yok".to_string())?;
        let mut next = board.clone();
        let captured = next.at(to);
        let is_promo = needs_pawn_promo(piece, to);
        let placed = if is_promo {
            Piece::new(piece.side, promotion.unwrap_or(PieceKind::Queen))
        } else {
            piece
        };

        next.set(from, None);
        if captured.is_some() {
            // Capturing piece and captured piece both vaporize, plus all non-pawns in 3x3!
            next.set(to, None);
            for df in -1i8..=1 {
                for dr in -1i8..=1 {
                    if df == 0 && dr == 0 {
                        continue;
                    }
                    if let Some(adj) = step_coord(to.file as i8 + df, to.rank as i8 + dr) {
                        if let Some(victim) = next.at(adj) {
                            if victim.kind != PieceKind::Pawn {
                                next.set(adj, None);
                            }
                        }
                    }
                }
            }
        } else {
            next.set(to, Some(placed));
        }

        let own_king_alive = next.find_king(mover).is_some();
        if !own_king_alive {
            return Err("Kendi şahını patlatamazsın".to_string());
        }
        let enemy_king_alive = next.find_king(mover.opposite()).is_some();
        let outcome = if !enemy_king_alive {
            GameOutcome::Checkmate(mover)
        } else {
            GameOutcome::Ongoing
        };

        Ok((next, captured, is_promo, outcome))
    }

    fn build_view(&self, ply: usize) -> BoardView {
        let state = &self.states[ply];
        let last_move = if ply > 0 {
            self.history.get(ply - 1)
        } else {
            None
        };

        let mut squares = Vec::with_capacity(64);
        for idx in 0..64 {
            let coord = Coord::from_index(idx).unwrap();
            let piece = state.board.cells[idx];
            let w_att = state.board.attackers_at(coord, Side::White, Self::opts());
            let b_att = state.board.attackers_at(coord, Side::Black, Self::opts());
            let is_blast_zone = state.blast_center.is_some_and(|bc| {
                (bc.file as i8 - coord.file as i8).abs() <= 1
                    && (bc.rank as i8 - coord.rank as i8).abs() <= 1
            });

            squares.push(SquareView {
                coord,
                piece,
                visibility: Visibility::Visible,
                white_attackers: w_att,
                black_attackers: b_att,
                heat: w_att as i8 - b_att as i8,
                is_last_from: last_move.is_some_and(|m| m.from == coord),
                is_last_to: last_move.is_some_and(|m| m.to == coord),
                is_check_king: false,
                effects: Vec::new(),
                has_duck: false,
                cooldown_pct: None,
                is_blast_zone,
            });
        }

        let (cap_w, cap_b, mat) = compute_custom_captures(&self.start_board, &state.board);
        BoardView {
            squares,
            turn: state.turn,
            in_check: false,
            outcome: state.outcome,
            captured_by_white: cap_w,
            captured_by_black: cap_b,
            material_balance: mat,
            opening_name: Some("Atomic: 3x3 Patlamalı Satranç".to_string()),
            fen: state.board.to_fen(state.turn, ply),
            status_banner: Some(
                "Her yeme 3x3 patlama yaratır (piyonlar kurtulur, şah yiyemez)".to_string(),
            ),
            active_protocols: Vec::new(),
            awaiting_duck_placement: false,
            protocol_choices: Vec::new(),
            wave_info: None,
        }
    }
}

impl RuleSet for AtomicRuleSet {
    fn mode(&self) -> GameMode {
        GameMode::Atomic
    }

    fn turn(&self) -> Side {
        self.current().turn
    }

    fn outcome(&self) -> GameOutcome {
        self.current().outcome
    }

    fn last_blast_center(&self) -> Option<Coord> {
        self.current().blast_center
    }

    fn legal_targets_from(&self, from: Coord) -> Vec<Coord> {
        let cur = self.current();
        if cur.outcome.is_over() {
            return Vec::new();
        }
        let Some(p) = cur.board.at(from) else {
            return Vec::new();
        };
        if p.side != cur.turn {
            return Vec::new();
        }
        cur.board
            .pseudo_targets(from, Self::opts())
            .into_iter()
            .filter(|&to| Self::simulate_atomic(&cur.board, cur.turn, from, to, None).is_ok())
            .collect()
    }

    fn needs_promotion(&self, from: Coord, to: Coord) -> bool {
        let cur = self.current();
        cur.board
            .at(from)
            .is_some_and(|p| p.side == cur.turn && needs_pawn_promo(p, to) && cur.board.at(to).is_none())
    }

    fn apply_move(
        &mut self,
        from: Coord,
        to: Coord,
        promotion: Option<PieceKind>,
    ) -> Result<PlayedMove, String> {
        let cur = self.current().clone();
        if cur.outcome.is_over() {
            return Err("Oyun bitti".to_string());
        }
        let piece = cur
            .board
            .at(from)
            .filter(|p| p.side == cur.turn)
            .ok_or_else(|| "Geçerli taş seçilmedi".to_string())?;
        if !cur.board.pseudo_targets(from, Self::opts()).contains(&to) {
            return Err(format!("Geçersiz hamle: {from} -> {to}"));
        }

        let (next_board, captured, is_promo, next_outcome) =
            Self::simulate_atomic(&cur.board, cur.turn, from, to, promotion)?;
        let blast_center = if captured.is_some() { Some(to) } else { None };
        let next_turn = cur.turn.opposite();
        let ply = self.history.len() + 1;
        let fen_after = next_board.to_fen(next_turn, ply);
        let san = if captured.is_some() {
            format!("{from}💥{to}")
        } else {
            format!("{}{from}-{to}", piece.kind.letter())
        };

        let played = PlayedMove {
            ply,
            san,
            uci: format!("{from}{to}"),
            from,
            to,
            captured,
            is_check: false,
            is_castle: false,
            is_promotion: is_promo,
            fen_after,
        };

        self.states.push(AtomicState {
            board: next_board,
            turn: next_turn,
            outcome: next_outcome,
            blast_center,
        });
        self.history.push(played.clone());
        Ok(played)
    }

    fn apply_san_or_uci(&mut self, input: &str) -> Result<PlayedMove, String> {
        let (from, to, promo) =
            parse_uci_like(input).ok_or_else(|| "Koordinat yazın (örn: e2e4)".to_string())?;
        self.apply_move(from, to, promo)
    }

    fn view_for(&self, _viewer: Side) -> BoardView {
        self.build_view(self.states.len() - 1)
    }

    fn history(&self) -> &[PlayedMove] {
        &self.history
    }

    fn undo(&mut self) -> bool {
        if self.history.is_empty() {
            return false;
        }
        self.history.pop();
        self.states.pop();
        true
    }

    fn resign(&mut self, loser: Side) {
        if let Some(last) = self.states.last_mut() {
            if !last.outcome.is_over() {
                last.outcome = GameOutcome::Resigned(loser.opposite());
            }
        }
    }

    fn branch_from_ply(&mut self, ply: usize) -> bool {
        if ply >= self.states.len() {
            return false;
        }
        self.states.truncate(ply + 1);
        self.history.truncate(ply);
        true
    }

    fn view_at_ply(&self, ply: usize, _viewer: Side) -> Option<BoardView> {
        if ply >= self.states.len() {
            return None;
        }
        Some(self.build_view(ply))
    }

    fn current_fen(&self) -> String {
        let cur = self.current();
        cur.board.to_fen(cur.turn, self.history.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_capture_explodes_3x3_and_can_win_by_blowing_up_king() {
        let mut game = AtomicRuleSet::new();
        // 1. Nf3 e6 2. Ne5 a6 3. Nxf7 -> explodes f7 + g8(N) + e8(K) -> White wins!
        game.apply_san_or_uci("g1f3").unwrap();
        game.apply_san_or_uci("e7e6").unwrap();
        game.apply_san_or_uci("f3e5").unwrap();
        game.apply_san_or_uci("a7a6").unwrap();
        let res = game.apply_san_or_uci("e5f7").unwrap();
        assert!(res.captured.is_some());
        assert_eq!(game.outcome(), GameOutcome::Checkmate(Side::White));
        assert_eq!(game.last_blast_center(), Coord::from_algebraic("f7"));
    }
}
